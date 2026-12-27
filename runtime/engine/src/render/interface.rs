//! Paints what an app shows around a film, such as the outline of what is
//! selected or a panel below it.
//!
//! The painter is the same as for the film, but it works on a graphics device
//! of its own. So nothing here waits for a picture of the film, and if one of
//! them fails the other goes on.
mod squares;
mod text;

use super::gpu::{Card, Readback};
use crate::render_policy::DeviceLost;
use anyhow::{Context, Result};
use nothing_paint_wgpu::{Painter, Quality};
use nothing_picture::{
    Blend, Bounds, Color, Drawing, Fill, Group, Ink, Items, Kind, Mask, Outline, Picture, Place,
    Shape, Shared,
};
use squares::{SIDE, Square};
pub use text::{InterfaceFont, Text};

/// So many squares are painted together at most.
const MOST: usize = 1024;

/// So many pixels one picture has at most on each side.
const LONGEST: u32 = 8192;

pub const fn rgb(red: u8, green: u8, blue: u8) -> Color {
    Color {
        red: red as f32 / 255.,
        green: green as f32 / 255.,
        blue: blue as f32 / 255.,
        alpha: 1.,
    }
}

/// Everything inside an outline, in one color.
pub fn filled(outline: impl Into<Shared<Outline>>, color: Color) -> Kind {
    let fill = Fill::Color(color);
    let blend = Blend::Normal;
    Kind::Drawing(Drawing {
        shape: Shape::Outline(outline.into()),
        inks: vec![Ink { fill, blend }],
    })
}

/// Paints things in the pixels of the screen that shows them.
#[derive(Default)]
pub struct InterfacePainter {
    /// It is opened for the first picture, and anew after a failure.
    equipment: Option<Equipment>,
}

impl InterfacePainter {
    /// Paint what lies over a film, in a window that begins at `origin` and has
    /// `size` pixels. One unit is a pixel. The answer is RGBA with 8 bits each,
    /// row by row, and the colors aren't multiplied by their alpha.
    ///
    /// Only the parts of the window are painted that something reaches.
    pub fn paint(&mut self, items: &Items, origin: [u32; 2], size: [u32; 2]) -> Result<Vec<u8>> {
        let mut pixels = vec![0; size[0] as usize * size[1] as usize * 4];
        let origin = origin.map(f64::from);
        let squares = squares::reached(items, origin, size);
        // Where there are smooth edges the painter goes over a whole sheet many
        // times. So the squares without any get sheets of their own.
        let (split, whole): (Vec<_>, Vec<_>) =
            squares.into_iter().partition(|square| square.is_split);
        let (mut split, mut whole) = (split.chunks(MOST), whole.chunks(MOST));
        loop {
            let sheets: Vec<_> = [split.next(), whole.next()].into_iter().flatten().collect();
            if sheets.is_empty() {
                return Ok(pixels);
            }
            let pictures = sheets.iter().map(|squares| sheet(squares, origin));
            let pictures: Vec<_> = pictures.collect();
            for (squares, painted) in sheets.into_iter().zip(self.read(&pictures)?) {
                for (number, square) in squares.iter().enumerate() {
                    let from = spot(number, squares.len());
                    cut_out(
                        (&painted, from, [SIDE; 2]),
                        &mut pixels,
                        size,
                        square.corner,
                    );
                }
            }
        }
    }

    /// Paint a panel with so many pixels, which has something everywhere. The
    /// answer is like that of [`paint`](Self::paint).
    pub fn panel(&mut self, items: &Items, size: [u32; 2]) -> Result<Vec<u8>> {
        let begins = |axis: usize| (0..size[axis]).step_by(LONGEST as usize);
        let corners = begins(1).flat_map(|y| begins(0).map(move |x| [x, y]));
        let corners: Vec<_> = corners.collect();
        let pictures = corners.iter().map(|corner| {
            let sides = [0, 1].map(|axis| LONGEST.min(size[axis] - corner[axis]));
            Picture::of(sides, moved(items, corner.map(|at| -f64::from(at))))
        });
        let pictures: Vec<_> = pictures.collect();
        let mut pixels = vec![0; size[0] as usize * size[1] as usize * 4];
        for (corner, painted) in corners.into_iter().zip(self.read(&pictures)?) {
            cut_out((&painted, [0; 2], painted.size), &mut pixels, size, corner);
        }
        Ok(pixels)
    }

    fn read(&mut self, pictures: &[Picture]) -> Result<Vec<Readback>> {
        self.read_once(pictures).or_else(|error| {
            // A card that was lost doesn't come back, but a new one works.
            if error.is::<DeviceLost>() {
                self.read_once(pictures)
            } else {
                Err(error)
            }
        })
    }

    fn read_once(&mut self, pictures: &[Picture]) -> Result<Vec<Readback>> {
        let mut equipment = match self.equipment.take() {
            Some(equipment) => equipment,
            None => Equipment::open()?,
        };
        let painted = equipment.read(pictures)?;
        // After a failure nobody uses it again.
        self.equipment = Some(equipment);
        Ok(painted)
    }
}

/// All things, but somewhere else.
fn moved(items: &Items, by: [f64; 2]) -> Items {
    let mut moved = Items::default();
    let group = moved.open();
    for thing in items {
        moved.copy(&thing);
    }
    moved.close(group, Place::HERE.moved(by), Group::default());
    moved
}

/// Some squares side by side, each where [`spot`] says.
fn sheet(squares: &[Square<'_>], origin: [f64; 2]) -> Picture {
    let mut items = Items::default();
    for (number, square) in squares.iter().enumerate() {
        let group = items.open();
        for thing in &square.things {
            items.copy(thing);
        }
        // A thing goes on beyond the square, where another one begins.
        let corner = [0, 1].map(|axis| origin[axis] + f64::from(square.corner[axis]));
        let bounds = Bounds::of([f64::from(SIDE); 2]).moved(corner);
        let mask = Mask::Outline {
            place: Place::HERE,
            outline: Shared::new(bounds.into()),
        };
        let spot = spot(number, squares.len()).map(f64::from);
        let place = Place::HERE.moved([spot[0] - corner[0], spot[1] - corner[1]]);
        let about = Group {
            mask: Some(mask),
            ..Group::default()
        };
        items.close(group, place, about);
    }
    let counts = counts(squares.len());
    Picture::of(counts.map(|count| count as u32 * SIDE), items)
}

/// How many squares a sheet with so many of them has side by side, and how many
/// below each other. While something moves their number changes all the time.
/// In steps of four the size of the sheet seldom does, and then the painter can
/// use its textures again.
fn counts(squares: usize) -> [usize; 2] {
    let across = ((squares - 1).isqrt() + 1).next_multiple_of(4);
    [across, squares.div_ceil(across).next_multiple_of(4)]
}

/// Where one of so many squares lies on their sheet, in pixels.
fn spot(number: usize, squares: usize) -> [u32; 2] {
    let [across, _] = counts(squares);
    [number % across, number / across].map(|count| count as u32 * SIDE)
}

/// Bring a part of what was painted to its place in a window with so many
/// pixels. The part has a corner and two sides.
fn cut_out(
    (painted, from, sides): (&Readback, [u32; 2], [u32; 2]),
    window: &mut [u8],
    size: [u32; 2],
    to: [u32; 2],
) {
    let [width, height] = [0, 1].map(|axis| sides[axis].min(size[axis] - to[axis]));
    let bytes = |[x, y]: [u32; 2], row: u32, across: u32| {
        let start = ((y + row) as usize * across as usize + x as usize) * 4;
        start..start + width as usize * 4
    };
    for row in 0..height {
        let from = &painted.pixels[bytes(from, row, painted.size[0])];
        let to = &mut window[bytes(to, row, size[0])];
        for (from, to) in from.as_chunks().0.iter().zip(to.as_chunks_mut().0) {
            *to = straight(*from);
        }
    }
}

/// The same color, but not multiplied by its alpha any more.
fn straight(color @ [red, green, blue, alpha]: [u8; 4]) -> [u8; 4] {
    if matches!(alpha, 0 | 255) {
        return color;
    }
    let whole = u32::from(alpha);
    let part = |part: u8| ((u32::from(part) * 255 + whole / 2) / whole).min(255) as u8;
    [part(red), part(green), part(blue), alpha]
}

/// What it takes to paint.
struct Equipment {
    card: Card,
    device: wgpu::Device,
    queue: wgpu::Queue,
    painter: Painter,
}

impl Equipment {
    fn open() -> Result<Self> {
        let (card, device, queue) = Card::open(wgpu::Backends::all())
            .context("open the graphics card for what is shown around the film")?;
        let painter = Painter::new(&device, &queue);
        Ok(Self {
            card,
            device,
            queue,
            painter,
        })
    }

    fn read(&mut self, pictures: &[Picture]) -> Result<Vec<Readback>> {
        let mut painted = Vec::with_capacity(pictures.len());
        for picture in pictures {
            let texture = (self.painter).paint(picture, Quality::Finished, "the interface")?;
            painted.push(texture);
        }
        let commands = self.device.create_command_encoder(&Default::default());
        let on = (&self.card, &self.device, &self.queue);
        Readback::all(&painted, commands, on, || self.painter.finished())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RENDER_TEST_READBACK_LOSSES, render::gpu::coarse};
    use nothing_picture::{Cap, Join, Pen, Rule, Stroke};

    const RED: Color = rgb(255, 0, 0);

    fn line(points: &[[f64; 2]], width: f64) -> Outline {
        let mut pen = Pen::default();
        pen.start(points[0]);
        for &point in &points[1..] {
            pen.line(point);
        }
        Outline::Trace(pen.finish(Rule::NonZero)).stroked(&Stroke {
            width,
            cap: Cap::Butt,
            join: Join::Round,
            limit: 4.,
        })
    }

    fn one(kind: Kind) -> Items {
        let mut items = Items::default();
        items.push(Place::HERE, kind);
        items
    }

    fn pixel(pixels: &[u8], [width, _]: [u32; 2], [x, y]: [u32; 2]) -> [u8; 4] {
        let at = (y as usize * width as usize + x as usize) * 4;
        pixels[at..][..4].try_into().unwrap()
    }

    #[test]
    fn squares_look_as_if_the_window_was_painted_at_once() -> Result<()> {
        let mut items = Items::default();
        let bent = [[-20., 30.], [150., 90.], [90., 190.], [310., 250.]];
        items.push(Place::HERE.moved([700., 90.]), filled(line(&bent, 3.), RED));
        let ring = Outline::Ellipse(Bounds::of([170., 110.]));
        items.push(
            Place::turned(20.).moved([800., 130.]),
            filled(line(&[[0., 0.], [170., 0.]], 9.), rgb(0, 90, 255)),
        );
        let group = items.open();
        let half = Color {
            alpha: 0.5,
            ..rgb(20, 200, 60)
        };
        items.push(Place::HERE.moved([830., 170.]), filled(ring, half));
        let window = Outline::from(Bounds::of([140., 80.]).moved([820., 200.]));
        let mask = Mask::Outline {
            place: Place::HERE,
            outline: Shared::new(window),
        };
        let about = Group {
            mask: Some(mask),
            ..Group::default()
        };
        items.close(group, Place::HERE, about);

        let (origin, size) = ([701, 97], [290, 230]);
        let mut painter = InterfacePainter::default();
        let squares = painter.paint(&items, origin, size)?;
        let whole = painter.panel(&moved(&items, origin.map(|at| -f64::from(at))), size)?;
        // How much of each color shows.
        let shown = |pixel: &[u8]| {
            let alpha = u32::from(pixel[3]);
            let [red, green, blue] =
                [0, 1, 2].map(|part| (u32::from(pixel[part]) * alpha + 127) / 255);
            [red, green, blue, alpha]
        };
        let mut uneven = 0;
        for (one, other) in squares.chunks(4).zip(whole.chunks(4)) {
            let [one, other] = [one, other].map(shown);
            let far = (0..4).map(|part| one[part].abs_diff(other[part]));
            // An edge that runs through a sample may take it or leave it.
            let far = far.max().unwrap();
            assert!(far <= 17, "{one:?} is not {other:?}");
            uneven += usize::from(far > 1);
        }
        // Windows' driver in software rounds at twice as many of them.
        let device = &painter.equipment.context("it has painted")?.device;
        let most = 40 * (1 + usize::from(coarse(device)));
        assert!(uneven < most, "{uneven} pixels differ");
        Ok(())
    }

    #[test]
    fn colors_are_not_multiplied_by_their_alpha() -> Result<()> {
        let half = Bounds::of([7.5, 20.]).moved([10., 10.]);
        let items = one(filled(Outline::from(half), rgb(200, 100, 50)));
        let size = [30, 40];
        let pixels = InterfacePainter::default().paint(&items, [0; 2], size)?;
        assert_eq!(pixel(&pixels, size, [16, 20]), [200, 100, 50, 255]);
        let [red, green, blue, alpha] = pixel(&pixels, size, [17, 20]);
        assert!((120..=136).contains(&alpha), "{alpha}");
        for (part, whole) in [(red, 200), (green, 100), (blue, 50)] {
            assert!(part.abs_diff(whole) <= 1, "{part} is not {whole}");
        }
        assert_eq!(pixel(&pixels, size, [18, 20]), [0; 4]);
        Ok(())
    }

    #[test]
    fn a_window_can_be_bigger_than_a_texture() -> Result<()> {
        let mut painter = InterfacePainter::default();
        let size = [16_384, 70];
        let long = one(filled(line(&[[105., 235.], [16_105., 235.]], 2.), RED));
        let pixels = painter.paint(&long, [100, 200], size)?;
        let lit = pixels.chunks(4).filter(|pixel| *pixel == [255, 0, 0, 255]);
        assert_eq!(lit.count(), 16_000 * 2);
        for (at, red) in [(4, 0), (5, 255), (8191, 255), (16_004, 255), (16_005, 0)] {
            assert_eq!(pixel(&pixels, size, [at, 34])[0], red, "{at}");
        }
        // This one takes more than one sheet.
        let size = [33 * SIDE, 33 * SIDE];
        let wide = one(filled(Outline::from(Bounds::of([3000.; 2])), RED));
        let pixels = painter.paint(&wide, [0; 2], size)?;
        assert!(pixels.chunks(4).all(|pixel| pixel == [255, 0, 0, 255]));
        Ok(())
    }

    #[test]
    fn a_panel_can_be_wider_than_a_texture() -> Result<()> {
        let mut items = one(filled(Outline::from(Bounds::of([20_000., 9.])), RED));
        let late = Bounds::of([3., 2.]).moved([f64::from(LONGEST) - 1., 5.]);
        items.push(Place::HERE, filled(Outline::from(late), rgb(0, 0, 255)));
        let size = [LONGEST + 5, 9];
        let pixels = InterfacePainter::default().panel(&items, size)?;
        for (number, pixel) in pixels.chunks(4).enumerate() {
            let at = [number as u32 % size[0], number as u32 / size[0]];
            let is_late = (LONGEST - 1..LONGEST + 2).contains(&at[0]) && (5..7).contains(&at[1]);
            let color = if is_late {
                [0, 0, 255, 255]
            } else {
                [255, 0, 0, 255]
            };
            assert_eq!(pixel, color, "{at:?}");
        }
        Ok(())
    }

    #[test]
    fn a_card_is_opened_for_the_first_thing_that_shows() -> Result<()> {
        let mut painter = InterfacePainter::default();
        let beside = one(filled(Outline::from(Bounds::of([50.; 2])), RED));
        assert_eq!(painter.paint(&beside, [60, 0], [9, 4])?, [0; 9 * 4 * 4]);
        assert!(painter.equipment.is_none());
        assert_eq!(painter.paint(&beside, [40, 0], [1, 1])?, [255, 0, 0, 255]);
        assert!(painter.equipment.is_some());
        Ok(())
    }

    #[test]
    fn a_card_that_was_lost_is_replaced_once() -> Result<()> {
        let mut painter = InterfacePainter::default();
        let items = one(filled(Outline::from(Bounds::of([50.; 2])), RED));
        let mut paint = |losses| {
            RENDER_TEST_READBACK_LOSSES.set(losses);
            painter.paint(&items, [0; 2], [1; 2])
        };
        assert_eq!(paint(1)?, [255, 0, 0, 255]);
        let error = paint(2).unwrap_err();
        assert!(error.is::<DeviceLost>(), "{error:#}");
        assert_eq!(paint(0)?, [255, 0, 0, 255]);
        Ok(())
    }
}

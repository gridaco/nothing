//! How what is being described lands on pixels.
use super::finite_scalar;
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Result, ensure};
use nothing_paint_wgpu::look::COARSE;
use nothing_picture::{Effect, GAUSSIAN_DEVIATIONS, Lens, Pose, Seen, View};
use skia_safe::{IRect, M44, Matrix, Rect, RoundOut};
use std::rc::Rc;

/// From the units a thing is written in to the pixels it is painted on. A
/// scene needs it only to be sharp enough and to bound work: how finely a
/// brush is cut, how large an SVG is drawn, how much of a mark can show.
#[derive(Clone)]
pub(super) struct PixelGrid {
    /// Multiplied one place after the other, as a painter does. Joining two
    /// places first would round differently.
    to_pixels: M44,
    /// The pixels on which anything that stands here can show.
    visible: IRect,
    /// An author's shader can read all of it, also past those. It gets that in a
    /// coarser image, which has so many pixels at most.
    coarse: Option<f32>,
    /// On a plane that stands in space. Its pixels are those of its nearest
    /// point, and what is farther away gets fewer.
    plane: Option<Rc<PlaneInView>>,
}

/// How a camera sees a plane.
pub(super) struct PlaneInView {
    pub(super) pose: Pose,
    lens: Lens,
    view: View,
    /// How many pixels a unit of the scene takes in the picture.
    scale: f64,
    /// The box around all that is seen of it, in its own units.
    seen: [[f64; 2]; 2],
    /// How far ahead its nearest point is.
    nearest: f64,
    /// How many pixels of its own the plane has for a unit.
    density: f64,
}

/// Something on a plane can go from the camera to the horizon. That gets no
/// more pixels than this in a row.
const LONGEST: f64 = MAX_SURFACE_DIMENSION as f64;

/// The power of two below or above. Then what stands on a plane stays the same
/// while the camera moves, until it is seen half or twice as large.
fn power_of_two(density: f64, round: fn(f64) -> f64) -> f64 {
    2_f64.powi(round(density.log2()) as i32)
}

impl PlaneInView {
    /// `scale` is how many pixels a unit of the scene takes in the picture.
    pub(super) fn new(
        (lens, scale): (Lens, f64),
        view: View,
        pose: Pose,
        seen: &Seen,
    ) -> Result<Self> {
        let mut plane = Self {
            pose,
            lens,
            view,
            scale,
            seen: seen.bounds(),
            nearest: seen.nearest,
            density: 1.,
        };
        plane.density = power_of_two(plane.density_in(plane.seen), f64::floor);
        ensure!(
            finite_scalar(plane.density)? > 0.,
            "invalid local plane scale"
        );
        let mut ends = plane.seen.as_flattened().iter();
        ensure!(
            ends.all(|end| ((end * plane.density) as f32).is_finite()),
            "invalid local plane transform"
        );
        Ok(plane)
    }

    /// How many pixels a unit takes in the picture where a box on the plane is
    /// nearest. What is out of sight counts like the edge next to it.
    fn density_in(&self, [min, max]: [[f64; 2]; 2]) -> f64 {
        let [low, high] = self.seen;
        let [min, max] = [min, max].map(|corner| {
            let inside = |axis: usize| corner[axis].max(low[axis]).min(high[axis]);
            [inside(0), inside(1)]
        });
        let corners = [min, [max[0], min[1]], [min[0], max[1]], max];
        let ahead = corners.map(|corner| self.view.ahead(&self.pose, corner));
        let nearest = ahead.into_iter().fold(f64::INFINITY, f64::min);
        let longest = (max[0] - min[0]).max(max[1] - min[1]);
        (self.scale * self.lens.scale(nearest.max(self.nearest))).min(LONGEST / longest)
    }
}

impl PixelGrid {
    /// The pixels of a whole image. `scale` is how many a unit takes.
    pub(super) fn new(size: [u32; 2], scale: [f32; 2]) -> Self {
        let [width, height] = size.map(|side| side as i32);
        Self {
            to_pixels: M44::scale(scale[0], scale[1], 1.),
            visible: IRect::from_wh(width, height),
            coarse: None,
            plane: None,
        }
    }

    /// The pixels of a plane. Only as many count as a camera sees.
    pub(super) fn on_plane(plane: PlaneInView) -> Self {
        let scale = plane.density as f32;
        let [min, max] = (plane.seen).map(|corner| corner.map(|at| (at * plane.density) as f32));
        Self {
            to_pixels: M44::scale(scale, scale, 1.),
            visible: Rect::new(min[0], min[1], max[0], max[1]).round_out(),
            coarse: None,
            plane: Some(Rc::new(plane)),
        }
    }

    /// How much finer than its plane something inside of a box is seen that
    /// stands here. In a flat scene everything is seen alike.
    fn nearness(&self, bounds: Rect) -> f64 {
        self.plane.as_ref().map_or(1., |plane| {
            let there = self.matrix().map_rect(bounds).0;
            let corner = |x: f32, y: f32| [x, y].map(|at| f64::from(at) / plane.density);
            let ends = [
                corner(there.left, there.top),
                corner(there.right, there.bottom),
            ];
            plane.density_in(ends) / plane.density
        })
    }

    /// The pixels for something inside of a box that stands here. On a plane
    /// they are up to twice as large as those of the picture, never smaller.
    pub(super) fn near(&self, bounds: Rect) -> Self {
        let nearness = power_of_two(self.nearness(bounds), f64::floor) as f32;
        if nearness == 1. {
            return self.clone();
        }
        let mut to_pixels = M44::scale(nearness, nearness, 1.);
        to_pixels.pre_concat(&self.to_pixels);
        let visible = Rect::from_irect(self.visible);
        let [left, top, right, bottom] =
            [visible.left, visible.top, visible.right, visible.bottom].map(|at| at * nearness);
        Self {
            to_pixels,
            visible: Rect::new(left, top, right, bottom).round_out(),
            coarse: self.coarse,
            plane: self.plane.clone(),
        }
    }

    /// Use the units of a thing that stands here.
    pub(super) fn stand(&mut self, place: &Matrix) {
        self.to_pixels.pre_concat(&M44::from(place));
    }

    /// Nothing shows past these edges.
    pub(super) fn clip(&mut self, edges: Rect) {
        let edges: IRect = self.matrix().map_rect(edges).0.round_out();
        self.visible = IRect::intersect(&self.visible, &edges).unwrap_or_default();
    }

    /// Nothing that stands here shows.
    pub(super) fn hide(&mut self) {
        self.visible = IRect::default();
        self.coarse = None;
    }

    /// Effects show pixels around the ones they read. The image of a scene ends
    /// at its edges, and past them its outermost colors go on.
    pub(super) fn reach(&mut self, effects: &[Effect], edges: Option<Rect>) {
        if self.visible.is_empty() {
            return;
        }
        let matrix = self.matrix();
        // Around each pixel that shows.
        let around = |visible: IRect, sigma: f32, [dx, dy]: [f32; 2]| -> IRect {
            let support = GAUSSIAN_DEVIATIONS as f32 * sigma;
            let spread = Rect::new(-support, -support, support, support).with_offset((-dx, -dy));
            let spread = matrix.map_rect(spread).0;
            let shift = matrix.map_origin();
            let mut read = Rect::from_irect(visible);
            read.left += spread.left - shift.x;
            read.top += spread.top - shift.y;
            read.right += spread.right - shift.x;
            read.bottom += spread.bottom - shift.y;
            read.round_out()
        };
        for effect in effects.iter().rev() {
            self.visible = match effect {
                Effect::Blur { sigma } => around(self.visible, *sigma, [0.; 2]),
                Effect::DropShadow(shadow) | Effect::InnerShadow(shadow) => {
                    let read = around(self.visible, shadow.sigma, shadow.offset);
                    IRect::join(&self.visible, &read)
                }
                Effect::Look(_) => {
                    let sides = [self.visible.width(), self.visible.height()];
                    let shown = sides[0] as f32 * sides[1] as f32;
                    self.coarse = Some(shown.min(COARSE as f32));
                    self.visible
                }
            };
            if let Some(edges) = edges {
                self.visible = nearest(self.visible, &matrix, edges);
            }
        }
    }

    pub(super) fn matrix(&self) -> Matrix {
        self.to_pixels.to_m33()
    }

    /// Every image that something inside of a box is painted on, and the part of
    /// it that can show.
    pub(super) fn images(&self, bounds: Rect) -> impl Iterator<Item = (Matrix, IRect)> {
        let matrix = self.matrix();
        let coarse = self.coarse.map(|pixels| {
            let all = matrix.map_rect(bounds).0;
            let share = (pixels / (all.width() * all.height())).sqrt().min(1.);
            let matrix = Matrix::scale((share, share)) * matrix;
            (matrix, matrix.map_rect(bounds).0.round_out())
        });
        std::iter::once((matrix, self.visible)).chain(coarse)
    }

    /// How many pixels a unit takes inside of a box, across and down.
    pub(super) fn units(&self, bounds: Rect) -> [f32; 2] {
        let nearness = self.nearness(bounds) as f32;
        let matrix = self.matrix();
        [(1., 0.), (0., 1.)].map(|axis| matrix.map_vector(axis).length() * nearness)
    }

    /// How many pixels a unit takes inside of a box, where it is longest. On a
    /// plane this is up to twice as many as the picture has.
    pub(super) fn density(&self, bounds: Rect) -> f32 {
        self.matrix().max_scale() * power_of_two(self.nearness(bounds), f64::ceil) as f32
    }

    /// How long a pixel is in units. Even a single magnified axis can expose
    /// facets. The fit stays isotropic, so that a shear or a stretch never
    /// changes the ratios along an outline.
    pub(super) fn pixel(&self) -> f32 {
        let density = self.matrix().max_scale();
        if density.is_finite() && density > 0. {
            1. / density
        } else {
            1.
        }
    }
}

/// What an area shows of an image that ends at these edges, whose outermost
/// colors go on.
fn nearest(area: IRect, to_pixels: &Matrix, edges: Rect) -> IRect {
    let there: IRect = to_pixels.map_rect(edges).0.round_out();
    let units = to_pixels
        .invert()
        .map(|back| back.map_rect(Rect::from_irect(area)).0);
    let Some(units) = units.filter(Rect::is_finite) else {
        return there;
    };
    let across = [units.left, units.right].map(|x| x.clamp(edges.left, edges.right));
    let down = [units.top, units.bottom].map(|y| y.clamp(edges.top, edges.bottom));
    let near = to_pixels
        .map_rect(Rect::new(across[0], down[0], across[1], down[1]))
        .0;
    // That can be a line or a point.
    let near = near.with_outset((1., 1.)).round_out();
    IRect::intersect(&near, &there).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Color, Look, Shader, Shadow, Shared};

    #[test]
    fn effects_can_bring_in_what_stands_outside_the_picture() {
        let black = Color {
            red: 0.,
            green: 0.,
            blue: 0.,
            alpha: 1.,
        };
        let shadow = |dx| {
            Effect::DropShadow(Shadow {
                sigma: 1.,
                offset: [dx, 0.],
                color: black,
            })
        };
        let visible = |effects: &[Effect]| {
            let mut pixels = PixelGrid::new([20, 10], [2., 1.]);
            pixels.stand(&Matrix::translate((5., 5.)));
            pixels.reach(effects, None);
            pixels.visible
        };
        assert_eq!(visible(&[]), IRect::new(0, 0, 20, 10));
        // Three units are six pixels across and three down.
        assert_eq!(
            visible(&[Effect::Blur { sigma: 1. }]),
            IRect::new(-6, -3, 26, 13)
        );
        // What casts the shadow stands ten units to the left of it.
        assert_eq!(visible(&[shadow(10.)]), IRect::new(-26, -3, 20, 13));
        assert_eq!(
            visible(&[shadow(10.), Effect::Blur { sigma: 1. }]),
            IRect::new(-32, -6, 26, 16)
        );
    }

    #[test]
    fn a_camera_can_bring_in_the_farthest_edge_of_its_scene() {
        // It lies on 8 by 4 pixels, and the picture shows the first two columns.
        let edges = Rect::from_wh(4., 4.);
        let visible = |effect: Effect| {
            let mut pixels = PixelGrid::new([12, 10], [2., 1.]);
            pixels.stand(&Matrix::translate((5., 5.)));
            pixels.clip(edges);
            assert_eq!(pixels.visible, IRect::new(10, 5, 12, 9));
            pixels.reach(&[effect], Some(edges));
            pixels.visible
        };
        let blur = |sigma| Effect::Blur { sigma };
        assert_eq!(visible(blur(0.3)), IRect::new(10, 5, 15, 9));
        assert_eq!(visible(blur(300.)), IRect::new(10, 5, 18, 9));
        // It comes from a hundred units to the right.
        let shadow = Shadow {
            sigma: 0.,
            offset: [-100., 0.],
            color: Color {
                red: 0.,
                green: 0.,
                blue: 0.,
                alpha: 1.,
            },
        };
        let shown = visible(Effect::DropShadow(shadow));
        assert_eq!(shown, IRect::new(10, 5, 18, 9));
    }

    #[test]
    fn edges_that_miss_the_picture_leave_nothing_to_show() {
        let mut pixels = PixelGrid::new([20, 10], [1.; 2]);
        pixels.stand(&Matrix::translate((15.5, 0.)));
        pixels.clip(Rect::from_wh(100., 4.5));
        assert_eq!(pixels.visible, IRect::new(15, 0, 20, 5));
        pixels.stand(&Matrix::translate((10., 0.)));
        pixels.clip(Rect::from_wh(4., 4.));
        assert!(pixels.visible.is_empty());
        // Nothing is left for an effect to bring in.
        pixels.reach(&[Effect::Blur { sigma: 9. }], None);
        assert!(pixels.visible.is_empty());
    }

    /// However large something is and however little of it shows, a shader reads
    /// about as many pixels of it.
    #[test]
    fn a_shader_sees_the_rest_with_no_more_pixels_than_the_picture_has() {
        let look = any_look();
        let mut pixels = PixelGrid::new([20, 10], [1.; 2]);
        pixels.stand(&Matrix::scale((50., 50.)));
        let images = |pixels: &PixelGrid, bounds| -> Vec<_> {
            let images = pixels.images(bounds);
            images
                .map(|(matrix, shown)| (matrix.scale_x(), shown))
                .collect()
        };
        let plain = (50., IRect::new(0, 0, 20, 10));
        let large = Rect::from_xywh(-40., -10., 80., 40.);
        assert_eq!(images(&pixels, large), [plain]);
        pixels.reach(&[look, Effect::Blur { sigma: 0.11 }], None);
        let plain = (50., IRect::new(-17, -17, 37, 27));
        // The look comes before the blur, so it has to fill all that this reads.
        let both = images(&pixels, large);
        assert_eq!(both[0], plain);
        let (scale, shown) = both[1];
        assert!(
            (scale - (54_f32 * 44. / 3200.).sqrt()).abs() < 1e-3,
            "{scale}"
        );
        assert_eq!(shown, IRect::new(-35, -9, 35, 26));
        // Nothing is ever finer than in the picture.
        let small = Rect::from_wh(0.2, 0.2);
        assert_eq!(
            images(&pixels, small),
            [plain, (50., IRect::new(0, 0, 10, 10))]
        );
        // It sees what stands past the edge of the picture, too.
        pixels.clip(Rect::from_xywh(5., 5., 9., 9.));
        assert!(pixels.visible.is_empty());
        assert_eq!(images(&pixels, large)[1], both[1]);
        pixels.hide();
        assert_eq!(images(&pixels, large), [(50., IRect::default())]);
    }

    /// A picture in 8K has four times the pixels of a painter's largest image.
    #[test]
    fn a_shader_sees_the_rest_on_one_image() {
        let mut pixels = PixelGrid::new([7680, 4320], [4.; 2]);
        pixels.reach(&[any_look()], None);
        let far = Rect::from_wh(20_000., 20_000.);
        let (_, shown) = pixels.images(far).nth(1).unwrap();
        let [width, height] = [shown.width(), shown.height()].map(|side| side as u64);
        // Its pixels are whole.
        assert!((width - 1) * (height - 1) <= COARSE, "{shown:?}");
        assert!(width * height > COARSE / 10 * 9, "{shown:?}");
    }

    fn any_look() -> Effect {
        let (file, text) = ("looks/any.wgsl".into(), String::new());
        let shader = Shared::new(Shader { file, text });
        Effect::Look(Look::new(shader, Vec::new(), 0.))
    }

    /// The pixels of a floor, as a camera sees it that looks along it from a
    /// height. Its zero point is right below the camera.
    fn floor(height: f64) -> PixelGrid {
        let lens = Lens {
            pose: Pose::at([0.; 3]),
            projection: 1000.,
            radius: 0.,
            focus: 1.,
            near: 1.,
            far: 1e5,
        };
        let view = lens.view([-500., -500.], [500., 500.]).unwrap();
        let pose = Pose {
            position: [0., height, 0.],
            axes: [[1., 0., 0.], [0., 0., -1.], [0., -1., 0.]],
        };
        let seen = view.of(&pose).unwrap().unwrap();
        PixelGrid::on_plane(PlaneInView::new((lens, 1.), view, pose, &seen).unwrap())
    }

    /// A square on the floor that begins so far ahead.
    fn ahead(distance: f32, side: f32) -> Rect {
        Rect::from_xywh(-side / 2., distance, side, side)
    }

    #[test]
    fn what_is_nearer_on_a_plane_gets_more_pixels() {
        let floor = floor(100.);
        for (distance, finest) in [(200., 5.), (300., 3.33), (1000., 1.), (30_000., 0.0333)] {
            let square = ahead(distance, 10.);
            let [exact, down] = floor.units(square);
            assert!((exact / finest - 1.).abs() < 2e-3, "{exact}, not {finest}");
            assert_eq!(exact, down);
            let (coarse, fine) = (1. / floor.near(square).pixel(), floor.density(square));
            assert!(coarse <= exact * 1.0001 && exact < coarse * 2.0001);
            assert!(fine >= exact * 0.9999 && fine < exact * 2.0001);
            assert_eq!([coarse, fine].map(|n| n.log2().fract()), [0.; 2]);
        }
        // What isn't seen counts like the edge next to it.
        let below = floor.units(ahead(-50., 10.));
        assert_eq!(below, floor.units(ahead(200., 0.)));
        // All of the floor can't be as fine as its nearest point.
        let whole = floor.units(ahead(200., 1e5))[0];
        assert!((whole - 8192. / 99_800.).abs() < 1e-3, "{whole}");
    }

    #[test]
    fn things_on_a_plane_have_their_own_place_and_pixels() {
        let mut pixels = floor(100.);
        let square = ahead(250., 20.);
        let there = pixels.near(square);
        let seen = there.visible;
        pixels.stand(&Matrix::scale((4., 4.)));
        // The same square, in units that are four times as long.
        let square = Rect::from_xywh(-2.5, 62.5, 5., 5.);
        assert_eq!(pixels.units(square), [16.; 2]);
        let here = pixels.near(square);
        assert_eq!(here.visible, seen);
        assert_eq!(here.pixel(), there.pixel() / 4.);
        assert_eq!(
            here.matrix().map_rect(square).0,
            there.matrix().map_rect(ahead(250., 20.)).0
        );
    }
}

//! How what is being described lands on pixels.
use super::fit;
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Result, ensure};
use nothing_paint_wgpu::look::COARSE;
use nothing_picture::{Bounds, Effect, GAUSSIAN_DEVIATIONS, Lens, Place, Point, Pose, Seen, View};
use std::rc::Rc;

/// From the units a thing is written in to the pixels it is painted on. A
/// scene needs it only to be sharp enough and to bound work: how finely a
/// brush is cut, how large an SVG is drawn, how much of a mark can show.
#[derive(Clone)]
pub(super) struct PixelGrid {
    to_pixels: Place,
    /// The pixels on which anything that stands here can show. They are whole.
    visible: Bounds,
    /// An author's shader can read all of it, also past those. It gets that in a
    /// coarser image, which has so many pixels at most.
    coarse: Option<f64>,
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
    seen: Bounds,
    /// How far ahead its nearest point is.
    nearest: f64,
    /// How many pixels of its own the plane has for a unit.
    density: f64,
}

/// Something on a plane can go from the camera to the horizon. That gets no
/// more pixels than this in a row.
const LONGEST: f64 = MAX_SURFACE_DIMENSION as f64;

/// All pixels that a box touches.
pub(super) fn whole(bounds: Bounds) -> Bounds {
    Bounds {
        min: bounds.min.map(f64::floor),
        max: bounds.max.map(f64::ceil),
    }
}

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
        ensure!(fit([plane.density]), "nonfinite computed coordinate");
        ensure!(plane.density as f32 > 0., "invalid local plane scale");
        let ends = plane.seen.min.into_iter().chain(plane.seen.max);
        ensure!(
            fit(ends.map(|end| end * plane.density)),
            "invalid local plane transform"
        );
        Ok(plane)
    }

    /// How many pixels a unit takes in the picture where a box on the plane is
    /// nearest. What is out of sight counts like the edge next to it.
    fn density_in(&self, bounds: Bounds) -> f64 {
        let Bounds { min, max } = self.seen;
        let inside = |corner: Point| [0, 1].map(|axis| corner[axis].max(min[axis]).min(max[axis]));
        let bounds = Bounds {
            min: inside(bounds.min),
            max: inside(bounds.max),
        };
        let ahead = (bounds.corners()).map(|corner| self.view.ahead(&self.pose, corner));
        let nearest = ahead.into_iter().fold(f64::INFINITY, f64::min);
        let [width, height] = bounds.sides();
        let longest = width.max(height);
        (self.scale * self.lens.scale(nearest.max(self.nearest))).min(LONGEST / longest)
    }
}

impl PixelGrid {
    /// The pixels of a whole image. `scale` is how many a unit takes.
    pub(super) fn new(size: [u32; 2], scale: [f64; 2]) -> Self {
        Self {
            to_pixels: Place::scaled(scale),
            visible: Bounds::of(size.map(f64::from)),
            coarse: None,
            plane: None,
        }
    }

    /// The pixels of a plane. Only as many count as a camera sees.
    pub(super) fn on_plane(plane: PlaneInView) -> Self {
        let to_pixels = Place::scaled([plane.density; 2]);
        Self {
            to_pixels,
            visible: whole(to_pixels.around(&plane.seen)),
            coarse: None,
            plane: Some(Rc::new(plane)),
        }
    }

    /// How much finer than its plane something inside of a box is seen that
    /// stands here. In a flat scene everything is seen alike.
    fn nearness(&self, bounds: &Bounds) -> f64 {
        self.plane.as_ref().map_or(1., |plane| {
            let pixel = Place::scaled([plane.density.recip(); 2]);
            let there = pixel.after(&self.to_pixels).around(bounds);
            plane.density_in(there) / plane.density
        })
    }

    /// The pixels for something inside of a box that stands here. On a plane
    /// they are up to twice as large as those of the picture, never smaller.
    pub(super) fn near(&self, bounds: &Bounds) -> Self {
        let nearness = power_of_two(self.nearness(bounds), f64::floor);
        if nearness == 1. {
            return self.clone();
        }
        let nearer = Place::scaled([nearness; 2]);
        Self {
            to_pixels: nearer.after(&self.to_pixels),
            visible: whole(nearer.around(&self.visible)),
            coarse: self.coarse,
            plane: self.plane.clone(),
        }
    }

    /// Use the units of a thing that stands here.
    pub(super) fn stand(&mut self, place: &Place) {
        self.to_pixels = self.to_pixels.after(place);
    }

    /// Nothing shows past these edges.
    pub(super) fn clip(&mut self, edges: &Bounds) {
        let edges = whole(self.to_pixels.around(edges));
        self.visible = self.visible.within(edges);
    }

    /// Nothing that stands here shows.
    pub(super) fn hide(&mut self) {
        self.visible = Bounds::NOTHING;
        self.coarse = None;
    }

    /// Effects show pixels around the ones they read. The image of a scene ends
    /// at its edges, and past them its outermost colors go on.
    pub(super) fn reach(&mut self, effects: &[Effect], edges: Option<&Bounds>) {
        if self.visible.is_empty() {
            return;
        }
        let to_pixels = self.to_pixels;
        // Around each pixel that shows.
        let around = |visible: Bounds, sigma: f32, offset: [f32; 2]| {
            let support = GAUSSIAN_DEVIATIONS * f64::from(sigma);
            let offset = offset.map(f64::from);
            let spread = Bounds {
                min: offset.map(|by| -by - support),
                max: offset.map(|by| -by + support),
            };
            let from_zero = to_pixels.moved(to_pixels.at([0.; 2]).map(|at| -at));
            let spread = from_zero.around(&spread);
            whole(Bounds {
                min: [0, 1].map(|axis| visible.min[axis] + spread.min[axis]),
                max: [0, 1].map(|axis| visible.max[axis] + spread.max[axis]),
            })
        };
        for effect in effects.iter().rev() {
            self.visible = match effect {
                Effect::Blur { sigma } => around(self.visible, *sigma, [0.; 2]),
                Effect::DropShadow(shadow) | Effect::InnerShadow(shadow) => {
                    let read = around(self.visible, shadow.sigma, shadow.offset);
                    self.visible.with(read)
                }
                Effect::Look(_) => {
                    let [width, height] = self.visible.sides();
                    self.coarse = Some((width * height).min(COARSE as f64));
                    self.visible
                }
            };
            if let Some(edges) = edges {
                self.visible = nearest(self.visible, &to_pixels, edges);
            }
        }
    }

    /// Every image that something inside of a box is painted on, and the part of
    /// it that can show.
    pub(super) fn images(&self, bounds: &Bounds) -> impl Iterator<Item = (Place, Bounds)> {
        let coarse = self.coarse.map(|pixels| {
            let [width, height] = self.to_pixels.around(bounds).sides();
            let share = (pixels / (width * height)).sqrt().min(1.);
            let to_pixels = Place::scaled([share; 2]).after(&self.to_pixels);
            (to_pixels, whole(to_pixels.around(bounds)))
        });
        std::iter::once((self.to_pixels, self.visible)).chain(coarse)
    }

    /// How many pixels a unit takes inside of a box, across and down.
    pub(super) fn units(&self, bounds: &Bounds) -> [f64; 2] {
        let nearness = self.nearness(bounds);
        [[1., 0.], [0., 1.]].map(|axis| {
            let [x, y] = self.to_pixels.way(axis);
            x.hypot(y) * nearness
        })
    }

    /// How many pixels a unit takes inside of a box, where it is longest. On a
    /// plane this is up to twice as many as the picture has.
    pub(super) fn density(&self, bounds: &Bounds) -> f64 {
        self.to_pixels.stretch() * power_of_two(self.nearness(bounds), f64::ceil)
    }

    /// How long a pixel is in units. Even a single magnified axis can expose
    /// facets. The fit stays isotropic, so that a shear or a stretch never
    /// changes the ratios along an outline.
    pub(super) fn pixel(&self) -> f64 {
        let pixel = self.to_pixels.stretch().recip();
        if pixel.is_finite() { pixel } else { 1. }
    }
}

/// What an area shows of an image that ends at these edges, whose outermost
/// colors go on.
fn nearest(area: Bounds, to_pixels: &Place, edges: &Bounds) -> Bounds {
    let there = whole(to_pixels.around(edges));
    let Some(back) = to_pixels.back() else {
        return there;
    };
    let units = back.around(&area);
    let inside = |at: Point| [0, 1].map(|axis| at[axis].clamp(edges.min[axis], edges.max[axis]));
    // That can be a line or a point.
    let near = to_pixels.around(&Bounds {
        min: inside(units.min),
        max: inside(units.max),
    });
    let wider = Bounds {
        min: near.min.map(|at| at - 1.),
        max: near.max.map(|at| at + 1.),
    };
    whole(wider).within(there)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Color, Look, Shader, Shadow, Shared};

    fn sides(left: f64, top: f64, right: f64, bottom: f64) -> Bounds {
        Bounds {
            min: [left, top],
            max: [right, bottom],
        }
    }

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
            pixels.stand(&Place::HERE.moved([5.; 2]));
            pixels.reach(effects, None);
            pixels.visible
        };
        assert_eq!(visible(&[]), sides(0., 0., 20., 10.));
        // Three units are six pixels across and three down.
        assert_eq!(
            visible(&[Effect::Blur { sigma: 1. }]),
            sides(-6., -3., 26., 13.)
        );
        // What casts the shadow stands ten units to the left of it.
        assert_eq!(visible(&[shadow(10.)]), sides(-26., -3., 20., 13.));
        assert_eq!(
            visible(&[shadow(10.), Effect::Blur { sigma: 1. }]),
            sides(-32., -6., 26., 16.)
        );
    }

    #[test]
    fn a_camera_can_bring_in_the_farthest_edge_of_its_scene() {
        // It lies on 8 by 4 pixels, and the picture shows the first two columns.
        let edges = Bounds::of([4.; 2]);
        let visible = |effect: Effect| {
            let mut pixels = PixelGrid::new([12, 10], [2., 1.]);
            pixels.stand(&Place::HERE.moved([5.; 2]));
            pixels.clip(&edges);
            assert_eq!(pixels.visible, sides(10., 5., 12., 9.));
            pixels.reach(&[effect], Some(&edges));
            pixels.visible
        };
        let blur = |sigma| Effect::Blur { sigma };
        assert_eq!(visible(blur(0.3)), sides(10., 5., 15., 9.));
        assert_eq!(visible(blur(300.)), sides(10., 5., 18., 9.));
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
        assert_eq!(shown, sides(10., 5., 18., 9.));
    }

    #[test]
    fn edges_that_miss_the_picture_leave_nothing_to_show() {
        let mut pixels = PixelGrid::new([20, 10], [1.; 2]);
        pixels.stand(&Place::HERE.moved([15.5, 0.]));
        pixels.clip(&Bounds::of([100., 4.5]));
        assert_eq!(pixels.visible, sides(15., 0., 20., 5.));
        pixels.stand(&Place::HERE.moved([10., 0.]));
        pixels.clip(&Bounds::of([4.; 2]));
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
        pixels.stand(&Place::scaled([50.; 2]));
        let images = |pixels: &PixelGrid, bounds| -> Vec<_> {
            let images = pixels.images(bounds);
            images
                .map(|(place, shown)| (place.across[0], shown))
                .collect()
        };
        let plain = (50., sides(0., 0., 20., 10.));
        let large = &sides(-40., -10., 40., 30.);
        assert_eq!(images(&pixels, large), [plain]);
        pixels.reach(&[look, Effect::Blur { sigma: 0.11 }], None);
        let plain = (50., sides(-17., -17., 37., 27.));
        // The look comes before the blur, so it has to fill all that this reads.
        let both = images(&pixels, large);
        assert_eq!(both[0], plain);
        let (scale, shown) = both[1];
        assert!(
            (scale - (54_f64 * 44. / 3200.).sqrt()).abs() < 1e-3,
            "{scale}"
        );
        assert_eq!(shown, sides(-35., -9., 35., 26.));
        // Nothing is ever finer than in the picture.
        let small = &Bounds::of([0.2; 2]);
        assert_eq!(
            images(&pixels, small),
            [plain, (50., sides(0., 0., 10., 10.))]
        );
        // It sees what stands past the edge of the picture, too.
        pixels.clip(&sides(5., 5., 14., 14.));
        assert!(pixels.visible.is_empty());
        assert_eq!(images(&pixels, large)[1], both[1]);
        pixels.hide();
        assert_eq!(images(&pixels, large), [(50., Bounds::NOTHING)]);
    }

    /// A picture in 8K has four times the pixels of a painter's largest image.
    #[test]
    fn a_shader_sees_the_rest_on_one_image() {
        let mut pixels = PixelGrid::new([7680, 4320], [4.; 2]);
        pixels.reach(&[any_look()], None);
        let far = Bounds::of([20_000.; 2]);
        let (_, shown) = pixels.images(&far).nth(1).unwrap();
        let [width, height] = shown.sides().map(|side| side as u64);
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
    fn ahead(distance: f64, side: f64) -> Bounds {
        sides(-side / 2., distance, side / 2., distance + side)
    }

    #[test]
    fn what_is_nearer_on_a_plane_gets_more_pixels() {
        let floor = floor(100.);
        for (distance, finest) in [(200., 5.), (300., 3.33), (1000., 1.), (30_000., 0.0333)] {
            let square = &ahead(distance, 10.);
            let [exact, down] = floor.units(square);
            assert!((exact / finest - 1.).abs() < 2e-3, "{exact}, not {finest}");
            assert_eq!(exact, down);
            let (coarse, fine) = (1. / floor.near(square).pixel(), floor.density(square));
            assert!(coarse <= exact * 1.0001 && exact < coarse * 2.0001);
            assert!(fine >= exact * 0.9999 && fine < exact * 2.0001);
            assert_eq!([coarse, fine].map(|n| n.log2().fract()), [0.; 2]);
        }
        // What isn't seen counts like the edge next to it.
        let below = floor.units(&ahead(-50., 10.));
        assert_eq!(below, floor.units(&ahead(200., 0.)));
        // All of the floor can't be as fine as its nearest point.
        let whole = floor.units(&ahead(200., 1e5))[0];
        assert!((whole - 8192. / 99_800.).abs() < 1e-3, "{whole}");
    }

    #[test]
    fn things_on_a_plane_have_their_own_place_and_pixels() {
        let mut pixels = floor(100.);
        let square = &ahead(250., 20.);
        let there = pixels.near(square);
        let seen = there.visible;
        pixels.stand(&Place::scaled([4.; 2]));
        // The same square, in units that are four times as long.
        let square = &sides(-2.5, 62.5, 2.5, 67.5);
        assert_eq!(pixels.units(square), [16.; 2]);
        let here = pixels.near(square);
        assert_eq!(here.visible, seen);
        assert_eq!(here.pixel(), there.pixel() / 4.);
        assert_eq!(
            here.to_pixels.around(square),
            there.to_pixels.around(&ahead(250., 20.))
        );
    }
}

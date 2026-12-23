//! What a Gaussian adds up around each pixel.
use crate::pixels::{Growth, ToPixels};

/// A Gaussian reads next to nothing past this many deviations.
const DEVIATIONS: f64 = 3.;

/// An image is halved before it is softened by more pixels than this.
const WIDEST: f64 = 8.;

/// How far a pixel of the image that was halved spreads when it grows again,
/// to each side.
pub(super) const GROWS: i32 = 2;

/// How wide a Gaussian is once it is turned and stretched with a group: how
/// much it varies across, across with down, and down, in square pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spread(pub(crate) [f64; 3]);

/// How a Gaussian is worked out. A wide one works on an image that is halved a
/// few times first. Then it goes across, and then down along a slant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Kernel {
    /// How often the image is halved in each direction.
    pub(super) halved: [u32; 2],
    /// The deviation of the first step, in pixels of the halved image.
    pub(super) across: f64,
    /// How far the second step goes to the right with each row down.
    pub(super) slant: f64,
    pub(super) down: f64,
}

impl Spread {
    pub(crate) fn new(sigma: f32, place: &ToPixels) -> Self {
        let ([a, b, _], [d, e, _]) = (place.across, place.down);
        let square = f64::from(sigma).powi(2);
        Self([
            square * (a * a + b * b),
            square * (a * d + b * e),
            square * (d * d + e * e),
        ])
    }

    /// Whether it changes nothing.
    pub(crate) fn is_sharp(&self) -> bool {
        self.0 == [0.; 3]
    }

    /// Whether single pixels disappear in it, whichever way they stand beside
    /// each other.
    pub(crate) fn is_wide(&self) -> bool {
        self.narrowest() >= WIDEST * WIDEST
    }

    /// Whether it is so narrow that parts of a pixel still show.
    pub(crate) fn is_fine(&self) -> bool {
        self.narrowest() < 1.
    }

    /// How much it varies along the line where it varies least.
    fn narrowest(&self) -> f64 {
        let [a, b, c] = self.0;
        (a + c) / 2. - ((a - c) / 2.).hypot(b)
    }

    /// How far the description lets it read.
    pub(super) fn deviations(&self) -> Growth {
        let reach = [self.0[0], self.0[2]].map(|square| DEVIATIONS * square.sqrt());
        Growth::even(reach)
    }

    /// How far this painter reads for it.
    pub(crate) fn reach(&self) -> Growth {
        if self.is_sharp() {
            return Growth::default();
        }
        // It reads most if all that is halved was painted so.
        let kernel = self.kernel(self.halvings());
        let rows = radius(kernel.down);
        let slanted = match kernel.slant {
            0. => 0.,
            slant => slant.abs() * rows + 1.,
        };
        let reach = [radius(kernel.across) + slanted, rows];
        let reach = [0, 1].map(|axis| {
            // One pixel more, because a shadow falls between two.
            let small = reach[axis] + 1.;
            match kernel.halved[axis] {
                0 => small,
                times => (small + f64::from(GROWS) + 2.) * f64::from(1_u32 << times),
            }
        });
        Growth::even(reach)
    }

    /// How often an image is halved before it is softened so much.
    pub(crate) fn halvings(&self) -> [u32; 2] {
        let [a, b, c] = self.0;
        // How wide it is on a line across or down.
        let alone = |own: f64, other: f64| if other > 0. { own - b * b / other } else { own };
        [alone(a, c), alone(c, a)].map(|square| {
            let (mut sigma, mut times) = (square.max(0.).sqrt(), 0);
            while sigma >= WIDEST {
                sigma /= 2.;
                times += 1;
            }
            times
        })
    }

    /// For an image that was painted at a size that is halved so often.
    pub(super) fn kernel(&self, painted: [u32; 2]) -> Kernel {
        let [a, b, c] = self.0;
        let halved = self.halvings();
        let [wide, high] = halved.map(|times| f64::from(1_u32 << times));
        let own = [0, 1].map(|axis| softened(painted[axis], halved[axis]));
        let a = a / (wide * wide) - own[0];
        let b = b / (wide * high);
        let c = c / (high * high) - own[1];
        let slant = if b != 0. { b / c } else { 0. };
        // Slanted rows are read between two pixels.
        let between = if b != 0. { 1. / 6. } else { 0. };
        Kernel {
            halved,
            across: (a - b * slant - between).max(0.).sqrt(),
            slant,
            down: c.max(0.).sqrt(),
        }
    }
}

/// Halving an image and growing it again softens it too, and so does painting
/// it smaller. This says how much, in square pixels of the smallest image.
fn softened(painted: u32, halved: u32) -> f64 {
    if halved == 0 {
        return 0.;
    }
    let pixels = |times: u32| 4_f64.powi(times as i32);
    // A pixel shows the average of a square. What is as large as a pixel of the
    // picture itself doesn't count.
    let samples = (pixels(painted) - 1.) / 12.;
    let halves = (pixels(halved) - pixels(painted)) / 4.;
    (samples + halves) / pixels(halved) + 1. / 3.
}

/// How many whole pixels a Gaussian goes to each side.
fn radius(sigma: f64) -> f64 {
    (DEVIATIONS * sigma).ceil()
}

/// The pixels that a Gaussian adds up on a line, from the first one on, and
/// how much each of them counts. Its middle is so far away.
pub(super) fn line(sigma: f64, middle: f64) -> (i32, Vec<f64>) {
    let (whole, part) = (middle.floor(), middle - middle.floor());
    // Two pixels share a middle that lies between them. That softens it a bit
    // already.
    let width = width((sigma * sigma - part * (1. - part)).max(0.));
    let radius = radius(sigma) as i32;
    let bell = |at: i32| {
        if at.abs() > radius {
            0.
        } else if width == 0. {
            f64::from(u8::from(at == 0))
        } else {
            (-f64::from(at * at) / (2. * width * width)).exp()
        }
    };
    let share = |at: i32| (1. - part) * bell(at) + part * bell(at - 1);
    let shares: Vec<f64> = (-radius..=radius + 1).map(share).collect();
    let last = shares.iter().rposition(|&share| share > 0.).unwrap_or(0);
    let all: f64 = shares.iter().sum();
    let shares = shares[..=last].iter().map(|share| share / all).collect();
    (whole as i32 - radius, shares)
}

/// How wide a Gaussian has to be, so that it is as wide as it should be when
/// it is only looked at once per pixel. That matters below a pixel, where it
/// falls through between them.
fn width(square: f64) -> f64 {
    if square == 0. || square >= 1. {
        return square.sqrt();
    }
    let looked_at = |width: f64| {
        let bell = |at: f64| (-at * at / (2. * width * width)).exp();
        let sides = [1., 2., 3., 4., 5.].map(|at| 2. * bell(at));
        let squares = [1., 4., 9., 16., 25.];
        let square: f64 = sides.iter().zip(squares).map(|(side, at)| side * at).sum();
        square / (1. + sides.iter().sum::<f64>())
    };
    let (mut low, mut high) = (0., 1.);
    for _ in 0..40 {
        let middle = (low + high) / 2.;
        if looked_at(middle) < square {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

/// Two pixels side by side are read at once, at a point between them.
pub(super) fn pairs(first: i32, shares: &[f64]) -> impl Iterator<Item = (f64, f64)> {
    (first..)
        .step_by(2)
        .zip(shares.chunks(2))
        .map(|(at, pair)| {
            let share: f64 = pair.iter().sum();
            let part = pair.get(1).map_or(0., |second| second / share);
            (f64::from(at) + part, share)
        })
}

/// How an image is halved. Each pixel reads four in a row, those in the middle
/// three times as much. So a thing that moves by one pixel still moves by half
/// a pixel on the small image, and is as soft everywhere.
pub(super) fn half_taps(halves: [bool; 2]) -> Vec<([f64; 2], f64)> {
    let along = |halves: bool| if halves { vec![-0.75, 0.75] } else { vec![0.] };
    let [across, down] = halves.map(along);
    let share = 1. / (across.len() * down.len()) as f64;
    let taps = (down.iter()).flat_map(|&y| across.iter().map(move |&x| ([x, y], share)));
    taps.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_takes_as_much_from_each_side_however_an_image_got_small() {
        // Halved once by four pixels in a row, or painted so.
        assert!((softened(0, 1) - (0.1875 + 1. / 3.)).abs() < 1e-9);
        assert!((softened(1, 1) - (0.0625 + 1. / 3.)).abs() < 1e-9);
        assert_eq!(softened(0, 0), 0.);
        // It never takes more than the Gaussian itself has.
        for sigma in [8., 8.5, 15.9, 16., 100., 5000.] {
            let spread = Spread::new(sigma, &ToPixels::scaled([1.; 2]));
            let halved = spread.halvings()[0];
            for painted in 0..=halved {
                let kernel = spread.kernel([painted; 2]);
                assert!(kernel.down > 3.8, "{sigma} {painted}: {}", kernel.down);
            }
        }
    }

    /// The middle of what a line adds up, and how wide it is.
    fn measure((first, shares): &(i32, Vec<f64>)) -> (f64, f64) {
        let at = |place: usize| f64::from(*first) + place as f64;
        let each = || shares.iter().enumerate();
        let middle: f64 = each().map(|(place, share)| at(place) * share).sum();
        let square = each().map(|(place, share)| (at(place) - middle).powi(2) * share);
        (middle, square.sum::<f64>().sqrt())
    }

    #[test]
    fn a_line_is_as_wide_and_as_far_away_as_asked() {
        for sigma in [0.5, 0.51, 0.7, 0.99, 1., 1.4, 3., 7.99] {
            for middle in [0., 0.3, 0.5, -0.9, 4., -7.25] {
                let line = line(sigma, middle);
                let (there, wide) = measure(&line);
                assert!((there - middle).abs() < 1e-9, "{sigma} {middle}: {there}");
                // What lies past three deviations is missing.
                assert!(
                    (0.97..1.0001).contains(&(wide / sigma)),
                    "{sigma} {middle}: {wide}"
                );
                assert!((line.1.iter().sum::<f64>() - 1.).abs() < 1e-9);
            }
        }
        // On a pixel even the smallest width is right.
        for sigma in [0.01, 0.1, 0.35, 0.45] {
            let (_, wide) = measure(&line(sigma, 2.));
            assert!((wide / sigma - 1.).abs() < 1e-3, "{sigma}: {wide}");
        }
        assert_eq!(line(0., -3.), (-3, vec![1.]));
        assert_eq!(line(0., 1.25), (1, vec![0.75, 0.25]));
    }

    #[test]
    fn nothing_jumps_when_a_line_gets_wider() {
        // Compare what an edge shows on each pixel around it.
        let edge = |sigma: f64, middle: f64| {
            let (first, shares) = line(sigma, middle);
            (-40..40).map(move |pixel: i32| {
                let below = shares.iter().zip(first..).filter(|(_, at)| *at <= pixel);
                below.map(|(share, _)| share).sum::<f64>()
            })
        };
        for middle in [0., 0.4, 0.5] {
            for step in 0..4000 {
                let sigma = f64::from(step) / 500.;
                let next = edge(sigma + 0.002, middle);
                let jump = edge(sigma, middle).zip(next).map(|(a, b)| (a - b).abs());
                let jump = jump.fold(0., f64::max);
                assert!(jump < 0.004, "{sigma} {middle}: {jump}");
            }
        }
    }

    #[test]
    fn two_pixels_are_read_at_once() {
        let shares = [0.1, 0.3, 0.2, 0.2, 0.2];
        let read: Vec<_> = pairs(-2, &shares).collect();
        let near = |(at, share): (f64, f64), (there, much): (f64, f64)| {
            (at - there).abs() < 1e-9 && (share - much).abs() < 1e-9
        };
        assert!(near(read[0], (-1.25, 0.4)));
        assert!(near(read[1], (0.5, 0.4)));
        assert!(near(read[2], (2., 0.2)));
    }
}

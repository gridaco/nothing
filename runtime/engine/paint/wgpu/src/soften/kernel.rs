//! What a Gaussian adds up around each pixel.
use crate::{
    pixels::{Growth, ToPixels},
    works::Tap,
};
use nothing_picture::GAUSSIAN_DEVIATIONS;

/// An image is halved before it is softened by more pixels than this.
const WIDEST: f64 = 8.;

/// A line that leans takes every pixel up to this deviation. A longer one is
/// several lines: the last takes every pixel, the one before it every eighth, and
/// so on.
const LONG: f64 = 2. * WIDEST;

/// An image is halved even if that shows before a line that leans gets longer
/// than this. So three steps are enough for it.
const LONGEST: f64 = LONG * WIDEST * WIDEST;

/// Nobody can tell anything wider than this from something still wider.
const ENDLESS: f64 = 1_048_576.;

/// How far a pixel of the image that was halved spreads when it grows again,
/// to each side.
pub(super) const GROWS: i32 = 2;

/// How wide a Gaussian is once it is turned and stretched with a group: how
/// much it varies across, across with down, and down, in square pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spread(pub(crate) [f64; 3]);

/// How a Gaussian is worked out. A wide one works on an image that is halved a
/// few times first. Then pixels are added up along one line after the other.
///
/// An upright Gaussian goes across and then down. If it leans, all lines but the
/// last lean with it. They go across or down, whichever way it is wider, so they
/// never go farther aside than on. The longest steps come first: only they read
/// all that is far away, and leave a small image for the others.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Kernel {
    /// How often the image is halved in each direction.
    pub(super) halved: [u32; 2],
    pub(super) lines: Vec<Line>,
}

/// What is added up for each pixel in one step.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub(super) taps: Vec<Tap>,
    /// The first and the last pixel that this takes.
    pub(super) min: [i32; 2],
    pub(super) max: [i32; 2],
}

impl Spread {
    pub(crate) fn new(sigma: f32, place: &ToPixels) -> Self {
        let ([a, b, _], [d, e, _]) = (place.across, place.down);
        let sigma = f64::from(sigma);
        // It is as wide as two lines together, one along each side of a unit.
        let [[a, d], [b, e]] = [[a, d], [b, e]].map(|side: [f64; 2]| {
            let long = side[0].hypot(side[1]);
            if long * sigma > ENDLESS {
                side.map(|way| way / long * (ENDLESS / sigma))
            } else {
                side
            }
        });
        let square = sigma.powi(2);
        let (across, down) = (square * (a * a + b * b), square * (d * d + e * e));
        let both = square * (a * d + b * e);
        // How far it leans aside where it ends. No device reads closer to a
        // point than this.
        let aside = GAUSSIAN_DEVIATIONS * both.abs() / across.max(down).sqrt();
        let both = if aside >= 1. / 512. { both } else { 0. };
        Self([across, both, down])
    }

    /// The same, but no wider than so many pixels across and down.
    pub(super) fn up_to(self, most: [f64; 2]) -> Self {
        let [a, b, c] = self.0;
        let part = |square: f64, most: f64| (most / square.sqrt()).min(1.);
        let [x, y] = [part(a, most[0]), part(c, most[1])];
        Self([a * x * x, b * x * y, c * y * y])
    }

    /// The same, on an image that is halved so often. What is endless on the
    /// whole picture has to be so there.
    pub(crate) fn on(self, halved: [u32; 2]) -> Self {
        self.up_to(halved.map(|times| ENDLESS / f64::from(1_u32 << times)))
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
    pub(crate) fn deviations(&self) -> Growth {
        let reach = [self.0[0], self.0[2]].map(|square| GAUSSIAN_DEVIATIONS * square.sqrt());
        Growth::even(reach)
    }

    /// How far this painter reads for it.
    pub(crate) fn reach(&self) -> Growth {
        if self.is_sharp() {
            return Growth::default();
        }
        // It reads most if all that is halved was painted so.
        let kernel = self.kernel(self.halvings(), [0.; 2]);
        let leans = kernel.lines[0].leans();
        let reach = [0, 1].map(|axis| {
            let lines = kernel.lines.iter().map(|line| line.reach(axis));
            // One pixel more, because a shadow falls between two. That also
            // moves lines aside.
            let small = f64::from(lines.sum::<i32>() + 1 + i32::from(leans));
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
        [(a, c), (c, a)].map(|(own, other)| {
            let hidden = alone(own, other).max(0.).sqrt() / WIDEST;
            let (mut wide, mut times) = (hidden.max(own.sqrt() / LONGEST), 0);
            while wide >= 1. {
                wide /= 2.;
                times += 1;
            }
            times
        })
    }

    /// For an image that was `painted` at a size that is halved so often, and
    /// falls `by` so many pixels.
    pub(super) fn kernel(&self, painted: [u32; 2], by: [f64; 2]) -> Kernel {
        let halvings = self.halvings();
        let halved = [0, 1].map(|axis| halvings[axis].max(painted[axis]));
        let size = halved.map(|times| f64::from(1_u32 << times));
        let middle = [0, 1].map(|axis| -by[axis] / size[axis]);
        let upright = |axis: usize, square: f64| {
            let (first, shares) = line(square.max(0.).sqrt(), middle[axis]);
            Line::upright(axis, first, &shares)
        };

        let [across, both, down] = self.0;
        let both = both / (size[0] * size[1]);
        // What is left once all the halving is done.
        let left = [(0, across), (1, down)].map(|(axis, all)| {
            all / (size[axis] * size[axis]) - softened(painted[axis], halved[axis])
        });
        let wide = usize::from(left[0] <= left[1]);
        if both == 0. || left[wide] <= 0. {
            let lines = vec![upright(0, left[0]), upright(1, left[1])];
            return Kernel { halved, lines };
        }
        let narrow = 1 - wide;
        let lean = (both / left[wide]).clamp(-1., 1.);
        let mut lines = leaning(wide, lean, left[wide], middle[wide]);
        // They go aside, too, and reading between two pixels softens a bit.
        let aside = lean * lean * left[wide];
        let between: f64 = lines.iter().map(|line| line.between(narrow)).sum();
        lines.push(upright(narrow, left[narrow] - aside - between));
        Kernel { halved, lines }
    }
}

impl Line {
    fn upright(axis: usize, first: i32, shares: &[f64]) -> Self {
        let on = |at: i32| if axis == 0 { [at, 0] } else { [0, at] };
        let taps = pairs(first, shares).map(|(at, share)| {
            let at = if axis == 0 { [at, 0.] } else { [0., at] };
            (at, share)
        });
        Self {
            taps: taps.collect(),
            min: on(first),
            max: on(first + shares.len() as i32 - 1),
        }
    }

    /// `at` tells how far on and how far aside each point is.
    fn leaning(axis: usize, at: impl Iterator<Item = Tap>) -> Self {
        let taps: Vec<Tap> = at
            .map(|([on, aside], share)| (if axis == 0 { [on, aside] } else { [aside, on] }, share))
            .collect();
        let end = |axis: usize, pick: fn(f64, f64) -> f64| {
            let places = taps.iter().map(|(at, _)| at[axis]);
            places.reduce(pick).unwrap_or(0.)
        };
        let min = [0, 1].map(|axis| end(axis, f64::min).floor() as i32);
        let max = [0, 1].map(|axis| end(axis, f64::max).ceil() as i32);
        Self { taps, min, max }
    }

    /// Whether it takes one pixel, so that all of them only stand elsewhere.
    pub(super) fn is_single(&self) -> bool {
        self.min == self.max
    }

    fn leans(&self) -> bool {
        (0..2).all(|axis| self.min[axis] != self.max[axis])
    }

    /// The pixel that is farthest away.
    fn reach(&self, axis: usize) -> i32 {
        self.min[axis].abs().max(self.max[axis].abs())
    }

    /// How much it softens an image only because it reads between two pixels.
    fn between(&self, axis: usize) -> f64 {
        let taps = self.taps.iter().map(|(at, share)| {
            let part = at[axis] - at[axis].floor();
            share * part * (1. - part)
        });
        taps.sum()
    }
}

/// Lines that go so far aside with each pixel, those with the longest steps
/// first. Together they are as wide as this square, and lie around the middle.
fn leaning(axis: usize, lean: f64, square: f64, middle: f64) -> Vec<Line> {
    let mut lines = Vec::new();
    let (mut rest, mut step, mut middle) = (square, 1, middle);
    loop {
        let one = f64::from(step);
        let is_last = rest <= (LONG * one).powi(2);
        let part = if is_last {
            rest
        } else {
            (WIDEST * one).powi(2)
        };
        let (first, shares) = line(part.sqrt() / one, middle);
        let taps = (first..).zip(shares).map(|(at, share)| {
            let on = f64::from(at * step);
            ([on, (on - middle) * lean], share)
        });
        lines.push(Line::leaning(axis, taps));
        if is_last {
            lines.reverse();
            return lines;
        }
        (rest, step, middle) = (rest - part, step * WIDEST as i32, 0.);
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
    (GAUSSIAN_DEVIATIONS * sigma).ceil()
}

/// The pixels that a Gaussian adds up on a line, from the first one on, and
/// how much each of them counts. Its middle is so far away.
fn line(sigma: f64, middle: f64) -> (i32, Vec<f64>) {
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

/// Two pixels side by side are read at once, at a point between them. Those
/// that count nothing aren't read.
fn pairs(first: i32, shares: &[f64]) -> impl Iterator<Item = (f64, f64)> {
    (first..)
        .step_by(2)
        .zip(shares.chunks(2))
        .filter_map(|(at, pair)| {
            let share: f64 = pair.iter().sum();
            let part = pair.get(1).map_or(0., |second| second / share);
            (share > 0.).then_some((f64::from(at) + part, share))
        })
}

/// How an image is halved. Each pixel reads four in a row, those in the middle
/// three times as much. So a thing that moves by one pixel still moves by half
/// a pixel on the small image, and is as soft everywhere.
pub(super) fn half_taps(halves: [bool; 2]) -> Vec<Tap> {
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
                let lines = spread.kernel([painted; 2], [0.; 2]).lines;
                let (_, [_, _, down]) = together(&lines);
                assert!(down > 3.7_f64.powi(2), "{sigma} {painted}: {down}");
            }
        }
    }

    /// The middle of what some lines add up one after the other, and how wide
    /// that is: across, across with down, and down.
    fn together(lines: &[Line]) -> ([f64; 2], [f64; 3]) {
        let (mut middle, mut wide) = ([0.; 2], [0.; 3]);
        for line in lines {
            let sum = |of: &dyn Fn([f64; 2]) -> f64| -> f64 {
                line.taps.iter().map(|(at, share)| of(*at) * share).sum()
            };
            let here = [sum(&|[x, _]| x), sum(&|[_, y]| y)];
            middle = [middle[0] + here[0], middle[1] + here[1]];
            let away = |axis: usize, at: f64| at - here[axis];
            wide[0] += sum(&|[x, _]| away(0, x).powi(2)) + line.between(0);
            wide[1] += sum(&|[x, y]| away(0, x) * away(1, y));
            wide[2] += sum(&|[_, y]| away(1, y).powi(2)) + line.between(1);
        }
        (middle, wide)
    }

    /// Something that is turned, and squeezed before that.
    fn turned(squeezed: f64, degrees: f64) -> ToPixels {
        let (sin, cos) = degrees.to_radians().sin_cos();
        ToPixels {
            across: [cos, -sin * squeezed, 0.],
            down: [sin, cos * squeezed, 0.],
        }
    }

    /// Gaussians of every width, squeezed and turned in every way.
    fn many() -> impl Iterator<Item = (String, Spread)> {
        let sigmas = [0.6, 1., 2.3, 6., 11., 40., 300., 900., 4000., 1e5];
        let squeezes = [1., 0.3, 0.1, 0.02, 1e-3, 1e-7, 0.];
        let ways = move |sigma| squeezes.map(|squeezed| (sigma, squeezed));
        let turns = |way| (0..72).map(move |turn| (way, f64::from(turn) * 2.5));
        let all = sigmas.into_iter().flat_map(ways).flat_map(turns);
        all.map(|((sigma, squeezed), degrees)| {
            let spread = Spread::new(sigma, &turned(squeezed, degrees));
            (format!("{sigma} {squeezed} {degrees}"), spread)
        })
    }

    #[test]
    fn a_gaussian_that_leans_is_as_wide_as_asked() {
        for (text, spread) in many() {
            let Kernel { halved, lines } = spread.kernel([0; 2], [0.; 2]);
            let (_, wide) = together(&lines);
            let [across, down] = halved.map(|times| 0.5_f64.powi(times as i32));
            let [a, b, c] = spread.0;
            let asked = [
                a * across * across - softened(0, halved[0]),
                b * across * down,
                c * down * down - softened(0, halved[1]),
            ];
            // What lies past three deviations is missing. And reading between
            // two pixels makes a thin one a bit wider.
            let most = asked[0].max(asked[2]);
            let off = [0, 1, 2].map(|part| wide[part] - asked[part]);
            let is_right = off[1].abs() < 0.01 + 0.03 * most
                && [off[0], off[2]]
                    .iter()
                    .all(|off| (-0.01 - 0.03 * most..0.51 + 1e-3 * most).contains(off));
            assert!(is_right, "{text}: {wide:?} instead of {asked:?}");
        }
    }

    #[test]
    fn no_line_is_long_or_goes_far_aside() {
        for (text, spread) in many() {
            let lines = spread.kernel([0; 2], [0.; 2]).lines;
            assert!(lines.len() <= 4, "{text}: {}", lines.len());
            for line in lines {
                assert!(line.taps.len() < 100, "{text}: {}", line.taps.len());
                let goes_on = |axis: usize| {
                    let mut taps = line.taps.iter();
                    taps.all(|(at, _)| at[axis].abs() >= at[1 - axis].abs())
                };
                assert!(goes_on(0) || goes_on(1), "{text}: {:?}", line.taps);
            }
        }
    }

    /// Everything that a line reads is worked out before it. So one that reads
    /// far comes before those that don't.
    #[test]
    fn the_longest_steps_come_first() {
        for (text, spread) in many() {
            let lines = spread.kernel([0; 2], [0.; 2]).lines;
            let leaning = lines.iter().filter(|line| line.leans());
            let far = leaning.map(|line| line.reach(0).max(line.reach(1)));
            assert!(far.is_sorted_by(|a, b| a >= b), "{text}: {lines:?}");
        }
    }

    #[test]
    fn it_falls_as_far_as_asked() {
        for (text, spread) in many() {
            for by in [[0., 0.], [3.25, -7.4], [-1e6, 0.3]] {
                let Kernel { halved, lines } = spread.kernel([0; 2], by);
                let (middle, _) = together(&lines);
                for axis in 0..2 {
                    let there = -by[axis] * 0.5_f64.powi(halved[axis] as i32);
                    let off = (middle[axis] - there).abs();
                    assert!(off < 1e-6, "{text}: {middle:?} instead of {there}");
                }
            }
        }
    }

    /// Everything it takes has to be painted.
    #[test]
    fn it_reads_no_farther_than_it_says() {
        for (text, spread) in many() {
            let reach = spread.reach();
            let most = spread.halvings();
            for painted in [[0; 2], most.map(|times| times / 2), most] {
                for by in [[0.; 2], [0.5; 2], [0.99, 0.01], [0.01, 0.99]] {
                    let Kernel { halved, lines } = spread.kernel(painted, by);
                    for (axis, (times, reach)) in halved.into_iter().zip(reach.min).enumerate() {
                        let far: i32 = lines.iter().map(|line| line.reach(axis)).sum();
                        let far = f64::from(far) * 2_f64.powi(times as i32);
                        assert!(far <= reach, "{text} {by:?}: {far} {reach}");
                    }
                }
            }
        }
    }

    /// The middle of what a line adds up, and how wide it is.
    fn measure((first, shares): &(i32, Vec<f64>)) -> (f64, f64) {
        let ([middle, _], [square, ..]) = together(&[Line::upright(0, *first, shares)]);
        (middle, square.max(0.).sqrt())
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
        let read: Vec<_> = pairs(3, &[0., 0., 1.]).collect();
        assert_eq!(read, [(5., 1.)]);
    }
}

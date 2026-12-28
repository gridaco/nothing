//! Pictures that nobody would think of: everything in everything else.
use super::{
    marks::strip,
    tree::{Thing, Tree, What},
    *,
};
use nothing_picture::{Mark, Tone};

/// Always the same numbers for the same seed.
pub(super) struct Random(pub(super) u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    pub(super) fn below(&mut self, count: usize) -> usize {
        (self.next() % count as u64) as usize
    }

    pub(super) fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (self.next() % 10_000) as f32 / 9_999.
    }

    pub(super) fn chance(&mut self, one_in: usize) -> bool {
        self.below(one_in) == 0
    }

    pub(super) fn point(&mut self, low: f32, high: f32) -> [f32; 2] {
        [self.between(low, high), self.between(low, high)]
    }

    fn color(&mut self) -> Color {
        let alpha = [1., 1., self.between(0., 1.)][self.below(3)];
        let [red, green, blue] = [(); 3].map(|()| self.between(0., 1.));
        color(red, green, blue, alpha)
    }

    fn blend(&mut self) -> Blend {
        [Blend::Normal, Blend::Normal, Blend::Multiply, Blend::Screen][self.below(4)]
    }

    fn place(&mut self) -> Place {
        let [x, y] = self.point(-8., 12.);
        match self.below(5) {
            0 | 1 => Place::HERE,
            2 => Place::HERE.moved([x, y].map(|by| by.round().into())),
            3 => Place {
                across: [self.between(0.4, 1.6), 0., x].map(f64::from),
                down: [0., self.between(-1.5, 1.5), y].map(f64::from),
            },
            _ => {
                let (sine, cosine) = self.between(-3., 3.).sin_cos();
                let [wide, high] = self.point(0.5, 1.4);
                Place {
                    across: [cosine * wide, -sine * high, x + 8.].map(f64::from),
                    down: [sine * wide, cosine * high, y + 4.].map(f64::from),
                }
            }
        }
    }

    fn straight_outline(&mut self) -> Outline {
        let min = self.point(-5., 25.);
        if self.chance(2) {
            let [width, height] = self.point(1., 30.);
            let snap = self.chance(2);
            let end = |at: f32| if snap { at.round() } else { at };
            return Outline::Box {
                bounds: Bounds {
                    min: min.map(|at| end(at).into()),
                    max: [min[0] + width, min[1] + height].map(|at| (end(at) + 1.).into()),
                },
                radii: [[0.; 2]; 4],
            };
        }
        let corners = 3 + self.below(5);
        let verbs = [vec![Verb::Move], vec![Verb::Line; corners - 1]].concat();
        let points = (0..corners).map(|_| self.point(-10., 50.)).collect();
        let rule = [Rule::NonZero, Rule::EvenOdd][self.below(2)];
        Outline::Trace(Trace::new(verbs, points, Vec::new(), rule).unwrap())
    }

    fn round_outline(&mut self) -> Outline {
        let min = self.point(-5., 25.);
        let sides = self.point(3., 30.);
        let bounds = Bounds {
            min: min.map(f64::from),
            max: [0, 1].map(|axis| (min[axis] + sides[axis]).into()),
        };
        match self.below(3) {
            0 => Outline::Ellipse(bounds),
            1 => Outline::Box {
                bounds,
                radii: [(); 4].map(|()| sides.map(|side| f64::from(self.between(0., side / 2.)))),
            },
            _ => {
                use Verb::*;
                let verbs = vec![Move, Quad, Cubic, Conic, Line, Close, Move, Cubic, Quad];
                let count = verbs.iter().map(|verb| verb.points()).sum();
                let points = (0..count).map(|_| self.point(-10., 50.)).collect();
                let weights = vec![self.between(0.3, 3.)];
                let rule = [Rule::NonZero, Rule::EvenOdd][self.below(2)];
                Outline::Trace(Trace::new(verbs, points, weights, rule).unwrap())
            }
        }
    }

    fn pixels(&mut self) -> Pixels {
        let size = [1 + self.below(6) as u32, 1 + self.below(6) as u32];
        let alpha = [Alpha::Opaque, Alpha::Straight, Alpha::Premultiplied][self.below(3)];
        let mut bytes = Vec::new();
        for _ in 0..size[0] * size[1] {
            let [red, green, blue, opaque] = self.next().to_le_bytes().as_chunks::<4>().0[0];
            let under = |part: u8| (u16::from(part) * u16::from(opaque) / 255) as u8;
            bytes.extend(match alpha {
                Alpha::Opaque => [red, green, blue, 255],
                Alpha::Straight => [red, green, blue, opaque],
                Alpha::Premultiplied => [under(red), under(green), under(blue), opaque],
            });
        }
        Pixels::new(size, Format::Color(alpha), Arc::new(bytes)).unwrap()
    }

    fn fill(&mut self) -> Fill {
        match self.below(4) {
            0 | 1 => Fill::Color(self.color()),
            2 => {
                let center = self.point(0., 30.);
                let ramp = match self.below(4) {
                    0 => Ramp::Linear {
                        from: center,
                        to: self.point(-10., 50.),
                    },
                    1 => Ramp::Radial {
                        center,
                        radius: self.between(3., 30.),
                    },
                    2 => Ramp::Sweep { center },
                    _ => Ramp::Diamond {
                        center,
                        radii: self.point(3., 30.),
                    },
                };
                let count = 2 + self.below(4);
                let mut at: Vec<_> = (0..count).map(|_| self.between(0., 1.)).collect();
                at.sort_by(f32::total_cmp);
                let stops = at.into_iter().map(|at| Stop {
                    at,
                    color: self.color(),
                });
                Fill::Gradient(Gradient {
                    ramp,
                    stops: stops.collect(),
                })
            }
            _ => {
                let [x, y] = self.point(0., 10.);
                let (sine, cosine) = self.between(-3., 3.).sin_cos();
                let scale = self.between(4., 20.);
                Fill::Image(nothing_picture::ImagePaint::new(
                    self.pixels(),
                    Place {
                        across: [cosine * scale, -sine * scale, x].map(f64::from),
                        down: [sine * scale, cosine * scale, y].map(f64::from),
                    },
                ))
            }
        }
    }

    fn inks(&mut self) -> Vec<Ink> {
        let count = [1, 1, 1, 2, 3][self.below(5)];
        let inks = (0..count).map(|_| Ink {
            fill: self.fill(),
            blend: self.blend(),
        });
        inks.collect()
    }

    fn mesh(&mut self) -> Mesh {
        let side = 2 + self.below(3);
        let (mut rest, mut points, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
        for y in 0..side {
            for x in 0..side {
                let there = [x, y].map(|at| at as f64);
                rest.push(there.map(|at| at * 6. / (side - 1) as f64));
                let away = self.point(-6., 6.);
                points.push([0, 1].map(|axis| {
                    2. + there[axis] * 26. / (side - 1) as f64 + f64::from(away[axis])
                }));
                if x > 0 && y > 0 {
                    let here = y * side + x;
                    let corners = [here - side - 1, here - side, here - 1, here];
                    triangles.push([corners[0], corners[1], corners[2]]);
                    triangles.push([corners[1], corners[3], corners[2]]);
                }
            }
        }
        Mesh::new(Shared::new(Grid::new(rest, triangles).unwrap()), points).unwrap()
    }

    fn bent(&mut self) -> Bent {
        Bent {
            image: self.pixels().into(),
            mesh: self.mesh(),
        }
    }

    fn outline(&mut self, round: bool) -> Shared<Outline> {
        Shared::new(if round && self.chance(2) {
            self.round_outline()
        } else {
            self.straight_outline()
        })
    }

    fn group(&mut self, depth: usize, round: bool) -> What {
        let inside = self.things(depth - 1, round);
        let about = Group {
            merged: self.chance(2).then(|| Merged::new(self.blend())),
            clip: self.chance(5).then(|| Clip {
                by: (0..1 + self.below(2)).map(|_| self.bent()).collect(),
                inverted: self.chance(2),
            }),
            mask: match self.below(6) {
                0 | 1 => Some(Mask::Outline {
                    place: self.place(),
                    outline: self.outline(round),
                }),
                2 => Some(Mask::Silhouette(self.mesh())),
                _ => None,
            },
            opacity: if self.chance(2) {
                1.
            } else {
                self.between(0., 1.)
            },
            ..Group::default()
        };
        let mask = (about.mask.is_none() && self.chance(3)).then(|| {
            let reading = [Reading::Alpha, Reading::Brightness][self.below(2)];
            (self.things(depth - 1, round), reading)
        });
        What::Group {
            about,
            inside,
            mask,
        }
    }

    fn thing(&mut self, depth: usize, round: bool) -> Thing {
        let place = self.place();
        let what = match self.below(if depth == 0 { 5 } else { 9 }) {
            0..=2 => {
                let outline = self.outline(round);
                let inks = self.inks();
                What::One(if self.chance(4) {
                    marked(outline, inks)
                } else {
                    drawing(outline, inks)
                })
            }
            3 => What::One(Kind::Bent(self.bent())),
            4 => What::One(Kind::Footage(self.pixels())),
            5..=7 => self.group(depth, round),
            _ => What::Scene(self.scene(depth - 1, round)),
        };
        Thing { place, what }
    }

    fn things(&mut self, depth: usize, round: bool) -> Vec<Thing> {
        let count = 1 + self.below(4);
        (0..count).map(|_| self.thing(depth, round)).collect()
    }

    fn scene(&mut self, depth: usize, round: bool) -> Tree {
        Tree {
            extent: self.point(5., 40.).map(f64::from),
            background: self.chance(2).then(|| self.color()),
            view: self.place(),
            inside: self.things(depth, round),
        }
    }

    pub(super) fn picture(&mut self, round: bool) -> Tree {
        let depth = self.below(4);
        Tree {
            extent: [36., 28.],
            ..self.scene(depth, round)
        }
    }
}

/// A brush whose artwork is solid and covers everything leaves the shape that
/// cuts it.
fn marked(footprint: Shared<Outline>, inks: Vec<Ink>) -> Kind {
    let solid = Pixels::new([1; 2], Format::Coverage, Arc::new(vec![255])).unwrap();
    let ends = [[-400., 20.], [400., 20.]];
    let tone = Tone::Bent(vec![strip(&solid, ends, 800., [true; 2])]);
    let shape = Shape::Mark(Mark { footprint, tone });
    Kind::Drawing(Drawing { shape, inks })
}

/// Every thread has its own painter, and paints many pictures with it.
fn all(seeds: std::ops::Range<u64>, round: bool, slack: f64) {
    let next = std::sync::atomic::AtomicU64::new(seeds.start);
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(10);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut painter = painter();
                loop {
                    let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if !seeds.contains(&seed) {
                        return;
                    }
                    let mut wrong = |tree: &Tree| {
                        differs(&mut painter, &tree.picture(), Quality::Draft, slack, 4.)
                    };
                    let tree = Random(seed).picture(round);
                    if wrong(&tree).is_some() {
                        let tree = tree.smallest(|tree| wrong(tree).is_some());
                        panic!("seed {seed}: {:?} in {tree:#?}", wrong(&tree));
                    }
                }
            });
        }
    });
}

#[test]
fn everything_with_straight_edges_follows_the_rules() {
    all(0..100, false, STRAIGHT);
}

#[test]
fn everything_with_round_edges_follows_the_rules() {
    all(1000..1100, true, ROUND);
}

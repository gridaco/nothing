//! Pictures as trees, from which a test can take parts away.
use super::*;

#[derive(Clone, Debug)]
pub(super) struct Thing {
    pub(super) place: Place,
    pub(super) what: What,
}

#[derive(Clone, Debug)]
pub(super) enum What {
    One(Kind),
    Group {
        about: Group,
        inside: Vec<Thing>,
        /// What paints its mask.
        mask: Option<(Vec<Thing>, Reading)>,
    },
    Scene(Tree),
}

/// A scene.
#[derive(Clone, Debug)]
pub(super) struct Tree {
    pub(super) extent: [f64; 2],
    pub(super) background: Option<Color>,
    pub(super) view: Place,
    pub(super) inside: Vec<Thing>,
}

pub(super) fn items(things: &[Thing]) -> Items {
    let mut all = Items::default();
    add(&mut all, things);
    all
}

fn add(all: &mut Items, things: &[Thing]) {
    for Thing { place, what } in things {
        match what {
            What::One(kind) => all.push(*place, kind.clone()),
            What::Group {
                about,
                inside,
                mask,
            } => {
                let open = all.open();
                add(all, inside);
                match mask {
                    Some((mask, reading)) => {
                        all.close_masked(open, *place, about.clone(), items(mask), *reading)
                    }
                    None => all.close(open, *place, about.clone()),
                }
            }
            What::Scene(tree) => all.push(*place, Kind::Scene(Shared::new(tree.scene()))),
        }
    }
}

impl Tree {
    pub(super) fn scene(&self) -> Scene {
        Scene {
            extent: self.extent,
            background: self.background,
            effects: Vec::new(),
            content: Content::Flat {
                view: self.view,
                items: items(&self.inside),
            },
        }
    }

    pub(super) fn picture(&self) -> Picture {
        Picture {
            size: self.extent.map(|side| side as u32),
            scale: [1.; 2],
            scene: self.scene(),
        }
    }

    /// Take away all that a picture doesn't need to go wrong.
    pub(super) fn smallest(mut self, mut goes_wrong: impl FnMut(&Self) -> bool) -> Self {
        while let Some(simpler) = self.simpler().into_iter().find(&mut goes_wrong) {
            self = simpler;
        }
        self
    }

    /// The same with one thing less.
    fn simpler(&self) -> Vec<Self> {
        let mut all = Vec::new();
        if self.background.is_some() {
            all.push(Self {
                background: None,
                ..self.clone()
            });
        }
        if self.view != Place::HERE {
            all.push(Self {
                view: Place::HERE,
                ..self.clone()
            });
        }
        all.extend(simpler(&self.inside).into_iter().map(|inside| Self {
            inside,
            ..self.clone()
        }));
        all
    }
}

fn simpler(things: &[Thing]) -> Vec<Vec<Thing>> {
    let mut all = Vec::new();
    let mut instead = |at: usize, others: Vec<Thing>| {
        let mut things = things.to_vec();
        things.splice(at..=at, others);
        all.push(things);
    };
    for (at, thing) in things.iter().enumerate() {
        instead(at, Vec::new());
        match &thing.what {
            What::Group { inside, .. } => instead(at, inside.clone()),
            What::Scene(tree) => instead(at, tree.inside.clone()),
            What::One(_) => {}
        }
        for simple in thing.simpler() {
            instead(at, vec![simple]);
        }
    }
    all
}

impl Thing {
    fn simpler(&self) -> Vec<Self> {
        let mut all = Vec::new();
        if self.place != Place::HERE {
            all.push(Self {
                place: Place::HERE,
                ..self.clone()
            });
        }
        let mut instead = |what| {
            all.push(Self {
                what,
                place: self.place,
            });
        };
        match &self.what {
            What::One(Kind::Drawing(drawing)) => {
                let mut with = |inks| {
                    let shape = drawing.shape.clone();
                    instead(What::One(Kind::Drawing(Drawing { shape, inks })));
                };
                for at in 0..drawing.inks.len() {
                    let mut inks = drawing.inks.clone();
                    if inks.len() > 1 {
                        inks.remove(at);
                        with(inks.clone());
                        inks = drawing.inks.clone();
                    }
                    let red = Fill::Color(color(1., 0., 0., 1.));
                    if inks[at].fill != red {
                        inks[at].fill = red;
                        with(inks.clone());
                        inks = drawing.inks.clone();
                    }
                    if inks[at].blend != Blend::Normal {
                        inks[at].blend = Blend::Normal;
                        with(inks);
                    }
                }
            }
            What::One(_) => {}
            What::Group {
                about,
                inside,
                mask,
            } => {
                let mut with = |about| {
                    instead(What::Group {
                        about,
                        inside: inside.clone(),
                        mask: mask.clone(),
                    });
                };
                if about.merged.is_some() {
                    with(Group {
                        merged: None,
                        ..about.clone()
                    });
                }
                if about.clip.is_some() {
                    with(Group {
                        clip: None,
                        ..about.clone()
                    });
                }
                if about.mask.is_some() {
                    with(Group {
                        mask: None,
                        ..about.clone()
                    });
                }
                if about.behind.is_some() {
                    with(Group {
                        behind: None,
                        ..about.clone()
                    });
                }
                if about.opacity != 1. {
                    with(Group {
                        opacity: 1.,
                        ..about.clone()
                    });
                }
                if let Some(merged) = &about.merged {
                    for at in 0..merged.effects.len() {
                        let mut merged = merged.clone();
                        merged.effects.remove(at);
                        with(Group {
                            merged: Some(merged),
                            ..about.clone()
                        });
                    }
                    if merged.blend != Blend::Normal {
                        let effects = merged.effects.clone();
                        let blend = Blend::Normal;
                        with(Group {
                            merged: Some(Merged { effects, blend }),
                            ..about.clone()
                        });
                    }
                }
                if let Some((painted, reading)) = mask {
                    instead(What::Group {
                        about: about.clone(),
                        inside: inside.clone(),
                        mask: None,
                    });
                    for painted in simpler(painted) {
                        instead(What::Group {
                            about: about.clone(),
                            inside: inside.clone(),
                            mask: Some((painted, *reading)),
                        });
                    }
                }
                for inside in simpler(inside) {
                    instead(What::Group {
                        about: about.clone(),
                        inside,
                        mask: mask.clone(),
                    });
                }
            }
            What::Scene(tree) => {
                for tree in tree.simpler() {
                    instead(What::Scene(tree));
                }
            }
        }
        all
    }
}

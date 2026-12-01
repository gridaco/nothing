use super::{Element, PictureContext};
use anyhow::{Context, Result, ensure};
use n4_format::fonts::FontBindings;
use rustybuzz::{Face, Variation, ttf_parser::Tag};
use skia_safe::{
    FontMgr, FontStyle, Typeface,
    font_style::{Slant, Width},
};
use std::{
    collections::{BTreeSet, HashMap},
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

pub(super) struct ResolvedFace {
    family: String,
    bytes: Arc<[u8]>,
    index: u32,
    variations: Vec<Variation>,
}

impl ResolvedFace {
    pub(super) fn same_font(&self, other: &Self) -> bool {
        self.index == other.index
            && Arc::ptr_eq(&self.bytes, &other.bytes)
            && self.variations == other.variations
    }

    pub(super) fn face(&self) -> Face<'_> {
        let mut face = Face::from_slice(&self.bytes, self.index).expect("validated face");
        face.set_variations(&self.variations);
        face
    }
}

struct PinnedFace {
    family: String,
    weight: u16,
    face: Arc<ResolvedFace>,
}

thread_local! {
    static FONT_MANAGER: FontMgr = FontMgr::new();
}

#[derive(Default)]
struct Installed {
    faces: HashMap<u32, Option<Arc<ResolvedFace>>>,
    requests: HashMap<(String, u16), Option<Arc<ResolvedFace>>>,
    substitutes: HashMap<u16, Option<Arc<ResolvedFace>>>,
    fallback: HashMap<(String, u16, char), Option<Arc<ResolvedFace>>>,
}

impl Installed {
    fn face(&mut self, face: Typeface) -> Option<Arc<ResolvedFace>> {
        self.faces
            .entry(face.unique_id())
            .or_insert_with(|| {
                let family = face.family_name();
                let name = family.trim_start_matches('.');
                if name.eq_ignore_ascii_case("LastResort")
                    || name.eq_ignore_ascii_case("Last Resort")
                {
                    return None;
                }
                let (bytes, index) = face.to_font_bytes()?;
                let parsed = Face::from_slice(&bytes, index)?;
                let variations = if parsed.is_variable() {
                    face.variation_design_position()
                        .unwrap_or_default()
                        .iter()
                        .map(|axis| Variation {
                            tag: Tag::from_bytes(&(*axis.axis).to_be_bytes()),
                            value: axis.value,
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                Some(Arc::new(ResolvedFace {
                    family,
                    bytes: bytes.into(),
                    index,
                    variations,
                }))
            })
            .clone()
    }
}

enum Sources {
    Pinned(Vec<PinnedFace>),
    Installed(Mutex<Installed>),
}

pub(super) struct FontEnvironment {
    bindings: Arc<FontBindings>,
    sources: Sources,
    warnings: Mutex<BTreeSet<String>>,
}

impl PartialEq for FontEnvironment {
    fn eq(&self, other: &Self) -> bool {
        self.bindings == other.bindings
    }
}

impl Hash for FontEnvironment {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bindings.hash(state);
    }
}

impl FontEnvironment {
    pub(super) fn new(bindings: Arc<FontBindings>) -> Result<Self> {
        let sources = match bindings.pinned() {
            Some(entries) => {
                let mut faces = Vec::new();
                for (family, weight, binding) in entries {
                    ensure!(
                        Face::from_slice(&binding.bytes, binding.face_index).is_some(),
                        "invalid font face {} in {}",
                        binding.face_index,
                        binding.path.display()
                    );
                    faces.push(PinnedFace {
                        family: family.clone(),
                        weight: *weight,
                        face: Arc::new(ResolvedFace {
                            family: family.clone(),
                            bytes: Arc::clone(&binding.bytes),
                            index: binding.face_index,
                            variations: Vec::new(),
                        }),
                    });
                }
                Sources::Pinned(faces)
            }
            None => Sources::Installed(Mutex::default()),
        };
        Ok(Self {
            bindings,
            sources,
            warnings: Mutex::default(),
        })
    }

    pub(super) fn warn(&self, ctx: &PictureContext<'_>, owner: Element<'_, '_>, message: String) {
        let message = ctx.error(owner, message).to_string();
        if self.warnings.lock().unwrap().insert(message.clone()) {
            eprintln!("{message}");
        }
    }

    #[cfg(test)]
    pub(super) fn warnings(&self) -> Vec<String> {
        self.warnings.lock().unwrap().iter().cloned().collect()
    }

    pub(super) fn primary(
        &self,
        ctx: &PictureContext<'_>,
        owner: Element<'_, '_>,
        family: &str,
        weight: u16,
    ) -> Result<Arc<ResolvedFace>> {
        let (matched, substitute) = match &self.sources {
            Sources::Pinned(faces) => {
                let matched = faces
                    .iter()
                    .filter(|entry| entry.family == family)
                    .min_by_key(|entry| entry.weight.abs_diff(weight));
                (
                    matched.map(|entry| Arc::clone(&entry.face)),
                    faces.first().map(|entry| Arc::clone(&entry.face)),
                )
            }
            Sources::Installed(installed) => {
                let mut installed = installed.lock().unwrap();
                let key = (family.to_owned(), weight);
                let matched = match installed.requests.get(&key) {
                    Some(face) => face.clone(),
                    None => {
                        let face = FONT_MANAGER
                            .with(|manager| manager.match_family_style(family, style(weight)));
                        let face = face.and_then(|face| installed.face(face));
                        installed.requests.insert(key, face.clone());
                        face
                    }
                };
                let substitute = if matched.is_some() {
                    None
                } else if let Some(face) = installed.substitutes.get(&weight) {
                    face.clone()
                } else {
                    let face = FONT_MANAGER.with(|manager| {
                        manager
                            .legacy_make_typeface(None, style(weight))
                            .and_then(|face| installed.face(face))
                            .or_else(|| {
                                (0..manager.count_families()).find_map(|index| {
                                    let family = manager.family_name(index);
                                    let face = manager.match_family_style(family, style(weight))?;
                                    installed.face(face)
                                })
                            })
                    });
                    installed.substitutes.insert(weight, face.clone());
                    face
                };
                (matched, substitute)
            }
        };
        if let Some(face) = matched {
            return Ok(face);
        }
        let face = substitute.with_context(|| {
            ctx.error(
                owner,
                format!("empty font environment for {family:?} at weight {weight}"),
            )
        })?;
        self.warn(
            ctx,
            owner,
            format!(
                "missing font family {family:?} at weight {weight}; using substitute {:?}",
                face.family
            ),
        );
        Ok(face)
    }

    pub(super) fn fallback(
        &self,
        family: &str,
        weight: u16,
        copy: &str,
        mut covers: impl FnMut(&ResolvedFace) -> bool,
    ) -> Option<Arc<ResolvedFace>> {
        match &self.sources {
            Sources::Pinned(faces) => faces
                .iter()
                .find(|entry| covers(&entry.face))
                .map(|entry| Arc::clone(&entry.face)),
            Sources::Installed(installed) => {
                let mut installed = installed.lock().unwrap();
                let mut tried = BTreeSet::new();
                copy.chars().find_map(|ch| {
                    let key = (family.to_owned(), weight, ch);
                    let face = match installed.fallback.get(&key) {
                        Some(face) => face.clone(),
                        None => {
                            let face = FONT_MANAGER
                                .with(|manager| {
                                    manager.match_family_style_character(
                                        family,
                                        style(weight),
                                        &["und"],
                                        ch as i32,
                                    )
                                })
                                .and_then(|face| installed.face(face));
                            installed.fallback.insert(key, face.clone());
                            face
                        }
                    }?;
                    let id = Arc::as_ptr(&face);
                    (tried.insert(id) && covers(&face)).then_some(face)
                })
            }
        }
    }
}

fn style(weight: u16) -> FontStyle {
    FontStyle::new(i32::from(weight).into(), Width::NORMAL, Slant::Upright)
}

use super::{Element, PictureContext};
use anyhow::{Context, Result, ensure};
use n4_format::{fonts::FontBindings, ncf};
use rustybuzz::{Face, Variation, ttf_parser::Tag};
use skia_safe::{
    FontMgr, FontStyle, Typeface,
    font_style::{Slant, Width},
};
use std::{
    collections::{BTreeSet, HashMap},
    hash::{Hash, Hasher},
    path::Path,
    sync::{Arc, Mutex},
};

pub(super) struct ResolvedFace {
    pub(super) family: String,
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

#[derive(Clone, Default)]
struct Installed {
    frozen: bool,
    uncached_fallback: Option<(String, u16, char)>,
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

    pub(super) fn has_installed_fonts(&self) -> bool {
        matches!(self.sources, Sources::Installed(_))
    }

    pub(super) fn frozen(&self) -> Option<Self> {
        let Sources::Installed(installed) = &self.sources else {
            return None;
        };
        let mut installed = installed.lock().unwrap().clone();
        installed.frozen = true;
        Some(Self {
            bindings: Arc::clone(&self.bindings),
            sources: Sources::Installed(Mutex::new(installed)),
            warnings: Mutex::default(),
        })
    }

    pub(super) fn prepare_fallbacks(&self, family: &str, weight: u16, cluster: &str) {
        for ch in cluster.chars() {
            let _ = self.fallback(family, weight, ch.encode_utf8(&mut [0; 4]), |_| true);
        }
    }

    pub(super) fn check_frozen_fallbacks(&self) -> Result<()> {
        if let Sources::Installed(installed) = &self.sources
            && let Some((family, weight, ch)) = installed.lock().unwrap().uncached_fallback.take()
        {
            anyhow::bail!(
                "snapshot has no pinned fallback for {ch:?} in {family:?} at weight {weight}"
            );
        }
        Ok(())
    }

    pub(super) fn warn(&self, ctx: &PictureContext<'_>, owner: Element<'_, '_>, message: String) {
        let message = ctx.error(owner, message).to_string();
        if self.warnings.lock().unwrap().insert(message.clone()) {
            eprintln!("{message}");
        }
    }

    fn matched_face(&self, family: &str, weight: u16) -> Option<Arc<ResolvedFace>> {
        match &self.sources {
            Sources::Pinned(faces) => faces
                .iter()
                .filter(|entry| entry.family == family)
                .min_by_key(|entry| entry.weight.abs_diff(weight))
                .map(|entry| Arc::clone(&entry.face)),
            Sources::Installed(installed) => {
                let mut installed = installed.lock().unwrap();
                let key = (family.to_owned(), weight);
                if let Some(face) = installed.requests.get(&key) {
                    return face.clone();
                }
                if installed.frozen {
                    return None;
                }
                let face = FONT_MANAGER
                    .with(|manager| manager.match_family_style(family, style(weight)))
                    .and_then(|face| installed.face(face));
                installed.requests.insert(key, face.clone());
                face
            }
        }
    }

    pub(super) fn has_family(&self, family: &str) -> bool {
        // The host matches the nearest available weight within a family.
        self.matched_face(family, 400).is_some()
    }

    fn substitute(&self, weight: u16) -> Option<Arc<ResolvedFace>> {
        match &self.sources {
            Sources::Pinned(faces) => faces.first().map(|entry| Arc::clone(&entry.face)),
            Sources::Installed(installed) => {
                let mut installed = installed.lock().unwrap();
                if let Some(face) = installed.substitutes.get(&weight) {
                    return face.clone();
                }
                if installed.frozen {
                    return None;
                }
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
            }
        }
    }

    pub(super) fn primary(
        &self,
        path: &Path,
        owner: Element<'_, '_>,
        family: &str,
        weight: u16,
    ) -> Result<(Arc<ResolvedFace>, bool)> {
        if let Sources::Installed(installed) = &self.sources {
            let installed = installed.lock().unwrap();
            ensure!(
                !installed.frozen
                    || installed
                        .requests
                        .contains_key(&(family.to_owned(), weight)),
                "snapshot has no pinned face request for {family:?} at weight {weight}"
            );
        }
        if let Some(face) = self.matched_face(family, weight) {
            return Ok((face, false));
        }
        let face = self.substitute(weight).with_context(|| {
            format!(
                "{}: empty font environment for {family:?} at weight {weight}",
                ncf::location(path, owner)
            )
        })?;
        Ok((face, true))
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
                        None if installed.frozen => {
                            installed.uncached_fallback = Some(key);
                            None
                        }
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

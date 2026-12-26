use super::Element;
pub(super) use crate::render::face::ResolvedFace;
use anyhow::{Context, Result, ensure};
use nothing_format::{fonts::FontBindings, ncf};
use nothing_installed_fonts::{InstalledFont, InstalledFonts};
use std::{
    collections::{BTreeSet, HashMap},
    hash::{Hash, Hasher},
    path::Path,
    sync::{Arc, Mutex},
};

struct PinnedFace {
    family: String,
    weight: u16,
    face: Arc<ResolvedFace>,
}

thread_local! {
    /// The fonts of this computer, or why they can't be asked for. A thread
    /// that starts later also finds what was installed until then.
    static FONTS: Result<InstalledFonts, String> =
        InstalledFonts::new().map_err(|error| error.to_string());
}

/// Ask for an installed font.
fn ask<T>(question: impl FnOnce(&InstalledFonts) -> Option<T>) -> Option<T> {
    FONTS.with(|fonts| fonts.as_ref().ok().and_then(question))
}

#[derive(Clone, Default)]
struct Installed {
    frozen: bool,
    uncached_fallback: Option<(String, u16, char)>,
    faces: HashMap<InstalledFont, Option<Arc<ResolvedFace>>>,
    requests: HashMap<(String, u16), Option<Arc<ResolvedFace>>>,
    substitutes: HashMap<u16, Option<Arc<ResolvedFace>>>,
    fallback: HashMap<(String, u16, char), Option<Arc<ResolvedFace>>>,
}

impl Installed {
    fn face(&mut self, font: InstalledFont) -> Option<Arc<ResolvedFace>> {
        self.faces
            .entry(font.clone())
            .or_insert_with(|| ResolvedFace::installed(&font).map(Arc::new))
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
                    let bytes = Arc::clone(&binding.bytes);
                    let face = ResolvedFace::new(family.clone(), bytes, binding.face_index);
                    let face = face.with_context(|| {
                        let path = binding.path.display();
                        format!("invalid font face {} in {path}", binding.face_index)
                    })?;
                    faces.push(PinnedFace {
                        family: family.clone(),
                        weight: *weight,
                        face: Arc::new(face),
                    });
                }
                Sources::Pinned(faces)
            }
            None => Sources::Installed(Mutex::default()),
        };
        Ok(Self { bindings, sources })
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

    /// Whether somebody asked this snapshot for a fallback that it doesn't
    /// have, and nobody has checked that yet.
    pub(super) fn lacks_fallback(&self) -> bool {
        match &self.sources {
            Sources::Pinned(_) => false,
            Sources::Installed(installed) => installed.lock().unwrap().uncached_fallback.is_some(),
        }
    }

    /// A snapshot that knows only this one face.
    #[cfg(test)]
    pub(super) fn as_snapshot(&self, family: &str, weight: u16) -> Self {
        let face = self.matched_face(family, weight);
        let installed = Installed {
            frozen: true,
            requests: HashMap::from([((family.to_owned(), weight), face)]),
            ..Installed::default()
        };
        Self {
            bindings: Arc::default(),
            sources: Sources::Installed(Mutex::new(installed)),
        }
    }

    pub(super) fn matched_face(&self, family: &str, weight: u16) -> Option<Arc<ResolvedFace>> {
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
                let font = ask(|fonts| fonts.of_family(family, weight));
                let face = font.and_then(|font| installed.face(font));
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
                let face = ask(|fonts| {
                    let mut fonts = fonts.defaults(weight);
                    fonts.find_map(|font| installed.face(font))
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
            let why = FONTS.with(|fonts| match fonts {
                Err(why) if self.has_installed_fonts() => format!(": {why}"),
                _ => String::new(),
            });
            format!(
                "{}: empty font environment for {family:?} at weight {weight}{why}",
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
                            let font = ask(|fonts| fonts.with_character(family, weight, ch));
                            let face = font.and_then(|font| installed.face(font));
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

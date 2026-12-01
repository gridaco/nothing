use rustybuzz::Face;
use std::{cell::OnceCell, collections::HashMap, path::PathBuf, rc::Rc};

#[derive(Default)]
pub(crate) struct Fonts {
    entries: Vec<(String, u16, Vec<u8>)>,
    installed: Option<OnceCell<SystemFonts>>,
}

struct SystemFonts {
    db: fontdb::Database,
    faces: Vec<SystemFace>,
}

struct SystemFace {
    info: fontdb::FaceInfo,
    data: Rc<OnceCell<Vec<u8>>>,
}

impl SystemFonts {
    fn load() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        // Apple's LastResort font maps whole Unicode ranges onto generic
        // placeholders. Those are missing glyphs for this resolver.
        let mut faces: Vec<_> = db
            .faces()
            .filter(|face| face.post_script_name.trim_start_matches('.') != "LastResort")
            .cloned()
            .collect();
        faces.sort_by(|a, b| {
            (
                a.style != fontdb::Style::Normal,
                &a.post_script_name,
                a.index,
            )
                .cmp(&(
                    b.style != fontdb::Style::Normal,
                    &b.post_script_name,
                    b.index,
                ))
        });
        let mut files = HashMap::<PathBuf, _>::new();
        let faces = faces
            .into_iter()
            .map(|info| {
                let data = match &info.source {
                    fontdb::Source::File(path) => Rc::clone(
                        files
                            .entry(path.clone())
                            .or_insert_with(|| Rc::new(OnceCell::new())),
                    ),
                    fontdb::Source::Binary(_) | fontdb::Source::SharedFile(..) => {
                        Rc::new(OnceCell::new())
                    }
                };
                SystemFace { info, data }
            })
            .collect();
        Self { db, faces }
    }
}

impl SystemFace {
    fn probe(&self, db: &fontdb::Database, covers: &impl Fn(&Face) -> bool) -> bool {
        if let Some(data) = self.data.get() {
            return Face::from_slice(data, self.info.index).is_some_and(|face| covers(&face));
        }
        // Inspect a mapped file in place and retain owned bytes only for winning fonts.
        let data = db
            .with_face_data(self.info.id, |data, index| {
                Face::from_slice(data, index)
                    .filter(covers)
                    .map(|_| data.to_vec())
            })
            .flatten();
        if let Some(data) = data {
            let _ = self.data.set(data);
            true
        } else {
            false
        }
    }
}

impl Fonts {
    pub(crate) fn insert(
        &mut self,
        family: String,
        weight: u16,
        bytes: Vec<u8>,
    ) -> Result<(), String> {
        if family.is_empty() || !(1..=1000).contains(&weight) {
            return Err("a font binding needs a family and a weight from 1 to 1000".into());
        }
        if self.has_binding(&family, weight) {
            return Err(format!("duplicate binding for {family} at weight {weight}"));
        }
        let face = Face::from_slice(&bytes, 0)
            .ok_or_else(|| format!("invalid font for {family} at weight {weight}"))?;
        if face.is_variable() || bytes.starts_with(b"ttcf") {
            return Err(format!(
                "{family} at weight {weight}: explicit bindings require a single static font face"
            ));
        }
        self.entries.push((family, weight, bytes));
        Ok(())
    }

    pub(crate) fn has_binding(&self, family: &str, weight: u16) -> bool {
        self.entries
            .iter()
            .any(|(f, w, _)| f == family && *w == weight)
    }

    pub(crate) fn use_installed(&mut self) {
        self.installed = Some(OnceCell::new());
    }

    fn system(&self) -> Option<&SystemFonts> {
        self.installed
            .as_ref()
            .map(|installed| installed.get_or_init(SystemFonts::load))
    }
}

// The parsed Face borrows the exact same bytes for shaping and outlining.
pub(crate) struct Faces<'a> {
    fonts: &'a Fonts,
    explicit: Vec<Face<'a>>,
    installed: OnceCell<Vec<OnceCell<Option<Face<'a>>>>>,
}

impl<'a> Faces<'a> {
    pub(crate) fn new(fonts: &'a Fonts) -> Self {
        Self {
            fonts,
            explicit: fonts
                .entries
                .iter()
                .map(|(_, _, bytes)| Face::from_slice(bytes, 0).unwrap())
                .collect(),
            installed: OnceCell::new(),
        }
    }

    pub(crate) fn get(&self, id: usize) -> Option<&Face<'a>> {
        if let Some(face) = self.explicit.get(id) {
            return Some(face);
        }
        let index = id - self.explicit.len();
        let installed = self.fonts.system()?;
        let parsed = self
            .installed
            .get_or_init(|| installed.faces.iter().map(|_| OnceCell::new()).collect());
        parsed[index]
            .get_or_init(|| {
                let system = &installed.faces[index];
                Face::from_slice(system.data.get()?, system.info.index)
            })
            .as_ref()
    }

    pub(crate) fn matching(&self, family: &str, weight: u16) -> Option<usize> {
        self.fonts
            .entries
            .iter()
            .enumerate()
            .filter(|(_, (name, _, _))| name == family)
            .min_by_key(|(_, (_, w, _))| w.abs_diff(weight))
            .map(|(id, _)| id)
            .or_else(|| {
                let installed = self.fonts.system()?;
                let mut matching: Vec<_> = installed
                    .faces
                    .iter()
                    .enumerate()
                    .filter(|(_, font)| font.info.families.iter().any(|(name, _)| name == family))
                    .collect();
                matching.sort_by_key(|(_, font)| {
                    (
                        font.info.style != fontdb::Style::Normal,
                        font.info.weight.0.abs_diff(weight),
                    )
                });
                matching
                    .into_iter()
                    .find(|(_, font)| font.probe(&installed.db, &|_| true))
                    .map(|(index, _)| self.explicit.len() + index)
            })
    }

    pub(crate) fn fallback(
        &self,
        primary: Option<usize>,
        covers: impl Fn(&Face) -> bool,
    ) -> Option<usize> {
        let explicit = self
            .explicit
            .iter()
            .enumerate()
            .find(|(id, face)| Some(*id) != primary && covers(face));
        if let Some((id, _)) = explicit {
            return Some(id);
        }
        let installed = self.fonts.system()?;
        installed.faces.iter().enumerate().find_map(|(i, system)| {
            let id = self.explicit.len() + i;
            (Some(id) != primary && system.probe(&installed.db, &covers)).then_some(id)
        })
    }
}

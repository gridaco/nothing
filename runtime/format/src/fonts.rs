//! Exact, project-local font bindings for editable NCF artwork.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

pub const FONT_BINDINGS: &str = "ncf-fonts.json";

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
struct AuthoredBinding {
    family: String,
    weight: u16,
    path: PathBuf,
    #[serde(default)]
    face_index: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FontBinding {
    pub path: PathBuf,
    pub bytes: Arc<[u8]>,
    pub face_index: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FontBindings(Option<Vec<(String, u16, FontBinding)>>);

impl FontBindings {
    /// Load the opened project's optional manifest and snapshot each bound font file.
    pub fn load(directory: &Path, observe: &mut dyn FnMut(&Path)) -> Result<Self> {
        let manifest = directory.join(FONT_BINDINGS);
        observe(&manifest);
        let bytes = match fs::read(&manifest) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => {
                return Err(error).with_context(|| format!("read {}", manifest.display()));
            }
        };
        let bindings: Vec<AuthoredBinding> = serde_json::from_slice(&bytes)
            .with_context(|| format!("read {}", manifest.display()))?;
        let mut faces = Vec::new();
        let mut files = BTreeMap::<_, Arc<[u8]>>::new();
        for (index, binding) in bindings.into_iter().enumerate() {
            let location = || format!("{} binding {}", manifest.display(), index + 1);
            ensure!(
                !binding.family.trim().is_empty() && (1..=1000).contains(&binding.weight),
                "{}: expected a nonempty family and a weight from 1 through 1000",
                location()
            );
            ensure!(
                !binding.path.as_os_str().is_empty()
                    && binding.path.components().all(|component| matches!(
                        component,
                        Component::CurDir | Component::Normal(_)
                    )),
                "{}: font path {:?} must be relative to the project directory",
                location(),
                binding.path
            );
            ensure!(
                !faces
                    .iter()
                    .any(|(family, weight, _)| family == &binding.family
                        && *weight == binding.weight),
                "{}: duplicate font binding for {:?} at weight {}",
                location(),
                binding.family,
                binding.weight
            );
            let path = directory.join(binding.path);
            let bytes = match files.entry(path.clone()) {
                std::collections::btree_map::Entry::Occupied(file) => file.get().clone(),
                std::collections::btree_map::Entry::Vacant(file) => {
                    observe(&path);
                    let bytes = fs::read(&path)
                        .with_context(|| format!("{}: read font {}", location(), path.display()))?;
                    file.insert(Arc::from(bytes)).clone()
                }
            };
            faces.push((
                binding.family,
                binding.weight,
                FontBinding {
                    path,
                    bytes,
                    face_index: binding.face_index,
                },
            ));
        }
        Ok(Self(Some(faces)))
    }

    /// Entries are ordered by the project manifest. An absent manifest uses host fonts.
    pub fn pinned(&self) -> Option<&[(String, u16, FontBinding)]> {
        self.0.as_deref()
    }

    pub fn get(&self, family: &str, weight: u16) -> Option<&FontBinding> {
        self.pinned()?
            .iter()
            .find_map(|(name, value, face)| (name == family && *value == weight).then_some(face))
    }
}

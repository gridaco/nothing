//! Native reader for Nothing film projects.
pub mod fonts;
pub mod index;
pub mod model;
pub mod ncf;

use std::path::{Component, Path};

/// Whether a path begins somewhere else than at the file that names it. On
/// Windows it can also begin at a server, at the root without a drive, or at a
/// drive without its root.
fn begins_elsewhere(path: &str) -> bool {
    let begins = Path::new(path).components().next();
    matches!(begins, Some(Component::RootDir | Component::Prefix(_)))
}

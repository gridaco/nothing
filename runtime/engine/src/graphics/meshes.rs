//! The models of a film, as they come out of their files.
use super::UsdInstance;
use crate::Project;
use anyhow::{Context, Result, ensure};
use nothing_spatial::Mesh;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

/// By the file, and the part of it that is shown.
pub(crate) type Meshes = HashMap<(PathBuf, String), Arc<Mesh>>;

/// Read every model that the film shows, but none that is known. `check` is
/// asked about a file before it is read, and again after that.
pub(crate) fn import(
    project: &Project,
    known: &Meshes,
    check: impl Fn(&Path) -> Result<()>,
) -> Result<Meshes> {
    let mut meshes = Meshes::new();
    for model in project.models() {
        let key = model.key();
        if meshes.contains_key(&key) {
            continue;
        }
        let mesh = if let Some(mesh) = known.get(&key) {
            Arc::clone(mesh)
        } else {
            let (file, part) = &key;
            check(file)?;
            let mesh = nothing_openusd::load(file, part)?;
            check(file)?;
            Arc::new(mesh)
        };
        meshes.insert(key, mesh);
    }
    for model in project.models() {
        check_bindings(model, &meshes[&model.key()])?;
    }
    Ok(meshes)
}

/// Whether a model has everything that the film turns or draws on.
fn check_bindings(model: &UsdInstance, mesh: &Mesh) -> Result<()> {
    for part in &model.parts {
        ensure!(
            mesh.parts.iter().any(|p| p.path == part.prim),
            "USD {} at {} has no part {}; update the part path",
            model.source.display(),
            model.prim,
            part.prim
        );
    }
    for surface in &model.surfaces {
        let slot = mesh
            .materials
            .iter()
            .position(|m| m.slot == surface.slot)
            .with_context(|| {
                format!(
                    "USD {} at {} has no material slot {}; update the surface binding",
                    model.source.display(),
                    model.prim,
                    surface.slot
                )
            })?;
        ensure!(
            mesh.indices.as_chunks::<3>().0.iter().any(|triangle| {
                let a = mesh.vertices[triangle[0] as usize];
                if a.material as usize != slot {
                    return false;
                }
                let b = mesh.vertices[triangle[1] as usize].uv;
                let c = mesh.vertices[triangle[2] as usize].uv;
                (b[0] - a.uv[0]) * (c[1] - a.uv[1]) != (c[0] - a.uv[0]) * (b[1] - a.uv[1])
            }),
            "USD {} at {} material slot {} has no usable UV area; author st coordinates on the bound faces",
            model.source.display(),
            model.prim,
            surface.slot
        );
    }
    Ok(())
}

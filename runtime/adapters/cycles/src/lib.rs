//! Nothing's spatial scene conversion for the standalone Cycles renderer.
pub use nothing_spatial::pose;

use anyhow::{Context, Result, ensure};
use cycles_rs::{
    Channel, ImageId, Material, MaterialId, ObjectId, Session, SurfaceTexture, TriangleMesh,
};
use nothing_spatial::{Mesh, TextureChannel, TextureMap};
use std::collections::HashMap;

/// Holds a spatial material's uploaded maps so a scalar or surface edit can reuse them.
pub struct SpatialMaterial {
    id: MaterialId,
    descriptor: Material,
}

impl SpatialMaterial {
    pub fn update(
        &mut self,
        session: &mut Session,
        material: &nothing_spatial::Material,
        surface: SurfaceTexture,
    ) -> Result<()> {
        let descriptor = appearance(material, surface, self.descriptor.clone());
        session.update_material(self.id, &descriptor)?;
        self.descriptor = descriptor;
        Ok(())
    }
}

fn appearance(
    material: &nothing_spatial::Material,
    surface: SurfaceTexture,
    uploaded: Material,
) -> Material {
    Material {
        base_color: material.diffuse,
        metallic: material.metallic,
        roughness: material.roughness,
        specular_ior_level: 0.5,
        coat_weight: material.clearcoat,
        coat_roughness: material.clearcoat_roughness,
        emission: material.emissive,
        surface,
        ..uploaded
    }
}

fn channel(channel: TextureChannel) -> Channel {
    match channel {
        TextureChannel::Rgb | TextureChannel::R => Channel::Red,
        TextureChannel::G => Channel::Green,
        TextureChannel::B => Channel::Blue,
        TextureChannel::A => Channel::Alpha,
    }
}

/// Upload one Cycles material per evaluated spatial material slot.
pub fn materials(
    session: &mut Session,
    mesh: &Mesh,
    surface: impl Fn(&str) -> SurfaceTexture,
) -> Result<Vec<SpatialMaterial>> {
    let mut images = vec![[None::<ImageId>; 2]; mesh.images.len()];
    let mut lookup =
        |session: &mut Session, map: &Option<TextureMap>| -> Result<Option<(ImageId, Channel)>> {
            let Some(map) = map else { return Ok(None) };
            let cached = images.get_mut(map.image).context("spatial texture index")?;
            let slot = &mut cached[usize::from(map.srgb)];
            if slot.is_none() {
                let image = &mesh.images[map.image];
                *slot = Some(session.image([image.width, image.height], map.srgb, &image.rgba)?);
            }
            Ok(slot.map(|image| (image, channel(map.channel))))
        };
    mesh.materials
        .iter()
        .map(|material| {
            let uploaded = Material {
                base_image: lookup(session, &material.maps.diffuse)?.map(|(image, _)| image),
                normal_image: lookup(session, &material.maps.normal)?.map(|(image, _)| image),
                roughness_image: lookup(session, &material.maps.roughness)?,
                metallic_image: lookup(session, &material.maps.metallic)?,
                ..Default::default()
            };
            let descriptor = appearance(material, surface(&material.slot), uploaded);
            let id = session.material(&descriptor)?;
            Ok(SpatialMaterial { id, descriptor })
        })
        .collect()
}

/// Upload one Cycles object per nonempty rigid part, preserving the spatial part index.
pub fn objects(
    session: &mut Session,
    mesh: &Mesh,
    materials: &[SpatialMaterial],
    pass_id: u32,
) -> Result<Vec<Option<ObjectId>>> {
    ensure!(
        materials.len() == mesh.materials.len(),
        "one material per slot"
    );
    let materials: Vec<_> = materials.iter().map(|material| material.id).collect();
    mesh.parts
        .iter()
        .map(|part| {
            let range = part.indices.start as usize..part.indices.end as usize;
            let indices = mesh
                .indices
                .get(range)
                .context("spatial part index range")?;
            if indices.is_empty() {
                return Ok(None);
            }
            let chunks = indices.chunks_exact(3);
            ensure!(
                chunks.remainder().is_empty(),
                "a spatial part must contain whole triangles"
            );
            let mut remap = HashMap::new();
            let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
            let (mut triangles, mut triangle_materials) = (Vec::new(), Vec::new());
            for triangle in chunks {
                let mut local = [0; 3];
                for (corner, &index) in triangle.iter().enumerate() {
                    let vertex = mesh
                        .vertices
                        .get(index as usize)
                        .context("spatial vertex index")?;
                    let next = u32::try_from(remap.len()).context("too many spatial vertices")?;
                    local[corner] = *remap.entry(index).or_insert_with(|| {
                        positions.push(vertex.position);
                        normals.push(vertex.normal);
                        uvs.push(vertex.uv);
                        next
                    });
                    if corner == 0 {
                        triangle_materials.push(vertex.material);
                    }
                }
                triangles.push(local);
            }
            let triangles = TriangleMesh {
                positions: &positions,
                normals: &normals,
                uvs: &uvs,
                triangles: &triangles,
                triangle_materials: &triangle_materials,
            };
            session
                .object(&part.path, &triangles, &materials, pass_id)
                .map(Some)
        })
        .collect()
}

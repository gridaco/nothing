use super::{
    Model,
    materials::{self, Binding},
    transform,
};
use anyhow::{Context, Result, ensure};
use n3_render::{
    NamedValues, Object, ObjectId, Scene, Shape, Tangents, Values,
    glam::{DAffine3, DVec3, Vec2, Vec3},
};
use nothing_spatial::{Mesh, pose};
use std::collections::{BTreeMap, HashMap};

/// One N3 shape per (rigid part, material slot), retaining the original winding.
#[derive(Default)]
struct Faces {
    indices: HashMap<u32, u32>,
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    uv: Vec<Vec2>,
    triangles: Vec<[u32; 3]>,
}

impl Faces {
    fn push(&mut self, mesh: &Mesh, triangle: &[u32], slot: u32) -> Result<()> {
        let mut local = [0; 3];
        for (&index, corner) in triangle.iter().zip(&mut local) {
            let vertex = mesh
                .vertices
                .get(index as usize)
                .context("invalid vertex")?;
            ensure!(
                vertex.material == slot,
                "mixed material indices in triangle"
            );
            *corner = *self.indices.entry(index).or_insert_with(|| {
                self.points.push(vertex.position.into());
                self.normals.push(vertex.normal.into());
                self.uv.push(vertex.uv.into());
                (self.points.len() - 1) as u32
            });
        }
        self.triangles.push(local);
        Ok(())
    }

    fn upload(&self, scene: &mut Scene, normal_map: bool) -> Result<n3_render::ShapeId> {
        let uv = Values::Points(&self.uv);
        let mut named = vec![("st", NamedValues::Two(uv))];
        let shape = Shape {
            points: &self.points,
            triangles: &self.triangles,
            normals: Some(Values::Points(&self.normals)),
            named: &[],
        };
        let tangents;
        if normal_map {
            tangents = Tangents::default().of(&shape, uv)?;
            named.push(("tangent", NamedValues::Four(Values::Corners(&tangents))));
        }
        Ok(scene.add_shape(&Shape {
            named: &named,
            ..shape
        })?)
    }
}

#[test]
fn a_shared_edge_keeps_the_corner_order_uv_and_slot() -> Result<()> {
    use nothing_spatial::Vertex;
    let mesh = Mesh {
        vertices: [[0., 0.], [1., 0.], [1., 1.], [0., 1.]]
            .map(|uv| Vertex {
                position: [uv[0], uv[1], 0.],
                normal: [0., 0., 1.],
                uv,
                material: 3,
            })
            .to_vec(),
        ..Default::default()
    };
    let mut faces = Faces::default();
    faces.push(&mesh, &[2, 0, 1], 3)?;
    faces.push(&mesh, &[0, 2, 3], 3)?;
    assert_eq!(faces.triangles, [[0, 1, 2], [1, 0, 3]]);
    assert_eq!(faces.uv, [Vec2::ONE, Vec2::ZERO, Vec2::X, Vec2::Y]);
    assert_eq!(faces.normals, [Vec3::Z; 4]);
    assert!(faces.push(&mesh, &[0, 1, 2], 4).is_err());
    Ok(())
}

pub(super) struct Placed {
    content: u64,
    parts: Vec<Vec<ObjectId>>,
    bindings: Vec<Binding>,
}

impl Placed {
    pub fn accepts(&self, model: &Model<'_>) -> bool {
        self.content == model.content
            && self.bindings.len() == model.surfaces.len()
            && self.bindings.iter().zip(&model.surfaces).all(|(b, s)| {
                b.slot == s.slot && b.ink == s.ink && b.texture.format() == s.texture.format()
            })
    }

    pub fn add(scene: &mut Scene, model: &Model<'_>) -> Result<Self> {
        let mesh = model.mesh;
        ensure!(
            !mesh.parts.is_empty() || model.parts.is_empty(),
            "no rigid parts for the requested pose"
        );
        let mut bindings = Vec::new();
        for surface in &model.surfaces {
            ensure!(
                mesh.materials.iter().any(|m| m.slot == surface.slot),
                "unknown material slot {:?}",
                surface.slot
            );
            bindings.push(
                Binding::add(scene, surface)
                    .with_context(|| format!("artwork slot {:?}", surface.slot))?,
            );
        }
        let materials = materials::upload(scene, mesh, &bindings)?;
        // A flat mesh without a hierarchy has a single rigid placement.
        let ranges = mesh
            .parts
            .iter()
            .map(|p| (p.path.as_str(), p.indices.clone()))
            .chain(
                mesh.parts
                    .is_empty()
                    .then_some((model.prim, 0..mesh.indices.len().try_into()?)),
            );
        let mut parts = Vec::with_capacity(mesh.parts.len().max(1));
        for (path, range) in ranges {
            let mut groups = BTreeMap::<u32, Faces>::new();
            let indices = mesh
                .indices
                .get(range.start as usize..range.end as usize)
                .with_context(|| format!("invalid indices on {path}"))?;
            let (triangles, remainder) = indices.as_chunks::<3>();
            ensure!(remainder.is_empty(), "incomplete triangle on {path}");
            for triangle in triangles {
                let slot = mesh
                    .vertices
                    .get(triangle[0] as usize)
                    .with_context(|| format!("invalid vertex on {path}"))?
                    .material;
                groups
                    .entry(slot)
                    .or_default()
                    .push(mesh, triangle, slot)
                    .with_context(|| format!("part {path} material {slot}"))?;
            }
            let mut objects = Vec::new();
            for (slot, faces) in groups {
                let i = slot as usize;
                let m = mesh
                    .materials
                    .get(i)
                    .with_context(|| format!("missing material {i} on {path}"))?;
                let shape = faces
                    .upload(scene, m.maps.normal.is_some())
                    .with_context(|| format!("part {path} slot {:?}", m.slot))?;
                for &(material, role) in &materials[i] {
                    let id = scene.add_object(Object {
                        shape,
                        material,
                        to_world: DAffine3::IDENTITY,
                    })?;
                    scene.set_role(id, role)?;
                    objects.push(id);
                }
            }
            parts.push(objects);
        }
        Ok(Self {
            content: model.content,
            parts,
            bindings,
        })
    }

    pub fn update(&mut self, scene: &mut Scene, model: &Model<'_>, origin: DVec3) -> Result<()> {
        let pose = pose::rigid(model.position, model.rotation);
        let world = if model.mesh.parts.is_empty() {
            vec![pose]
        } else {
            pose::part_transforms(model.mesh, &pose, &model.parts)
        };
        for (ids, m) in self.parts.iter().zip(world) {
            let mut to_world = transform(m);
            to_world.translation -= origin;
            for &id in ids {
                let object = *scene.object(id).context("missing N3 object")?;
                if object.to_world != to_world {
                    scene.set_object(id, Object { to_world, ..object })?;
                }
            }
        }
        for (binding, surface) in self.bindings.iter_mut().zip(&model.surfaces) {
            binding
                .update(scene, surface)
                .with_context(|| format!("artwork slot {:?}", surface.slot))?;
        }
        Ok(())
    }
}

//! Imported images are straight RGBA8. Only live drawings are premultiplied.
//! Model surfaces are premultiplied in linear light and use sRGB views.
//! A free-standing drawing is premultiplied in sRGB and uses an unorm view.
use super::{Ink, Surface};
use anyhow::{Context, Result, ensure};
use n3_render::{
    Beyond, Binary, Encoding, Layer, Material, MaterialId, Network, OpenPbr, Rays, Role, Scene,
    Setting, Step, Texture, TextureId, Wire,
    glam::{Vec3, Vec4},
};
use nothing_spatial::{Mesh, TextureChannel, TextureMap};
use std::collections::HashMap;
use wgpu::TextureFormat::{Rgba8Unorm, Rgba8UnormSrgb};

pub(super) struct Binding {
    pub slot: String,
    pub ink: Ink,
    pub texture: wgpu::Texture,
    pub id: TextureId,
}

impl Binding {
    pub fn add(scene: &mut Scene, surface: &Surface<'_>) -> Result<Self> {
        check(surface.texture, surface.ink)?;
        Ok(Self {
            slot: surface.slot.into(),
            ink: surface.ink,
            texture: surface.texture.clone(),
            id: scene.add_texture_of(surface.texture)?,
        })
    }

    pub fn update(&mut self, scene: &mut Scene, surface: &Surface<'_>) -> Result<()> {
        if &self.texture != surface.texture {
            check(surface.texture, surface.ink)?;
            scene.set_texture_of(self.id, surface.texture)?;
            self.texture = surface.texture.clone();
        } else if surface.redrawn {
            scene.texture_has_changed(self.id)?;
        }
        Ok(())
    }
}

fn check(texture: &wgpu::Texture, ink: Ink) -> Result<()> {
    ensure!(
        texture.format() == Rgba8UnormSrgb || (ink == Ink::Unlit && texture.format() == Rgba8Unorm),
        "expected a premultiplied sRGB drawing, got {:?}",
        texture.format()
    );
    Ok(())
}

fn sample(network: &mut Network, id: TextureId, edge: Beyond) -> Wire {
    let place = network.add(Step::Named {
        name: "st".into(),
        otherwise: Vec4::ZERO,
    });
    network.add(Step::Texture {
        texture: id,
        place,
        beyond: [edge; 2],
        otherwise: Vec4::ZERO,
    })
}

pub(super) fn settings(m: &nothing_spatial::Material) -> OpenPbr {
    let mut pbr = OpenPbr {
        base_color: m.diffuse.into(),
        base_metalness: m.metallic,
        specular_roughness: m.roughness,
        specular_ior: 1.5,
        coat_weight: m.clearcoat,
        coat_roughness: m.clearcoat_roughness,
        emission_color: m.emissive.into(),
        emission_luminance: if m.emissive == [0.; 3] { 0. } else { 1. },
        ..Default::default()
    };
    if m.use_specular_workflow {
        // As in N3's UsdPreviewSurface translator, split head-on reflectance
        // into tint and strength relative to a dielectric with IOR 1.5.
        let color = Vec3::from(m.specular);
        let peak = color.max_element();
        pbr.base_metalness = 0.;
        pbr.specular_color = if peak > 0. { color / peak } else { Vec3::ZERO };
        pbr.specular_weight = peak / 0.04;
        pbr.coat_ior = 1.5;
        pbr.coat_darkening = 0.;
        pbr.specular_ior *= 1. + (pbr.coat_ior - 1.) * pbr.coat_weight;
    }
    pbr
}

#[derive(Default)]
struct Maps(HashMap<(usize, bool), TextureId>);

impl Maps {
    fn read(
        &mut self,
        scene: &mut Scene,
        mesh: &Mesh,
        net: &mut Network,
        map: &TextureMap,
    ) -> Result<Wire> {
        let image = mesh.images.get(map.image).context("missing image")?;
        let id = match self.0.entry((map.image, map.srgb)) {
            std::collections::hash_map::Entry::Occupied(slot) => *slot.get(),
            std::collections::hash_map::Entry::Vacant(slot) => {
                let texture = Texture {
                    size: [image.width, image.height].into(),
                    format: if map.srgb { Rgba8UnormSrgb } else { Rgba8Unorm },
                    bytes: &image.rgba,
                };
                *slot.insert(
                    scene
                        .add_texture(&texture)
                        .with_context(|| image.source.clone())?,
                )
            }
        };
        let mut value = sample(net, id, Beyond::Repeat);
        if map.scale != [1.; 4] {
            let scale = net.add(Step::Value(map.scale.into()));
            value = net.add(Step::Binary(Binary::Multiply, value, scale));
        }
        if map.bias != [0.; 4] {
            let bias = net.add(Step::Value(map.bias.into()));
            value = net.add(Step::Binary(Binary::Add, value, bias));
        }
        let index = match map.channel {
            TextureChannel::Rgb => return Ok(value),
            TextureChannel::R => 0,
            TextureChannel::G => 1,
            TextureChannel::B => 2,
            TextureChannel::A => 3,
        };
        Ok(net.add(Step::Pick(value, [index; 4])))
    }

    fn paint(
        &mut self,
        scene: &mut Scene,
        mesh: &Mesh,
        m: &nothing_spatial::Material,
        drawing: Option<TextureId>,
    ) -> Result<Material> {
        ensure!(
            m.maps.occlusion.is_none(),
            "N3 cannot apply baked ambient occlusion to indirect light alone"
        );
        let mut mat = Material {
            settings: settings(m),
            ..Default::default()
        };
        let net = &mut mat.network;
        let mut base = m
            .maps
            .diffuse
            .as_ref()
            .map(|map| self.read(scene, mesh, net, map))
            .transpose()?;
        if let Some(id) = drawing {
            // Premultiplied over the opaque original base, before lighting.
            let from = base.unwrap_or_else(|| net.add(Step::color(m.diffuse.into())));
            let art = sample(net, id, Beyond::Clamp);
            let alpha = net.add(Step::Pick(art, [3; 4]));
            let black = net.add(Step::color(Vec3::ZERO));
            let under = net.add(Step::Mix {
                from,
                to: black,
                share: alpha,
            });
            base = Some(net.add(Step::Binary(Binary::Add, art, under)));
        }
        if let Some(base) = base {
            net.set(Setting::BaseColor, base);
        }
        for (map, setting) in [
            (
                m.maps
                    .metallic
                    .as_ref()
                    .filter(|_| !m.use_specular_workflow),
                Setting::BaseMetalness,
            ),
            (m.maps.roughness.as_ref(), Setting::SpecularRoughness),
        ] {
            if let Some(map) = map {
                let value = self.read(scene, mesh, net, map)?;
                net.set(setting, value);
            }
        }
        if let Some(map) = &m.maps.normal {
            let normal = self.read(scene, mesh, net, map)?;
            let tangent = net.add(Step::Named {
                name: "tangent".into(),
                otherwise: Vec4::X,
            });
            let bent = net.add(Step::Bend { normal, tangent });
            net.set(Setting::Normal, bent);
        }
        Ok(mat)
    }
}

/// A screen with distinct visible and cast gains has two disjoint sets of rays
/// on the same shape. Only the second one participates in light sampling.
fn screen(scene: &mut Scene, binding: &Binding) -> Result<Vec<(MaterialId, Role)>> {
    let (gain, glow, layer) = match binding.ink {
        Ink::Unlit => (1., 0., Layer::Artwork),
        Ink::Emissive { emission, glow } => (emission, glow, Layer::Scene),
        Ink::BaseColor => unreachable!(),
    };
    let encoding = if binding.texture.format() == Rgba8Unorm {
        Encoding::Srgb
    } else {
        Encoding::Linear
    };
    let mut material = Material::artwork(binding.id, "st", encoding);
    material.settings.emission_luminance = gain;
    let first = scene.add_material(material.clone())?;
    if glow == 1. {
        return Ok(vec![(first, Role::default())]);
    }
    material.settings.emission_luminance = gain * glow;
    let cast = scene.add_material(material)?;
    Ok(vec![
        (
            first,
            Role {
                seen_by: Rays::CAMERA,
                layer,
                ..Default::default()
            },
        ),
        (
            cast,
            Role {
                seen_by: Rays::all() - Rays::CAMERA,
                ..Default::default()
            },
        ),
    ])
}

pub(super) fn upload(
    scene: &mut Scene,
    mesh: &Mesh,
    bindings: &[Binding],
) -> Result<Vec<Vec<(MaterialId, Role)>>> {
    let mut maps = Maps::default();
    mesh.materials
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let binding = bindings.iter().find(|b| b.slot == m.slot);
            let mut make = || {
                if let Some(b) = binding
                    && b.ink != Ink::BaseColor
                {
                    return screen(scene, b);
                }
                let mat = maps.paint(scene, mesh, m, binding.map(|b| b.id))?;
                Ok(vec![(scene.add_material(mat)?, Role::default())])
            };
            make().with_context(|| format!("material {i} slot {:?}", m.slot))
        })
        .collect()
}

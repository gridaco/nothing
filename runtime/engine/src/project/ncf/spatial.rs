//! Standalone spatial studio trial. Lower the authored rig to the native spatial pass.
use crate::camera::Camera;
use crate::graphics::{
    AnimatedScalar, Content, Graphic, PathTrace, RectLight, Scalar, ScalarKey, Scene3d, Timing,
    UsdInstance,
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use nothing_format::{
    model::Easing,
    ncf::{self, FrameRate, NcfDocument, Sample, UnqualifiedAttributes},
};
use roxmltree::Node;
use std::path::PathBuf;

const NS: &str = "https://nothing.graphics/ns/n4-spatial-trial";
const POSITION: [&str; 3] = ["position-x", "position-y", "position-z"];
const ROTATION: [&str; 3] = ["rotate-x", "rotate-y", "roll"];

pub(super) fn studio(
    document: &NcfDocument,
    viewport: [f64; 2],
    output_rate: &FrameRate,
) -> Result<Option<(Graphic, Camera)>> {
    let xml = document.xml();
    let root = xml.root_element();
    let Some(rig) = root
        .children()
        .find(|node| node.has_tag_name((NS, "studio")))
    else {
        return Ok(None);
    };
    document.validate_with_root_extension(NS, "studio")?;
    // Every other camera can have one. It works on a picture that is painted in
    // 2D, and this one is traced.
    let mut cameras = root.children().filter(|node| node.has_tag_name("camera"));
    let filter = cameras.find_map(|camera| {
        let mut parts = camera.children();
        parts.find(|part| part.has_tag_name("filter"))
    });
    if let Some(filter) = filter {
        let refused = anyhow!("the camera of a spatial studio trial takes no filter yet");
        return Err(refused.context(ncf::location(document.path(), filter)));
    }
    let parse = || -> Result<_> {
        let camera_node = root
            .children()
            .find(|node| node.has_tag_name("camera"))
            .context("a spatial studio trial needs a perspective camera")?;
        ensure!(
            root.children().filter(Node::is_element).count() == 2,
            "a spatial studio trial needs exactly one camera and one studio"
        );
        ensure!(
            !root.has_unqualified_attribute("background"),
            "a spatial studio trial uses a black canvas"
        );
        for track in camera_node.children().filter(Node::is_element) {
            let property = required(track, "attributeName")?;
            ensure!(
                POSITION.contains(&property) || ROTATION.contains(&property),
                "a spatial studio trial can animate camera pose, got {property:?}"
            );
            ensure!(
                track.unqualified_attribute("fill") == Some("freeze")
                    && track.unqualified_attribute("repeatCount").is_none(),
                "studio camera tracks require fill=\"freeze\" and a single play"
            );
        }
        ensure!(
            !["clip-near", "clip-far", "focus-distance"]
                .iter()
                .any(|&name| camera_node.has_unqualified_attribute(name)),
            "a spatial studio trial uses the native clip range and a pinhole camera"
        );
        check_node(rig, &["samples"])?;
        let authored_rate = document.frame_rate()?;
        let sample = Sample {
            time: None,
            rate: authored_rate.as_ref(),
        };
        let view = sample
            .perspective_camera(root, viewport)?
            .context("a spatial studio trial needs a selected perspective camera")?;
        ensure!(
            view.f_stop == 0.,
            "a spatial studio trial needs a pinhole camera"
        );
        let scale = view.meters_per_unit;
        let channel = |name, base, factor| {
            camera_channel(
                camera_node,
                name,
                base,
                factor,
                authored_rate.as_ref(),
                output_rate,
            )
        };
        let fov = 2.
            * (viewport[1] / viewport[0] * view.sensor_width_mm / (2. * view.focal_length_mm))
                .atan()
                .to_degrees();
        let camera = Camera::Perspective {
            id: required(camera_node, "id")?.to_owned(),
            position: [
                channel(POSITION[0], view.position[0], scale)?,
                channel(POSITION[1], view.position[1], -scale)?,
                channel(POSITION[2], view.position[2], scale)?,
            ],
            rotation: [
                channel(ROTATION[0], view.rotation[0], -1.)?,
                channel(ROTATION[1], view.rotation[1], 1.)?,
                channel(ROTATION[2], view.rotation[2], -1.)?,
            ],
            fov_y: AnimatedScalar::Value(scalar(fov)?),
        };

        let mut models = Vec::new();
        let mut rect_lights = Vec::new();
        for child in rig.children().filter(Node::is_element) {
            let mut decode = || -> Result<()> {
                ensure!(
                    !child.children().any(|node| node.is_element()),
                    "expected a studio leaf"
                );
                if child.has_tag_name((NS, "mesh")) {
                    check_node(child, &["href", "prim"])?;
                    let href = required(child, "href")?;
                    document.resolve_reference(href)?;
                    models.push(UsdInstance {
                        id: None,
                        source: PathBuf::from(href),
                        prim: required(child, "prim")?.to_owned(),
                        position: Default::default(),
                        rotation_x: Default::default(),
                        rotation_y: Default::default(),
                        rotation_z: Default::default(),
                        parts: vec![],
                        surfaces: vec![],
                    });
                } else if child.has_tag_name((NS, "rect-light")) {
                    check_node(child, &["center", "aim", "size", "intensity", "color"])?;
                    let [r, g, b, a] = sample.colour(child, "color")?;
                    ensure!(a == 1., "studio lights need opaque colors");
                    let [width, height] = numbers(child, "size")?;
                    rect_lights.push(RectLight {
                        center: native_point(numbers(child, "center")?, scale)?,
                        aim: native_point(numbers(child, "aim")?, scale)?,
                        size: [scalar(width * scale)?, scalar(height * scale)?],
                        intensity: scalar(ncf::finite(required(child, "intensity")?)?)?,
                        color: [r, g, b].map(|channel| (channel * 255.).round() as u8),
                    });
                } else {
                    bail!("unexpected studio element <{}>", child.tag_name().name());
                }
                Ok(())
            };
            decode().with_context(|| ncf::location(document.path(), child))?;
        }
        ensure!(!models.is_empty(), "a studio needs at least one USD mesh");
        let spatial = Scene3d {
            pixels_per_meter: scalar(1. / scale)?,
            lights: vec![],
            studio: None,
            models,
            planes: vec![],
            rect_lights,
            ambient: None,
            path_trace: Some(PathTrace {
                samples: required(rig, "samples")?
                    .parse()
                    .context("invalid Cycles sample count")?,
                bounces: 8,
                clamp: scalar(10.)?,
                denoise: true,
                seed: 0,
            }),
        };
        Ok((
            Graphic {
                name: Some("Spatial studio".to_string()),
                content: Content::Scene3d(spatial),
                blend: Default::default(),
                position: [0; 2],
                text_anchor: None,
                span: None,
                type_on: None,
                text_animators: vec![],
                transform: None,
                motion: vec![],
                channels: None,
                wipe: None,
                effects: vec![],
                filter: None,
                mask: None,
                underlay: None,
            },
            camera,
        ))
    };
    parse()
        .map(Some)
        .with_context(|| ncf::location(document.path(), rig))
}

fn camera_channel(
    camera: Node,
    property: &str,
    base: f64,
    factor: f64,
    authored_rate: Option<&FrameRate>,
    output_rate: &FrameRate,
) -> Result<AnimatedScalar<Scalar>> {
    let base = scalar(base * factor)?;
    let Some(authored_rate) = authored_rate else {
        return Ok(AnimatedScalar::Value(base));
    };
    let keys = ncf::scalar_keyframes(camera, property, authored_rate)?;
    if keys.is_empty() {
        return Ok(AnimatedScalar::Value(base));
    }
    let (numerator, denominator) = ncf::rate_parts(output_rate)?;
    let mut native = Vec::with_capacity(keys.len() + 1);
    for key in keys {
        let frame = ncf::frames_covering(&key.time, output_rate)?;
        ensure!(
            ncf::frame_time(frame, numerator, denominator) == key.time,
            "studio camera key for {property} must align with an output frame"
        );
        if native.is_empty() && frame != 0 {
            native.push(ScalarKey {
                frame: 0,
                value: base,
                ease: Timing::Hold,
            });
        }
        let ease = match key.easing {
            None | Some(Easing::Linear) => Timing::Linear,
            Some(Easing::Hold) => Timing::Hold,
            Some(Easing::Cubic([a, b, c, d])) => {
                Timing::Cubic([scalar(a)?, scalar(b)?, scalar(c)?, scalar(d)?])
            }
        };
        native.push(ScalarKey {
            frame,
            value: scalar(key.value * factor)?,
            ease,
        });
    }
    Ok(AnimatedScalar::Keys(native))
}

fn check_node(node: Node, attributes: &[&str]) -> Result<()> {
    for attribute in node.attributes() {
        ensure!(
            attribute.namespace().is_none() && attributes.contains(&attribute.name()),
            "unexpected studio attribute {:?}",
            attribute.name()
        );
    }
    ensure!(
        node.children().filter(Node::is_text).all(|child| child
            .text()
            .unwrap_or("")
            .trim()
            .is_empty()),
        "unexpected text in studio"
    );
    Ok(())
}

fn required<'a>(node: Node<'a, '_>, name: &str) -> Result<&'a str> {
    node.unqualified_attribute(name)
        .with_context(|| format!("missing {name}"))
}

fn numbers<const N: usize>(node: Node, name: &str) -> Result<[f64; N]> {
    let values = required(node, name)?
        .split_ascii_whitespace()
        .map(ncf::finite)
        .collect::<Result<Vec<_>>>()?;
    values
        .try_into()
        .map_err(|_| anyhow::anyhow!("{name} needs {N} numbers"))
}

fn scalar(value: f64) -> Result<Scalar> {
    Scalar::try_from(value as f32)
}

fn native_point([x, y, z]: [f64; 3], metres_per_unit: f64) -> Result<[Scalar; 3]> {
    Ok([
        scalar(x * metres_per_unit)?,
        scalar(-y * metres_per_unit)?,
        scalar(z * metres_per_unit)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::SampleTime;

    const APERTURE: &str = include_str!("../../../../examples/aperture/studio/main.nothing");
    const RECORDER: &str = include_str!("../../../../examples/recorder/studio/main.nothing");

    #[test]
    fn aperture_resolves_to_a_native_usd_scene_with_a_cycles_recipe() -> Result<()> {
        let document = NcfDocument::parse("main.nothing", APERTURE.to_owned())?;
        assert!(document.validate().is_err());
        let rate = document.frame_rate()?.context("missing frame rate")?;
        let (graphic, camera) =
            studio(&document, [960., 640.], &rate)?.context("missing studio")?;
        let Content::Scene3d(scene) = graphic.content else {
            bail!("expected native 3D content");
        };
        assert_eq!(scene.models.len(), 2);
        assert_eq!(scene.models[0].source, PathBuf::from("aperture.usda"));
        assert_eq!(scene.models[0].prim, "/Aperture");
        assert_eq!(scene.rect_lights.len(), 3);
        assert_eq!(
            scene.path_trace.context("missing Cycles recipe")?.samples,
            48
        );
        let Camera::Perspective { position, .. } = camera else {
            bail!("expected a perspective camera");
        };
        assert_eq!(position[1], AnimatedScalar::Value(scalar(3.55)?));
        Ok(())
    }

    #[test]
    fn an_unknown_studio_field_reports_its_source() -> Result<()> {
        let source = APERTURE.replace("samples=\"48\"", "samples=\"48\" bogus=\"1\"");
        let document = NcfDocument::parse("main.nothing", source)?;
        let rate = document.frame_rate()?.context("missing frame rate")?;
        let error = studio(&document, [960., 640.], &rate).unwrap_err();
        assert!(format!("{error:#}").contains("unexpected studio attribute \"bogus\""));
        assert!(format!("{error:#}").contains("main.nothing:"));
        Ok(())
    }

    #[test]
    fn a_filter_on_the_camera_is_refused_where_it_stands() -> Result<()> {
        let pose = "rotate-y=\"34.36\"";
        let filtered = format!("{pose}><filter><blur sigma=\"2\"/></filter></camera>");
        let source = APERTURE.replace(&format!("{pose}/>"), &filtered);
        let document = NcfDocument::parse("main.nothing", source)?;
        let rate = document.frame_rate()?.context("missing frame rate")?;
        let error = studio(&document, [960., 640.], &rate).unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            "main.nothing:4:99 <filter>: the camera of a spatial studio trial takes no filter yet"
        );
        Ok(())
    }

    #[test]
    fn recorder_camera_channels_match_the_authored_clock() -> Result<()> {
        let source = RECORDER.replacen("frame=\"119\"", "time=\"119/24s\"", 1);
        let document = NcfDocument::parse("main.nothing", source)?;
        let rate = document.frame_rate()?.context("missing frame rate")?;
        let viewport = [1600., 900.];
        let (_, camera) = studio(&document, viewport, &rate)?.context("missing studio")?;
        let xml = document.xml();
        for frame in [0, 38, 59, 79, 119] {
            let time = ncf::frame_time(frame, 24, 1);
            let authored = Sample {
                time: Some(&time),
                rate: Some(&rate),
            }
            .perspective_camera(xml.root_element(), viewport)?
            .context("missing authored camera")?;
            let native = camera
                .perspective(SampleTime::at(frame, None, 0))
                .context("missing native camera")?;
            for (native, authored) in native
                .position
                .into_iter()
                .zip([
                    authored.position[0],
                    -authored.position[1],
                    authored.position[2],
                ])
                .chain(native.rotation_degrees.into_iter().zip([
                    -authored.rotation[0],
                    authored.rotation[1],
                    -authored.rotation[2],
                ]))
            {
                assert!((f64::from(native) - authored).abs() < 0.00001);
            }
        }
        Ok(())
    }

    #[test]
    fn studio_refuses_to_quantize_an_off_grid_key() -> Result<()> {
        let source = RECORDER.replacen("frame=\"56\"", "time=\"0.01s\"", 1);
        let document = NcfDocument::parse("main.nothing", source)?;
        let rate = document.frame_rate()?.context("missing frame rate")?;
        let error = studio(&document, [1600., 900.], &rate).unwrap_err();
        assert!(
            format!("{error:#}")
                .contains("studio camera key for position-y must align with an output frame")
        );
        Ok(())
    }
}

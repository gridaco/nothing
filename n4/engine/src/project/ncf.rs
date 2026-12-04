//! Open a standalone NCF master on the native project's sampling grid.
mod spatial;

use super::{AuthoringDocument, Background, DetailFile, Drafts, FrameRate, Project, Shot};
use super::{ncf_audio, normalize};
use crate::{
    inspect::{Layout, Placement},
    project_watch::InputOwner,
    render::ncf::Scene,
};
use anyhow::{Context, Result, ensure};
use n4_format::{
    fonts::FontBindings,
    ncf::{ExactTime, frames_covering, rate_parts},
};
use std::{collections::BTreeMap, path::Path, sync::Arc};

pub(super) fn standalone(
    path: &Path,
    bytes: &[u8],
    candidate: Option<(&str, &[u8])>,
    drafts: Option<&Drafts>,
    sampling_rate: Option<FrameRate>,
    observe: &mut dyn FnMut(&Path, InputOwner),
) -> Result<AuthoringDocument> {
    standalone_in(path, bytes, candidate, drafts, sampling_rate, observe, None)
}

pub(super) fn standalone_in(
    path: &Path,
    bytes: &[u8],
    candidate: Option<(&str, &[u8])>,
    drafts: Option<&Drafts>,
    sampling_rate: Option<FrameRate>,
    observe: &mut dyn FnMut(&Path, InputOwner),
    font_root: Option<&Path>,
) -> Result<AuthoringDocument> {
    let file = path.file_name().context("scene needs a file name")?;
    let key = file.to_string_lossy().into_owned();
    let bytes = match candidate {
        Some((id, bytes)) => {
            ensure!(id == key, "unknown detail {id:?} in {}", path.display());
            bytes
        }
        None => bytes,
    };
    let document = super::rows::read_ncf_source(path, drafts, Some(bytes))?;
    let dimensions = document
        .viewport()?
        .context("a standalone .nothing scene needs width and height for the native output")?;
    let rate = match sampling_rate {
        Some(FrameRate(numerator, denominator)) => {
            ensure!(
                numerator > 0 && denominator > 0,
                "output frame rate must be positive"
            );
            ExactTime::new(numerator.into(), denominator.into())
        }
        None => document
            .frame_rate()?
            .unwrap_or_else(|| ExactTime::from_integer(24.into())),
    };
    let (numerator, denominator) = rate_parts(&rate)?;
    let fps = FrameRate(numerator, denominator);
    let duration = if let Some(end) = document.duration()? {
        frames_covering(&end, &rate)?.max(1)
    } else if let Some(key) = document.animation_end()? {
        frames_covering(&key, &rate)?
            .checked_add(1)
            .context("NCF preview exceeds the native frame range")?
    } else {
        1
    };
    ensure!(
        dimensions
            .iter()
            .all(|&size| size <= f64::from(crate::MAX_SURFACE_DIMENSION)),
        "{} exceeds the native output dimension limit",
        path.display()
    );
    let root = font_root
        .or(path.parent())
        .context("scene needs a parent directory")?;
    let mut prepared_scenes = BTreeMap::new();
    let (graphics, cameras, camera, audio, fonts) = if let Some((graphic, camera)) =
        spatial::studio(&document, dimensions, &rate)?
    {
        let selected = camera.id().to_owned();
        (
            vec![graphic],
            vec![camera],
            Some(selected),
            vec![],
            crate::font_report::AuthoredFontReport::collect(root, []),
        )
    } else {
        let mut dependency = |path: &Path| observe(path, InputOwner::Shot(0));
        let fonts = FontBindings::load(root, &mut dependency)?;
        let mut references = BTreeMap::new();
        let scene = Arc::new(Scene::prepare(
            Arc::clone(&document),
            Arc::new(fonts),
            &mut |source| {
                let source = normalize(source);
                let document = super::rows::read_ncf_source(&source, drafts, None)?;
                references.insert(source, Arc::clone(&document));
                Ok(document)
            },
            &mut dependency,
        )?);
        let audio = ncf_audio::clips(
            &document,
            ncf_audio::Window {
                fps,
                project_frames: duration,
                frames: [0, duration],
                inpoint: 0,
                enabled: true,
            },
            &mut |source| {
                references
                    .get(&normalize(source))
                    .cloned()
                    .with_context(|| format!("NCF reference {} was not prepared", source.display()))
            },
        )?;
        prepared_scenes.insert(path.to_owned(), Arc::clone(&scene));
        (
            vec![scene.standalone_graphic(fps)],
            vec![],
            None,
            audio,
            crate::font_report::AuthoredFontReport::collect(root, [&scene]),
        )
    };
    let mut placement = Placement::new("", 0, "scene", "V1", [0, duration], Some(key.clone()))?;
    placement.owner = Some(InputOwner::Shot(0));
    let detail = DetailFile {
        path: file.into(),
        document,
    };
    let project = Project {
        size: dimensions.map(|size| size.ceil() as u32),
        fps,
        shots: vec![Shot {
            cameras,
            camera,
            camera_cuts: vec![],
            name: None,
            source: None,
            source_in: 0,
            duration,
            inpoint: 0,
            background: Some(Background {
                color: [0; 3],
                grain: 0,
                seed: 0,
            }),
            graphics,
        }],
        overlays: vec![],
        title: Default::default(),
        audio,
        graphics: vec![],
        exposure: None,
    };
    Ok(AuthoringDocument {
        project,
        fonts,
        layout: Layout {
            name: key.clone(),
            placements: vec![placement],
            off: Default::default(),
            markers: vec![],
        },
        details: [(key, detail)].into(),
        media: Default::default(),
        compositions: Default::default(),
        prepared_scenes,
        indexes: Default::default(),
        picture_root: root.to_owned(),
    })
}

pub(super) fn captured_picture(scene: &Arc<Scene>) -> Result<Project> {
    let document = scene.document();
    let dimensions = document
        .viewport()?
        .context("a standalone .nothing scene needs width and height for the native output")?;
    ensure!(
        dimensions
            .iter()
            .all(|&size| size <= f64::from(crate::MAX_SURFACE_DIMENSION)),
        "{} exceeds the native output dimension limit",
        document.path().display()
    );
    let rate = document
        .frame_rate()?
        .unwrap_or_else(|| ExactTime::from_integer(24.into()));
    let (numerator, denominator) = rate_parts(&rate)?;
    let fps = FrameRate(numerator, denominator);
    let duration = if let Some(end) = document.duration()? {
        frames_covering(&end, &rate)?.max(1)
    } else if let Some(key) = document.animation_end()? {
        frames_covering(&key, &rate)?
            .checked_add(1)
            .context("NCF preview exceeds the native frame range")?
    } else {
        1
    };
    Ok(Project {
        size: dimensions.map(|size| size.ceil() as u32),
        fps,
        shots: vec![Shot {
            name: None,
            source: None,
            source_in: 0,
            duration,
            inpoint: 0,
            background: Some(Background {
                color: [0; 3],
                grain: 0,
                seed: 0,
            }),
            graphics: vec![scene.standalone_graphic(fps)],
            cameras: vec![],
            camera: None,
            camera_cuts: vec![],
        }],
        title: Default::default(),
        overlays: vec![],
        audio: vec![],
        graphics: vec![],
        exposure: None,
    })
}

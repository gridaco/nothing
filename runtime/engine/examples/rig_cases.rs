//! Native reader for tools/check-rigs.py. Each JSON line covers one edited
//! source and host binding. Only probe data crosses the process boundary.
use anyhow::{Context, Error, Result, ensure};
use nothing_engine::{Engine, Project, render_policy::RenderPolicy};
use nothing_format::ncf::{self, NcfDocument, motion, rig};
use roxmltree::Document;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, BufRead, Write},
    path::PathBuf,
};

#[derive(Deserialize)]
struct Request {
    path: PathBuf,
    sets: Vec<String>,
    probes: Vec<Probe>,
}

#[derive(Deserialize)]
struct Probe {
    frame: u32,
    shapes: Vec<String>,
    pixels: Vec<[usize; 2]>,
    render: bool,
}

// Shape addresses count drawable siblings in source order. The caller composes
// these sampled transforms in double precision and checks the original point
// order, including curve handles. Sampling contour data avoids flattened paths.
fn shape(
    doc: &NcfDocument,
    xml: &Document<'_>,
    sample: &motion::Sample,
    address: &str,
    sets: &[String],
    transforms: &mut Vec<[f64; 6]>,
) -> Result<Value> {
    let mut node = xml.root_element();
    let mut sample = sample.clone();
    let viewport = doc.viewport()?.context("expected a fixed canvas")?;
    let camera = ncf::Sample {
        time: sample.time.as_ref(),
        rate: sample.rate.as_ref(),
        tracks: None,
    };
    if let Some(view) = camera.camera(node, viewport)? {
        let [cx, cy] = view.center;
        let (sin, cos) = (-view.roll).to_radians().sin_cos();
        let (a, b) = (cos * view.zoom, sin * view.zoom);
        transforms.push([
            a,
            b,
            -b,
            a,
            viewport[0] / 2.0 - a * cx + b * cy,
            viewport[1] / 2.0 - b * cx - a * cy,
        ]);
    }
    let mut parts = address.split('/');
    while let Some(part) = parts.next() {
        node = node
            .children()
            .filter(|n| motion::drawable(*n))
            .nth(part.parse()?)
            .with_context(|| format!("no drawable at {address}"))?;
        transforms.push(sample.transform(node).map_err(Error::msg)?.as_coeffs());
        if node.has_tag_name("sequence") {
            let cut = ncf::placement(node, sample.rate.as_ref().context("missing rate")?)?;
            let time = cut
                .source_at(sample.time.as_ref().context("missing time")?)
                .with_context(|| format!("inactive sequence at {address}"))?;
            if let Some(href) = node.attribute("href") {
                ensure!(
                    parts.next() == Some("source"),
                    "expected source at {address}"
                );
                let child = NcfDocument::open(&doc.resolve_reference(href)?)?;
                rig::validate(&child)?;
                let source = child.xml();
                let inputs = motion::Sample::placement_inputs(
                    &source,
                    motion::Sample::saved_inputs(node),
                    sets,
                )
                .map_err(Error::msg)?;
                let local = motion::Sample::prepare(&source, &inputs, false, |_| Ok(()), Err)
                    .map_err(Error::msg)?
                    .at(Some(time));
                return shape(
                    &child,
                    &source,
                    &local,
                    &parts.collect::<Vec<_>>().join("/"),
                    sets,
                    transforms,
                );
            }
            sample = sample.at(Some(time));
        }
    }
    ensure!(node.has_tag_name("shape"), "expected a shape at {address}");
    if let Some(path) = node.children().find(|n| n.has_tag_name("path")) {
        Ok(json!({"maps": transforms, "path": sample.path_data(path).map_err(Error::msg)?}))
    } else {
        let geometry = node
            .children()
            .find(|n| n.has_tag_name("polyline") || n.has_tag_name("polygon"))
            .with_context(|| format!("expected a contour at {address}"))?;
        Ok(json!({"maps": transforms, "points": sample.points(geometry).map_err(Error::msg)?}))
    }
}

fn run(request: Request) -> Result<Value> {
    let doc = NcfDocument::open(&request.path)?;
    if let Err(error) = rig::validate(&doc) {
        return Ok(json!({"refusal": format!("{error:#}")}));
    }
    // With no probes the caller expects a document refusal. A referenced
    // texture can be invalid even when its href passed syntax validation.
    if request.probes.is_empty()
        && let Err(error) = Project::load(&request.path)
    {
        return Ok(json!({"refusal": format!("{error:#}")}));
    }
    let xml = doc.xml();
    let base = motion::Sample::new(&xml, None, &request.sets).map_err(Error::msg)?;
    let mut engine = None;
    if let Some(last) = request
        .probes
        .iter()
        .filter(|p| p.render)
        .map(|p| p.frame)
        .max()
    {
        let mut project = Project::load(&request.path)?;
        // Tests can seek past the last authored key to check a hold, reset or
        // continuing spring. Only extend the standalone viewer's playback span.
        let [shot] = project.shots.as_mut_slice() else {
            anyhow::bail!("expected a standalone scene")
        };
        shot.duration = shot
            .duration
            .max(last.checked_add(1).context("frame overflow")?);
        if !request.sets.is_empty() {
            project.set_rig_inputs(&request.sets)?;
        }
        engine = Some(Engine::new_with_policy(project, RenderPolicy::Strict)?);
    }
    let mut results = Vec::new();
    for probe in request.probes {
        let mut shapes = BTreeMap::new();
        if !probe.shapes.is_empty() {
            let time = base
                .rate
                .as_ref()
                .map(|rate| ncf::ExactTime::from_integer(probe.frame.into()) / rate);
            let sample = base.at(time);
            for address in &probe.shapes {
                shapes.insert(
                    address,
                    shape(&doc, &xml, &sample, address, &request.sets, &mut Vec::new())?,
                );
            }
        }
        let mut pixels = Vec::new();
        if let Some(engine) = engine.as_mut().filter(|_| probe.render) {
            let frame = match engine.render(probe.frame) {
                Ok(frame) => frame,
                Err(error) => {
                    results.push(json!({"refusal":format!("{error:#}")}));
                    continue;
                }
            };
            ensure!(
                frame.trace.request.timeline_frame == probe.frame,
                "wrong frame returned"
            );
            let (size, rgba) = (frame.size, frame.rgba);
            let [w, h] = size.map(|n| n as usize);
            for [x, y] in probe.pixels {
                ensure!(
                    x > 0 && x < w && y > 0 && y < h,
                    "pixel probe outside the raster"
                );
                let mut block = Vec::with_capacity(4);
                for py in [y - 1, y] {
                    for px in [x - 1, x] {
                        let start = (py * w + px) * 4;
                        block.push(&rgba[start..start + 4]);
                    }
                }
                pixels.push(json!(block));
            }
        }
        results.push(json!({"shapes": shapes, "pixels": pixels}));
    }
    Ok(json!({"results":results}))
}

fn main() -> Result<()> {
    // Keep the helper alive across edits but reopen the project each time.
    for line in io::stdin().lock().lines() {
        let request = serde_json::from_str(&line?)?;
        let response = run(request).unwrap_or_else(|e| json!({"error": format!("{e:#}")}));
        println!("{response}");
        io::stdout().flush()?;
    }
    Ok(())
}

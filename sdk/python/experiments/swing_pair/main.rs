//! Compare one simulated joint across two placements of the same drawing.
//! Nothing here defines an SDK transport or a general placement resolver.
use anyhow::{Context, Result, ensure};
use nothing_format::{
    index,
    ncf::{
        NcfDocument, Sample as Authored, frame_time,
        motion::{Sample, diagnostic},
        rate_parts,
    },
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

const SOURCE: &str = "swing.nothing";
const TRACKS: [&str; 2] = ["V1", "V2"];

#[cfg(test)]
mod tests;

struct Capture {
    revision: String,
    heads: [u32; 2],
    source: NcfDocument,
    // Empty for a cold replay, one for the shared run, two for isolated runs.
    prepared: Vec<Sample>,
}

impl Capture {
    fn open(path: &Path, mode: &str) -> Result<Self> {
        let index = fs::read_to_string(path.join(index::INDEX))?;
        let (_, settings, lines) = index::read_header(&index)?;
        let (rows, _) = index::placements(lines)?;
        ensure!(
            settings.fps == (24, 1) && settings.size == [200, 100] && rows.len() == 2,
            "expected the 24 fps swing pair"
        );
        let mut heads = [0; 2];
        for (i, placement) in rows.iter().enumerate() {
            let row = &placement.row;
            ensure!(
                row.name == SOURCE
                    && row.track == TRACKS[i]
                    && (row.start, row.end) == (0, 25)
                    && row.inpoint <= 24,
                "expected V1 then V2, each [0, 25) within the 49-frame source"
            );
            heads[i] = row.inpoint;
        }
        let source = NcfDocument::open(&path.join(SOURCE))?;
        source.validate()?;
        let rate = source.frame_rate()?.context("missing source rate")?;
        ensure!(rate_parts(&rate)? == (24, 1), "expected a 24 fps drawing");
        let xml = source.xml();
        ensure!(
            xml.descendants()
                .any(|n| n.has_tag_name("spring") && n.attribute("bones") == Some("bob")),
            "expected a spring on bob"
        );
        let count = match mode {
            "fresh" => 0,
            "shared" | "full" => 1,
            "split" => 2,
            _ => anyhow::bail!("expected shared, split, fresh or full"),
        };
        let prepared = (0..count)
            .map(|_| Sample::new(&xml, None, &[]).map_err(anyhow::Error::msg))
            .collect::<Result<Vec<_>>>()?;
        // Content identity in this two-file trial. There are no external inputs.
        let digest = Sha256::new()
            .chain_update(index)
            .chain_update([0])
            .chain_update(source.source())
            .finalize();
        Ok(Self {
            revision: format!("{digest:x}"),
            heads,
            source,
            prepared,
        })
    }

    fn read(&self, frames: &[u32], full: bool) -> Result<Value> {
        ensure!(!frames.is_empty(), "expected frames");
        let limit = if full { 49 } else { 25 };
        for frame in frames {
            ensure!(*frame < limit, "frame {frame} outside [0, {limit})");
        }
        let xml = self.source.xml();
        let rate = self.source.frame_rate()?;
        let bob = xml
            .descendants()
            .find(|n| n.has_tag_name("group") && n.attribute("id") == Some("bob"))
            .context("missing bob group")?;
        let mut readings = Vec::new();
        for &frame in frames {
            for (i, head) in self.heads.iter().enumerate() {
                // Equal clocks, no nesting, both starting at zero. Full bypasses both trims.
                let local = if full { frame } else { frame + head };
                let time = frame_time(local, 24, 1);
                let authored = Authored {
                    time: Some(&time),
                    rate: rate.as_ref(),
                    tracks: None,
                }
                .scalar(bob, "rotate", Some(0.0))?;
                let fresh;
                let motion = match self.prepared.as_slice() {
                    [] => {
                        fresh = Sample::new(&xml, None, &[]).map_err(anyhow::Error::msg)?;
                        &fresh
                    }
                    [shared] => shared,
                    split => &split[i],
                };
                let occurrence = (!full).then(|| format!("{}:{SOURCE}@0", TRACKS[i]));
                let degrees = motion
                    .at(Some(time.clone()))
                    .scalar(bob, "rotate", Some(0.0))
                    .map_err(|message| {
                        anyhow::Error::msg(diagnostic(bob, &message, &format!("frame {local}")))
                    })
                    .with_context(|| {
                        format!(
                            "{} at frame {frame}, source {local}, bob after spring",
                            occurrence.as_deref().unwrap_or(SOURCE)
                        )
                    })?;
                ensure!(degrees.is_finite(), "non-finite rotation");
                readings.push(json!({
                    "occurrence": occurrence,
                    "project_frame": (!full).then_some(frame),
                    "source_frame": local, "source_seconds": time.to_string(),
                    "authored": authored, "after_spring": degrees,
                }));
                if full {
                    break;
                }
            }
        }
        Ok(json!({
            "revision": self.revision, "source": SOURCE,
            "owner": "bob", "quantity": "local rotate", "unit": "clockwise degrees",
            "history_supplied_from_frame": 0, "readings": readings,
        }))
    }
}

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let path = args.next().context("expected a pair project")?;
    let mode = args.next().context("expected a mode")?;
    let frames = if mode == "full" {
        ensure!(args.next().is_none(), "full takes no frames");
        (0..49).collect()
    } else {
        args.map(|arg| arg.parse())
            .collect::<Result<Vec<u32>, _>>()?
    };
    let capture = Capture::open(Path::new(&path), &mode)?;
    println!("{}", capture.read(&frames, mode == "full")?);
    Ok(())
}

//! Render one visual sample of the NCF review profile to a standalone SVG.
mod graphics;
mod render;
mod sample;
mod schema;
mod text;

use clap::Parser;
use render::{Address, Context, location, tag};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn is_scene_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("nothing"))
}
use text::Fonts;

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Source scene (.nothing).
    input: PathBuf,
    /// Write a standalone SVG here (default: stdout).
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Integer frame on the root scene's authored timeline.
    #[arg(long, conflicts_with = "time", allow_negative_numbers = true)]
    frame: Option<String>,
    /// Exact sample time in seconds, e.g. 0.5s or 1/3s. Omit both clocks for Base.
    #[arg(long, allow_hyphen_values = true)]
    time: Option<String>,
    /// Caller viewport for a scene without dimensions, e.g. 320x200.
    #[arg(long, value_parser = parse_viewport)]
    viewport: Option<(f64, f64)>,
    /// Bind an exact static face: 'Family@400=path.ttf'. Repeat per face.
    #[arg(long = "font", value_name = "FAMILY@WEIGHT=FILE")]
    fonts: Vec<String>,
    /// Report attachment errors on stderr and use their specified fallback.
    #[arg(long)]
    best_effort: bool,
    /// Annotate SVG drawables with their source address and sampled attachment point.
    #[arg(long)]
    inspect_attachments: bool,
}

fn positive(s: &str) -> Result<f64, String> {
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
        .ok_or_else(|| format!("expected a positive finite dimension, got {s:?}"))
}

fn parse_viewport(s: &str) -> Result<(f64, f64), String> {
    let (w, h) = s.split_once('x').ok_or("expected WIDTHxHEIGHT")?;
    Ok((positive(w)?, positive(h)?))
}

fn font_environment(args: &[String], destination: Option<&Path>) -> Result<Fonts, String> {
    use std::collections::BTreeMap;
    let mut bindings = BTreeMap::new();
    for arg in args {
        let (face, path) = arg
            .split_once('=')
            .ok_or("expected --font 'Family@400=path.ttf'")?;
        let (family, weight) = face
            .rsplit_once('@')
            .ok_or("expected @WEIGHT in font binding")?;
        let weight = weight
            .parse::<u16>()
            .ok()
            .filter(|n| (1..=1000).contains(n))
            .ok_or("expected font weight from 1 to 1000")?;
        if family.is_empty() || bindings.insert((family.to_owned(), weight), path).is_some() {
            return Err(format!("empty or duplicate font binding: {face}"));
        }
    }
    let mut fonts = Fonts::default();
    for (weight, bytes) in [
        (
            400,
            &include_bytes!("../../../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf")[..],
        ),
        (
            700,
            &include_bytes!("../../../../fixtures/fonts/PT_Serif/PTSerif-Bold.ttf")[..],
        ),
    ] {
        if !bindings.contains_key(&("PT Serif".to_owned(), weight)) {
            fonts.insert("PT Serif".to_owned(), weight, bytes.to_vec())?;
        }
    }
    for ((family, weight), path) in bindings {
        if destination.is_some_and(|d| Path::new(path).canonicalize().is_ok_and(|p| p == d)) {
            return Err(format!("output would overwrite font {path}"));
        }
        fonts.insert(
            family,
            weight,
            fs::read(path).map_err(|e| format!("{path}: {e}"))?,
        )?;
    }
    Ok(fonts)
}

fn run(args: Args) -> Result<(), String> {
    let destination = args.output.as_ref().and_then(|p| p.canonicalize().ok());
    if destination.is_some() && args.output.as_deref().is_some_and(is_scene_path) {
        return Err("refusing to replace an existing .nothing source with SVG".into());
    }
    let fonts = font_environment(&args.fonts, destination.as_deref())?;
    let address = if let Some(f) = &args.frame {
        Address::Frame(f)
    } else if let Some(t) = &args.time {
        Address::Time(sample::seconds(t)?)
    } else {
        Address::Base
    };
    let options = render::Options {
        best_effort: args.best_effort,
        inspect_attachments: args.inspect_attachments,
    };
    let mut svg = render::preview(
        &args.input,
        address,
        args.viewport,
        &fonts,
        destination,
        options,
    )?;
    svg.push('\n');
    if let Some(path) = args.output {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut output =
            tempfile::NamedTempFile::new_in(dir).map_err(|e| format!("{}: {e}", path.display()))?;
        output
            .write_all(svg.as_bytes())
            .map_err(|e| e.to_string())?;
        output
            .persist(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    } else {
        io::stdout()
            .lock()
            .write_all(svg.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run(Args::parse()) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

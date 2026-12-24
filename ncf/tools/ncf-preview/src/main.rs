//! Render one visual sample of the NCF review profile to a standalone SVG.
mod fonts;
mod graphics;
mod inputs;
#[path = "../../../shared/progressive.rs"]
mod progressive;
mod render;
#[path = "../../../shared/scatter.rs"]
mod scatter;
mod schema;
#[path = "../../../shared/shader.rs"]
mod shader;
mod text;
#[path = "../../../shared/xml.rs"]
mod xml;

use clap::Parser;
use ncf_motion as sample;
use render::{Address, Context, tag};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn is_scene_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("nothing"))
}
use fonts::Fonts;

#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Source scene (.nothing).
    input: PathBuf,
    /// Write the sample here. Omit this option or pass - for stdout.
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
    /// Use only explicitly bound faces, in the order supplied.
    #[arg(long)]
    fonts_only: bool,
    /// Report attachment errors on stderr and use their specified fallback.
    #[arg(long)]
    best_effort: bool,
    /// Annotate SVG drawables with their source address and sampled attachment point.
    #[arg(long)]
    inspect_attachments: bool,
    /// Write a PNG raster of the sample, one pixel per scene unit, instead of SVG.
    #[arg(long)]
    png: bool,
    /// Set a parameter as a host does: `ID=VALUE`, held at every instant, or
    /// `ID=VALUE@TIME,VALUE@TIME,…` with TIME as 12f or 0.5s, linear between and held outside.
    /// The morph must declare min and max. Repeat per parameter.
    #[arg(long = "set", value_name = "ID=VALUE", allow_hyphen_values = true)]
    sets: Vec<String>,
    /// Render the integer frames FIRST..LAST (inclusive) in one run, so springs step once for
    /// the whole sequence. The output path must contain {frame}, replaced by the frame number,
    /// or {frame:0N}, zero-padded to N digits. `-o -` streams the frames to stdout instead,
    /// one after another, for a pipe into an encoder.
    #[arg(long, value_name = "FIRST..LAST", conflicts_with_all = ["frame", "time"])]
    frames: Option<String>,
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

fn font_binding(arg: &str) -> Result<(&str, &str), String> {
    arg.split_once('=')
        .ok_or_else(|| "expected --font 'Family@400=path.ttf'".to_owned())
}

fn font_environment(args: &[String], fonts_only: bool) -> Result<Fonts, String> {
    let mut fonts = Fonts::default();
    for arg in args {
        let (face, path) = font_binding(arg)?;
        let (family, weight) = face
            .rsplit_once('@')
            .ok_or("expected @WEIGHT in font binding")?;
        let weight = weight
            .parse::<u16>()
            .map_err(|_| "expected font weight from 1 to 1000")?;
        fonts.insert(
            family.to_owned(),
            weight,
            fs::read(path).map_err(|e| format!("{path}: {e}"))?,
        )?;
    }
    if !fonts_only {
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
            if !fonts.has_binding("PT Serif", weight) {
                fonts.insert("PT Serif".to_owned(), weight, bytes.to_vec())?;
            }
        }
        fonts.use_installed();
    }
    Ok(fonts)
}

fn frame_range(s: &str) -> Result<(i64, i64), String> {
    let (a, b) = s.split_once("..").ok_or("expected --frames FIRST..LAST")?;
    let a = a
        .parse::<i64>()
        .map_err(|_| format!("bad first frame {a:?}"))?;
    let b = b
        .parse::<i64>()
        .map_err(|_| format!("bad last frame {b:?}"))?;
    if b < a {
        return Err("--frames needs FIRST <= LAST".into());
    }
    Ok((a, b))
}

/// Split an output pattern at its `{frame}` or `{frame:0N}` placeholder.
fn frame_pattern(pattern: &str) -> Result<(String, String, usize), String> {
    let start = pattern
        .find("{frame")
        .ok_or("--frames needs --output with {frame} in it")?;
    let end = start
        + pattern[start..]
            .find('}')
            .ok_or("unclosed {frame placeholder")?;
    let width = match &pattern[start + 6..end] {
        "" => 0,
        spec => spec
            .strip_prefix(":0")
            .and_then(|n| n.parse::<u16>().ok().map(usize::from))
            .ok_or_else(|| {
                format!(
                    "expected {{frame}} or {{frame:0N}}, got {}",
                    &pattern[start..=end]
                )
            })?,
    };
    Ok((
        pattern[..start].to_owned(),
        pattern[end + 1..].to_owned(),
        width,
    ))
}

/// Write the frames one after another to stdout, for a pipe into an encoder
/// (`ffmpeg -f image2pipe -c:v png -i -` reads the PNG stream).
fn stream_frames(args: &Args, first: i64, last: i64, fonts: &Fonts) -> Result<(), String> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for frame in first..=last {
        let text = frame.to_string();
        let options = render::Options {
            png: args.png,
            best_effort: args.best_effort,
            inspect_attachments: args.inspect_attachments,
            sets: args.sets.clone(),
        };
        let svg = render::preview(
            &args.input,
            Address::Frame(&text),
            args.viewport,
            fonts,
            None,
            options,
        )?;
        let bytes = if args.png {
            render::raster(&svg)?
        } else {
            format!("{svg}\n").into_bytes()
        };
        out.write_all(&bytes).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn run_frames(args: Args, range: &str) -> Result<(), String> {
    let (first, last) = frame_range(range)?;
    let pattern = args
        .output
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .ok_or("--frames needs --output with {frame} in it, or - for stdout")?;
    let fonts = font_environment(&args.fonts, args.fonts_only)?;
    if pattern == "-" {
        return stream_frames(&args, first, last, &fonts);
    }
    let (head, tail, width) = frame_pattern(&pattern)?;
    let output_path = |frame: i64| PathBuf::from(format!("{head}{frame:0width$}{tail}"));
    let inputs = inputs::Inputs::collect(&args.input, &args.fonts)?;
    for frame in first..=last {
        let path = output_path(frame);
        if is_scene_path(&path) {
            return Err("refusing to write SVG to a .nothing path".into());
        }
        inputs.check(&path)?;
    }
    for frame in first..=last {
        let path = output_path(frame);
        let destination = path.canonicalize().ok();
        let text = frame.to_string();
        let options = render::Options {
            png: args.png,
            best_effort: args.best_effort,
            inspect_attachments: args.inspect_attachments,
            sets: args.sets.clone(),
        };
        let svg = render::preview(
            &args.input,
            Address::Frame(&text),
            args.viewport,
            &fonts,
            destination,
            options,
        )?;
        let bytes = if args.png {
            render::raster(&svg)?
        } else {
            format!("{svg}\n").into_bytes()
        };
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut output =
            tempfile::NamedTempFile::new_in(dir).map_err(|e| format!("{}: {e}", path.display()))?;
        output.write_all(&bytes).map_err(|e| e.to_string())?;
        output
            .persist(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

fn run(args: Args) -> Result<(), String> {
    if let Some(range) = args.frames.clone() {
        return run_frames(args, &range);
    }
    let output_path = args.output.as_deref().filter(|p| p.as_os_str() != "-");
    let destination = output_path.and_then(|p| p.canonicalize().ok());
    if destination.is_some() && output_path.is_some_and(is_scene_path) {
        return Err("refusing to replace an existing .nothing source with SVG".into());
    }
    let fonts = font_environment(&args.fonts, args.fonts_only)?;
    let address = if let Some(f) = &args.frame {
        Address::Frame(f)
    } else if let Some(t) = &args.time {
        Address::Time(sample::seconds(t)?)
    } else {
        Address::Base
    };
    let options = render::Options {
        png: args.png,
        best_effort: args.best_effort,
        inspect_attachments: args.inspect_attachments,
        sets: args.sets.clone(),
    };
    let svg = render::preview(
        &args.input,
        address,
        args.viewport,
        &fonts,
        destination,
        options,
    )?;
    let bytes = if args.png {
        render::raster(&svg)?
    } else {
        format!("{svg}\n").into_bytes()
    };
    if let Some(path) = output_path {
        // Active references get the renderer's source-located diagnostics.
        // Check inactive references and font aliases before committing bytes.
        inputs::Inputs::collect(&args.input, &args.fonts)?.check(path)?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut output =
            tempfile::NamedTempFile::new_in(dir).map_err(|e| format!("{}: {e}", path.display()))?;
        output.write_all(&bytes).map_err(|e| e.to_string())?;
        output
            .persist(path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
    } else {
        io::stdout()
            .lock()
            .write_all(&bytes)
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

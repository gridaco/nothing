use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use nothing_engine::{
    AuthoringDocument, Engine, FontReport, Frame, FrameRate, Project, init_project,
    render_policy::{
        RenderDiagnostic, RenderFailure, RenderPolicy, RenderSourceLocation, diagnostics,
    },
    render_runtime::{
        RenderBackend, RenderInstance, RenderOutcome, RenderSize, RenderSource, SampleTime,
    },
};
#[cfg(feature = "host-audio")]
use std::io::BufRead;
use std::{
    fs,
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Parser)]
#[command(
    about = "Nothing native scene and film engine",
    after_help = concat!("Run '", env!("CARGO_BIN_NAME"), " <command> --help' for command options.

Online documentation:
  Film authoring guide and examples  https://nothing.graphics/docs/film
  .nothing scene format (NCF)        https://nothing.graphics/docs/format
  .timeline composition format      https://nothing.graphics/docs/timeline")
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a project from the bundled editable starter.
    Init { directory: PathBuf },
    /// Edit timeline files.
    Timeline {
        #[command(subcommand)]
        command: TimelineCommand,
    },
    /// Print the accepted hierarchy, shared definitions and their authored keyframes.
    Inspect {
        project: PathBuf,
        /// Limit output to one occurrence path from the full inspection document.
        #[arg(long)]
        placement: Option<String>,
        /// Preflight this edit and include observed input files as absolute paths.
        #[arg(long, conflicts_with = "placement")]
        check_inputs: bool,
    },
    /// Report missing font families used by the authored project.
    Fonts { project: PathBuf },
    /// Measure one plain Latin line from UTF-8 stdin, without a newline (experimental).
    MeasureText {
        /// Use the font bindings beside this project folder's index or .nothing entry.
        #[arg(long)]
        entry: Option<PathBuf>,
        /// Family name in the selected font collection. No substitution or fallback.
        #[arg(long)]
        font_family: String,
        /// Positive em size in scene units.
        #[arg(long)]
        font_size: f64,
        #[arg(long, default_value_t = 400)]
        font_weight: u16,
    },
    /// Check an authored document and its referenced assets.
    Check {
        project: PathBuf,
        /// Check a pending scene supplied on stdin at this project-relative scene ID.
        #[arg(long)]
        detail: Option<String>,
    },
    /// Return the exact authored source of a placed NCF scene.
    ReadDetail {
        project: PathBuf,
        #[arg(long)]
        detail: String,
        #[arg(long)]
        stdin: bool,
    },
    /// Patch one attribute in NCF source supplied on stdin and return the candidate.
    PatchDetail {
        project: PathBuf,
        #[arg(long)]
        detail: String,
        /// Zero-based element-child indexes. Omit for the scene element.
        #[arg(long, value_delimiter = ',')]
        element: Vec<usize>,
        #[arg(long)]
        attribute: String,
        #[arg(long, allow_hyphen_values = true)]
        value: String,
    },
    /// Inspect a media source or composed shot thumbnail at a project frame.
    Thumbnail {
        /// Fail if the output needs a substitute for a missing font, or shows a missing glyph.
        #[arg(long)]
        strict: bool,
        /// Run the shaders that the project links. A shader is a program, so
        /// say this only for a project that you trust.
        #[arg(long)]
        allow_shaders: bool,
        project: PathBuf,
        #[arg(long)]
        frame: u32,
        #[arg(long, default_value_t = 160)]
        width: u32,
        #[arg(long)]
        out: PathBuf,
    },
    /// Export the pinned edit to a new H.264/AAC MP4.
    Export {
        /// Fail if the output needs a substitute for a missing font, or shows a missing glyph.
        #[arg(long)]
        strict: bool,
        /// Run the shaders that the project links. A shader is a program, so
        /// say this only for a project that you trust.
        #[arg(long)]
        allow_shaders: bool,
        project: PathBuf,
        #[arg(long)]
        out: PathBuf,
        /// Sample a standalone .nothing scene at this output rate (e.g. 60 or 30000/1001).
        #[arg(long, value_parser = parse_rate)]
        fps: Option<FrameRate>,
    },
    /// Open an editor session with newline-delimited JSON requests and replies.
    #[cfg(feature = "host-audio")]
    Editor {
        project: PathBuf,
        /// Keep edits in a draft until a `save` request. Without this the
        /// session writes each edit as it is made.
        #[arg(long)]
        manual_save: bool,
        /// Run the shaders that the project links. A shader is a program, so
        /// say this only for a project that you trust.
        #[arg(long)]
        allow_shaders: bool,
    },
    /// Render exactly the requested frames, in order, through one engine instance.
    Render {
        /// Fail if the output needs a substitute for a missing font, or shows a missing glyph.
        #[arg(long)]
        strict: bool,
        /// Run the shaders that the project links. A shader is a program, so
        /// say this only for a project that you trust.
        #[arg(long)]
        allow_shaders: bool,
        project: PathBuf,
        /// Sample a standalone .nothing scene at this output rate (e.g. 60 or 30000/1001).
        #[arg(long, value_parser = parse_rate)]
        fps: Option<FrameRate>,
        #[arg(long, value_delimiter = ',', required = true)]
        frames: Vec<u32>,
        /// Trace pending spatial scenes through Cycles before writing the frame.
        #[arg(long = "final")]
        trace_final: bool,
        /// A new directory for the PNG frames and JSON receipt.
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum TimelineCommand {
    /// Set a timeline's display name without moving the file.
    Rename {
        timeline: PathBuf,
        #[arg(allow_hyphen_values = true)]
        name: String,
    },
}

fn parse_rate(text: &str) -> Result<FrameRate> {
    let (numerator, denominator) = text.split_once('/').unwrap_or((text, "1"));
    Ok(FrameRate(numerator.parse()?, denominator.parse()?))
}

/// Open a project to paint it. `allow_shaders` is whether its shaders may run.
fn load_project(path: &Path, fps: Option<FrameRate>, allow_shaders: bool) -> Result<Project> {
    let document = match fps {
        Some(fps) => AuthoringDocument::load_at_rate(path, fps),
        None => AuthoringDocument::load(path, None),
    }
    .map_err(|error| {
        let mut diagnostic =
            RenderDiagnostic::new("project_open_failed", "open", format!("{error:#}"));
        diagnostic.source = Some(RenderSourceLocation {
            file: path.to_owned(),
            line: None,
            column: None,
        });
        RenderFailure(vec![diagnostic])
    })?;
    let mut project = document.project;
    project.allow_shaders = allow_shaders;
    // Not only once it gets to a frame with one, which can take a while.
    project.check_shaders()?;
    Ok(project)
}

fn warn_missing_families(report: &FontReport) {
    let mut stderr = std::io::stderr().lock();
    for missing in &report.missing_families {
        let Some((site, remaining)) = missing.uses.split_first() else {
            continue;
        };
        let weight = site
            .weight
            .map(|weight| format!(" at weight {weight}"))
            .unwrap_or_default();
        let substitute = site
            .substitute
            .as_ref()
            .map(|family| format!(", using substitute {family:?}"))
            .unwrap_or_default();
        let additional = if remaining.is_empty() {
            String::new()
        } else {
            format!(" ({} more)", remaining.len())
        };
        let _ = writeln!(
            stderr,
            "warning: missing font family {:?} at {}:{}:{} <{}>{weight}{substitute}{additional}",
            missing.family,
            site.file.display(),
            site.line,
            site.column,
            site.element,
        );
    }
}

fn authoring(project: &Path, pending: Option<&str>) -> Result<AuthoringDocument> {
    let mut bytes = Vec::new();
    if pending.is_some() {
        std::io::stdin().lock().read_to_end(&mut bytes)?;
    }
    AuthoringDocument::load(project, pending.map(|id| (id, bytes.as_slice())))
}

fn save_png(path: &Path, size: [u32; 2], rgba: &[u8]) -> Result<()> {
    let output = BufWriter::new(fs::File::create_new(path)?);
    let mut png = png::Encoder::new(output, size[0], size[1]);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    let mut writer = png.write_header()?;
    writer.write_image_data(rgba)?;
    writer.finish()?;
    Ok(())
}

fn inspect_document(project: &Path, path: Option<&str>, check_inputs: bool) -> Result<()> {
    use serde_json::json;
    let mut out = BufWriter::new(std::io::stdout().lock());
    if check_inputs {
        #[derive(serde::Serialize)]
        struct Checked<T> {
            #[serde(flatten)]
            inspection: T,
            inputs: Vec<PathBuf>,
        }
        let (doc, inputs) = nothing_engine::project_watch::ProjectInputs::load(project)?;
        doc.validate_assets()?;
        let inspection = doc.inspection()?;
        inputs.check()?;
        let response = Checked {
            inspection,
            inputs: inputs.paths().map(Path::to_owned).collect(),
        };
        serde_json::to_writer_pretty(&mut out, &response)?;
        writeln!(out)?;
        return Ok(out.flush()?);
    }
    let model = authoring(project, None)?.inspection()?;
    if let Some(path) = path {
        let item = model
            .placement(path)
            .with_context(|| format!("unknown placement {path:?}"))?;
        let definition = item
            .definition
            .as_ref()
            .and_then(|id| model.definitions.get(id));
        let uses: Vec<_> = item
            .definition
            .iter()
            .flat_map(|id| model.uses(id))
            .map(|placement| placement.path.as_str())
            .collect();
        let response = json!({"placement": item, "definition": definition, "uses": uses});
        serde_json::to_writer_pretty(&mut out, &response)?;
    } else {
        serde_json::to_writer_pretty(&mut out, &model)?;
    }
    writeln!(out)?;
    out.flush()?;
    Ok(())
}

fn mode(strict: bool) -> RenderPolicy {
    if strict {
        RenderPolicy::Strict
    } else {
        RenderPolicy::BestEffort
    }
}

fn print_render_warnings<'a>(diagnostics: impl IntoIterator<Item = &'a RenderDiagnostic>) {
    for diagnostic in diagnostics {
        print_diagnostic("warning", diagnostic);
    }
}

fn print_diagnostic(level: &str, diagnostic: &RenderDiagnostic) {
    let mut stderr = std::io::stderr().lock();
    let _ = write!(stderr, "{level} [{}]", diagnostic.code);
    if let Some(place) = diagnostic.place() {
        let _ = write!(stderr, " {place}");
    }
    let _ = writeln!(stderr, ": {}", diagnostic.message);
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            let diagnostics = diagnostics(&error);
            if diagnostics.is_empty() {
                eprintln!("error: {error:#}");
            } else {
                if let Some(context) = error
                    .chain()
                    .next()
                    .filter(|cause| !cause.is::<RenderFailure>())
                {
                    eprintln!("error: {context}");
                }
                for diagnostic in &diagnostics {
                    print_diagnostic("error", diagnostic);
                }
                if diagnostics.iter().any(|it| it.code == "shader_refused") {
                    eprintln!("If you trust this project, add --allow-shaders.");
                }
            }
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    match Cli::parse().command {
        Command::Timeline {
            command: TimelineCommand::Rename { timeline, name },
        } => nothing_engine::rename_timeline(&timeline, &name),
        Command::Init { directory } => {
            init_project(&directory)?;
            println!("Created Nothing project at {}", directory.display());
            Ok(())
        }
        Command::Inspect {
            project,
            placement,
            check_inputs,
        } => inspect_document(&project, placement.as_deref(), check_inputs),
        Command::Fonts { project } => {
            let report = FontReport::load(&project)?;
            println!("{}", serde_json::to_string(&report)?);
            Ok(())
        }
        Command::MeasureText {
            entry,
            font_family,
            font_size,
            font_weight,
        } => {
            let copy = std::io::read_to_string(std::io::stdin().lock())?;
            let line = match entry {
                Some(path) => nothing_engine::measure_text_for_entry(
                    &path,
                    &copy,
                    &font_family,
                    font_size,
                    font_weight,
                )?,
                None => nothing_engine::measure_text(&copy, &font_family, font_size, font_weight)?,
            };
            println!("{}", serde_json::to_string(&line)?);
            Ok(())
        }
        Command::Check { project, detail } => {
            let check = || -> Result<_> {
                let doc = authoring(&project, detail.as_deref())?;
                let report = doc.font_report()?;
                warn_missing_families(report);
                doc.validate_assets()?;
                Ok(serde_json::json!({
                    "details": doc.detail_ids().collect::<Vec<_>>(),
                    "detail_files": doc.detail_files(),
                    "missingFamilies": report.missing_families,
                }))
            };
            let receipt = check().with_context(|| match detail {
                Some(id) => format!("check candidate detail {id} in {}", project.display()),
                None => format!("check {}", project.display()),
            })?;
            println!("{receipt}");
            Ok(())
        }
        Command::ReadDetail {
            project,
            detail,
            stdin,
        } => {
            let doc = authoring(&project, stdin.then_some(detail.as_str()))?;
            let scene = doc
                .ncf_source(&detail)
                .with_context(|| format!("unplaced scene {detail:?}"))?;
            println!("{}", serde_json::json!({"source":scene.source()}));
            Ok(())
        }
        Command::PatchDetail {
            project,
            detail,
            element,
            attribute,
            value,
        } => {
            let doc = authoring(&project, Some(&detail))?;
            let scene = doc
                .ncf_source(&detail)
                .with_context(|| format!("unplaced scene {detail:?}"))?;
            let patched = scene.edit_attributes(&element, &[(&attribute, &value)])?;
            let checked =
                AuthoringDocument::load(&project, Some((&detail, patched.source().as_bytes())))?;
            checked.validate_assets()?;
            println!("{}", serde_json::json!({"source":patched.source()}));
            Ok(())
        }
        Command::Thumbnail {
            strict,
            allow_shaders,
            project,
            frame,
            width,
            out,
        } => {
            let filmstrip = nothing_engine::preview::Filmstrip::open_with_policy(
                load_project(&project, None, allow_shaders)?,
                width,
                mode(strict),
            )?;
            let image = filmstrip.wait(filmstrip.request(frame))?;
            save_png(&out, image.size, &image.rgba)?;
            print_render_warnings(&image.diagnostics);
            let mut receipt = match image.source {
                Some(source) => {
                    serde_json::json!({"project_frame":frame, "source":source, "source_frame":image.source_frame, "size":image.size})
                }
                None => {
                    serde_json::json!({"project_frame":frame, "shot_frame":image.source_frame, "size":image.size})
                }
            };
            receipt["diagnostics"] = serde_json::to_value(&image.diagnostics)?;
            receipt["render"] = serde_json::to_value(&image.render)?;
            println!("{receipt}");
            Ok(())
        }
        Command::Export {
            project,
            out,
            fps,
            strict,
            allow_shaders,
        } => {
            let project = load_project(&project, fps, allow_shaders)?;
            let mut engine = Engine::new_with_policy(project, mode(strict))?;
            let report = nothing_engine::export::write_mp4(&mut engine, &out)?;
            print_render_warnings(report.diagnostics.iter().map(|entry| &entry.diagnostic));
            println!("{}", serde_json::to_string_pretty(&report)?);
            Ok(())
        }
        #[cfg(feature = "host-audio")]
        Command::Editor {
            project,
            manual_save,
            allow_shaders,
        } => run_editor(&project, manual_save, allow_shaders),
        Command::Render {
            strict,
            allow_shaders,
            project,
            fps,
            frames,
            trace_final,
            out,
        } => render_images(
            load_project(&project, fps, allow_shaders)?,
            frames,
            trace_final,
            out,
            mode(strict),
        ),
    }
}

#[cfg(feature = "host-audio")]
fn run_editor(project: &Path, manual_save: bool, allow_shaders: bool) -> Result<()> {
    use nothing_engine::editor::{EditorSession, Saving};
    use nothing_engine::host::OpenOptions;
    use serde_json::json;
    use std::{
        sync::mpsc::{RecvTimeoutError, sync_channel},
        thread,
        time::Duration,
    };

    let saving = if manual_save {
        Saving::Manual
    } else {
        Saving::Auto
    };
    let options = OpenOptions {
        allow_shaders,
        ..Default::default()
    };
    let mut session = EditorSession::open_with(project, saving, options)?;
    let (send, requests) = sync_channel(16);
    thread::Builder::new()
        .name("editor-input".into())
        .spawn(move || {
            for line in std::io::stdin().lock().lines() {
                if send.send(line).is_err() {
                    break;
                }
            }
        })?;
    let mut output = BufWriter::new(std::io::stdout().lock());
    loop {
        let line = match requests.recv_timeout(Duration::from_millis(50)) {
            Ok(line) => Some(line?),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        if let Some(event) = session.poll_changes() {
            let event = match event {
                Ok(result) => json!({"event": "stateChanged", "result": result}),
                Err(error) => json!({"event": "stateChanged", "error": error}),
            };
            writeln!(output, "{event}")?;
            output.flush()?;
        }
        if let Some(line) = line {
            let response = editor_reply(&mut session, &line);
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
}

#[cfg(feature = "host-audio")]
fn editor_reply(
    session: &mut nothing_engine::editor::EditorSession,
    line: &str,
) -> serde_json::Value {
    use serde_json::{Map, Value, json};

    let invalid_request = |id: Option<u64>, message: &str| {
        let error = json!({"code": "invalidRequest", "message": message});
        json!({"id": id, "error": error})
    };
    let mut fields: Map<String, Value> = match serde_json::from_str(line) {
        Ok(fields) => fields,
        Err(error) => return invalid_request(None, &error.to_string()),
    };
    let Some(id) = fields.remove("id").and_then(|value| value.as_u64()) else {
        return invalid_request(None, "expected a numeric request ID");
    };
    let command = match serde_json::from_value(Value::Object(fields)) {
        Ok(command) => command,
        Err(error) => return invalid_request(Some(id), &error.to_string()),
    };
    match session.dispatch(command) {
        Ok(result) => json!({"id": id, "result": result}),
        Err(error) => json!({"id": id, "error": error}),
    }
}

fn render_images(
    project: Project,
    frames: Vec<u32>,
    trace_final: bool,
    out: PathBuf,
    policy: RenderPolicy,
) -> Result<()> {
    ensure!(
        !out.exists(),
        "choose a new output directory: {}",
        out.display()
    );
    if trace_final {
        let mut engine = Engine::new_with_policy(project, policy)?;
        return write_render_images(frames, out, |number| {
            let (frame, _) = engine.render_final(number)?;
            Ok((frame, engine.adapter_name().to_owned()))
        });
    }

    let instance = RenderInstance::new_with_policy(RenderBackend::Auto, 1, policy)?;
    let session = instance.open_session()?;
    let snapshot = session.snapshot(&project, 0, RenderSource::Project)?;
    write_render_images(frames, out, |number| {
        let completion = session
            .submit(&snapshot, SampleTime::Frame(number), RenderSize::Native)?
            .wait();
        match completion.outcome {
            RenderOutcome::Picture(frame) => {
                Ok((frame, completion.adapter.context("render adapter missing")?))
            }
            RenderOutcome::Failed(error) => Err(error),
            RenderOutcome::Cancelled => anyhow::bail!("render request was cancelled"),
        }
    })
}

fn write_render_images(
    frames: Vec<u32>,
    out: PathBuf,
    mut render: impl FnMut(u32) -> Result<(Frame, String)>,
) -> Result<()> {
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let adapter = std::cell::RefCell::new(None);
    u32::try_from(frames.len()).context("too many requested frames")?;
    let ((staging, results), painter, diagnostics) = nothing_engine::export::render_delivery(
        |index| {
            let (frame, name) = render(frames[index as usize])?;
            *adapter.borrow_mut() = Some(name);
            Ok(frame)
        },
        |sample| {
            let staging = tempfile::Builder::new()
                .prefix(".nothing-render-")
                .tempdir_in(parent)
                .with_context(|| format!("prepare output beside {}", out.display()))?;
            let mut results = Vec::new();
            for (index, number) in frames.iter().enumerate() {
                let frame =
                    sample(index as u32).with_context(|| format!("render frame {number}"))?;
                let name = format!("{index:03}-f{number:04}.png");
                save_png(&staging.path().join(&name), frame.size, &frame.rgba)?;
                results.push(serde_json::json!({
                    "file": name, "trace": frame.trace, "diagnostics": frame.diagnostics,
                    "render": frame.render,
                }));
            }
            Ok((staging, results))
        },
    )?;
    let adapter = adapter.into_inner().context("no frames requested")?;
    let receipt = serde_json::json!({
        "adapter": adapter, "frames": results, "painter": painter, "diagnostics": diagnostics,
    });
    fs::write(
        staging.path().join("receipt.json"),
        serde_json::to_string_pretty(&receipt)?,
    )?;
    publish_render_directory(staging.path(), &out)
        .with_context(|| format!("publish {}", out.display()))?;
    print_render_warnings(diagnostics.iter().map(|entry| &entry.diagnostic));
    println!(
        "Rendered {} frame(s) on {} into {}",
        results.len(),
        adapter,
        out.display()
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn publish_render_directory(staging: &Path, output: &Path) -> std::io::Result<()> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let staging = CString::new(staging.as_os_str().as_bytes())?;
    let output = CString::new(output.as_os_str().as_bytes())?;
    let result = unsafe { libc::renamex_np(staging.as_ptr(), output.as_ptr(), libc::RENAME_EXCL) };
    if result == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(not(target_os = "macos"))]
fn publish_render_directory(staging: &Path, output: &Path) -> std::io::Result<()> {
    if output.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "output exists",
        ));
    }
    fs::rename(staging, output)
}

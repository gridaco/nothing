// Native editor and home previews use JSON lines on stdin and stdout.
// Inherited descriptor 3 carries tightly packed RGBA8.
mod home_preview;

use anyhow::{Context, Result, anyhow, bail, ensure};
use nothing_engine::{
    Frame, RevisionChange,
    editor::{
        EditorCommand, EditorError, EditorOpening, EditorReload, EditorReply, EditorSession,
        EditorTransition, OpeningCancellation, Saving,
    },
    export::failure_diagnostics,
    host::{OpenOptions, PendingReopen, ThumbnailTicket, Viewer},
    init_project,
    project_watch::ProjectWatch,
    render_policy::{RenderDiagnostic, RenderFailure, RenderMetadata, RenderPolicy, diagnostics},
    render_runtime::{
        RenderBackend, RenderInstance, RenderOutcome, RenderRequest, RenderSession, RenderSize,
        RenderSnapshot, RenderSource, RenderStream, SampleTime,
    },
    transport::ExportJob,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{self, BufRead, Write},
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
    time::Duration,
};

#[derive(Deserialize)]
struct Request {
    id: u64,
    #[serde(flatten)]
    command: Command,
    /// Requests queued against an earlier revision can be rejected before use.
    revision: Option<u64>,
    #[serde(rename = "pictureTarget")]
    picture_target: Option<PictureTarget>,
    #[serde(rename = "pictureTargetGeneration")]
    picture_target_generation: Option<u64>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum PictureTarget {
    Native,
    Fit { width: u32, height: u32 },
}

impl From<PictureTarget> for RenderSize {
    fn from(target: PictureTarget) -> Self {
        match target {
            PictureTarget::Native => Self::Native,
            PictureTarget::Fit { width, height } => Self::Fit([width, height]),
        }
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase")]
enum Command {
    OpeningPicture {
        frame: u32,
        generation: u64,
    },
    Inspect,
    Stats,
    PictureTarget,
    Reopen {
        frame: Option<u32>,
    },
    /// The person trusts the project, so its shaders may run from now on.
    AllowShaders,
    Seek {
        frame: u32,
        generation: u64,
        #[serde(default, rename = "previewOnly")]
        preview_only: bool,
        /// The picture may be a draft, because the client's pointer moves.
        #[serde(default)]
        draft: bool,
    },
    ClearSkim {
        generation: u64,
    },
    Audition {
        frame: AuditionTarget,
        sequence: u64,
    },
    AudioLevels,
    Editor {
        command: EditorCommand,
    },
    EditorPreview {
        frame: u32,
        gesture: u64,
        after: u64,
        #[serde(default)]
        measure: bool,
        #[serde(default)]
        draft: bool,
    },
    Hud {
        frame: u32,
        /// Where the host shows the picture. Without one the tile is in picture pixels.
        #[serde(default)]
        view: Option<nothing_engine::editor::hud::View>,
    },
    /// A picture of one thing the media list names, for its poster and for skimming it.
    Media {
        source: String,
        frame: u32,
        width: u32,
    },
    Thumbnail {
        frame: u32,
        generation: u64,
        placement: Option<String>,
    },
    Play {
        frame: u32,
        generation: u64,
        range: Option<[u32; 2]>,
        /// The pictures of this playback may be drafts.
        #[serde(default)]
        draft: bool,
    },
    SetLoopPlayback {
        enabled: bool,
    },
    Next {
        generation: u64,
    },
    Presented {
        frame: u32,
        generation: u64,
    },
    Pause {
        generation: u64,
    },
    Export {
        path: PathBuf,
        #[serde(rename = "renderPolicy")]
        render_policy: Option<WirePolicy>,
    },
    ExportStatus,
    CancelExport,
    Close,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AuditionTarget {
    Frame(u32),
    Stop(()),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum WirePolicy {
    BestEffort,
    Strict,
}

impl From<WirePolicy> for RenderPolicy {
    fn from(policy: WirePolicy) -> Self {
        match policy {
            WirePolicy::BestEffort => Self::BestEffort,
            WirePolicy::Strict => Self::Strict,
        }
    }
}

fn policy_name(policy: RenderPolicy) -> &'static str {
    match policy {
        RenderPolicy::BestEffort => "bestEffort",
        RenderPolicy::Strict => "strict",
    }
}

fn render_failure(error: anyhow::Error, code: &str, phase: &str) -> anyhow::Error {
    if error.downcast_ref::<RenderFailure>().is_some() {
        error
    } else {
        RenderFailure(vec![RenderDiagnostic::new(
            code,
            phase,
            format!("{error:#}"),
        )])
        .into()
    }
}

fn include_render(
    fields: &mut Value,
    render: Option<RenderMetadata>,
    diagnostics: &[RenderDiagnostic],
) {
    if let Some(render) = render {
        fields["render"] = json!(render);
    }
    if !diagnostics.is_empty() {
        fields["diagnostics"] = json!(diagnostics);
    }
}

fn write_control(fields: &Value) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, fields)?;
    out.write_all(b"\n")?;
    out.flush()?;
    Ok(())
}

fn reply(id: u64, mut fields: Value) -> Result<()> {
    fields["id"] = json!(id);
    if fields.get("ok").is_none() {
        fields["ok"] = json!(true);
    }
    write_control(&fields)
}

fn reject(id: u64, err: anyhow::Error) -> Result<()> {
    if let Some(error) = err.downcast_ref::<EditorError>() {
        let mut fields = json!({"ok":false, "error":error.message, "editorError":error});
        include_render(&mut fields, None, &error.diagnostics);
        return reply(id, fields);
    }
    let mut fields = json!({"ok":false, "error":format!("{err:#}")});
    include_render(&mut fields, None, &diagnostics(&err));
    reply(id, fields)
}

#[derive(Clone, Copy)]
struct Target {
    id: u64,
    frame: u32,
    generation: u64,
}

struct PreviewTarget {
    id: u64,
    revision: u64,
    frame: u32,
    gesture: u64,
    after: u64,
    measure: bool,
    draft: bool,
}

struct PendingSeek {
    target: Target,
    skim: Option<RenderRequest>,
}

enum Reload {
    View(PendingReopen),
    Edit(EditorReload),
}

impl Reload {
    fn is_ready(&mut self) -> bool {
        match self {
            Self::View(pending) => pending.is_ready(),
            Self::Edit(pending) => pending.is_ready(),
        }
    }
}

struct SkimRenderer {
    snapshot: Option<RenderSnapshot>,
    stream: RenderStream,
    session: RenderSession,
    _instance: RenderInstance,
}

impl SkimRenderer {
    fn new(policy: RenderPolicy) -> Result<Self> {
        // A cancelled render can still be running while the stream replaces a queued seek.
        let instance = RenderInstance::new_with_policy(RenderBackend::Auto, 3, policy)?;
        let session = instance.open_session()?;
        let stream = session.open_stream()?;
        Ok(Self {
            snapshot: None,
            stream,
            session,
            _instance: instance,
        })
    }

    fn submit(&mut self, viewer: &Viewer, frame: u32, draft: bool) -> Result<RenderRequest> {
        if self
            .snapshot
            .as_ref()
            .is_none_or(|snapshot| snapshot.id().revision != viewer.snapshot.revision)
        {
            let snapshot = self
                .session
                .snapshot_project(&viewer.snapshot, RenderSource::Project)?;
            self.snapshot = Some(snapshot);
        }
        let snapshot = self.snapshot.as_ref().expect("accepted skim snapshot");
        let (sample, size) = (SampleTime::Frame(frame), viewer.picture_size());
        Ok(if draft {
            self.stream.submit_draft(snapshot, sample, size)?
        } else {
            self.stream.submit(snapshot, sample, size)?
        })
    }
}

struct Service {
    export: Option<ExportJob>,
    export_outcome: Value,
    export_policy: Option<RenderPolicy>,
    render_policy: RenderPolicy,
    session: Session,
    /// Tell the client that there is something new to load, once no export runs.
    announce_change: bool,
    generation: u64,
    picture_target_generation: u64,
    skim_frame: Option<u32>,
    audition_sequence: Option<u64>,
    seek: Option<PendingSeek>,
    reload: Option<(u64, Box<Reload>)>,
    skim_renderer: Option<SkimRenderer>,
    editor_preview: Option<PreviewTarget>,
    thumbnail: Option<(Target, ThumbnailTicket)>,
    /// One playback picture awaits renderer submission before another can leave.
    awaiting: Option<(u32, u64)>,
    pixels: SyncSender<Arc<Vec<u8>>>,
}

enum Session {
    ReadOnly {
        session_id: String,
        project: PathBuf,
        viewer: Viewer,
        watch: ProjectWatch,
    },
    Editable(EditorSession),
}

impl Session {
    /// `editable` is how an editable session saves. A session without it only reads.
    fn open(project: PathBuf, editable: Option<Saving>, options: OpenOptions) -> Result<Self> {
        if let Some(saving) = editable {
            let editor = EditorSession::open_unpresented_with(&project, saving, options)?;
            return Ok(Self::Editable(editor));
        }
        let viewer = Viewer::open_unpresented_with(&project, 0, options)?;
        let watch = ProjectWatch::new(&viewer.snapshot.inputs)?;
        let mut id = [0u8; 16];
        getrandom::fill(&mut id).context("identify native session")?;
        Ok(Self::ReadOnly {
            session_id: format!("{:032x}", u128::from_be_bytes(id)),
            project,
            viewer,
            watch,
        })
    }

    fn session_id(&self) -> &str {
        match self {
            Self::ReadOnly { session_id, .. } => session_id,
            Self::Editable(editor) => editor.session_id(),
        }
    }

    fn viewer(&self) -> &Viewer {
        match self {
            Self::ReadOnly { viewer, .. } => viewer,
            Self::Editable(editor) => editor.viewer(),
        }
    }

    fn viewer_mut(&mut self) -> &mut Viewer {
        match self {
            Self::ReadOnly { viewer, .. } => viewer,
            Self::Editable(editor) => editor.viewer_mut(),
        }
    }

    fn take_input_change(&self) -> bool {
        match self {
            Self::ReadOnly { watch, .. } => watch.take_changed(),
            Self::Editable(editor) => editor.take_input_change(),
        }
    }

    fn set_playhead(&mut self, frame: u32) -> Result<()> {
        if let Self::Editable(editor) = self {
            editor.set_playhead(frame)?;
        }
        Ok(())
    }

    fn check_playhead(&self, frame: u32) -> Result<()> {
        if let Self::Editable(editor) = self {
            editor.check_playhead(frame)?;
        } else {
            self.viewer().check_frame(frame)?;
        }
        Ok(())
    }

    fn check_playback(&self, frame: u32) -> Result<()> {
        self.viewer().check_frame(frame)?;
        if let Self::Editable(editor) = self {
            editor.check_playback()?;
        }
        Ok(())
    }
}

impl Service {
    fn refresh_export(&mut self) {
        let Some(job) = &self.export else {
            return;
        };
        self.export_outcome = match job.poll() {
            Ok(Some(report)) => json!({"state":"completed","report":report}),
            Err(_) if job.cancellation_requested() => json!({"state":"cancelled"}),
            Err(err) => {
                let err = render_failure(err, "export_failed", "export");
                let diagnostics = failure_diagnostics(&err);
                json!({"state":"failed","error":format!("{err:#}"),"diagnostics":diagnostics})
            }
            Ok(None) => return,
        };
        self.export = None;
    }

    fn export_status(&self, id: u64) -> Result<()> {
        let status = self.export.as_ref().map_or_else(
            || self.export_outcome.clone(),
            |job| {
                let state = if job.cancellation_requested() { "cancelling" } else { "running" };
                json!({"state":state,"rendered":job.rendered(),"frames":self.session.viewer().inspection.duration})
            },
        );
        let mut fields = json!({"status":status});
        if let Some(policy) = self.export_policy {
            fields["renderPolicy"] = json!(policy_name(policy));
        }
        reply(id, fields)
    }

    fn include_inspection(&self, fields: &mut Value) {
        self.include_document(fields);
        fields["waveforms"] = json!(self.session.viewer().waveforms());
    }

    fn include_document(&self, fields: &mut Value) {
        fields["protocol"] = json!(6);
        fields["renderPolicy"] = json!(policy_name(self.render_policy));
        fields["supportsStrictRender"] = json!(true);
        fields["supportsAudioSkim"] = json!(true);
        fields["supportsAudioLevels"] = json!(true);
        fields["supportsLoopPlayback"] = json!(true);
        fields["supportsPlaybackRange"] = json!(true);
        fields["pictureTargetGeneration"] = json!(self.picture_target_generation);
        fields["sessionId"] = json!(self.session.session_id());
        fields["revision"] = json!(self.session.viewer().snapshot.revision);
        fields["snapshot"] = json!(self.session.viewer().inspection);
        let project = &self.session.viewer().snapshot.document.project;
        fields["size"] = json!(project.size);
        let shaders = project.shader_files().into_iter();
        let shaders: Vec<_> = shaders.map(|file| file.display().to_string()).collect();
        if !shaders.is_empty() {
            fields["shaders"] = json!({"files": shaders, "allowed": project.allow_shaders});
        }
        if self.session.viewer().native_picture_only() {
            fields["nativePictureOnly"] = json!(true);
        }
        if matches!(self.session, Session::Editable(_)) {
            fields["editable"] = json!(true);
            fields["supportsAddressedHover"] = json!(true);
        }
    }

    fn advance(&mut self, generation: u64) -> Result<()> {
        ensure!(generation >= self.generation, "stale generation");
        self.supersede_reload()?;
        self.generation = generation;
        self.awaiting = None;
        self.skim_frame = None;
        self.supersede_seek()
    }

    fn supersede_seek(&mut self) -> Result<()> {
        if let Some(prior) = self.seek.take() {
            if let Some(skim) = prior.skim {
                skim.cancel();
            }
            reject(prior.target.id, anyhow!("seek superseded"))?;
        }
        Ok(())
    }

    fn bind_picture_target(
        &mut self,
        target: PictureTarget,
        generation: Option<u64>,
    ) -> Result<bool> {
        let size = target.into();
        let same_size = self.session.viewer().picture_size() == size;
        let current = self.picture_target_generation;
        let generation = match generation {
            Some(generation) => generation,
            None if same_size => current,
            None => current
                .checked_add(1)
                .context("picture target generation overflow")?,
        };
        ensure!(
            generation > current || (generation == current && same_size),
            "stale picture target generation"
        );
        if generation == current {
            return Ok(false);
        }
        self.session.viewer_mut().set_picture_size(size)?;
        self.picture_target_generation = generation;
        Ok(true)
    }

    fn with_picture_target(
        &mut self,
        target: Option<PictureTarget>,
        generation: Option<u64>,
        operation: impl FnOnce(&mut Self, bool) -> Result<()>,
    ) -> Result<()> {
        let previous = (
            self.session.viewer().picture_size(),
            self.picture_target_generation,
        );
        let changed = match target {
            Some(target) => self.bind_picture_target(target, generation)?,
            None => false,
        };
        let result = operation(self, changed);
        if changed {
            if result.is_err() {
                self.session.viewer_mut().set_picture_size(previous.0)?;
                self.picture_target_generation = previous.1;
            } else {
                self.supersede_reload()?;
                if let Some(prior) = self.editor_preview.take() {
                    reply(prior.id, json!({"empty":true}))?;
                }
            }
        }
        result
    }

    fn refresh_picture_target(&mut self, id: u64, changed: bool) -> Result<()> {
        let viewer = self.session.viewer();
        let playing = viewer.controller.wants_play();
        let frame = self.skim_frame.unwrap_or(viewer.controller.cursor);
        if changed && playing {
            self.session
                .viewer_mut()
                .controller
                .refresh_playback_picture(self.awaiting.map(|(frame, _)| frame))?;
        }
        if !changed || playing {
            return reply(
                id,
                json!({
                    "revision":self.session.viewer().snapshot.revision,
                    "generation":self.generation,
                    "pictureTargetGeneration":self.picture_target_generation,
                    "playing":playing,"bytes":0
                }),
            );
        }
        let request = Target {
            id,
            frame,
            generation: self.generation,
        };
        if self.skim_frame.is_some() || self.export.is_some() {
            return self.seek_independent(request, self.skim_frame.is_some(), false);
        }

        self.session
            .viewer_mut()
            .controller
            .refresh_parked_picture()?;
        self.supersede_seek()?;
        self.seek = Some(PendingSeek {
            target: request,
            skim: None,
        });
        Ok(())
    }

    fn queue_pixels(&self, target: Target, size: [u32; 2], rgba: Arc<Vec<u8>>) -> Result<Value> {
        let bytes = rgba.len();
        // Queue the bytes in the same order as their metadata. The reader drains
        // the binary channel independently. Capacity is bounded at both ends.
        self.pixels.send(rgba).context("binary channel closed")?;
        Ok(
            json!({"revision":self.session.viewer().snapshot.revision, "frame":target.frame,
            "generation":target.generation, "width":size[0],"height":size[1],"bytes":bytes}),
        )
    }

    fn queue_main_pixels(
        &self,
        target: Target,
        size: [u32; 2],
        rgba: Arc<Vec<u8>>,
    ) -> Result<Value> {
        let mut fields = self.queue_pixels(target, size, rgba)?;
        fields["pictureTargetGeneration"] = json!(self.picture_target_generation);
        Ok(fields)
    }

    fn send_frame(&self, target: Target, picture: Frame) -> Result<()> {
        ensure!(
            target.frame == picture.trace.request.timeline_frame,
            "wrong native frame"
        );
        ensure!(
            picture.trace.revision == self.session.viewer().snapshot.revision,
            "wrong native revision"
        );
        let mut fields = self.queue_main_pixels(target, picture.size, picture.rgba)?;
        include_render(&mut fields, Some(picture.render), &picture.diagnostics);
        reply(target.id, fields)
    }

    fn finish_transition(
        &mut self,
        id: u64,
        picture: Frame,
        change: RevisionChange,
    ) -> Result<Value> {
        self.session.viewer_mut().stop_audition();
        self.advance(self.generation)?;
        if let Some((prior, _)) = self
            .thumbnail
            .take_if(|(target, ticket)| !ticket.survives(&change, target.frame))
        {
            reject(prior.id, anyhow!("thumbnail superseded by reopen"))?;
        }
        let target = Target {
            id,
            frame: picture.trace.request.timeline_frame,
            generation: self.generation,
        };
        let mut metadata = self.queue_main_pixels(target, picture.size, picture.rgba)?;
        include_render(&mut metadata, Some(picture.render), &picture.diagnostics);
        metadata["change"] = json!(change);
        self.include_inspection(&mut metadata);
        Ok(metadata)
    }

    fn poll_reload(&mut self) -> Result<()> {
        let Some((id, reload)) = self.reload.take_if(|(_, work)| work.is_ready()) else {
            return Ok(());
        };
        let result = match (&mut self.session, *reload) {
            (Session::ReadOnly { viewer, watch, .. }, Reload::View(pending)) => {
                match viewer.finish_reopen(pending) {
                    Ok((picture, change)) => {
                        watch.accepted(&viewer.snapshot.inputs);
                        self.finish_transition(id, picture, change)
                    }
                    Err(error) => {
                        watch.rejected(&error);
                        Err(error)
                    }
                }
            }
            (Session::Editable(editor), Reload::Edit(pending)) => editor
                .finish_reload(pending)
                .map_err(anyhow::Error::from)
                .and_then(|response| self.editor_metadata(id, response)),
            _ => unreachable!("a reload cannot change the session type"),
        };
        match result {
            Ok(metadata) => reply(id, metadata),
            Err(error) => reject(id, error),
        }
    }

    fn supersede_reload(&mut self) -> Result<()> {
        if let Some((id, _)) = self.reload.take() {
            // The watcher may have already sent its only hint for these
            // bytes. Let the client retry after the newer command.
            self.announce_change |= self.session.viewer().snapshot.inputs.check().is_err();
            reject(id, anyhow!("reload superseded"))?;
        }
        Ok(())
    }

    fn editor_command(&mut self, id: u64, command: EditorCommand) -> Result<()> {
        ensure!(
            !matches!(
                command,
                EditorCommand::Render { .. } | EditorCommand::EditorPreview { .. }
            ),
            "use seek for accepted pictures or editorpreview for tentative pictures"
        );
        if matches!(
            command,
            EditorCommand::SetTrackEnabled { .. }
                | EditorCommand::RenameTimeline { .. }
                | EditorCommand::Undo { .. }
                | EditorCommand::Redo { .. }
                | EditorCommand::Reload { .. }
        ) {
            if self.export.is_some() && matches!(command, EditorCommand::Reload { .. }) {
                self.announce_change = true;
            }
            ensure!(self.export.is_none(), "export in progress");
        }
        let Session::Editable(editor) = &mut self.session else {
            bail!("the native session is read-only");
        };
        if let EditorCommand::Reload {
            revision,
            discard_changes,
        } = command
        {
            let pending = editor.begin_reload(revision, discard_changes)?;
            self.reload = Some((id, Box::new(Reload::Edit(pending))));
            return self.poll_reload();
        }
        let response = editor.dispatch_with_picture(command)?;
        reply(id, self.editor_metadata(id, response)?)
    }

    fn editor_metadata(&mut self, id: u64, response: EditorReply) -> Result<Value> {
        let mut metadata = match response.transition {
            Some(EditorTransition::Picture(picture, change)) => {
                // Consent may have arrived while this replacement painted.
                // Keep the hint until the accepted revision includes it.
                self.announce_change = self.session.viewer().snapshot.has_new_consent();
                self.finish_transition(id, picture, change)?
            }
            Some(EditorTransition::Metadata(change)) => {
                let mut fields = json!({"change": change, "metadataOnly": true, "bytes": 0});
                self.include_document(&mut fields);
                fields
            }
            None => json!({}),
        };
        metadata["result"] = response.result;
        Ok(metadata)
    }

    fn poll_editor_preview(&mut self) -> Result<()> {
        let Some(request) = self.editor_preview.as_ref() else {
            return Ok(());
        };
        let Session::Editable(editor) = &mut self.session else {
            unreachable!("a preview is only accepted for an editable session");
        };
        if !editor.editor_preview_active(request.revision, request.frame, request.gesture) {
            let id = request.id;
            self.editor_preview = None;
            return reply(id, json!({"empty":true}));
        }
        let Some(result) = editor.take_editor_preview(
            request.revision,
            request.frame,
            request.gesture,
            request.after,
            request.draft,
        ) else {
            return Ok(());
        };
        let request = self.editor_preview.take().expect("ready preview request");
        match result {
            Ok((sequence, picture)) => {
                ensure!(
                    sequence > request.after
                        && picture.trace.request.timeline_frame == request.frame
                        && picture.trace.revision == request.revision,
                    "wrong native editor preview"
                );
                let target = Target {
                    id: request.id,
                    frame: request.frame,
                    generation: self.generation,
                };
                let mut fields = self.queue_main_pixels(target, picture.size, picture.rgba)?;
                include_render(&mut fields, Some(picture.render), &picture.diagnostics);
                fields["sessionId"] = json!(self.session.session_id());
                fields["gesture"] = json!(request.gesture);
                fields["sequence"] = json!(sequence);
                if request.measure {
                    fields["timing"] = json!({
                        "setupUs": picture.trace.setup_us,
                        "composeUs": picture.trace.compose_us,
                        "submitAndReadbackUs": picture.trace.graphics.submit_and_readback_us,
                    });
                }
                reply(request.id, fields)
            }
            Err(error) => reject(request.id, error.into()),
        }
    }

    fn hud(
        &mut self,
        id: u64,
        frame: u32,
        view: Option<nothing_engine::editor::hud::View>,
    ) -> Result<()> {
        let Session::Editable(editor) = &mut self.session else {
            bail!("the native session is read-only");
        };
        let hud_version = editor.hud_version();
        let transform = editor.hud_transform(frame);
        let Some(image) = editor.render_hud(frame, view.as_ref())? else {
            let mut fields = json!({"empty":true,"hudVersion":hud_version});
            if let Some(transform) = transform {
                fields["transform"] = json!(transform);
            }
            return reply(id, fields);
        };
        let target = Target {
            id,
            frame,
            generation: self.generation,
        };
        let mut fields = self.queue_pixels(target, image.size, image.rgba)?;
        fields["x"] = json!(image.origin[0]);
        fields["y"] = json!(image.origin[1]);
        fields["hudVersion"] = json!(hud_version);
        if let Some(transform) = transform {
            fields["transform"] = json!(transform);
        }
        reply(id, fields)
    }

    fn media(&mut self, id: u64, source: &str, frame: u32, width: u32) -> Result<()> {
        let Session::Editable(editor) = &mut self.session else {
            bail!("the native session is read-only");
        };
        let Some(picture) = editor.media_picture(source, frame, width)? else {
            return reply(id, json!({"empty":true}));
        };
        let target = Target {
            id,
            frame: picture.frame,
            generation: self.generation,
        };
        let mut fields = self.queue_pixels(target, picture.size, picture.rgba.into())?;
        include_render(&mut fields, Some(picture.render), &picture.diagnostics);
        fields["frames"] = json!(picture.frames);
        reply(id, fields)
    }

    /// Show a frame without the transport, which only does one thing at a time.
    /// While a pointer skims, the playhead stays where it is.
    fn seek_independent(&mut self, target: Target, skimming: bool, draft: bool) -> Result<()> {
        ensure!(target.generation >= self.generation, "stale generation");
        let viewer = self.session.viewer();
        viewer.check_frame(target.frame)?;
        let retained = viewer.retained_picture(target.frame, draft);
        let skim = if retained.is_none() {
            if self.skim_renderer.is_none() {
                self.skim_renderer = Some(SkimRenderer::new(self.render_policy)?);
            }
            let renderer = self.skim_renderer.as_mut().expect("skim renderer");
            Some(renderer.submit(viewer, target.frame, draft)?)
        } else {
            None
        };
        let playhead = if skimming {
            viewer.controller.cursor
        } else {
            target.frame
        };
        self.advance(target.generation)?;
        self.skim_frame = skimming.then_some(target.frame);
        self.session
            .viewer_mut()
            .controller
            .park_for_external_picture(playhead);
        if let Some(picture) = retained {
            self.receive_seek(target, picture)?;
        } else {
            self.seek = Some(PendingSeek { target, skim });
        }
        Ok(())
    }

    fn audition(
        &mut self,
        id: u64,
        target: AuditionTarget,
        sequence: u64,
        revision: Option<u64>,
    ) -> Result<()> {
        let status = if self.audition_sequence.is_some_and(|last| sequence <= last) {
            "superseded"
        } else {
            let viewer = self.session.viewer_mut();
            let status = match target {
                AuditionTarget::Stop(()) => {
                    viewer.stop_audition();
                    "silent"
                }
                AuditionTarget::Frame(frame) => {
                    let revision = revision.context("audio audition requires a revision")?;
                    ensure!(
                        revision == viewer.snapshot.revision
                            || viewer.accepts_media_revision(revision),
                        "stale revision"
                    );
                    viewer.check_frame(frame)?;
                    if self.export.is_some() {
                        "silent"
                    } else {
                        match viewer.audition(frame) {
                            Ok(true) => "scheduled",
                            Ok(false) => "silent",
                            Err(_) => {
                                viewer.stop_audition();
                                "unavailable"
                            }
                        }
                    }
                }
            };
            self.audition_sequence = Some(sequence);
            status
        };
        reply(id, json!({"sequence":sequence,"status":status,"bytes":0}))
    }

    fn command(&mut self, req: Request) -> Result<bool> {
        self.refresh_export();
        let id = req.id;
        // Export status and cancellation address the session's job even if the document advances.
        if let Some(expected) = req.revision
            && !matches!(
                req.command,
                Command::EditorPreview { .. }
                    | Command::PictureTarget
                    | Command::AllowShaders
                    | Command::ClearSkim { .. }
                    | Command::Audition { .. }
                    | Command::AudioLevels
                    | Command::SetLoopPlayback { .. }
                    | Command::ExportStatus
                    | Command::CancelExport
            )
        {
            let viewer = self.session.viewer();
            let media = matches!(
                req.command,
                Command::Seek { .. }
                    | Command::Play { .. }
                    | Command::Next { .. }
                    | Command::Pause { .. }
                    | Command::Presented { .. }
                    | Command::Thumbnail { .. }
                    | Command::Media { .. }
            );
            ensure!(
                expected == viewer.snapshot.revision
                    || (media && viewer.accepts_media_revision(expected)),
                "stale revision"
            );
        }
        if self.export.is_some() && matches!(&req.command, Command::Reopen { .. }) {
            // Export may have started after we sent a change event. Deliver
            // another hint when it finishes so clients need no retry timer.
            self.announce_change = true;
        }
        if matches!(
            &req.command,
            Command::Play { .. } | Command::Reopen { .. } | Command::Export { .. }
        ) {
            ensure!(self.export.is_none(), "export in progress");
        }
        if req.picture_target.is_some() {
            ensure!(
                matches!(
                    req.command,
                    Command::Seek { .. } | Command::Play { .. } | Command::PictureTarget
                ),
                "picture target requires seek, play or picturetarget"
            );
        }
        // Inspection can continue on the accepted project. Never let an
        // older reload move the cursor back over a newer transport command,
        // replace an edit or install a revision during export.
        if matches!(&req.command, Command::Reopen { .. })
            || matches!(&req.command, Command::Editor { command }
                if !matches!(command, EditorCommand::GetState | EditorCommand::Inspect))
        {
            self.supersede_reload()?;
        }
        match req.command {
            Command::OpeningPicture { .. } => bail!(
                "the opening picture is only available on the first request of an opted-in editor"
            ),
            Command::PictureTarget => {
                let target = req
                    .picture_target
                    .context("picturetarget requires a picture target")?;
                self.with_picture_target(
                    Some(target),
                    req.picture_target_generation,
                    |service, changed| service.refresh_picture_target(id, changed),
                )?;
            }
            Command::Inspect => {
                let mut fields = json!({});
                self.include_inspection(&mut fields);
                reply(id, fields)?;
            }
            Command::Stats => {
                reply(
                    id,
                    json!({
                        "revision": self.session.viewer().snapshot.revision,
                        "audioPreparations": self.session.viewer().audio_preparations(),
                        "frames": self.session.viewer().frame_cache_stats()
                    }),
                )?;
            }
            Command::Close => {
                self.session.viewer_mut().stop_audition();
                if let Some(prior) = self.editor_preview.take() {
                    reply(prior.id, json!({"empty":true}))?;
                }
                reply(id, json!({}))?;
                self.supersede_reload()?;
                return Ok(false);
            }
            Command::Reopen { frame } => {
                self.announce_change = false;
                let Session::ReadOnly {
                    viewer,
                    watch,
                    project,
                    ..
                } = &mut self.session
                else {
                    bail!("editable sessions use the editor reload command");
                };
                let pending = viewer
                    .begin_reopen(project, frame)
                    .inspect_err(|error| watch.rejected(error))?;
                self.reload = Some((id, Box::new(Reload::View(pending))));
                self.poll_reload()?;
            }
            Command::AllowShaders => {
                self.session.viewer().snapshot.allow_shaders();
                // The client loads the next revision like any other.
                self.announce_change = true;
                reply(id, json!({}))?;
            }
            Command::Editor { command } => self.editor_command(id, command)?,
            Command::EditorPreview {
                frame,
                gesture,
                after,
                measure,
                draft,
            } => {
                let Session::Editable(editor) = &self.session else {
                    bail!("the native session is read-only");
                };
                let revision = req.revision.context("editor preview requires a revision")?;
                if !editor.editor_preview_active(revision, frame, gesture) {
                    reply(id, json!({"empty":true}))?;
                    return Ok(true);
                }
                if let Some(prior) = self.editor_preview.replace(PreviewTarget {
                    id,
                    revision,
                    frame,
                    gesture,
                    after,
                    measure,
                    draft,
                }) {
                    reply(prior.id, json!({"empty":true}))?;
                }
                self.poll_editor_preview()?;
            }
            Command::Hud { frame, view } => self.hud(id, frame, view)?,
            Command::Media {
                source,
                frame,
                width,
            } => self.media(id, &source, frame, width)?,
            Command::Seek {
                frame,
                generation,
                preview_only,
                draft,
            } => {
                ensure!(generation >= self.generation, "stale generation");
                if preview_only {
                    self.session.viewer().check_frame(frame)?;
                } else {
                    self.session.check_playhead(frame)?;
                }
                self.with_picture_target(
                    req.picture_target,
                    req.picture_target_generation,
                    |service, _| {
                        let target = Target {
                            id,
                            frame,
                            generation,
                        };
                        if preview_only {
                            return service.seek_independent(target, true, draft);
                        }
                        if service.export.is_some() {
                            // The transport paints the film.
                            service.session.set_playhead(frame)?;
                            return service.seek_independent(target, false, draft);
                        }
                        let viewer = service.session.viewer_mut();
                        if draft {
                            viewer.scrub(frame)?;
                        } else {
                            viewer.seek(frame)?;
                        }
                        service.advance(generation)?;
                        service.session.set_playhead(frame)?;
                        service.seek = Some(PendingSeek { target, skim: None });
                        Ok(())
                    },
                )?;
            }
            Command::ClearSkim { generation } => {
                if generation >= self.generation && self.skim_frame.is_some() {
                    self.advance(generation)?;
                }
                reply(id, json!({}))?;
            }
            Command::Audition { frame, sequence } => {
                self.audition(id, frame, sequence, req.revision)?
            }
            Command::AudioLevels => {
                let peaks = self.session.viewer().controller.take_audio_levels();
                reply(id, json!({"peaks":peaks,"bytes":0}))?;
            }
            Command::Thumbnail {
                frame,
                generation,
                placement,
            } => {
                let ticket = self
                    .session
                    .viewer_mut()
                    .request_thumbnail(frame, placement.as_deref())?;
                let request = Target {
                    id,
                    frame,
                    generation,
                };
                if let Some((prior, _)) = self.thumbnail.replace((request, ticket)) {
                    reject(prior.id, anyhow!("thumbnail superseded"))?;
                }
            }
            Command::Play {
                frame,
                generation,
                range,
                draft,
            } => {
                self.session.check_playback(frame)?;
                ensure!(generation >= self.generation, "stale generation");
                self.with_picture_target(req.picture_target, req.picture_target_generation, |service, _| {
                    let viewer = service.session.viewer_mut();
                    if let Some([start, end]) = range {
                        viewer.play_in(frame, start..end, draft)?;
                    } else {
                        viewer.play(frame, draft)?;
                    }
                    service.advance(generation)?;
                    service.session.set_playhead(frame)?;
                    reply(
                        id,
                        json!({"revision":service.session.viewer().snapshot.revision,"generation":generation,"playing":true,
                            "pictureTargetGeneration":service.picture_target_generation}),
                    )
                })?;
            }
            Command::SetLoopPlayback { enabled } => {
                self.session
                    .viewer_mut()
                    .controller
                    .set_loop_playback(enabled);
                reply(id, json!({"loopPlayback":enabled,"bytes":0}))?;
            }
            Command::Next { generation } => {
                ensure!(generation == self.generation, "stale generation");
                let poll_playback =
                    self.awaiting.is_none() && self.session.viewer().controller.wants_play();
                if poll_playback && let Some(picture) = self.session.viewer_mut().poll()? {
                    let frame = picture.trace.request.timeline_frame;
                    self.awaiting = Some((frame, self.picture_target_generation));
                    self.send_frame(
                        Target {
                            id,
                            frame,
                            generation,
                        },
                        picture,
                    )?;
                } else {
                    let playing = self.session.viewer().controller.wants_play();
                    let mut fields = json!({"revision":self.session.viewer().snapshot.revision,
                        "generation":generation,"playing":playing,"bytes":0,
                        "pictureTargetGeneration":self.picture_target_generation});
                    // A poll can park active playback at its end. Other commands park before this pull.
                    if poll_playback && !playing {
                        fields["ended"] = json!(true);
                    }
                    reply(id, fields)?;
                }
            }
            Command::Presented { frame, generation } => {
                let (awaiting_frame, target_generation) = self
                    .awaiting
                    .context("unsolicited presentation acknowledgement")?;
                ensure!(
                    generation == self.generation
                        && awaiting_frame == frame
                        && req
                            .picture_target_generation
                            .is_none_or(|id| id == target_generation),
                    "stale or unsolicited presentation acknowledgement"
                );
                self.awaiting = None;
                if target_generation == self.picture_target_generation {
                    self.session.viewer_mut().controller.receiving(frame);
                    self.session.viewer_mut().controller.after_present(true)?;
                    self.session.set_playhead(frame)?;
                }
                reply(id, json!({}))?;
            }
            Command::Pause { generation } => {
                self.advance(generation)?;
                self.session.viewer_mut().controller.pause();
                reply(
                    id,
                    json!({"revision":self.session.viewer().snapshot.revision,"generation":generation,"playing":false}),
                )?;
            }
            Command::Export {
                path,
                render_policy,
            } => {
                let policy = render_policy
                    .map(RenderPolicy::from)
                    .unwrap_or(self.render_policy);
                let viewer = self.session.viewer_mut();
                let export = viewer.export_mp4_with_policy(path, policy);
                // The transport has dropped the picture that was on its way.
                // Somebody still waits for it.
                if let Some(PendingSeek { target, .. }) =
                    self.seek.take_if(|seek| seek.skim.is_none())
                    && let Err(error) = self.seek_independent(target, false, false)
                {
                    reject(target.id, error)?;
                }
                self.export = Some(export?);
                self.supersede_reload()?;
                self.export_policy = Some(policy);
                self.export_status(id)?;
            }
            Command::ExportStatus => self.export_status(id)?,
            Command::CancelExport => {
                if let Some(job) = &self.export {
                    job.cancel();
                }
                self.export_status(id)?;
            }
        }
        Ok(true)
    }

    fn poll_seek(&mut self) -> Result<()> {
        let Some(seek) = &mut self.seek else {
            return Ok(());
        };
        let result = if let Some(skim) = &mut seek.skim {
            let Some(completion) = skim.try_take() else {
                return Ok(());
            };
            match completion.outcome {
                RenderOutcome::Picture(mut picture) => {
                    let viewer = self.session.viewer();
                    // Metadata-only commits keep the same accepted render inputs.
                    if viewer.accepts_media_revision(picture.trace.revision) {
                        picture.trace.revision = viewer.snapshot.revision;
                        viewer.retain_picture(&picture);
                        Ok(picture)
                    } else {
                        Err(anyhow!("wrong native preview revision"))
                    }
                }
                RenderOutcome::Failed(error) => Err(error),
                RenderOutcome::Cancelled => Err(anyhow!("seek superseded")),
            }
        } else {
            let viewer = self.session.viewer_mut();
            let Some(result) = viewer.poll().transpose() else {
                return Ok(());
            };
            // A protocol seek has one response. While parked, keep polling
            // through the intermediate samples. Scrubbing never waits here.
            if result.is_ok() && viewer.controller.refining() {
                return Ok(());
            }
            result
        };
        let target = seek.target;
        self.seek = None;
        match result {
            Ok(picture) => self.receive_seek(target, picture),
            Err(err) => reject(target.id, err),
        }
    }

    fn receive_seek(&mut self, target: Target, picture: Frame) -> Result<()> {
        if self.skim_frame.is_none() {
            self.session.viewer_mut().controller.receiving(target.frame);
        }
        self.send_frame(target, picture)
    }

    fn poll(&mut self) -> Result<()> {
        self.poll_reload()?;
        self.poll_editor_preview()?;
        self.poll_seek()?;
        if let Some((target, ticket)) = &self.thumbnail
            && let Some(result) = ticket.try_take().transpose()
        {
            let target = *target;
            let revision = ticket.revision;
            self.thumbnail = None;
            match result {
                Ok(thumb) => {
                    let mut fields = self.queue_pixels(target, thumb.size, thumb.rgba)?;
                    include_render(&mut fields, thumb.render, &thumb.diagnostics);
                    fields["revision"] = json!(revision);
                    reply(target.id, fields)?;
                }
                Err(err) => reject(target.id, err)?,
            }
        }
        Ok(())
    }

    fn run(&mut self, commands: Receiver<io::Result<String>>) -> Result<()> {
        loop {
            self.session.viewer_mut().retire_audition();
            self.refresh_export();
            if self.export.is_none()
                && self.reload.is_none()
                && (self.session.take_input_change() || self.announce_change)
            {
                self.announce_change = false;
                write_control(
                    &json!({"event":"inputsChanged","revision":self.session.viewer().snapshot.revision}),
                )?;
            }
            let timeout = if self.reload.is_some()
                || self.seek.is_some()
                || self.thumbnail.is_some()
                || self.editor_preview.is_some()
            {
                self.poll()?;
                Duration::from_millis(1)
            } else {
                // The engine observes files on its own worker. Only check its
                // coalesced signal while waiting for the next host command.
                Duration::from_millis(100)
            };
            let line = match commands.recv_timeout(timeout) {
                Ok(line) => line?,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            match serde_json::from_str::<Request>(&line) {
                Ok(req) => {
                    let id = req.id;
                    match self.command(req) {
                        Ok(false) => break,
                        Err(err) => reject(id, err)?,
                        Ok(true) => {}
                    }
                }
                Err(err) => {
                    let id = serde_json::from_str::<Value>(&line)
                        .ok()
                        .and_then(|v| v["id"].as_u64())
                        .unwrap_or(0);
                    reject(id, err.into())?;
                }
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
fn frame_pipe() -> Result<File> {
    use std::os::fd::FromRawFd;
    // Set close-on-exec before loading any media. Otherwise an FFmpeg child
    // could keep the socket alive after the host disconnects.
    let fd = 3;
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    ensure!(
        flags >= 0,
        "{} expects an inherited binary pipe on descriptor 3",
        env!("CARGO_BIN_NAME")
    );
    if unsafe { libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC) } == -1 {
        return Err(io::Error::last_os_error().into());
    }
    // The dedicated descriptor is transferred to this process by the launcher.
    Ok(unsafe { File::from_raw_fd(fd) })
}

#[cfg(windows)]
fn frame_pipe() -> Result<File> {
    use std::os::windows::io::BorrowedHandle;

    const FD: libc::c_int = 3;
    // Node supplies this extra stdio slot through the child CRT's descriptor table.
    let raw = {
        #[cfg(target_env = "msvc")]
        {
            type InvalidParameterHandler =
                extern "C" fn(*const u16, *const u16, *const u16, u32, usize);
            unsafe extern "C" {
                fn _set_thread_local_invalid_parameter_handler(
                    handler: Option<InvalidParameterHandler>,
                ) -> Option<InvalidParameterHandler>;
            }
            extern "C" fn missing_descriptor(
                _: *const u16,
                _: *const u16,
                _: *const u16,
                _: u32,
                _: usize,
            ) {
            }

            // MSVC's CRT normally terminates on a missing fd. Let this lookup
            // return an error so a misconfigured launch reports a diagnostic.
            unsafe {
                let previous =
                    _set_thread_local_invalid_parameter_handler(Some(missing_descriptor));
                let raw = libc::get_osfhandle(FD);
                _set_thread_local_invalid_parameter_handler(previous);
                raw
            }
        }
        #[cfg(not(target_env = "msvc"))]
        unsafe {
            libc::get_osfhandle(FD)
        }
    };
    ensure!(
        !matches!(raw, -2..=0),
        "{} expects an inherited binary pipe on descriptor 3",
        env!("CARGO_BIN_NAME")
    );

    // The CRT owns the original handle. Duplicate it as a non-inheritable Rust
    // handle, then close the CRT descriptor before any media subprocess can inherit it.
    let handle = unsafe { BorrowedHandle::borrow_raw(raw as _) }.try_clone_to_owned();
    let closed = unsafe { libc::close(FD) };
    let handle = handle.context("duplicate the inherited picture pipe")?;
    ensure!(closed == 0, "close the inherited picture pipe descriptor");
    Ok(File::from(handle))
}

#[cfg(not(any(unix, windows)))]
fn frame_pipe() -> Result<File> {
    bail!("the embedded host currently requires Unix or Windows pipe support")
}

enum OpeningUpdate {
    Picture(Option<Frame>),
    Prepared(Result<EditorOpening>),
}

struct OpeningWorker {
    cancellation: OpeningCancellation,
    thread: Option<thread::JoinHandle<()>>,
}

impl Drop for OpeningWorker {
    fn drop(&mut self) {
        self.cancellation.cancel();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn opening_session(
    project: PathBuf,
    saving: Saving,
    options: OpenOptions,
    requests: &Receiver<io::Result<String>>,
    pixels: &SyncSender<Arc<Vec<u8>>>,
) -> Result<Option<(Session, Vec<u64>)>> {
    let Ok(line) = requests.recv() else {
        return Ok(None);
    };
    let line = line?;
    let request: Request = match serde_json::from_str(&line) {
        Ok(request) => request,
        Err(error) => {
            reject(request_id(&line), error.into())?;
            return Ok(None);
        }
    };
    let id = request.id;
    let Command::OpeningPicture { frame, generation } = request.command else {
        return if matches!(request.command, Command::Close) {
            reply(id, json!({}))?;
            Ok(None)
        } else {
            reject(
                id,
                anyhow!("the opted-in editor expects openingpicture as its first request"),
            )?;
            Ok(None)
        };
    };
    let size = request
        .picture_target
        .map(RenderSize::from)
        .unwrap_or(RenderSize::Native);
    let target_generation = request.picture_target_generation.unwrap_or(0);
    let (publish, updates) = mpsc::channel();
    let cancellation = OpeningCancellation::default();
    let worker_cancellation = cancellation.clone();
    let thread = thread::Builder::new()
        .name("host-editor-opening".into())
        .spawn(move || {
            let result = EditorOpening::prepare(
                &project,
                options,
                frame,
                size,
                &worker_cancellation,
                |picture| {
                    publish
                        .send(OpeningUpdate::Picture(picture))
                        .map_err(|_| anyhow!("opening cancelled"))
                },
            );
            let _ = publish.send(OpeningUpdate::Prepared(result));
        })?;
    let worker = OpeningWorker {
        cancellation,
        thread: Some(thread),
    };
    let send_picture = |picture: Option<Frame>| {
        let mut fields = json!({"openingId":id,"frame":frame,"generation":generation,
            "pictureTargetGeneration":target_generation,"bytes":0});
        if let Some(picture) = picture {
            fields["width"] = json!(picture.size[0]);
            fields["height"] = json!(picture.size[1]);
            fields["bytes"] = json!(picture.rgba.len());
            include_render(&mut fields, Some(picture.render), &picture.diagnostics);
            pixels
                .send(picture.rgba)
                .map_err(|_| anyhow!("opening picture pipe closed"))?;
        } else {
            fields["empty"] = json!(true);
        }
        reply(id, fields)
    };
    let mut sent_picture = false;
    let mut inspect = Vec::new();
    let mut failure = None;
    loop {
        match requests.recv_timeout(Duration::from_millis(5)) {
            Ok(line) => {
                let line = line?;
                match serde_json::from_str::<Request>(&line) {
                    Ok(Request {
                        id,
                        command: Command::Close,
                        ..
                    }) => {
                        worker.cancellation.cancel();
                        reply(id, json!({}))?;
                        return Ok(None);
                    }
                    Ok(Request {
                        id,
                        command: Command::Inspect,
                        ..
                    }) if inspect.len() < 8 => inspect.push(id),
                    Ok(Request { id, .. }) => reject(id, anyhow!("the editor is still opening"))?,
                    Err(error) => reject(request_id(&line), error.into())?,
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(None),
            Err(mpsc::RecvTimeoutError::Timeout) => (),
        }
        if failure.is_none() {
            match updates.try_recv() {
                Ok(OpeningUpdate::Picture(picture)) => {
                    send_picture(picture)?;
                    sent_picture = true;
                }
                Ok(OpeningUpdate::Prepared(result)) => {
                    if !sent_picture {
                        send_picture(None)?;
                    }
                    match result.and_then(|opening| opening.accept(saving)) {
                        Ok(editor) => return Ok(Some((Session::Editable(editor), inspect))),
                        Err(error) => failure = Some(error),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    if !sent_picture {
                        send_picture(None)?;
                    }
                    failure = Some(anyhow!("opening worker stopped"));
                }
                Err(mpsc::TryRecvError::Empty) => (),
            }
        }
        if !inspect.is_empty()
            && let Some(error) = failure.take()
        {
            reject(
                inspect.remove(0),
                render_failure(error, "source_open_failed", "capture"),
            )?;
            for id in inspect {
                reject(id, anyhow!("the editor failed to open"))?;
            }
            return Ok(None);
        }
    }
}

fn request_id(line: &str) -> u64 {
    serde_json::from_str::<Value>(line)
        .ok()
        .and_then(|value| value["id"].as_u64())
        .unwrap_or(0)
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let usage = concat!(
        "usage: ",
        env!("CARGO_BIN_NAME"),
        " [--editor [--manual-save] [--opening-picture]] [--strict] [--allow-shaders] <project> | ",
        env!("CARGO_BIN_NAME"),
        " --capabilities | ",
        env!("CARGO_BIN_NAME"),
        " --init <directory> | ",
        env!("CARGO_BIN_NAME"),
        " --timeline-names <paths...> | ",
        env!("CARGO_BIN_NAME"),
        " --home-preview [--strict]"
    );
    let first = args.next().context(usage)?;
    if first == "--capabilities" {
        ensure!(args.next().is_none(), "{usage}");
        return write_control(&json!({"openingPicture": true}));
    }
    if first == "--timeline-names" {
        let names: Vec<_> = args
            .map(PathBuf::from)
            .map(|file| nothing_engine::read_timeline_name(&file).ok().flatten())
            .collect();
        println!("{}", serde_json::to_string(&names)?);
        return Ok(());
    }
    if first == "--init" {
        let directory = PathBuf::from(args.next().context(usage)?);
        ensure!(args.next().is_none(), "{usage}");
        return init_project(&directory);
    }
    if first == "--home-preview" {
        let policy = match args.next() {
            None => RenderPolicy::BestEffort,
            Some(flag) if flag == "--strict" => RenderPolicy::Strict,
            _ => bail!("{usage}"),
        };
        ensure!(args.next().is_none(), "{usage}");
        let (pixels, requests) = channels(frame_pipe()?)?;
        return home_preview::run(pixels, requests, policy);
    }
    let binary = frame_pipe()?;
    // An editable session writes each edit as it is made. With
    // `--manual-save` it keeps a draft until a `save` request.
    let mut editable = (first == "--editor").then_some(Saving::Auto);
    let mut project = if editable.is_some() {
        args.next().context(usage)?
    } else {
        first
    };
    let mut opening_picture = false;
    while editable.is_some() && (project == "--manual-save" || project == "--opening-picture") {
        if project == "--manual-save" {
            editable = Some(Saving::Manual);
        } else {
            opening_picture = true;
        }
        project = args.next().context(usage)?;
    }
    let mut options = OpenOptions::default();
    if project == "--strict" {
        options.render_policy = RenderPolicy::Strict;
        project = args.next().context(usage)?;
    }
    if project == "--allow-shaders" {
        options.allow_shaders = true;
        project = args.next().context(usage)?;
    }
    ensure!(args.next().is_none(), "{usage}");
    let (pixels, requests) = channels(binary)?;
    let (session, inspect) = if opening_picture {
        let Some(opened) = opening_session(
            project.into(),
            editable.context(usage)?,
            options,
            &requests,
            &pixels,
        )?
        else {
            return Ok(());
        };
        opened
    } else {
        match Session::open(project.into(), editable, options) {
            Ok(session) => (session, vec![]),
            Err(error) => {
                if let Ok(line) = requests.recv() {
                    reject(
                        request_id(&line?),
                        render_failure(error, "source_open_failed", "capture"),
                    )?;
                }
                return Ok(());
            }
        }
    };
    let mut service = Service {
        export: None,
        export_outcome: json!({"state":"idle"}),
        export_policy: None,
        render_policy: options.render_policy,
        session,
        announce_change: false,
        generation: 0,
        picture_target_generation: 0,
        skim_frame: None,
        audition_sequence: None,
        seek: None,
        reload: None,
        skim_renderer: None,
        editor_preview: None,
        thumbnail: None,
        awaiting: None,
        pixels,
    };
    for id in inspect {
        let mut fields = json!({});
        service.include_inspection(&mut fields);
        reply(id, fields)?;
    }
    service.run(requests)
}

fn channels(mut binary: File) -> Result<(SyncSender<Arc<Vec<u8>>>, Receiver<io::Result<String>>)> {
    let (pixels, packets) = mpsc::sync_channel::<Arc<Vec<u8>>>(1);
    thread::Builder::new()
        .name("host-frame-writer".into())
        .spawn(move || {
            for bytes in packets {
                if binary.write_all(&bytes).is_err() {
                    break;
                }
            }
        })?;
    let (input, requests) = mpsc::sync_channel(8);
    thread::Builder::new()
        .name("host-command-reader".into())
        .spawn(move || {
            for line in io::stdin().lock().lines() {
                if input.send(line).is_err() {
                    break;
                }
            }
        })?;
    Ok((pixels, requests))
}

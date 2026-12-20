//! Media subprocesses normally use the standard blocking capture. An opted-in
//! opening worker can interrupt and reap its decoder or probe before it exits.
#[cfg(all(feature = "host-audio", feature = "native-decode"))]
use std::process::ChildStdout;
use std::{
    io,
    path::{Path, PathBuf},
    process::{Child, Command, Output},
};

#[cfg(feature = "host-audio")]
use std::{
    cell::RefCell,
    io::Read,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

#[cfg(feature = "host-audio")]
#[derive(Clone, Default)]
pub struct OpeningCancellation(Arc<AtomicBool>);

#[cfg(feature = "host-audio")]
thread_local! {
    static OPENING: RefCell<Option<OpeningCancellation>> = const { RefCell::new(None) };
}

#[cfg(feature = "host-audio")]
impl OpeningCancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    pub(crate) fn run<T>(&self, task: impl FnOnce() -> T) -> T {
        struct Restore(Option<OpeningCancellation>);
        impl Drop for Restore {
            fn drop(&mut self) {
                OPENING.replace(self.0.take());
            }
        }
        let _restore = Restore(OPENING.replace(Some(self.clone())));
        task()
    }
}

#[cfg(feature = "host-audio")]
pub(crate) fn check() -> io::Result<()> {
    if OPENING.with_borrow(|opening| opening.as_ref().is_some_and(OpeningCancellation::cancelled)) {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "editor opening cancelled",
        ))
    } else {
        Ok(())
    }
}

/// Installed executables and their media tools move together. A contributor
/// build without a bundled tool keeps resolving it through the shell PATH.
pub(crate) fn tool_path(executable: &Path, name: &str, fallback: &str) -> io::Result<PathBuf> {
    // Follow the executable through launch symlinks. A still-running binary
    // may already have been replaced or removed by a contributor rebuild.
    let resolved = match executable.canonicalize() {
        Ok(path) => Some(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let runtime = resolved
        .as_deref()
        .unwrap_or(executable)
        .parent()
        .ok_or_else(|| io::Error::other("locate media tools beside the native executable"))?;
    let bundled = runtime.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if runtime.join("nothing-runtime.json").try_exists()? || bundled.try_exists()? {
        Ok(bundled)
    } else {
        Ok(PathBuf::from(fallback))
    }
}

pub(crate) fn tool(name: &str, fallback: &str) -> io::Result<Command> {
    let executable = std::env::current_exe()?;
    Ok(Command::new(tool_path(&executable, name, fallback)?))
}

pub(crate) fn output(command: &mut Command) -> io::Result<Output> {
    #[cfg(feature = "host-audio")]
    if OPENING.with_borrow(Option::is_some) {
        check()?;
        return wait(
            command
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?,
        );
    }
    command.output()
}

pub(crate) fn wait(child: Child) -> io::Result<Output> {
    #[cfg(feature = "host-audio")]
    if let Some(cancel) = OPENING.with_borrow(Clone::clone) {
        return wait_cancellable(child, || cancel.cancelled());
    }
    child.wait_with_output()
}

#[cfg(feature = "host-audio")]
fn wait_cancellable(mut child: Child, cancelled: impl Fn() -> bool) -> io::Result<Output> {
    fn drain(mut stream: impl Read) -> io::Result<Vec<u8>> {
        let mut result = Vec::new();
        stream.read_to_end(&mut result)?;
        Ok(result)
    }
    drop(child.stdin.take());
    thread::scope(|scope| {
        let stdout = child
            .stdout
            .take()
            .map(|stream| scope.spawn(move || drain(stream)));
        let stderr = child
            .stderr
            .take()
            .map(|stream| scope.spawn(move || drain(stream)));
        let status = loop {
            if cancelled() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "editor opening cancelled",
                ));
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => thread::sleep(Duration::from_millis(5)),
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(error);
                }
            }
        };
        let stdout = stdout.map_or_else(
            || Ok(Vec::new()),
            |reader| reader.join().expect("media stdout reader"),
        )?;
        let stderr = stderr.map_or_else(
            || Ok(Vec::new()),
            |reader| reader.join().expect("media stderr reader"),
        )?;
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    })
}

/// Keep kill and reap ownership off the thread reading probe records. Closing
/// an opening can then interrupt a stalled producer while its reader waits.
#[cfg(all(feature = "host-audio", feature = "native-decode"))]
pub(crate) struct StreamingProbe {
    stop: OpeningCancellation,
    worker: Option<thread::JoinHandle<io::Result<Output>>>,
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
impl StreamingProbe {
    pub(crate) fn spawn(command: &mut Command) -> io::Result<(Self, ChildStdout)> {
        check()?;
        let opening = OPENING.with_borrow(Clone::clone);
        let stop = OpeningCancellation::default();
        let child_stop = stop.clone();
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdout = child.stdout.take().expect("piped probe stdout");
        // Spawn can fail after the subprocess starts. Keep a reclaimable owner
        // until the supervisor takes the child.
        let pending = Arc::new(std::sync::Mutex::new(Some(child)));
        let worker_child = Arc::clone(&pending);
        let worker = match thread::Builder::new()
            .name("media-probe-wait".into())
            .spawn(move || {
                let child = worker_child.lock().unwrap().take().expect("probe child");
                wait_cancellable(child, || {
                    child_stop.cancelled()
                        || opening.as_ref().is_some_and(OpeningCancellation::cancelled)
                })
            }) {
            Ok(worker) => worker,
            Err(error) => {
                let mut child = pending
                    .lock()
                    .unwrap()
                    .take()
                    .expect("unclaimed probe child");
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        Ok((
            Self {
                stop,
                worker: Some(worker),
            },
            stdout,
        ))
    }

    pub(crate) fn finish(mut self) -> io::Result<Output> {
        self.worker
            .take()
            .expect("active probe supervisor")
            .join()
            .map_err(|_| io::Error::other("probe supervisor stopped"))?
    }
}

#[cfg(all(feature = "host-audio", feature = "native-decode"))]
impl Drop for StreamingProbe {
    fn drop(&mut self) {
        self.stop.cancel();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_tools_resolve_beside_the_program() -> io::Result<()> {
        let runtime = tempfile::tempdir()?;
        let executable = runtime.path().join("nothing");
        let tool = runtime.path().join(format!(
            "ffmpeg-nothing-export{}",
            std::env::consts::EXE_SUFFIX
        ));
        let resolve = || tool_path(&executable, "ffmpeg-nothing-export", "ffmpeg");
        assert_eq!(resolve()?, Path::new("ffmpeg"));

        std::fs::write(&tool, [])?;
        assert_eq!(resolve()?, tool);

        std::fs::remove_file(&tool)?;
        std::fs::write(runtime.path().join("nothing-runtime.json"), b"{}")?;
        assert_eq!(resolve()?, tool);
        Ok(())
    }
}

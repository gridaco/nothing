use anyhow::{Context, Result, ensure};
use std::{fs, io::Write, path::Path};

/// Serialize cooperating writers and check the baseline immediately before publishing.
pub(crate) fn write_document(
    file: &Path,
    baseline: &[u8],
    bytes: &[u8],
    verify_inputs: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let parent = file.parent().context("missing project directory")?;
    let mut lock_name = file
        .file_name()
        .context("missing project name")?
        .to_os_string();
    lock_name.push(".lock");
    let lock = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(parent.join(lock_name))?;
    lock.lock()?;
    let pending = if bytes != baseline {
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.as_file()
            .set_permissions(fs::metadata(file)?.permissions())?;
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        Some(temp)
    } else {
        None
    };
    verify_inputs()?;
    ensure!(
        fs::read(file)? == baseline,
        "project changed on disk; reload before saving"
    );
    if let Some(temp) = pending {
        temp.persist(file)?;
    }
    Ok(())
}

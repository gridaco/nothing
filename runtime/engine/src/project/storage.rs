use anyhow::{Context, Result, ensure};
use std::{fs, io::Write, path::Path};
use tempfile::NamedTempFile;

/// A file to fill before it gets its name in this folder. Whoever may read any
/// other new file there may read it, too. A plain temporary file is private.
pub(crate) fn staged_in(folder: &Path) -> std::io::Result<NamedTempFile> {
    // The system leaves out what this user's new files don't allow.
    #[cfg(unix)]
    return tempfile::Builder::new()
        .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666))
        .tempfile_in(folder);
    #[cfg(not(unix))]
    NamedTempFile::new_in(folder)
}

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
        let mut temp = NamedTempFile::new_in(parent)?;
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

/// Write a file that is not there yet, whole or not at all.
pub(crate) fn create_document(file: &Path, bytes: &[u8]) -> Result<()> {
    let folder = file.parent().context("a file has a folder")?;
    let mut pending = staged_in(folder)?;
    pending.write_all(bytes)?;
    pending.as_file().sync_all()?;
    pending.persist_noclobber(file)?;
    Ok(())
}

#[test]
fn who_can_read_a_new_file_can_read_ours() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let [new, ours] = ["new", "ours"].map(|name| folder.path().join(name));
    let permissions = |file: &Path| fs::metadata(file).map(|file| file.permissions());
    fs::write(&new, "")?;
    create_document(&ours, b"a word")?;
    assert_eq!(permissions(&ours)?, permissions(&new)?);

    // One that was there stays as open or closed as its owner made it.
    let mut closed = permissions(&ours)?;
    closed.set_readonly(true);
    fs::set_permissions(&ours, closed.clone())?;
    write_document(&ours, b"a word", b"two words", || Ok(()))?;
    assert_eq!(permissions(&ours)?, closed);
    assert_eq!(fs::read(&ours)?, b"two words");
    Ok(())
}

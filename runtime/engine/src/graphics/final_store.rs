//! Finished path-traced pictures of a spatial group, by the identity of everything that made them.
//! A picture found here is the Final; a scene whose picture is missing is drawn as Draft and
//! leaves a request behind for whoever can render it.
use super::spatial::PathTrace;
use anyhow::{Context, Result, ensure};
use std::collections::{HashMap, VecDeque};
use std::hash::Hasher;
use std::path::PathBuf;
use std::sync::Arc;

/// Bump when the meaning of a stored picture changes.
const FORMAT: u64 = 3;
/// Frozen disk namespace for existing Cycles pictures. N3 additionally keys
/// the renderer revision into the in-memory key, which reaches disk too.
pub(crate) const TRACER: &str = "cycles 5.3.0, cycles-rs bridge 3";
const MAGIC: &[u8; 8] = b"NTFINAL3";
/// Number of masks following the color. This version writes only the color.
const MASKS: u32 = 0;
/// The bytes before the color.
const HEADER: usize = 20;
const MEMORY_BUDGET: usize = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct FinalKey(pub u64);

impl FinalKey {
    /// The disk format and tracer version invalidate derived pictures without
    /// changing the sample pattern of an existing film.
    fn filename(self) -> String {
        let mut hash = StableHasher(0xcbf29ce484222325);
        hash.write_u64(FORMAT);
        hash.write(TRACER.as_bytes());
        hash.write_u64(self.0);
        format!("{:016x}.nothing-final", hash.finish())
    }
}

/// FNV-1a over the picture inputs. The low bits also seed Cycles.
pub(crate) struct StableHasher(u64);

impl StableHasher {
    pub(crate) fn new() -> Self {
        // Freeze the initial state used for sampling in the second store
        // format. Changing it also changes mesh digests and every rendered frame.
        Self(0x5d3e1cd233b149d3)
    }
}

impl Hasher for StableHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// The spatial group as the 2D stack receives it.
pub(crate) struct FinalPicture {
    pub size: [u32; 2],
    /// Premultiplied, sRGB-encoded RGBA8, top row first: the bytes of the resolved group texture.
    pub rgba: Vec<u8>,
}

/// Incomplete colour for one interactive composite. It cannot be written to the Final store.
pub(crate) struct ProgressivePicture {
    pub key: FinalKey,
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
}

// Only a build with a path tracer reads a request.
#[cfg_attr(not(any(feature = "cycles", nothing_n3)), allow(dead_code))]
pub(crate) struct FinalSurface {
    pub slot: String,
    pub texture: wgpu::Texture,
    pub role: super::spatial::SurfaceRole,
    pub emission: f32,
    pub glow: f32,
}

// Only a build with a path tracer reads a request.
#[cfg_attr(not(any(feature = "cycles", nothing_n3)), allow(dead_code))]
pub(crate) struct FinalModel {
    pub mesh: (PathBuf, String),
    /// Geometry made by the painter for an internal artwork plane.
    #[cfg(nothing_n3)]
    pub inline: Option<Arc<nothing_spatial::Mesh>>,
    /// Identity of the mesh's content: the same path can come to hold another mesh.
    pub content: u64,
    pub position: [f32; 3],
    pub rotation_degrees: [f32; 3],
    pub parts: Vec<(String, [f32; 3])>,
    pub surfaces: Vec<FinalSurface>,
}

// Only a build with a path tracer reads a request.
#[cfg_attr(not(any(feature = "cycles", nothing_n3)), allow(dead_code))]
pub(crate) struct FinalRect {
    pub center: [f32; 3],
    pub edge_u: [f32; 3],
    pub edge_v: [f32; 3],
    pub radiance: [f32; 3],
}

/// One evaluated instant of a path-traced scene: everything a renderer needs, and nothing that
/// refers back to the timeline.
#[cfg_attr(not(any(feature = "cycles", nothing_n3)), allow(dead_code))]
pub(crate) struct FinalRequest {
    pub key: FinalKey,
    pub size: [u32; 2],
    pub camera_position: [f32; 3],
    pub camera_rotation_degrees: [f32; 3],
    pub fov_y_degrees: f32,
    pub models: Vec<FinalModel>,
    pub rects: Vec<FinalRect>,
    pub ambient: [f32; 3],
    pub exposure_ev: f32,
    pub recipe: PathTrace,
}

#[derive(Default)]
pub(crate) struct FinalStore {
    pictures: HashMap<FinalKey, Arc<FinalPicture>>,
    order: VecDeque<FinalKey>,
    bytes: usize,
    pending: Vec<FinalRequest>,
    directory: Option<PathBuf>,
    /// The most the directory may hold, and what it holds now once that has been measured.
    budget: u64,
    stored: Option<u64>,
}

impl FinalStore {
    pub(crate) fn pinned_copy(&self) -> Self {
        Self {
            pictures: self.pictures.clone(),
            order: self.order.clone(),
            bytes: self.bytes,
            pending: Vec::new(),
            directory: self.directory.clone(),
            budget: self.budget,
            stored: self.stored,
        }
    }

    /// Keep finished pictures on disk as well, so they survive the process and a new revision.
    /// The pictures used longest ago are deleted once the directory outgrows its budget.
    pub(crate) fn persist_in(&mut self, directory: PathBuf, budget: u64) -> Result<()> {
        std::fs::create_dir_all(&directory)
            .with_context(|| format!("create final store {}", directory.display()))?;
        self.directory = Some(directory);
        self.budget = budget;
        self.stored = None;
        Ok(())
    }

    /// Delete the pictures used longest ago until the directory is a tenth under its budget.
    /// Another process may be deleting too; a picture that disappears is only traced again.
    fn evict(&mut self, added: u64) {
        let Some(directory) = &self.directory else {
            return;
        };
        let budget = self.budget;
        if let Some(stored) = &mut self.stored {
            *stored += added;
            if *stored <= budget {
                return;
            }
        }
        let Ok(entries) = std::fs::read_dir(directory) else {
            return;
        };
        let mut files: Vec<_> = entries
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                let data = std::fs::metadata(&path).ok()?;
                (path.extension()? == "nothing-final").then_some((
                    data.modified().ok()?,
                    data.len(),
                    path,
                ))
            })
            .collect();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        if total > budget {
            files.sort();
            for (_, size, path) in files {
                if total <= budget - budget / 10 {
                    break;
                }
                if std::fs::remove_file(path).is_ok() {
                    total -= size;
                }
            }
        }
        self.stored = Some(total);
    }

    fn path(&self, key: FinalKey) -> Option<PathBuf> {
        self.directory.as_ref().map(|d| d.join(key.filename()))
    }

    /// The picture for `key`, provided it has the size its scene asks for. A file is only
    /// trusted as far as it fits the request.
    pub(crate) fn get(&mut self, key: FinalKey, size: [u32; 2]) -> Option<Arc<FinalPicture>> {
        let fits = |p: &FinalPicture| p.size == size;
        if let Some(picture) = self.pictures.get(&key) {
            return fits(picture).then(|| Arc::clone(picture));
        }
        let path = self.path(key)?;
        let picture = Arc::new(read(&path).ok().filter(fits)?);
        // Mark the use, so eviction keeps what is still being looked at.
        if let Ok(file) = std::fs::File::options().write(true).open(&path) {
            let _ = file.set_modified(std::time::SystemTime::now());
        }
        self.remember(key, Arc::clone(&picture));
        Some(picture)
    }

    fn remember(&mut self, key: FinalKey, picture: Arc<FinalPicture>) {
        let size = picture.rgba.len();
        while self.bytes + size > MEMORY_BUDGET {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(p) = self.pictures.remove(&old) {
                self.bytes -= p.rgba.len();
            }
        }
        if self.pictures.insert(key, picture).is_none() {
            self.order.push_back(key);
            self.bytes += size;
        }
    }

    pub(crate) fn insert(&mut self, key: FinalKey, picture: FinalPicture) -> Result<()> {
        if let Some(path) = self.path(key) {
            self.evict(write(&path, &picture)?);
        }
        self.remember(key, Arc::new(picture));
        Ok(())
    }

    /// A scene was drawn as Draft because its Final is missing.
    pub(crate) fn want(&mut self, request: FinalRequest) {
        if !self.pending.iter().any(|p| p.key == request.key) {
            // A host that only draws Drafts never collects these; keep the newest few.
            if self.pending.len() == 8 {
                self.pending.remove(0);
            }
            self.pending.push(request);
        }
    }

    pub(crate) fn take_pending(&mut self) -> Vec<FinalRequest> {
        std::mem::take(&mut self.pending)
    }
}

/// Returns the number of bytes stored.
fn write(path: &PathBuf, picture: &FinalPicture) -> Result<u64> {
    let mut bytes = Vec::with_capacity(picture.rgba.len() + HEADER);
    bytes.extend_from_slice(MAGIC);
    for value in [picture.size[0], picture.size[1], MASKS] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&picture.rgba);
    // Write beside the destination and rename, so a reader never sees a partial picture.
    // Every write has its own partial file; two engines may finish the same picture at once.
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let partial = path.with_extension(format!(
        "{}-{}.partial",
        std::process::id(),
        WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::write(&partial, &bytes).with_context(|| format!("write {}", partial.display()))?;
    std::fs::rename(&partial, path).with_context(|| format!("store {}", path.display()))?;
    Ok(bytes.len() as u64)
}

fn read(path: &PathBuf) -> Result<FinalPicture> {
    let bytes = std::fs::read(path)?;
    ensure!(
        bytes.len() >= HEADER && &bytes[..8] == MAGIC,
        "not a final picture"
    );
    let field = |i: usize| u32::from_le_bytes(bytes[8 + i * 4..12 + i * 4].try_into().unwrap());
    let size = [field(0), field(1)];
    // The header is not trusted: sizes that overflow are simply not this file's length.
    let length = (size[0] as usize)
        .checked_mul(size[1] as usize)
        .filter(|&pixels| pixels > 0)
        .and_then(|pixels| pixels.checked_mul(4))
        .and_then(|body| body.checked_add(HEADER));
    ensure!(
        field(2) == MASKS && length == Some(bytes.len()),
        "final picture has an unexpected length"
    );
    Ok(FinalPicture {
        size,
        rgba: bytes[HEADER..].to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_round_trip_through_disk_and_keys_are_stable() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let mut store = FinalStore::default();
        store.persist_in(directory.path().to_path_buf(), 1 << 20)?;
        let key = FinalKey(0x1234);
        assert!(store.get(key, [2, 1]).is_none());
        store.insert(
            key,
            FinalPicture {
                size: [2, 1],
                rgba: vec![1, 2, 3, 4, 5, 6, 7, 8],
            },
        )?;
        // A new store over the same directory finds the picture without having rendered it.
        let mut reopened = FinalStore::default();
        reopened.persist_in(directory.path().to_path_buf(), 1 << 20)?;
        // A picture of another size is not the one a scene asks for.
        assert!(reopened.get(key, [1, 2]).is_none());
        let picture = reopened.get(key, [2, 1]).context("stored picture")?;
        assert_eq!(picture.size, [2, 1]);
        assert_eq!(picture.rgba, [1, 2, 3, 4, 5, 6, 7, 8]);
        // A header that lies about what follows is rejected, not followed.
        let lying = directory.path().join(FinalKey(0x99).filename());
        for fields in [[0x8000_0000u32, 0x8000_0000, 0], [1, 1, 1], [1, 2, 0]] {
            let mut bytes = MAGIC.to_vec();
            for field in fields {
                bytes.extend_from_slice(&field.to_le_bytes());
            }
            bytes.extend_from_slice(&[7; 5]);
            std::fs::write(&lying, bytes)?;
            assert!(read(&lying).is_err(), "{fields:?}");
        }
        // The scene digest survives disk format changes. Only the filename
        // should change on a FORMAT or TRACER bump.
        let mut a = StableHasher::new();
        a.write(b"scene");
        assert_eq!(a.finish(), 0xc5297a94d30ac431);
        assert_eq!(
            FinalKey(a.finish()).filename(),
            "e7317037aec2d206.nothing-final"
        );
        Ok(())
    }

    #[test]
    fn a_budgeted_store_deletes_the_pictures_used_longest_ago() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let picture = || FinalPicture {
            size: [5, 4],
            rgba: vec![7; 80],
        };
        // Each file is 100 bytes; four fit.
        let mut store = FinalStore::default();
        store.persist_in(directory.path().to_path_buf(), 400)?;
        let age = |key: u64, seconds: u64| -> Result<()> {
            let path = directory.path().join(FinalKey(key).filename());
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(seconds);
            Ok(std::fs::File::options()
                .write(true)
                .open(path)?
                .set_modified(then)?)
        };
        for key in 1..=4 {
            store.insert(FinalKey(key), picture())?;
            age(key, 100 - key)?;
        }
        // A second process reads the oldest picture, which marks it as used.
        let mut reader = FinalStore::default();
        reader.persist_in(directory.path().to_path_buf(), 400)?;
        assert!(reader.get(FinalKey(1), [5, 4]).is_some());
        store.insert(FinalKey(5), picture())?;
        let mut left: Vec<_> = std::fs::read_dir(directory.path())?
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        left.sort();
        let mut expected = [1, 4, 5].map(|key| FinalKey(key).filename());
        expected.sort();
        assert_eq!(left, expected);
        // What this process still holds in memory is unaffected; the deleted file is a miss
        // only for a process that never read it.
        assert!(reader.get(FinalKey(2), [5, 4]).is_none());
        Ok(())
    }
}

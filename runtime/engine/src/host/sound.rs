//! Playback and timeline audition read the same 48 kHz mix as offline export.
//! Only the feeder seeks or reads the spool. Generation-tagged blocks keep old
//! sound out of the callback when the cue changes.
use crate::{Project, export};
use anyhow::{Context, Result, ensure};
use sdl2::{
    AudioSubsystem,
    audio::{AudioCallback, AudioDevice, AudioSpecDesired},
};
use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    thread,
};

const CHANNELS: usize = 2;
const FRAME_BYTES: usize = CHANNELS * size_of::<f32>();
const BLOCK_FRAMES: usize = 1024;
const PEAKS: usize = 1536;
const MONITOR_GAIN: f32 = 0.25;
const AUDITION_SAMPLES: u64 = 80 * export::SAMPLE_RATE as u64 / 1000;
const AUDITION_FADE_SAMPLES: u64 = 3 * export::SAMPLE_RATE as u64 / 1000;

#[derive(Clone)]
pub struct PreparedSound {
    // The accepted mix may be opened independently by playback and export.
    mix: Option<Arc<tempfile::TempDir>>,
    frames: u64,
    pub peaks: Arc<[f32]>,
    /// Samples each source of the accepted mix can supply.
    pub(crate) sources: Arc<std::collections::HashMap<PathBuf, u64>>,
    /// The peaks of each sound of the project, in its order, from 0 to 255.
    pub(crate) waveforms: Arc<[Vec<u8>]>,
}

const MIX_FILENAME: &str = "timeline.f32le";

impl PreparedSound {
    pub(super) fn prepare(project: &Project, preparations: &AtomicU64) -> Result<Self> {
        let frames = export::sample_boundary(project.fps, project.duration()?)?;
        if project.audio.is_empty() {
            return Ok(Self {
                mix: None,
                frames,
                peaks: Arc::from([]),
                sources: Arc::default(),
                waveforms: Arc::from([]),
            });
        }
        let byte_len = frames
            .checked_mul(FRAME_BYTES as u64)
            .context("timeline audio exceeds file offsets")?;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join(MIX_FILENAME);
        let export::Mix { sources, waveforms } = export::write_pcm(project, &path)?;
        let mut file = File::open(&path)?;
        ensure!(
            file.metadata()?.len() == byte_len,
            "mixed audio length changed"
        );
        let peaks = waveform(&mut file, frames)?;
        preparations.fetch_add(1, Ordering::Relaxed);
        Ok(Self {
            mix: Some(Arc::new(dir)),
            frames,
            peaks: peaks.into(),
            sources: Arc::new(sources),
            waveforms: waveforms
                .into_iter()
                .map(|peaks| {
                    let level = |peak: &f32| (peak.min(1.) * 255.).round() as u8;
                    peaks.iter().map(level).collect()
                })
                .collect(),
        })
    }

    pub(crate) fn mix_path(&self) -> Option<PathBuf> {
        self.mix.as_ref().map(|mix| mix.path().join(MIX_FILENAME))
    }

    pub(super) fn can_audition(&self, sample: u64) -> bool {
        self.mix.is_some() && sample < self.frames
    }
}

fn waveform(file: &mut File, frames: u64) -> Result<Vec<f32>> {
    let bins = frames.min(PEAKS as u64);
    let mut peaks = Vec::with_capacity(bins as usize);
    let mut reader = BufReader::new(file);
    let mut bytes = [0u8; BLOCK_FRAMES * FRAME_BYTES];
    let mut pos = 0;
    for bin in 0..bins {
        let end = (u128::from(frames) * u128::from(bin + 1) / u128::from(bins)) as u64;
        let mut peak = 0.0f32;
        while pos < end {
            let n = (end - pos).min(BLOCK_FRAMES as u64) as usize;
            let data = &mut bytes[..n * FRAME_BYTES];
            reader.read_exact(data)?;
            for sample in data.as_chunks::<4>().0 {
                peak = peak.max(f32::from_le_bytes(*sample).abs());
            }
            pos += n as u64;
        }
        peaks.push(peak);
    }
    Ok(peaks)
}

#[derive(Clone, Copy)]
struct Cue {
    generation: u64,
    sample: u64,
    audition: Option<Audition>,
}

#[derive(Clone, Copy)]
struct Audition {
    start: u64,
    end: u64,
}

impl Audition {
    fn new(start: u64, total: u64) -> Self {
        Self {
            start,
            end: start.saturating_add(AUDITION_SAMPLES).min(total),
        }
    }

    fn gain_at(self, sample: u64) -> f32 {
        let edge = (sample - self.start).min(self.end - 1 - sample);
        edge.min(AUDITION_FADE_SAMPLES) as f32 / AUDITION_FADE_SAMPLES as f32
    }
}

struct Block {
    generation: u64,
    bytes: [u8; BLOCK_FRAMES * FRAME_BYTES],
    frames: usize,
}

#[derive(Default)]
struct Clock {
    sample: AtomicU64,
    // Exclusive PCM boundary granted by the latest presented picture.
    picture_limit: AtomicU64,
    held_samples: AtomicU64,
    audition_finished: AtomicBool,
    levels: AudioLevels,
}

/// The callback is the sole publisher. A pull clears both channels in one
/// atomic operation, so left and right always cover the same interval.
#[derive(Default)]
struct AudioLevels(AtomicU64);

impl AudioLevels {
    fn publish(&self, samples: &[f32]) {
        let mut peaks = [0.0_f32; CHANNELS];
        for &[left, right] in samples.as_chunks::<CHANNELS>().0 {
            peaks[0] = peaks[0].max(left.abs());
            peaks[1] = peaks[1].max(right.abs());
        }
        if peaks == [0.0; CHANNELS] {
            return;
        }

        // Nonnegative f32 amplitudes have the same order as their bit patterns.
        let [left, right] = peaks.map(f32::to_bits);
        let old = self.0.load(Ordering::Relaxed);
        let combined = Self::pack(left.max(old as u32), right.max((old >> u32::BITS) as u32));
        if self
            .0
            .compare_exchange(old, combined, Ordering::Relaxed, Ordering::Relaxed)
            .is_err()
        {
            // A pull cleared the old reading. This callback is the only writer
            // of nonzero amplitudes, so publish this buffer in the new interval.
            self.0.store(Self::pack(left, right), Ordering::Relaxed);
        }
    }

    fn take(&self) -> [f32; CHANNELS] {
        let peaks = self.0.swap(0, Ordering::Relaxed);
        [peaks as u32, (peaks >> u32::BITS) as u32].map(|bits| f32::from_bits(bits) / MONITOR_GAIN)
    }

    fn clear(&self) {
        self.0.store(0, Ordering::Relaxed);
    }

    fn pack(left: u32, right: u32) -> u64 {
        u64::from(left) | (u64::from(right) << u32::BITS)
    }
}

fn feed(mut file: File, total: u64, cues: Receiver<Cue>, output: SyncSender<Block>) -> Result<()> {
    while let Ok(mut cue) = cues.recv() {
        loop {
            // The receiver can be idle during a pause. Discard intermediate seeks.
            for next in cues.try_iter() {
                cue = next;
            }
            file.seek(SeekFrom::Start(cue.sample * FRAME_BYTES as u64))?;
            let mut cursor = cue.sample;
            let end = cue.audition.map_or(total, |audition| audition.end);
            let next = loop {
                if let Ok(next) = cues.try_recv() {
                    break Some(next);
                }
                if cursor >= end {
                    break None;
                }
                let frames = (end - cursor).min(BLOCK_FRAMES as u64) as usize;
                let mut block = Block {
                    generation: cue.generation,
                    bytes: [0; BLOCK_FRAMES * FRAME_BYTES],
                    frames,
                };
                file.read_exact(&mut block.bytes[..frames * FRAME_BYTES])?;
                if output.send(block).is_err() {
                    return Ok(());
                }
                cursor += frames as u64;
            };
            match next {
                Some(next) => cue = next,
                None => break,
            }
        }
    }
    Ok(())
}

struct Mixer {
    input: Receiver<Block>,
    current: Option<Block>,
    offset: usize,
    cue: Cue,
    total: u64,
    clock: Arc<Clock>,
    silent: bool,
    last_audition: [f32; CHANNELS],
    release: AuditionRelease,
    #[cfg(feature = "device-probe")]
    probe: Option<PlaybackProbe>,
}

// Only the SDL callback writes these counters. Read them once after parking.
#[cfg(feature = "device-probe")]
#[derive(Default)]
struct PlaybackProbe {
    delivered: u64,
    starved: u64,
    mute_monitor: bool,
}

#[derive(Default)]
struct AuditionRelease {
    from: [f32; CHANNELS],
    remaining: u64,
}

impl AuditionRelease {
    fn start(from: [f32; CHANNELS]) -> Self {
        let remaining = if from == [0.0; CHANNELS] {
            0
        } else {
            AUDITION_FADE_SAMPLES
        };
        Self { from, remaining }
    }

    fn add_to(&mut self, output: &mut [f32]) {
        for frame in output
            .chunks_exact_mut(CHANNELS)
            .take(self.remaining as usize)
        {
            self.remaining -= 1;
            let gain = self.remaining as f32 / AUDITION_FADE_SAMPLES as f32;
            for (sample, last) in frame.iter_mut().zip(self.from) {
                *sample += last * gain;
            }
        }
    }
}

impl Mixer {
    fn new(input: Receiver<Block>, total: u64, clock: Arc<Clock>, silent: bool) -> Self {
        Self {
            input,
            current: None,
            offset: 0,
            cue: Cue {
                generation: 0,
                sample: 0,
                audition: None,
            },
            total,
            clock,
            silent,
            last_audition: [0.0; CHANNELS],
            release: AuditionRelease::default(),
            #[cfg(feature = "device-probe")]
            probe: None,
        }
    }

    fn seek(&mut self, cue: Cue) {
        self.current = None;
        self.offset = 0;
        self.cue = cue;
        if cue.audition.is_some() {
            // Only the latest PCM is eligible to play. A short release from the
            // last emitted sample smooths an interrupted snippet.
            self.release = AuditionRelease::start(self.last_audition);
            self.clock.audition_finished.store(false, Ordering::Release);
        } else {
            self.clear_audition();
            self.clock.sample.store(cue.sample, Ordering::Release);
        }
    }

    fn stop_audition(&mut self) {
        if let Some(audition) = &mut self.cue.audition
            && self.cue.sample < audition.end
        {
            audition.end = self.cue.sample;
            self.current = None;
            self.release = AuditionRelease::start(self.last_audition);
        }
    }

    fn clear_audition(&mut self) {
        self.cue.audition = None;
        self.last_audition = [0.0; CHANNELS];
        self.release = AuditionRelease::default();
    }
}

impl AudioCallback for Mixer {
    type Channel = f32;
    fn callback(&mut self, out: &mut [f32]) {
        // SDL requests a new block after the previous one. Publish the start of
        // this block, including the exclusive end after a short final callback.
        out.fill(0.);
        let limit = if let Some(audition) = self.cue.audition {
            audition.end
        } else {
            self.clock.sample.store(self.cue.sample, Ordering::Release);
            self.clock
                .picture_limit
                .load(Ordering::Acquire)
                .min(self.total)
        };
        let requested = out.len() / CHANNELS;
        let available = limit.saturating_sub(self.cue.sample).min(requested as u64) as usize;
        let audition_idle =
            self.cue.audition.is_some() && self.cue.sample == limit && self.release.remaining == 0;
        let mut written = if self.silent { available } else { 0 };
        while written < available {
            if self.current.is_none() {
                let Ok(block) = self.input.try_recv() else {
                    break;
                };
                if block.generation != self.cue.generation {
                    continue;
                }
                self.current = Some(block);
                self.offset = 0;
            }
            let block = self.current.as_ref().unwrap();
            let count = (block.frames - self.offset).min(available - written);
            let data = &block.bytes[self.offset * FRAME_BYTES..(self.offset + count) * FRAME_BYTES];
            let output = &mut out[written * CHANNELS..(written + count) * CHANNELS];
            for (dst, src) in output.iter_mut().zip(data.as_chunks::<4>().0) {
                *dst = f32::from_le_bytes(*src) * MONITOR_GAIN;
            }
            if let Some(audition) = self.cue.audition {
                let start = self.cue.sample + written as u64;
                for (frame, channels) in output.chunks_exact_mut(CHANNELS).enumerate() {
                    let gain = audition.gain_at(start + frame as u64);
                    for sample in channels {
                        *sample *= gain;
                    }
                }
            }
            self.offset += count;
            written += count;
            if self.offset == block.frames {
                self.current = None;
            }
        }
        self.cue.sample += written as u64;
        if self.cue.audition.is_some() {
            self.release.add_to(out);
            if let Some(last) = out.rchunks_exact(CHANNELS).next() {
                self.last_audition.copy_from_slice(last);
            }
            // The previous buffer's tail has played when SDL asks for silence.
            if audition_idle {
                self.clock.audition_finished.store(true, Ordering::Release);
            }
        } else if self.cue.sample == limit && limit < self.total && written < requested {
            // Silence already fills the tail. The next callback resumes the
            // current PCM block at its first unplayed sample when the limit moves.
            self.clock
                .held_samples
                .fetch_add((requested - written) as u64, Ordering::Relaxed);
        }
        if !self.silent {
            self.clock.levels.publish(out);
        }
        #[cfg(feature = "device-probe")]
        if let Some(probe) = &mut self.probe {
            if self.cue.audition.is_none() {
                probe.delivered += written as u64;
                // Only count permitted frames missing from the feeder. The
                // picture limit and the final callback can both pad a block.
                probe.starved += (available - written) as u64;
            }
            if probe.mute_monitor {
                out.fill(0.);
            }
        }
    }
}

struct Feeder {
    cues: Option<Sender<Cue>>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Drop for Feeder {
    fn drop(&mut self) {
        self.cues.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub struct Sound {
    // Close SDL and its block receiver before joining a potentially full feeder.
    device: AudioDevice<Mixer>,
    feeder: Feeder,
    clock: Arc<Clock>,
    failed: Arc<AtomicBool>,
    generation: u64,
    total: u64,
    auditioning: bool,
}

impl Sound {
    /// Enable measurement on a freshly opened device, before starting Play.
    #[cfg(feature = "device-probe")]
    pub fn begin_playback_probe(&mut self, mute_monitor: bool) {
        self.device.lock().probe = Some(PlaybackProbe {
            mute_monitor,
            ..Default::default()
        });
    }

    /// True when the callback advances the clock without reading a PCM mix.
    #[cfg(feature = "device-probe")]
    pub fn playback_uses_silence(&mut self) -> bool {
        self.device.lock().silent
    }

    /// Delivered and starved stereo sample frames since the probe began.
    #[cfg(feature = "device-probe")]
    pub fn playback_probe_counts(&mut self) -> Option<(u64, u64)> {
        self.device
            .lock()
            .probe
            .as_ref()
            .map(|p| (p.delivered, p.starved))
    }

    pub fn open(audio: &AudioSubsystem, prepared: &PreparedSound) -> Result<Self> {
        let total = prepared.frames;
        let file = prepared.mix_path().map(File::open).transpose()?;
        let silent = file.is_none();
        let (send_blocks, input) = mpsc::sync_channel(4);
        let clock = Arc::new(Clock::default());
        let device = audio
            .open_playback(
                None,
                &AudioSpecDesired {
                    freq: Some(export::SAMPLE_RATE as i32),
                    channels: Some(CHANNELS as u8),
                    samples: Some(256),
                },
                |_| Mixer::new(input, total, Arc::clone(&clock), silent),
            )
            .map_err(anyhow::Error::msg)
            .context("open the default audio output")?;
        ensure!(
            device.spec().freq == export::SAMPLE_RATE as i32
                && device.spec().channels == CHANNELS as u8,
            "audio device did not provide 48 kHz stereo"
        );
        let failed = Arc::new(AtomicBool::new(false));
        let mut feeder = Feeder {
            cues: None,
            worker: None,
        };
        if let Some(file) = file {
            let (cues, commands) = mpsc::channel();
            let signal = Arc::clone(&failed);
            feeder.worker = Some(thread::Builder::new().name("player-audio".into()).spawn(
                move || {
                    if let Err(error) = feed(file, total, commands, send_blocks) {
                        eprintln!("Playback audio spool: {error:#}");
                        signal.store(true, Ordering::Release);
                    }
                },
            )?);
            feeder.cues = Some(cues);
        }
        Ok(Self {
            device,
            feeder,
            clock,
            failed,
            generation: 0,
            total,
            auditioning: false,
        })
    }

    pub fn pause(&mut self) {
        self.pause_device();
        self.clear_audio_levels();
    }

    fn pause_device(&mut self) {
        self.device.pause();
        if self.auditioning {
            self.device.lock().clear_audition();
        }
        self.auditioning = false;
    }

    pub fn play_from(&mut self, sample: u64) {
        // The controller clears levels for a new run. Re-cueing a pass keeps them.
        self.pause_device();
        self.set_cue(sample.min(self.total), None);
        self.device.resume();
    }

    pub(super) fn audition_from(&mut self, sample: u64) -> Result<()> {
        self.check()?;
        self.set_cue(sample, Some(Audition::new(sample, self.total)));
        if !self.auditioning {
            self.auditioning = true;
            self.device.resume();
        }
        Ok(())
    }

    pub(super) fn stop_audition(&mut self) {
        if self.auditioning {
            self.device.lock().stop_audition();
        }
    }

    pub(super) fn retire_audition(&mut self) {
        if self.auditioning
            && (self.clock.audition_finished.load(Ordering::Acquire)
                || self.failed.load(Ordering::Acquire))
        {
            // Keep the peak of a short skim until its next meter pull.
            self.pause_device();
        }
    }

    fn set_cue(&mut self, sample: u64, audition: Option<Audition>) {
        self.generation = self.generation.wrapping_add(1);
        let cue = Cue {
            generation: self.generation,
            sample,
            audition,
        };
        self.device.lock().seek(cue);
        if let Some(sender) = &self.feeder.cues {
            let _ = sender.send(cue);
        }
    }

    pub fn current_sample(&self) -> u64 {
        self.clock.sample.load(Ordering::Acquire)
    }

    pub fn allow_through(&self, end: u64) {
        self.clock.picture_limit.store(end, Ordering::Release);
    }

    pub fn picture_hold_samples(&self) -> u64 {
        self.clock.held_samples.load(Ordering::Relaxed)
    }

    pub(super) fn take_audio_levels(&self) -> [f32; CHANNELS] {
        self.clock.levels.take()
    }

    pub(super) fn clear_audio_levels(&self) {
        self.clock.levels.clear();
    }

    pub fn check(&self) -> Result<()> {
        ensure!(
            !self.failed.load(Ordering::Acquire),
            "could not read the prepared audio mix"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn audio_levels_drain_stereo_sample_peaks_before_monitor_gain() {
        let levels = AudioLevels::default();
        assert_eq!(levels.take(), [0.0; CHANNELS]);
        levels.publish(&[-0.75, 0.12, 0.3, -0.2].map(|sample| sample * MONITOR_GAIN));
        levels.publish(&[0.1, -0.625].map(|sample| sample * MONITOR_GAIN));
        assert_eq!(levels.take(), [0.75, 0.625]);
        levels.publish(&[0.0; 4]);
        assert_eq!(levels.take(), [0.0; CHANNELS]);
        levels.publish(&[MONITOR_GAIN; CHANNELS]);
        levels.clear();
        assert_eq!(levels.take(), [0.0; CHANNELS]);
    }

    #[test]
    fn seeks_skip_stale_blocks_and_hold_until_samples_arrive() -> Result<()> {
        let (tx, input) = mpsc::sync_channel(4);
        let clock = Arc::new(Clock::default());
        clock.picture_limit.store(6, Ordering::Relaxed);
        let mut mixer = Mixer::new(input, 6, Arc::clone(&clock), false);
        let mut stale = Block {
            generation: 0,
            frames: 4,
            bytes: [0; BLOCK_FRAMES * FRAME_BYTES],
        };
        stale.bytes[..4].copy_from_slice(&0.75f32.to_le_bytes());
        tx.send(stale)?;
        mixer.seek(Cue {
            generation: 1,
            sample: 4,
            audition: None,
        });
        let mut out = [1.; 8];
        mixer.callback(&mut out);
        assert_eq!(out, [0.; 8]);
        assert_eq!(clock.sample.load(Ordering::Acquire), 4);
        assert_eq!(clock.levels.take(), [0.0; CHANNELS]);
        let mut last = Block {
            generation: 1,
            frames: 2,
            bytes: [0; BLOCK_FRAMES * FRAME_BYTES],
        };
        for (dst, v) in last.bytes[..16]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip([0.4f32, -0.8, 0.2, -0.6])
        {
            *dst = v.to_le_bytes();
        }
        tx.send(last)?;
        mixer.callback(&mut out);
        assert_eq!(
            out,
            [
                0.4 * MONITOR_GAIN,
                -0.8 * MONITOR_GAIN,
                0.2 * MONITOR_GAIN,
                -0.6 * MONITOR_GAIN,
                0.,
                0.,
                0.,
                0.
            ]
        );
        mixer.callback(&mut out);
        assert_eq!(clock.sample.load(Ordering::Acquire), 6);
        assert_eq!(out, [0.; 8]);
        assert_eq!(clock.levels.take(), [0.4, 0.8]);
        assert_eq!(clock.levels.take(), [0.0; CHANNELS]);
        Ok(())
    }

    #[cfg(feature = "device-probe")]
    #[test]
    fn playback_probe_distinguishes_starvation_holds_and_end_padding() -> Result<()> {
        let (tx, input) = mpsc::sync_channel(1);
        let clock = Arc::new(Clock::default());
        let mut mixer = Mixer::new(input, 3, Arc::clone(&clock), false);
        mixer.probe = Some(PlaybackProbe {
            mute_monitor: true,
            ..Default::default()
        });
        let mut out = [0.; 4 * CHANNELS];
        clock.picture_limit.store(2, Ordering::Relaxed);
        mixer.callback(&mut out); // No PCM for the two permitted frames.
        let mut block = Block {
            generation: 0,
            bytes: [0; BLOCK_FRAMES * FRAME_BYTES],
            frames: 3,
        };
        block.bytes[..4].copy_from_slice(&0.5f32.to_le_bytes());
        tx.send(block)?;
        mixer.callback(&mut out); // Two played, two held for picture.
        assert_eq!(clock.levels.take(), [0.5, 0.]);
        assert_eq!(out, [0.; 4 * CHANNELS]);
        clock.picture_limit.store(3, Ordering::Relaxed);
        mixer.callback(&mut out); // One played, three past EOF.
        let probe = mixer.probe.unwrap();
        assert_eq!((probe.delivered, probe.starved), (3, 2));
        assert_eq!(clock.held_samples.load(Ordering::Relaxed), 2);
        Ok(())
    }

    #[test]
    fn picture_stall_emits_silence_then_resumes_at_first_unheard_pcm_sample() -> Result<()> {
        let (send, input) = mpsc::sync_channel(1);
        let clock = Arc::new(Clock::default());
        clock.picture_limit.store(3, Ordering::Relaxed);
        let mut mixer = Mixer::new(input, 8, Arc::clone(&clock), false);
        let mut block = Block {
            generation: 0,
            bytes: [0; BLOCK_FRAMES * FRAME_BYTES],
            frames: 8,
        };
        for (n, sample) in block.bytes[..8 * FRAME_BYTES]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .enumerate()
        {
            sample.copy_from_slice(&(n as f32 + 1.).to_le_bytes());
        }
        send.send(block)?;
        let mut played = Vec::new();
        for limit in [3, 3, 6, 8] {
            clock.picture_limit.store(limit, Ordering::Release);
            let mut out = [0.; 8];
            mixer.callback(&mut out);
            played.extend(out.into_iter().filter(|&v| v != 0.));
            assert!(mixer.cue.sample <= limit);
        }
        assert_eq!(
            played,
            (1..=16)
                .map(|n| n as f32 * MONITOR_GAIN)
                .collect::<Vec<_>>()
        );
        assert_eq!(mixer.cue.sample, 8);
        // One held sample, then four, then one. Padding after EOF is excluded.
        assert_eq!(clock.held_samples.load(Ordering::Relaxed), 6);
        Ok(())
    }

    #[test]
    fn audition_feeder_reads_only_the_requested_window() -> Result<()> {
        let mut file = tempfile::tempfile()?;
        let start = 1200;
        let total = start + AUDITION_SAMPLES + 200;
        for sample in 0..total {
            for _ in 0..CHANNELS {
                file.write_all(&(sample as f32).to_le_bytes())?;
            }
        }
        let audition = Audition::new(start, total);
        assert_eq!(audition.end, start + AUDITION_SAMPLES);
        assert_eq!(Audition::new(total - 2, total).end, total);
        let (send_cues, cues) = mpsc::channel();
        let capacity = AUDITION_SAMPLES.div_ceil(BLOCK_FRAMES as u64) as usize;
        let (output, blocks) = mpsc::sync_channel(capacity);
        send_cues.send(Cue {
            generation: 5,
            sample: start,
            audition: Some(audition),
        })?;
        drop(send_cues);
        feed(file, total, cues, output)?;
        let mut next = start;
        for block in blocks {
            assert_eq!(block.generation, 5);
            for frame in block.bytes[..block.frames * FRAME_BYTES].chunks_exact(FRAME_BYTES) {
                for sample in frame.as_chunks::<4>().0 {
                    assert_eq!(f32::from_le_bytes(*sample), next as f32);
                }
                next += 1;
            }
        }
        assert_eq!(next, audition.end);
        Ok(())
    }

    #[test]
    fn audition_fades_and_replaces_stale_samples_without_driving_playback() -> Result<()> {
        let (send, input) = mpsc::sync_channel(4);
        let clock = Arc::new(Clock::default());
        let start = 1000;
        let frames = (AUDITION_FADE_SAMPLES * 2 + 1) as usize;
        let end = start + frames as u64;
        let mut mixer = Mixer::new(input, end, Arc::clone(&clock), false);
        let block = |generation, value: f32| {
            let mut block = Block {
                generation,
                frames,
                bytes: [0; BLOCK_FRAMES * FRAME_BYTES],
            };
            for sample in block.bytes[..frames * FRAME_BYTES].chunks_exact_mut(4) {
                sample.copy_from_slice(&value.to_le_bytes());
            }
            block
        };
        send.send(block(0, -1.0))?;
        send.send(block(1, 1.0))?;
        mixer.seek(Cue {
            generation: 1,
            sample: start,
            audition: Some(Audition { start, end }),
        });
        let mut out = vec![1.0; (frames + 2) * CHANNELS];
        mixer.callback(&mut out);
        assert_eq!(out[..CHANNELS], [0.0; CHANNELS]);
        let center = AUDITION_FADE_SAMPLES as usize * CHANNELS;
        assert_eq!(out[center..center + CHANNELS], [MONITOR_GAIN; CHANNELS]);
        assert!(out[CHANNELS..center].iter().all(|&sample| sample > 0.0));
        assert_eq!(out[(frames - 1) * CHANNELS..], [0.0; 3 * CHANNELS]);
        assert!(!clock.audition_finished.load(Ordering::Acquire));
        mixer.callback(&mut out);
        assert!(out.iter().all(|&sample| sample == 0.0));
        assert!(clock.audition_finished.load(Ordering::Acquire));
        assert_eq!(clock.sample.load(Ordering::Acquire), 0);
        assert_eq!(clock.held_samples.load(Ordering::Acquire), 0);

        send.send(block(1, -1.0))?;
        send.send(block(2, 0.5))?;
        mixer.seek(Cue {
            generation: 2,
            sample: 6,
            audition: None,
        });
        clock.picture_limit.store(7, Ordering::Release);
        let mut out = [0.0; 2 * CHANNELS];
        mixer.callback(&mut out);
        assert_eq!(out, [0.5 * MONITOR_GAIN, 0.5 * MONITOR_GAIN, 0.0, 0.0]);
        assert_eq!(clock.sample.load(Ordering::Acquire), 6);
        assert_eq!(clock.held_samples.load(Ordering::Acquire), 1);
        Ok(())
    }

    #[test]
    fn replacing_or_stopping_audition_fades_from_the_last_emitted_sample() -> Result<()> {
        let (send, input) = mpsc::sync_channel(2);
        let clock = Arc::new(Clock::default());
        let mut mixer = Mixer::new(input, 10_000, Arc::clone(&clock), false);
        let cue = |generation, sample| Cue {
            generation,
            sample,
            audition: Some(Audition::new(sample, 10_000)),
        };
        let block = |generation| {
            let mut bytes = [0; BLOCK_FRAMES * FRAME_BYTES];
            for sample in bytes.as_chunks_mut::<4>().0 {
                *sample = 1.0f32.to_le_bytes();
            }
            Block {
                generation,
                bytes,
                frames: BLOCK_FRAMES,
            }
        };
        let fade = AUDITION_FADE_SAMPLES as usize;
        let mut output = vec![0.0; (fade + 1) * CHANNELS];
        mixer.seek(cue(1, 12));
        send.send(block(1))?;
        mixer.callback(&mut output);
        assert_eq!(output[fade * CHANNELS], MONITOR_GAIN);
        assert_eq!(clock.levels.take(), [1.0; CHANNELS]);

        mixer.seek(cue(2, 456));
        // The release fills the onset while the new PCM is still in flight.
        mixer.callback(&mut output);
        assert!(output[0] > 0.99 * MONITOR_GAIN);
        assert_eq!(output[(fade - 1) * CHANNELS..], [0.0; 2 * CHANNELS]);
        assert_eq!(mixer.cue.sample, 456);
        assert_eq!(clock.levels.take(), [output[0] / MONITOR_GAIN; CHANNELS]);

        send.send(block(2))?;
        mixer.callback(&mut output);
        assert_eq!(output[fade * CHANNELS], MONITOR_GAIN);
        assert_eq!(clock.levels.take(), [1.0; CHANNELS]);
        mixer.stop_audition();
        mixer.callback(&mut output);
        assert!(output[0] > 0.99 * MONITOR_GAIN);
        assert_eq!(output[(fade - 1) * CHANNELS..], [0.0; 2 * CHANNELS]);
        assert!(!clock.audition_finished.load(Ordering::Acquire));
        mixer.callback(&mut output);
        assert!(output.iter().all(|&sample| sample == 0.0));
        assert!(clock.audition_finished.load(Ordering::Acquire));
        assert_eq!(
            clock.levels.take(),
            [(AUDITION_FADE_SAMPLES - 1) as f32 / AUDITION_FADE_SAMPLES as f32; CHANNELS]
        );
        Ok(())
    }

    #[test]
    fn inherited_audio_keeps_the_pcm_spool_and_peaks_alive_until_last_owner() -> Result<()> {
        let film = tempfile::tempdir()?;
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures");
        std::fs::copy(
            fixtures.join("video/av-cut/cues.generated.flac"),
            film.path().join("cues.flac"),
        )?;
        std::fs::write(
            film.path().join("composition.timeline"),
            "composition fps 30/1 size 16x16\n[0,30) A1 cues.flac\n",
        )?;
        let project = Project::load(film.path())?;
        let count = AtomicU64::new(0);
        let original = PreparedSound::prepare(&project, &count)?;
        let inherited = original.clone();
        let spool = inherited.mix_path().expect("the film has a soundtrack");
        assert!(Arc::ptr_eq(&inherited.peaks, &original.peaks));
        assert_eq!(original.mix_path().as_ref(), Some(&spool));
        drop(original);
        assert_eq!(
            File::open(&spool)?.metadata()?.len(),
            inherited.frames * FRAME_BYTES as u64
        );
        assert_eq!(count.load(Ordering::Relaxed), 1);
        drop(inherited);
        assert!(!spool.exists());
        Ok(())
    }

    #[test]
    fn waveform_uses_both_channels_and_contains_the_final_sample() -> Result<()> {
        let mut file = tempfile::tempfile()?;
        for _ in 0..3000 {
            file.write_all(&0.0_f32.to_le_bytes())?;
            file.write_all(&0.0_f32.to_le_bytes())?;
        }
        file.write_all(&0.0_f32.to_le_bytes())?;
        file.write_all(&(-0.75_f32).to_le_bytes())?;
        file.rewind()?;
        let peaks = waveform(&mut file, 3001)?;
        assert_eq!(peaks.len(), PEAKS);
        assert!(peaks[..PEAKS - 1].iter().all(|&v| v == 0.));
        assert_eq!(peaks[PEAKS - 1], 0.75);
        Ok(())
    }
}

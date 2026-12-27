//! Carries lists and the frames of movies to the memory of the device.
//!
//! A device doesn't read them where they are made. They are written into a
//! buffer that both can reach, and copied from there into one of the device. To
//! get new memory for a large frame or the long lists of a crowded picture takes
//! longer than to fill it. So these buffers go round, and one window after
//! another uses them.
use crate::{pool::PATIENCE, recorder::Recorder};
use std::{ops::Range, sync::mpsc};

/// Buffers that wait go earlier if all together take more bytes than this.
/// There is room for the frames of several movies.
const ROOM: u64 = 256 << 20;

/// All buffers have at least so much room.
const SMALL: u64 = 1 << 16;

pub(crate) struct Carrier {
    device: wgpu::Device,
    room: u64,
    waiting: Vec<Pair>,
    /// Where they come back when the device is through with them.
    home: mpsc::Sender<Pair>,
    back: mpsc::Receiver<Pair>,
}

/// Two buffers with the same room.
struct Pair {
    /// The one that is written. Unless the device reads it, it is mapped.
    here: wgpu::Buffer,
    there: wgpu::Buffer,
    /// How many windows were painted since it was used.
    waits: u32,
}

impl Pair {
    fn room(&self) -> u64 {
        self.here.size()
    }
}

/// The lists of a window, on their way to the device.
pub(crate) struct Load<'c> {
    carrier: &'c mut Carrier,
    /// The buffers that are full, and those that the next list goes into, with
    /// how much of them is used.
    full: Vec<(Pair, u64)>,
    now: (Pair, u64),
    /// Where a list can begin.
    step: u64,
}

/// Where a list is on the device.
pub(crate) struct Part {
    buffer: wgpu::Buffer,
    bytes: Range<u64>,
}

impl Part {
    pub(crate) fn slice(&self) -> wgpu::BufferSlice<'_> {
        self.buffer.slice(self.bytes.clone())
    }

    /// How a shader reads so many bytes of it at once.
    pub(crate) fn binding(&self, bytes: Option<u64>) -> wgpu::BindingResource<'_> {
        let all = self.bytes.end - self.bytes.start;
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.buffer,
            offset: self.bytes.start,
            size: wgpu::BufferSize::new(bytes.unwrap_or(all)),
        })
    }
}

impl Carrier {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Self::with_room(device, ROOM)
    }

    fn with_room(device: &wgpu::Device, room: u64) -> Self {
        let (home, back) = mpsc::channel();
        Self {
            device: device.clone(),
            room,
            waiting: Vec::new(),
            home,
            back,
        }
    }

    /// Begin to carry some lists, about so many bytes.
    pub(crate) fn load(&mut self, bytes: u64) -> Load<'_> {
        let limits = self.device.limits();
        let storage = limits.min_storage_buffer_offset_alignment;
        let step = storage.max(limits.min_uniform_buffer_offset_alignment);
        Load {
            now: (self.pair(bytes.min(self.most())), 0),
            carrier: self,
            full: Vec::new(),
            step: step.into(),
        }
    }

    /// The most room that a buffer can have. The limit of a device can be any
    /// number, but buffers are copied and mapped in whole steps.
    fn most(&self) -> u64 {
        let limit = self.device.limits().max_buffer_size;
        limit - limit % wgpu::COPY_BUFFER_ALIGNMENT
    }

    /// Buffers with room for so many bytes. If they have much more, they stay
    /// for a window that needs it, or go.
    fn pair(&mut self, bytes: u64) -> Pair {
        self.waiting.extend(self.back.try_iter());
        let room = room(bytes).min(self.most());
        let waiting = self.waiting.iter().enumerate();
        let fit = waiting.filter(|(_, pair)| (bytes..=2 * room).contains(&pair.room()));
        if let Some((found, _)) = fit.min_by_key(|(_, pair)| pair.room()) {
            return self.waiting.swap_remove(found);
        }
        let buffer = |label, usage, mapped_at_creation| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: room,
                usage,
                mapped_at_creation,
            })
        };
        use wgpu::BufferUsages as Use;
        let read = Use::VERTEX | Use::INDEX | Use::STORAGE | Use::UNIFORM;
        Pair {
            here: buffer("lists on their way", Use::MAP_WRITE | Use::COPY_SRC, true),
            there: buffer("lists", read | Use::COPY_DST, false),
            waits: 0,
        }
    }

    /// A window is painted.
    pub(crate) fn rest(&mut self) {
        self.waiting.extend(self.back.try_iter());
        self.waiting.sort_by_key(|pair| pair.waits);
        let mut left = self.room;
        self.waiting.retain_mut(|pair| {
            pair.waits += 1;
            let bytes = 2 * pair.room();
            let stays = pair.waits <= PATIENCE && bytes <= left;
            if stays {
                left -= bytes;
            }
            stays
        });
    }
}

/// How much room buffers get for so many bytes. Windows that need nearly as much
/// can use the same.
fn room(bytes: u64) -> u64 {
    let bytes = bytes.max(SMALL);
    bytes.next_multiple_of(bytes.next_power_of_two() / 8)
}

impl Load<'_> {
    /// How many bytes a list can have.
    pub(crate) fn most(&self) -> u64 {
        self.carrier.most()
    }

    /// Where a list is once the device has it.
    pub(crate) fn add<T: bytemuck::Pod>(&mut self, list: &[T]) -> Part {
        let list: &[u8] = bytemuck::cast_slice(list);
        // Buffers are copied and read in whole steps.
        let bytes = (list.len() as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT);
        let mut from = self.now.1.next_multiple_of(self.step);
        if from + bytes > self.now.0.room() {
            let next = (self.carrier.pair(bytes), 0);
            self.full.push(std::mem::replace(&mut self.now, next));
            from = 0;
        }
        let (pair, used) = &mut self.now;
        let bytes = from..from + bytes;
        // Nobody else has these buffers. So they are here to be written, unless the
        // device is lost or full, and then it says so itself.
        if !bytes.is_empty()
            && let Ok(mut here) = pair.here.get_mapped_range_mut(bytes.clone())
        {
            here.slice(..list.len()).copy_from_slice(list);
        }
        *used = bytes.end;
        Part {
            buffer: pair.there.clone(),
            bytes,
        }
    }

    /// All passes that are recorded from now on can read them.
    pub(crate) fn send(self, recorder: &mut Recorder<'_>) {
        for (pair, used) in self.full.into_iter().chain([self.now]) {
            if used == 0 {
                self.carrier.waiting.push(pair);
                continue;
            }
            pair.here.unmap();
            let home = self.carrier.home.clone();
            let here = pair.here.clone();
            recorder.write(&here, &pair.there.clone(), used, move || {
                // If the painter is gone, so are they.
                let _ = home.send(Pair { waits: 0, ..pair });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::device;
    use std::time::Duration;

    /// Carry lists of so many bytes for one window, and tell which buffers they
    /// are in.
    fn window(carrier: &mut Carrier, lists: &[usize]) -> Vec<wgpu::Buffer> {
        carry(carrier, lists.iter().sum(), lists)
    }

    /// The same for a window that expected `about` so many bytes.
    fn carry(carrier: &mut Carrier, about: usize, lists: &[usize]) -> Vec<wgpu::Buffer> {
        let (device, queue) = device();
        let mut recorder = Recorder::new(device, queue, "a window");
        let mut load = carrier.load(about as u64);
        let lists = lists.iter().map(|&bytes| load.add(&vec![7_u8; bytes]));
        let buffers = lists.map(|part| part.buffer).collect();
        let sent = load.full.iter().chain([&load.now]);
        let sent = sent.filter(|(_, used)| *used > 0).count();
        load.send(&mut recorder);
        recorder.hand_in();
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        // The other tests ask the same device. One of them can hear of these
        // buffers first, and then they come home a moment later.
        for _ in 0..sent {
            let pair = carrier.back.recv_timeout(Duration::from_secs(60));
            carrier.waiting.push(pair.expect("the device is through"));
        }
        carrier.rest();
        buffers
    }

    fn bytes(carrier: &Carrier) -> u64 {
        carrier.waiting.iter().map(|pair| 2 * pair.room()).sum()
    }

    #[test]
    fn one_window_after_another_uses_the_same_buffers() {
        let mut carrier = Carrier::new(&device().0);
        let first = window(&mut carrier, &[300_000, 0, 4_999, 1]);
        assert!(first.iter().all(|buffer| *buffer == first[0]));
        for bytes in [310_000, 200_000, 320_000] {
            assert_eq!(window(&mut carrier, &[bytes]), first[..1]);
        }
        // It would waste most of the room, or needs more than there is.
        for bytes in [100_000, 400_000] {
            assert_ne!(window(&mut carrier, &[bytes]), first[..1]);
        }
        assert_eq!(window(&mut carrier, &[300_000]), first[..1]);
        assert_eq!(carrier.waiting.len(), 3);
    }

    #[test]
    fn a_list_that_was_not_counted_gets_a_buffer_of_its_own() {
        let mut carrier = Carrier::new(&device().0);
        let buffers = carry(&mut carrier, 16, &[16, 100_000]);
        assert_ne!(buffers[0], buffers[1]);
        assert_eq!(carrier.waiting.len(), 2);
    }

    #[test]
    fn buffers_go_when_nobody_needs_them_or_there_is_no_room() {
        let mut carrier = Carrier::with_room(&device().0, 1 << 20);
        window(&mut carrier, &[100_000]);
        window(&mut carrier, &[300_000]);
        let both = 2 * (room(100_000) + room(300_000));
        assert_eq!(bytes(&carrier), both);
        // There is no room for this one, and the others stay.
        window(&mut carrier, &[700_000]);
        assert_eq!(bytes(&carrier), both);
        // The one that waits the longest goes first.
        window(&mut carrier, &[120_000]);
        assert_eq!(bytes(&carrier), 2 * (room(120_000) + room(300_000)));
        for _ in 0..PATIENCE {
            assert!(bytes(&carrier) > 0);
            carrier.rest();
        }
        assert_eq!(bytes(&carrier), 0);
    }
}

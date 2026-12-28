//! Textures that are painted on. A texture goes back to the pool as soon as
//! nothing reads it any more, and whoever needs its size next gets it again.
use crate::{
    bindings::Bindings,
    sheet::{SAMPLES, SHEET},
    textures::Textures,
};
use std::{collections::HashMap, sync::Arc};

/// The format of finished stills. Bytes would leave steps in a soft shadow.
pub(crate) const STILL: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Whatever is kept for the next windows goes when so many were painted without
/// it.
pub(crate) const PATIENCE: u32 = 30;

/// Textures that wait go earlier if all together take more bytes than this.
/// What this window or the last one used stays.
const ROOM: u64 = 512 << 20;

/// A texture with all samples of each pixel.
pub(crate) struct Sheet {
    pub(crate) color: wgpu::TextureView,
    /// How a shader reads its samples.
    pub(crate) samples: wgpu::BindGroup,
}

/// A texture with finished pixels.
pub(crate) struct Finished {
    pub(crate) view: wgpu::TextureView,
    /// How a shader reads it as the color of something, together with its
    /// copies.
    pub(crate) pixels: wgpu::BindGroup,
    /// How a shader reads it as a tone.
    pub(crate) tone: wgpu::BindGroup,
    /// Each is half as large as the one before.
    pub(crate) copies: Vec<Copy>,
}

/// A smaller copy of a texture.
pub(crate) struct Copy {
    pub(crate) view: wgpu::TextureView,
    /// How a shader reads what it is a copy of.
    pub(crate) source: wgpu::BindGroup,
}

/// What a texture is made for. Two of the same kind and size can stand in for
/// each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Kind {
    pub(crate) format: wgpu::TextureFormat,
    /// How many samples each pixel has.
    pub(crate) samples: u32,
    /// How many smaller copies it has.
    pub(crate) copies: u32,
}

impl Kind {
    /// How many bytes a texture of it takes, if it has room for this size.
    pub(crate) fn bytes(self, size: [u32; 2]) -> u64 {
        Wanted::new(self, size).bytes()
    }

    /// Finished pixels without smaller copies.
    pub(crate) fn plain(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            samples: 1,
            copies: 0,
        }
    }

    /// All samples of each pixel.
    pub(crate) fn sampled(format: wgpu::TextureFormat) -> Self {
        Self {
            samples: SAMPLES,
            ..Self::plain(format)
        }
    }
}

pub(crate) struct Pool {
    device: wgpu::Device,
    /// How many bytes all sheets and stills can take while some of them wait.
    room: u64,
    sheets: Kept<Sheet>,
    stills: Kept<Finished>,
    /// What tells which triangles hide others. Most devices need no memory for
    /// it, because nothing of it is left after a pass.
    depths: Kept<wgpu::TextureView>,
    #[cfg(test)]
    pub(crate) load: Load,
}

/// How many bytes the device has for sheets and stills. It keeps those that it
/// still paints with, so they count until somebody waits for it.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct Load {
    live: u64,
    now: u64,
    /// The most at one time.
    pub(crate) most: u64,
    /// All that it ever had.
    pub(crate) all: u64,
}

#[cfg(test)]
impl Drop for Load {
    fn drop(&mut self) {
        crate::testing::cost::pool(self.live, 0, 0);
    }
}

impl Pool {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Self::with_room(device, ROOM)
    }

    fn with_room(device: &wgpu::Device, room: u64) -> Self {
        Self {
            device: device.clone(),
            room,
            sheets: Kept::default(),
            stills: Kept::default(),
            depths: Kept::default(),
            #[cfg(test)]
            load: Load::default(),
        }
    }

    pub(crate) fn sheet(&mut self, bindings: &Bindings, size: [u32; 2]) -> Arc<Sheet> {
        let wanted = Wanted::new(Kind::sampled(SHEET), size);
        self.sheets.free(&wanted).unwrap_or_else(|| {
            self.make_room(wanted.bytes());
            let color = view(&wanted.texture(&self.device, USED));
            let samples = group(&self.device, &bindings.sheet, &color);
            self.sheets.add(wanted, Sheet { color, samples })
        })
    }

    /// A texture for finished pixels.
    pub(crate) fn still(
        &mut self,
        bindings: &Bindings,
        textures: &Textures,
        kind: Kind,
        size: [u32; 2],
    ) -> Arc<Finished> {
        let wanted = Wanted::new(kind, size);
        self.stills.free(&wanted).unwrap_or_else(|| {
            self.make_room(wanted.bytes());
            let usage = if kind.format == crate::average::PICTURE {
                USED | wgpu::TextureUsages::COPY_SRC
            } else {
                USED
            };
            let texture = wanted.texture(&self.device, usage);
            let one = |copy: u32| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: copy,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            };
            let copies = (1..=kind.copies).map(|copy| Copy {
                view: one(copy),
                source: textures.group(bindings, &one(copy - 1)),
            });
            let still = Finished {
                pixels: textures.group(bindings, &view(&texture)),
                tone: group(&self.device, &bindings.tone, &one(0)),
                view: one(0),
                copies: copies.collect(),
            };
            self.stills.add(wanted, still)
        })
    }

    /// The depths for one pass on a texture of the same size.
    pub(crate) fn depth(&mut self, kind: Kind, size: [u32; 2]) -> Arc<wgpu::TextureView> {
        self.depth_for(Wanted::new(kind, size))
    }

    /// A depth attachment has to match its picture, including exact
    /// dimensions that would otherwise round up in the pool.
    pub(crate) fn picture_depth(&mut self, size: [u32; 2]) -> Arc<wgpu::TextureView> {
        self.depth_for(Wanted {
            kind: Kind::plain(crate::sheet::DEPTH),
            size,
        })
    }

    fn depth_for(&mut self, wanted: Wanted) -> Arc<wgpu::TextureView> {
        self.depths.free(&wanted).unwrap_or_else(|| {
            #[cfg(test)]
            crate::testing::cost::depth();
            let depth = view(&wanted.texture(&self.device, ONCE));
            self.depths.add(wanted, depth)
        })
    }

    /// A window is painted.
    pub(crate) fn rest(&mut self) {
        self.sheets.rest(PATIENCE);
        self.stills.rest(PATIENCE);
        self.depths.rest(1);
        self.make_room(0);
    }

    /// Drop any idle surfaces that cannot be reused by the next batch.
    /// Already submitted commands keep their own references.
    pub(crate) fn keep(&mut self, next: &[(Kind, [u32; 2])]) {
        let next = next.iter().map(|&(kind, size)| Wanted::new(kind, size));
        let mut next: Vec<_> = next.collect();
        self.sheets.keep(&mut next);
        self.stills.keep(&mut next);
        self.depths.keep(&mut next);
        #[cfg(test)]
        {
            crate::testing::cost::pool(self.load.live, self.bytes(), 0);
            self.load.live = self.bytes();
        }
    }

    /// Let go of all that waits, but for what fits the textures that come next,
    /// and wait until the device has done so, too. It keeps whatever it still
    /// paints with, so hand in what was recorded before.
    pub(crate) fn wait(&mut self, next: &[(Kind, [u32; 2])]) {
        self.keep(next);
        // If it is lost, whoever wants the picture finds out.
        #[cfg(test)]
        let _wait = crate::testing::cost::Part::Wait.start();
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        #[cfg(test)]
        {
            self.load.now = self.bytes();
        }
    }

    /// Let go of what waits the longest, until there is room for so many more
    /// bytes.
    fn make_room(&mut self, bytes: u64) {
        for patience in (1..PATIENCE).rev() {
            if self.bytes() + bytes <= self.room {
                break;
            }
            self.sheets.let_go(patience);
            self.stills.let_go(patience);
        }
        #[cfg(test)]
        {
            let live = self.bytes() + bytes;
            crate::testing::cost::pool(self.load.live, live, bytes);
            self.load.live = live;
            self.load.now += bytes;
            self.load.all += bytes;
            self.load.most = self.load.most.max(self.load.now);
        }
    }

    /// How much memory all sheets and stills take.
    pub(crate) fn bytes(&self) -> u64 {
        self.sheets.bytes() + self.stills.bytes()
    }
}

/// Adds up the sheets and stills that something takes, one after another.
pub(crate) struct Taken {
    /// How many bytes all of them should take at most.
    room: u64,
    /// How many of each wait.
    free: HashMap<Wanted, u64>,
    /// How many bytes all of them take now.
    now: u64,
    /// The most at one time.
    pub(crate) most: u64,
}

impl Taken {
    pub(crate) fn new(room: u64) -> Self {
        Self {
            room,
            free: HashMap::new(),
            now: 0,
            most: 0,
        }
    }

    /// Take these at the same time. If there is no room for them, all others
    /// that wait have to go first, see [`Pool::wait`]. The answer is whether
    /// that is so.
    pub(crate) fn take(&mut self, these: &[(Kind, [u32; 2])]) -> bool {
        for &(kind, size) in these {
            let wanted = Wanted::new(kind, size);
            match self.free.get_mut(&wanted) {
                Some(free) if *free > 0 => *free -= 1,
                _ => self.now += wanted.bytes(),
            }
        }
        let mut goes = 0;
        if self.now > self.room {
            let free = self.free.drain();
            goes = free.map(|(one, count)| one.bytes() * count).sum();
        }
        self.now -= goes;
        self.most = self.most.max(self.now);
        goes > 0
    }

    pub(crate) fn give_back(&mut self, (kind, size): (Kind, [u32; 2])) {
        *self.free.entry(Wanted::new(kind, size)).or_default() += 1;
    }
}

/// Textures of one sort, those in use and those that wait.
struct Kept<T>(Vec<One<T>>);

struct One<T> {
    is: Wanted,
    texture: Arc<T>,
    /// How many windows were painted since it was used.
    waits: u32,
}

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Kept<T> {
    /// A texture that fits and that nobody holds.
    fn free(&mut self, wanted: &Wanted) -> Option<Arc<T>> {
        let fits = |one: &&mut One<T>| one.is == *wanted && Arc::strong_count(&one.texture) == 1;
        let one = self.0.iter_mut().find(fits)?;
        one.waits = 0;
        Some(Arc::clone(&one.texture))
    }

    fn add(&mut self, is: Wanted, texture: T) -> Arc<T> {
        let texture = Arc::new(texture);
        self.0.push(One {
            is,
            texture: Arc::clone(&texture),
            waits: 0,
        });
        texture
    }

    fn rest(&mut self, patience: u32) {
        for one in &mut self.0 {
            one.waits += 1;
        }
        self.let_go(patience);
    }

    /// Let go of those that wait for longer.
    fn let_go(&mut self, patience: u32) {
        self.0.retain(|one| one.waits <= patience);
    }

    /// Let go of those that nobody holds, unless it is one that comes `next`.
    fn keep(&mut self, next: &mut Vec<Wanted>) {
        self.0.retain(|one| {
            if Arc::strong_count(&one.texture) > 1 {
                return true;
            }
            let fits = next.iter().position(|next| *next == one.is);
            fits.map(|at| next.swap_remove(at)).is_some()
        });
    }

    fn bytes(&self) -> u64 {
        self.0.iter().map(|one| one.is.bytes()).sum()
    }
}

/// A texture that is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Wanted {
    kind: Kind,
    size: [u32; 2],
}

impl Wanted {
    /// Sides grow in steps of a sixteenth or less, so that what changes a
    /// little finds its texture again. It never depends on what is there
    /// already, so the same picture is painted on the same sizes every time.
    fn new(kind: Kind, size: [u32; 2]) -> Self {
        // The smallest copy has whole pixels, too.
        let least = 32.max(1 << kind.copies);
        let size = size.map(|side| {
            let side = side.max(1);
            side.next_multiple_of((side.next_power_of_two() / 32).max(least))
        });
        Self { kind, size }
    }

    fn bytes(&self) -> u64 {
        let pixels = u64::from(self.size[0]) * u64::from(self.size[1]);
        let each = self.kind.format.block_copy_size(None).unwrap_or(4) * self.kind.samples;
        let copies = (0..=self.kind.copies).map(|copy| pixels >> (2 * copy));
        copies.sum::<u64>() * u64::from(each)
    }

    fn texture(&self, device: &wgpu::Device, usage: wgpu::TextureUsages) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("painted on"),
            size: wgpu::Extent3d {
                width: self.size[0],
                height: self.size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: self.kind.copies + 1,
            sample_count: self.kind.samples,
            dimension: wgpu::TextureDimension::D2,
            format: self.kind.format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }
}

/// Painted on, and read later.
const USED: wgpu::TextureUsages =
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TEXTURE_BINDING);
/// Only of use while it is painted on.
const ONCE: wgpu::TextureUsages =
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TRANSIENT_ATTACHMENT);

fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&Default::default())
}

pub(crate) fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("painted on"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::device;

    /// A pool, and what it takes to get stills from it.
    struct Stills {
        pool: Pool,
        bindings: Bindings,
        textures: Textures,
    }

    impl Stills {
        fn with_room(room: u64) -> Self {
            let (device, queue) = device();
            Self {
                pool: Pool::with_room(device, room),
                bindings: Bindings::new(device),
                textures: Textures::new(device, queue),
            }
        }

        fn get(&mut self, size: [u32; 2]) -> Arc<Finished> {
            let kind = Kind::plain(STILL);
            (self.pool).still(&self.bindings, &self.textures, kind, size)
        }
    }

    #[test]
    fn a_texture_waits_a_while_for_its_next_use() {
        let mut stills = Stills::with_room(ROOM);
        let first = stills.get([70, 50]);
        // Somebody holds it, so the next one is another.
        let second = stills.get([70, 50]);
        assert!(!Arc::ptr_eq(&first, &second));
        let kept = Arc::downgrade(&first);
        drop((first, second));
        for _ in 0..40 {
            // Almost as large is the same size.
            let again = stills.get([66, 60]);
            assert!(Arc::ptr_eq(&again, &kept.upgrade().unwrap()));
            drop(again);
            stills.pool.rest();
        }
        // The other one was never needed again.
        assert_eq!(stills.pool.bytes(), 96 * 64 * 8);
        for _ in 0..40 {
            stills.pool.rest();
        }
        assert_eq!(stills.pool.bytes(), 0);
    }

    #[test]
    fn what_waits_the_longest_goes_when_there_is_no_room() {
        const ROOM: u64 = 10 * 64 * 64 * 8;
        let mut stills = Stills::with_room(ROOM);
        let size = |number: u32| [64, 64 * (number % 5 + 1)];
        for number in 0..5 {
            stills.get(size(number));
            stills.pool.rest();
            assert!(stills.pool.bytes() <= ROOM);
        }
        // The first ones went when the last one needed their room.
        let bytes = |numbers: &[u64]| numbers.iter().sum::<u64>() * 64 * 64 * 8;
        assert_eq!(stills.pool.bytes(), bytes(&[4, 5]));
        // What one window needs is there for the next one, however much it is.
        let window = |stills: &mut Stills| [0, 1, 2, 3, 4].map(|number| stills.get(size(number)));
        let held = window(&mut stills);
        let kept = held.each_ref().map(Arc::downgrade);
        drop(held);
        stills.pool.rest();
        assert_eq!(stills.pool.bytes(), bytes(&[1, 2, 3, 4, 5]));
        let again = window(&mut stills);
        for (kept, again) in kept.iter().zip(&again) {
            assert!(Arc::ptr_eq(&kept.upgrade().unwrap(), again));
        }
    }
}

//! The pixels of images and videos, on the device.
use crate::{bindings::Bindings, carrier::Carrier, recorder::Recorder, video::Developer};
use nothing_picture::{Alpha, Artwork, Format, ImageSource, Pixels, Shared};
use std::{
    cell::OnceCell,
    collections::HashMap,
    sync::{Arc, Weak},
};

/// Pixels that nobody showed for the longest go if all together take more bytes
/// than this. They are uploaded again when a picture shows them again.
const ROOM: u64 = 512 << 20;

/// Pixels that were uploaded stay as long as somebody else holds them and there
/// is room for all.
pub(crate) struct Textures {
    device: wgpu::Device,
    queue: wgpu::Queue,
    room: u64,
    evenly: wgpu::Sampler,
    /// Made when a picture shows a video.
    developer: OnceCell<Developer>,
    known: HashMap<Key, usize>,
    kept: Vec<Option<Kept>>,
    waiting: Vec<(usize, Pixels)>,
    /// New picture grids reached while planning visible coats and meshes.
    pub(crate) grids: Vec<Grid>,
    pub(crate) passes: usize,
}

/// A missing source. After planning, every input belongs to an earlier round.
pub(crate) struct Grid {
    pub(crate) id: usize,
    pub(crate) art: Shared<Artwork>,
    pub(crate) round: usize,
}

/// While the bytes live, their address tells them apart. How they are read
/// goes with it.
type Key = (usize, [u32; 2], Format, usize);

enum Owner {
    Bytes(Weak<Vec<u8>>),
    Grid(Weak<Artwork>),
}

impl Owner {
    fn gone(&self) -> bool {
        match self {
            Self::Bytes(bytes) => bytes.strong_count() == 0,
            Self::Grid(grid) => grid.strong_count() == 0,
        }
    }
}

struct Kept {
    key: Key,
    owner: Owner,
    group: Option<wgpu::BindGroup>,
    /// How many pictures were painted since one showed it.
    waits: u32,
}

impl Kept {
    fn is_grid(&self) -> bool {
        matches!(self.owner, Owner::Grid(_))
    }

    fn bytes(&self) -> u64 {
        let (_, [width, height], format, _) = self.key;
        u64::from(width) * u64::from(height) * u64::from(each(format))
    }

    /// Whether a movie went on. Its frames are large, and to develop one again
    /// takes little.
    fn is_past(&self) -> bool {
        self.key.2 == Format::Video && self.waits > 0
    }
}

impl Textures {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self::with_room(device, queue, ROOM)
    }

    fn with_room(device: &wgpu::Device, queue: &wgpu::Queue, room: u64) -> Self {
        Self {
            room,
            evenly: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("evenly between pixels"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            developer: OnceCell::new(),
            device: device.clone(),
            queue: queue.clone(),
            known: HashMap::new(),
            kept: Vec::new(),
            waiting: Vec::new(),
            grids: Vec::new(),
            passes: 0,
        }
    }

    /// Ask for pixels. The number stands for them until the next
    /// [`Self::sweep`].
    pub(crate) fn want(&mut self, pixels: &Pixels) -> usize {
        let address = Arc::as_ptr(pixels.bytes()).addr();
        let key = (address, pixels.size(), pixels.format(), 0);
        let (number, new) = self.slot(key, Owner::Bytes(Arc::downgrade(pixels.bytes())));
        if new {
            self.waiting.push((number, pixels.clone()));
        }
        number
    }

    pub(crate) fn sample(&mut self, source: &ImageSource) -> usize {
        match source {
            ImageSource::Pixels(pixels) => self.want(pixels),
            ImageSource::Artwork(artwork) => {
                let (number, new) = self.grid(artwork);
                if new {
                    self.grids.push(Grid {
                        id: number,
                        art: artwork.clone(),
                        round: 0,
                    });
                }
                number
            }
        }
    }

    pub(crate) fn grid(&mut self, art: &Shared<Artwork>) -> (usize, bool) {
        let address = Arc::as_ptr(art.arc()).addr();
        let format = Format::Color(Alpha::Premultiplied);
        let key = (address, art.picture.size, format, self.passes);
        let slot = self.slot(key, Owner::Grid(Arc::downgrade(art.arc())));
        #[cfg(test)]
        crate::testing::cost::grid(slot.0, slot.1);
        slot
    }

    fn slot(&mut self, key: Key, owner: Owner) -> (usize, bool) {
        if let Some(&number) = self.known.get(&key) {
            if let Some(kept) = &mut self.kept[number] {
                kept.waits = 0;
            }
            return (number, false);
        }
        let kept = Kept {
            key,
            owner,
            group: None,
            waits: 0,
        };
        let number = match self.kept.iter().position(Option::is_none) {
            Some(free) => {
                self.kept[free] = Some(kept);
                free
            }
            None => {
                self.kept.push(Some(kept));
                self.kept.len() - 1
            }
        };
        self.known.insert(key, number);
        (number, true)
    }

    pub(crate) fn ready(&self, number: usize) -> bool {
        self.kept[number]
            .as_ref()
            .is_some_and(|kept| kept.group.is_some())
    }

    pub(crate) fn store(&mut self, number: usize, bindings: &Bindings, texture: &wgpu::Texture) {
        let group = self.group(bindings, &texture.create_view(&Default::default()));
        if let Some(kept) = &mut self.kept[number] {
            kept.group = Some(group);
        }
    }

    /// Upload everything that was asked for, for all passes that are recorded
    /// from now on.
    pub(crate) fn finish(
        &mut self,
        bindings: &Bindings,
        recorder: &mut Recorder<'_>,
        carrier: &mut Carrier,
    ) {
        for (number, pixels) in std::mem::take(&mut self.waiting) {
            let texture = match pixels.format() {
                Format::Video => self.develop(recorder, carrier, &pixels),
                _ => self.upload(&pixels),
            };
            self.store(number, bindings, &texture);
        }
    }

    pub(crate) fn pixels(&self, number: usize) -> &wgpu::BindGroup {
        (self.kept[number].as_ref())
            .and_then(|kept| kept.group.as_ref())
            .expect("everything that a picture shows is uploaded")
    }

    /// How a shader reads a texture between its pixels.
    pub(crate) fn group(&self, bindings: &Bindings, view: &wgpu::TextureView) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pixels"),
            layout: &bindings.pixels,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.evenly),
                },
            ],
        })
    }

    /// A picture is painted, or it can't be. Let go of pixels that nobody can ask
    /// for again, and of others that wait if there is no room. What the picture
    /// showed stays.
    pub(crate) fn sweep(&mut self) {
        // Without a picture nobody uploads what it asked for.
        self.waiting.clear();
        self.grids.clear();
        self.let_go(|kept| kept.group.is_none() || kept.owner.gone() || kept.is_past());
        self.trim(self.room, |_| true);
        for kept in self.kept.iter_mut().flatten() {
            kept.waits = kept.waits.saturating_add(1);
        }
    }

    /// Only grids needed by this picture compete with its working textures.
    /// Any others can go as soon as we know the peak of the next pass.
    pub(crate) fn reserved_grids(&self) -> u64 {
        self.kept
            .iter()
            .flatten()
            .filter(|kept| kept.is_grid() && kept.waits == 0)
            .map(Kept::bytes)
            .sum()
    }

    /// Make the window or filter fit even if an earlier picture is still live.
    /// Keep a ready grid that the current picture reads, including nested inputs.
    pub(crate) fn fit_grids(&mut self, bytes: u64) {
        self.trim(bytes, Kept::is_grid);
        self.trim(self.room, |_| true);
    }

    fn trim(&mut self, room: u64, counts: impl Fn(&Kept) -> bool) {
        loop {
            let kept = self.kept.iter().flatten().filter(|k| counts(k));
            if kept.clone().map(Kept::bytes).sum::<u64>() <= room {
                break;
            }
            let waits = kept.map(|kept| kept.waits).max();
            let Some(longest) = waits.filter(|&waits| waits > 0) else {
                break;
            };
            self.let_go(|kept| kept.waits == longest && counts(kept));
        }
    }

    fn let_go(&mut self, mut goes: impl FnMut(&Kept) -> bool) {
        for kept in &mut self.kept {
            if let Some(gone) = kept.take_if(|kept| goes(kept)) {
                #[cfg(test)]
                if gone.is_grid() && gone.group.is_some() {
                    crate::testing::cost::released(gone.bytes());
                }
                self.known.remove(&gone.key);
            }
        }
    }

    /// How much memory all pixels take.
    #[cfg(test)]
    pub(crate) fn bytes(&self) -> u64 {
        self.kept.iter().flatten().map(Kept::bytes).sum()
    }

    /// See [`Developer::develop`].
    pub(crate) fn develop(
        &self,
        recorder: &mut Recorder<'_>,
        carrier: &mut Carrier,
        frame: &Pixels,
    ) -> wgpu::Texture {
        let developer = || Developer::new(&self.device);
        let developer = self.developer.get_or_init(developer);
        developer.develop(recorder, carrier, frame)
    }

    /// The engine opens no image and no video with a side that is longer than a
    /// texture can be on every device.
    fn upload(&self, pixels: &Pixels) -> wgpu::Texture {
        let [width, height] = pixels.size();
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let format = match pixels.format() {
            Format::Coverage => wgpu::TextureFormat::R8Unorm,
            _ => wgpu::TextureFormat::Rgba8Unorm,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pixels"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let weighed;
        let bytes = match pixels.format() {
            Format::Color(Alpha::Straight) => {
                weighed = premultiplied(pixels.bytes());
                &weighed
            }
            _ => &**pixels.bytes(),
        };
        self.queue.write_texture(
            texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * each(pixels.format())),
                rows_per_image: None,
            },
            size,
        );
        texture
    }
}

/// How many bytes a pixel takes on the device.
fn each(format: Format) -> u32 {
    match format {
        Format::Color(_) | Format::Video => 4,
        Format::Coverage => 1,
    }
}

/// Multiply colors by their alpha. A color that hides in a see-through pixel
/// must not tint the edge beside it.
fn premultiplied(straight: &[u8]) -> Vec<u8> {
    let mut bytes = straight.to_vec();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for color in &mut pixel[..3] {
            *color = ((u16::from(*color) * alpha + 127) / 255) as u8;
        }
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::device;

    fn finish(textures: &mut Textures, bindings: &Bindings) {
        let (device, queue) = device();
        let mut recorder = Recorder::new(device, queue, "a picture");
        textures.finish(bindings, &mut recorder, &mut Carrier::new(device));
        recorder.hand_in();
    }

    #[test]
    fn images_that_somebody_keeps_are_uploaded_once() {
        let (device, queue) = device();
        let mut textures = Textures::new(device, queue);
        let bytes = Arc::new(vec![9; 4]);
        let pixels = |alpha| Pixels::new([1; 2], Format::Color(alpha), bytes.clone()).unwrap();
        let image = pixels(Alpha::Premultiplied);
        let number = textures.want(&image);
        // The same bytes mean something else here.
        assert_ne!(textures.want(&pixels(Alpha::Straight)), number);
        finish(&mut textures, &Bindings::new(device));
        let first = textures.pixels(number).clone();
        textures.sweep();
        assert_eq!(textures.want(&image.clone()), number);
        assert_eq!(textures.pixels(number), &first);
        drop((image, bytes));
        textures.sweep();
        let another = Pixels::new([1; 2], Format::Coverage, Arc::new(vec![9])).unwrap();
        assert_eq!(textures.want(&another), number);
    }

    /// A film with many large images could take more memory than there is.
    #[test]
    fn uploads_that_wait_the_longest_go_when_there_is_no_room() {
        let (device, queue) = device();
        let bindings = Bindings::new(device);
        let mut textures = Textures::with_room(device, queue, 3 * 16);
        let image = |color| {
            let bytes = Arc::new(vec![color; 16]);
            Pixels::new([2; 2], Format::Color(Alpha::Opaque), bytes).unwrap()
        };
        let images: Vec<_> = (0..4).map(image).collect();
        // The uploads of a picture that shows some of the images.
        let mut show = |some: &[usize]| {
            let some = some.iter().map(|&number| textures.want(&images[number]));
            let some: Vec<_> = some.collect();
            finish(&mut textures, &bindings);
            let uploads = some.iter().map(|&number| textures.pixels(number).clone());
            let uploads: Vec<_> = uploads.collect();
            textures.sweep();
            uploads
        };
        let [first, second, third] = [0, 1, 2].map(|number| show(&[number]));
        assert_eq!(show(&[0]), first);
        // Now the second one waits the longest, and there is no room for a fourth.
        show(&[3]);
        assert_eq!([show(&[2]), show(&[0])], [third, first]);
        assert_ne!(show(&[1]), second);
        // A picture gets all that it shows, and the next one finds it there.
        let all = show(&[0, 1, 2, 3]);
        assert_eq!(show(&[0, 1, 2, 3]), all);
        assert_eq!(textures.bytes(), 4 * 16);
    }

    /// Somebody still holds the last frames of a movie, to go back to them.
    #[test]
    fn a_movie_that_went_on_keeps_one_frame() {
        let (device, queue) = device();
        let bindings = Bindings::new(device);
        let mut textures = Textures::new(device, queue);
        let frame = |color| Pixels::new([2; 2], Format::Video, Arc::new(vec![color; 6])).unwrap();
        let frames = [1, 2].map(frame);
        let mut show = |frame| {
            let number = textures.want(&frames[frame]);
            finish(&mut textures, &bindings);
            let group = textures.pixels(number).clone();
            textures.sweep();
            (group, textures.bytes())
        };
        let first = show(0);
        assert_eq!((show(0), first.1), (first.clone(), 16));
        let second = show(1);
        assert!(second.0 != first.0 && second.1 == 16);
        assert_ne!(show(0).0, first.0);
    }

    #[test]
    fn pixels_that_were_never_uploaded_go_with_their_picture() {
        let (device, queue) = device();
        let mut textures = Textures::new(device, queue);
        for color in 0..5 {
            let bytes = Arc::new(vec![color; 16]);
            let pixels = Pixels::new([2; 2], Format::Color(Alpha::Opaque), bytes).unwrap();
            textures.want(&pixels);
            textures.sweep();
            assert_eq!((textures.bytes(), textures.waiting.len()), (0, 0));
            // Somebody still holds them, and the next picture can show them.
            let number = textures.want(&pixels);
            finish(&mut textures, &Bindings::new(device));
            textures.pixels(number);
        }
        textures.sweep();
        assert_eq!(textures.bytes(), 0);
    }
}

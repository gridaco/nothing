//! Several images side by side on one texture.

/// The format of every sheet.
pub(crate) const SHEET: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Counts masks, and tells what has painted a sample last.
pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;
/// Every device keeps so many samples of a pixel.
pub(crate) const SAMPLES: u32 = 4;
/// Masks are counted in these bits of a sample.
pub(crate) const COUNTED: u32 = 0x7f;
/// This one says that nothing is painted there.
pub(crate) const SPARED: u32 = 0x80;

/// The longest side of a texture that every device has.
pub(crate) const LONGEST: u32 = 8192;

/// How many pixels a sheet has at most, unless a single image needs more. A
/// picture in 4K fits once. Some devices paint nothing on sheets that are four
/// times as large, and don't say so.
pub(crate) const ROOM: u64 = 8_650_000;

/// Lays boxes in rows, each into the lowest row that it fits.
pub(crate) struct Rows {
    limit: [u32; 2],
    rows: Vec<Row>,
    size: [u32; 2],
}

struct Row {
    top: u32,
    height: u32,
    used: u32,
}

impl Rows {
    pub(crate) fn new(limit: [u32; 2]) -> Self {
        Self {
            limit,
            rows: Vec::new(),
            size: [0; 2],
        }
    }

    /// Where a box goes. `None` if there is no room left for it.
    pub(crate) fn place(&mut self, [width, height]: [u32; 2]) -> Option<[u32; 2]> {
        let limit = self.limit[0];
        let fits = |row: &&mut Row| row.height >= height && limit - row.used >= width;
        let row = self
            .rows
            .iter_mut()
            .filter(fits)
            .min_by_key(|row| row.height);
        // A row that wastes most of its height would better hold others.
        let row = match row.filter(|row| row.height / 2 <= height) {
            Some(row) => row,
            None => {
                let top = self.size[1];
                if width > limit || height > self.limit[1] - top {
                    return None;
                }
                self.size[1] += height;
                self.rows.push(Row {
                    top,
                    height,
                    used: 0,
                });
                self.rows.last_mut()?
            }
        };
        let at = [row.used, row.top];
        row.used += width;
        self.size[0] = self.size[0].max(row.used);
        Some(at)
    }

    /// The size of the box around all of them.
    pub(crate) fn size(&self) -> [u32; 2] {
        self.size
    }
}

/// Boxes side by side on one texture.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Shelf {
    pub(crate) size: [u32; 2],
    /// What each box is for, and where its corner is.
    pub(crate) boxes: Vec<(usize, [u32; 2])>,
}

/// Lay boxes on as few textures as they fit on.
pub(crate) fn shelves(mut boxes: Vec<(usize, [u32; 2])>) -> Vec<Shelf> {
    // Rows waste least when boxes of the same height follow each other.
    boxes.sort_by_key(|&(number, [width, height])| std::cmp::Reverse((height, width, number)));
    let mut shelves = Vec::new();
    while !boxes.is_empty() {
        let limit = around(boxes.iter().map(|&(_, size)| size));
        let mut rows = Rows::new(limit);
        let mut here = Vec::new();
        boxes.retain(|&(number, size)| match rows.place(size) {
            Some(at) => {
                here.push((number, at));
                false
            }
            None => true,
        });
        shelves.push(Shelf {
            size: rows.size(),
            boxes: here,
        });
    }
    shelves
}

/// How large a texture for some boxes can be. It has room for the first one,
/// which has to be the tallest.
pub(crate) fn around(sizes: impl Iterator<Item = [u32; 2]> + Clone) -> [u32; 2] {
    let first = sizes.clone().next().unwrap_or_default();
    let [width, height] = first.map(|side| side.max(1));
    let widest = sizes.clone().map(|size| size[0]).max().unwrap_or(1);
    let area: u64 = sizes
        .map(|[width, height]| u64::from(width) * u64::from(height))
        .sum();
    let across = (area * 5 / 4).isqrt().min(LONGEST.into()) as u32;
    // Something wide and something tall can take too much side by side.
    let most = (ROOM / u64::from(height)).min(LONGEST.into()) as u32;
    let across = across.max(widest).min(most).max(width);
    let down = (ROOM / u64::from(across)).min(LONGEST.into()) as u32;
    [across, down.max(height)]
}

/// The same block of images several times over, once for each pass that is
/// painted at the same time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tiles {
    pub(crate) size: [u32; 2],
    pub(crate) columns: u32,
    pub(crate) count: u32,
}

impl Tiles {
    pub(crate) fn new(size: [u32; 2], count: u32) -> Self {
        Self {
            size,
            columns: (LONGEST / size[0].max(1)).clamp(1, count),
            count,
        }
    }

    /// How large the sheet has to be.
    pub(crate) fn sheet(&self) -> [u32; 2] {
        let rows = self.count.div_ceil(self.columns);
        [self.size[0] * self.columns, self.size[1] * rows]
    }

    /// How many blocks of a size fit on a sheet, and how large the blocks on
    /// other sheets can be, so that just as many fit.
    pub(crate) fn fit([width, height]: [u32; 2], passes: u32) -> (u32, [u32; 2]) {
        let block = u64::from(width) * u64::from(height);
        let count = (ROOM / block.max(1)).clamp(1, u64::from(passes));
        let room = (ROOM / count).max(block);
        let widest = (room / u64::from(height.max(1))).min(u64::from(LONGEST));
        let across = room
            .isqrt()
            .clamp(u64::from(width), widest.max(width.into()));
        let down = (room / across.max(1)).min(u64::from(LONGEST));
        (count as u32, [across as u32, down as u32])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_never_overlap_and_stay_inside() {
        let mut random = 7_u32;
        let mut next = |below: u32| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 16) % below + 1
        };
        let limit = [1000, 700];
        let mut rows = Rows::new(limit);
        let mut placed: Vec<([u32; 2], [u32; 2])> = Vec::new();
        for _ in 0..200 {
            let size = [next(120), next(90)];
            let Some(at) = rows.place(size) else {
                continue;
            };
            for (other, other_size) in &placed {
                let apart = |axis: usize| {
                    at[axis] + size[axis] <= other[axis]
                        || other[axis] + other_size[axis] <= at[axis]
                };
                assert!(apart(0) || apart(1));
            }
            assert!((0..2).all(|axis| at[axis] + size[axis] <= rows.size()[axis]));
            assert!((0..2).all(|axis| rows.size()[axis] <= limit[axis]));
            placed.push((at, size));
        }
        let area =
            |sizes: &mut dyn Iterator<Item = [u32; 2]>| sizes.map(|[w, h]| w * h).sum::<u32>();
        let used = area(&mut placed.iter().map(|(_, size)| *size));
        assert!(used * 10 > area(&mut [limit].into_iter()) * 6, "{used}");
    }

    #[test]
    fn something_wide_and_something_tall_take_no_more_than_there_is() {
        let mut random = 7_u32;
        let mut next = |below: u32| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 16) % below + 1
        };
        let mut boxes = vec![(0, [8000, 40]), (1, [40, 8000]), (2, [0; 2])];
        for number in 3..60 {
            let long = next(8000);
            let short = next((ROOM / u64::from(long)).min(8000) as u32);
            let mut size = [long, short];
            if next(2) == 1 {
                size.reverse();
            }
            boxes.push((number, size));
        }
        let shelves = shelves(boxes);
        let pixels = |[width, height]: [u32; 2]| u64::from(width) * u64::from(height);
        assert!(shelves.iter().all(|shelf| pixels(shelf.size) <= ROOM));
        let count = shelves.iter().map(|shelf| shelf.boxes.len()).sum::<usize>();
        assert_eq!(count, 60);
    }

    #[test]
    fn other_sheets_have_room_for_as_many_passes() {
        for size in [
            [1, 1],
            [321, 181],
            [1921, 1081],
            [3841, 2161],
            [100, 8000],
            [8000, 100],
            [6000, 4000],
        ] {
            for passes in [1, 8, 16, 64] {
                let (count, room) = Tiles::fit(size, passes);
                assert!((1..=passes).contains(&count));
                assert!(
                    (0..2).all(|axis| room[axis] >= size[axis]),
                    "{size:?} {room:?}"
                );
                for block in [size, room] {
                    let sheet = Tiles::new(block, count).sheet();
                    assert!(
                        sheet.iter().all(|&side| side <= LONGEST),
                        "{block:?} {sheet:?}"
                    );
                }
            }
        }
        assert_eq!(Tiles::fit([1921, 1081], 16).0, 4);
        assert_eq!(Tiles::fit([3841, 2161], 16).0, 1);
    }
}

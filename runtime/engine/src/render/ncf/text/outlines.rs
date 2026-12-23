//! The outlines of placed glyphs, joined into one. An unchanged union is
//! reused. Paragraph layout, substitution, diagnostics and the current paint
//! still run each time.
use super::paragraph::PositionedText;
use crate::render::ncf::{finite_scalar, fonts::ResolvedFace, moment::Moment, outline::Region};
use anyhow::{Context, Result, ensure};
use rustybuzz::ttf_parser::OutlineBuilder;
use skia_safe::{Path, PathBuilder, PathOp, Rect};
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::{Arc, Weak},
};

const BYTES: usize = 1 << 20;
const ENTRIES: usize = 8;
const GLYPHS: usize = 1024;
// Weak references may keep the empty Arc allocation after a face is
// dropped. Charge one per glyph even in a run that shares a live face.
const PLACED_BYTES: usize =
    size_of::<Placed>() + size_of::<ResolvedFace>() + 2 * size_of::<usize>();

// Keep a weak identity for the exact immutable face, including its index
// and variations. A missing outline only succeeds for blank source text.
struct Placed {
    face: Weak<ResolvedFace>,
    id: u16,
    position: [u64; 3],
    blank: bool,
}

impl PartialEq for Placed {
    fn eq(&self, other: &Self) -> bool {
        self.face.ptr_eq(&other.face)
            && self.id == other.id
            && self.position == other.position
            && self.blank == other.blank
    }
}

#[derive(PartialEq)]
struct Key(Vec<Placed>);

impl Key {
    fn new(layout: &PositionedText<'_, '_>) -> Option<Self> {
        let paragraph = &layout.paragraph;
        if paragraph.runs.len() != 1 || paragraph.fills.len() != 1 {
            return None;
        }
        let len = layout
            .lines
            .iter()
            .map(|line| line.glyphs.len())
            .sum::<usize>();
        if !(2..=GLYPHS).contains(&len) {
            return None;
        }
        let mut placed = Vec::with_capacity(len);
        for (i, line) in layout.lines.iter().enumerate() {
            let [left, baseline] = layout.line_origin(i, line.width);
            finite_scalar(left).ok()?;
            finite_scalar(baseline).ok()?;
            for glyph in &line.glyphs {
                if glyph.missing {
                    return None;
                }
                let source = &paragraph.copy[glyph.cluster.clone()];
                placed.push(Placed {
                    face: Arc::downgrade(&glyph.face),
                    id: glyph.id.0,
                    position: [left + glyph.x, baseline - glyph.y, glyph.scale].map(f64::to_bits),
                    blank: source
                        .chars()
                        .all(|ch| ch.is_whitespace() || ch.is_control()),
                });
            }
        }
        Some(Self(placed))
    }
}

struct Entry {
    key: Key,
    region: Region,
    bytes: usize,
}

#[derive(Default)]
pub(in crate::render::ncf) struct Outlines(RefCell<VecDeque<Entry>>);

impl Outlines {
    pub(super) fn resolve(
        &self,
        layout: &PositionedText<'_, '_>,
        build: impl FnOnce() -> Result<Region>,
    ) -> Result<Region> {
        let Some(key) = Key::new(layout) else {
            return build();
        };
        if let Some(region) = self.find(&key) {
            #[cfg(test)]
            HITS.set(HITS.get() + 1);
            return Ok(region);
        }
        let region = build()?;
        self.remember(key, &region);
        Ok(region)
    }

    fn find(&self, key: &Key) -> Option<Region> {
        let mut paths = self.0.borrow_mut();
        let i = paths.iter().position(|r| r.key == *key)?;
        let entry = paths.remove(i)?;
        let region = entry.region.clone();
        paths.push_back(entry);
        Some(region)
    }

    fn remember(&self, key: Key, region: &Region) {
        // Whoever gets the region later shares this one outline.
        region.outline();
        let bytes = size_of::<Entry>()
            + key.0.capacity() * PLACED_BYTES
            + 2 * region.path.approximate_bytes_used();
        if bytes > BYTES {
            return;
        }
        let mut paths = self.0.borrow_mut();
        let mut used = paths.iter().map(|p| p.bytes).sum::<usize>();
        while paths.len() >= ENTRIES || used + bytes > BYTES {
            used -= paths.pop_front().unwrap().bytes;
        }
        paths.push_back(Entry {
            key,
            region: region.clone(),
            bytes,
        });
    }
}

struct Outline {
    path: PathBuilder,
    x: f64,
    y: f64,
    scale: f64,
}

impl Outline {
    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        (
            (self.x + f64::from(x) * self.scale) as f32,
            (self.y - f64::from(y) * self.scale) as f32,
        )
    }
}

impl OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.point(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.point(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.path.quad_to(self.point(x1, y1), self.point(x, y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path
            .cubic_to(self.point(x1, y1), self.point(x2, y2), self.point(x, y));
    }
    fn close(&mut self) {
        self.path.close();
    }
}

pub(super) fn outline(
    ctx: &Moment<'_>,
    layout: &PositionedText<'_, '_>,
    ink: &mut [Path],
    appearance: bool,
    editing: bool,
) -> Result<Path> {
    let paragraph = &layout.paragraph;
    let mut path = Path::new();
    let separate_ink = appearance && ink.len() > 1;
    for (i, line) in layout.lines.iter().enumerate() {
        let [left, baseline] = layout.line_origin(i, line.width);
        finite_scalar(left)?;
        finite_scalar(baseline)?;
        for glyph in &line.glyphs {
            let run = paragraph.run_at(glyph.cluster.start);
            let first = &paragraph.runs[run];
            if appearance {
                for run in &paragraph.runs[run..=paragraph.run_at(glyph.cluster.end - 1)] {
                    ensure!(
                        first.style.ink == run.style.ink,
                        "{}",
                        ctx.error(
                            run.owner,
                            "a shaped glyph cluster crosses a span fill boundary"
                        )
                    );
                }
            }
            let source = &paragraph.copy[glyph.cluster.clone()];
            let face = glyph.face.face();
            let mut outline = Outline {
                path: PathBuilder::new(),
                x: left + glyph.x,
                y: baseline - glyph.y,
                scale: glyph.scale,
            };
            let glyph_path = if face.outline_glyph(glyph.id, &mut outline).is_some() {
                outline.path.detach()
            } else if glyph.missing {
                let em = glyph.scale * f64::from(face.units_per_em());
                let x = outline.x;
                let y = outline.y;
                let mut mark = PathBuilder::new();
                mark.add_rect(
                    Rect::new(
                        finite_scalar(x + em * 0.1)?,
                        finite_scalar(y - em * 0.7)?,
                        finite_scalar(x + em * 0.5)?,
                        finite_scalar(y)?,
                    ),
                    None,
                    None,
                );
                mark.detach()
            } else {
                ensure!(
                    source
                        .chars()
                        .all(|ch| ch.is_whitespace() || ch.is_control())
                        || editing,
                    "{}",
                    ctx.error(
                        first.owner,
                        format!(
                            "glyph has no usable monochrome outline at text bytes {}..{}",
                            paragraph.source_offset(glyph.cluster.start),
                            paragraph.source_offset(glyph.cluster.end),
                        )
                    )
                );
                continue;
            };
            ensure!(
                glyph_path.is_finite(),
                "{}",
                ctx.error(first.owner, "glyph exceeds native coordinates")
            );
            path = union(&path, &glyph_path)?;
            if separate_ink && paragraph.fills[first.style.ink].is_some() {
                let fill = &mut ink[first.style.ink];
                *fill = union(fill, &glyph_path)?;
            }
        }
    }
    Ok(path)
}

fn union(a: &Path, b: &Path) -> Result<Path> {
    if a.is_empty() {
        return Ok(b.clone());
    }
    a.op(b, PathOp::Union)
        .context("could not combine positioned glyphs")
}

#[cfg(test)]
thread_local! {static HITS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_evict_by_size_and_age_and_check_blank_clusters() {
        let key = |id, blank| {
            Key(vec![Placed {
                face: Weak::new(),
                id,
                position: [0; 3],
                blank,
            }])
        };
        let outlines = Outlines::default();
        for i in 0..ENTRIES {
            outlines.remember(key(i as u16, false), &Region::default());
        }
        assert!(outlines.find(&key(0, true)).is_none());
        assert!(outlines.find(&key(0, false)).is_some());
        outlines.remember(key(80, false), &Region::default());
        assert!(outlines.find(&key(1, false)).is_none());
        assert_eq!(outlines.0.borrow().len(), ENTRIES);
        let mut large = key(81, false);
        large.0.reserve(BYTES / size_of::<Placed>());
        outlines.remember(large, &Region::default());
        assert!(outlines.find(&key(81, false)).is_none());
        let mut near = key(82, false);
        near.0.reserve_exact(BYTES / PLACED_BYTES / 2);
        outlines.remember(near, &Region::default());
        let mut other = key(83, false);
        other.0.reserve_exact(BYTES / PLACED_BYTES / 2);
        outlines.remember(other, &Region::default());
        assert!(outlines.find(&key(82, false)).is_none());
        assert!(outlines.find(&key(83, false)).is_some());
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64", feature = "skia-gpu"))]
    #[test]
    fn only_the_ordered_outlines_survive_a_paint_change() -> Result<()> {
        use crate::render::gpu::Gpu;
        use crate::render::ncf::{Kept, Scene};
        use crate::{FrameRate, RenderBackend, RenderPainter, graphics::SampleTime};
        use nothing_format::{fonts::FontBindings, ncf::NcfDocument};

        let dir = tempfile::tempdir()?;
        let root = dir.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let source = r##"<scene width="200" height="80" frame-rate="24">
            <shape>
              <text x="10" y="36" font-family="NCF Arithmetic" font-size="20">ABC<animate attributeName="font-size" fill="freeze">
                <key frame="0" value="20" ease="hold"/><key frame="2" value="25"/>
              </animate><animate attributeName="value" fill="freeze">
                <key frame="0" value="ABC" ease="hold"/><key frame="3" value="CBA" ease="hold"/><key frame="4" value="C A"/>
              </animate><animate attributeName="x" fill="freeze">
                <key frame="0" value="10" ease="hold"/><key frame="5" value="13.5"/>
              </animate></text>
              <fill><paint><solid color="#FF0000FF">
               <animate attributeName="color" fill="freeze">
                <key frame="0" value="#FF0000FF" ease="hold"/><key frame="1" value="#0000FFFF"/>
               </animate>
              </solid></paint></fill>
            </shape>
        </scene>"##;
        let prepare = || {
            Scene::prepare(
                Arc::new(NcfDocument::parse(
                    root.join("caption.nothing"),
                    source.to_owned(),
                )?),
                Arc::new(FontBindings::load(root, &mut |_| {})?),
                &mut |_| unreachable!(),
                &mut |_| {},
            )
        };
        let scene = prepare()?;
        let mut gpu = Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let render = |gpu: &mut Gpu, scene: &Scene, frame, hit| -> Result<Vec<u8>> {
            let draw = |gpu: &mut Gpu, reuse: bool| -> Result<_> {
                let fresh = Kept::default();
                let (picture, diag) = crate::render_policy::capture(|| {
                    scene.describe(
                        [200, 80].into(),
                        true,
                        (SampleTime::at(frame, None, 0), FrameRate(24, 1)),
                        if reuse {
                            gpu.ncf_kept_for_test()
                        } else {
                            &fresh
                        },
                        0..usize::MAX,
                        None,
                    )
                });
                let (texture, _) = gpu.skia_for_test().paint_picture(&picture?, None)?;
                Ok((gpu.read_texture(&texture)?, diag))
            };
            HITS.set(0);
            let fresh = draw(gpu, false)?;
            let cached = draw(gpu, true)?;
            assert_eq!(HITS.get(), usize::from(hit), "frame {frame}");
            assert!(cached == fresh);
            Ok(cached.0)
        };
        let red = render(&mut gpu, &scene, 0, false)?;
        let blue = render(&mut gpu, &scene, 1, true)?;
        assert!(red != blue);
        let bigger = render(&mut gpu, &scene, 2, false)?;
        assert!(bigger != blue);
        // This face maps A, B and C to the same box glyph. Reversing
        // the copy keeps the outline, replacing a box with a space does not.
        assert!(bigger == render(&mut gpu, &scene, 3, true)?);
        let changed = render(&mut gpu, &scene, 4, false)?;
        assert!(bigger != changed);
        let moved = render(&mut gpu, &scene, 5, false)?;
        assert!(changed != moved);
        assert!(changed == render(&mut gpu, &scene, 4, true)?);
        // A newly bound face has a different identity, even with identical bytes.
        assert!(red == render(&mut gpu, &prepare()?, 0, false)?);
        assert!(red == render(&mut gpu, &scene, 0, true)?);
        gpu.clear_ncf_caches();
        assert!(red == render(&mut gpu, &scene, 0, false)?);
        Ok(())
    }
}

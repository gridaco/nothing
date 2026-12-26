//! Native timeline geometry is expressed in window points. Only painting converts it to
//! drawable pixels, so high-DPI input and the playhead use exactly the same coordinate space.
mod strip;

use anyhow::Result;
use nothing_engine::{Project, interface::InterfacePainter, preview::Thumbnail};
use nothing_picture::Items;
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect as SdlRect,
    render::{ScaleMode, Texture, TextureCreator, WindowCanvas},
    video::WindowContext,
};
use std::{collections::BTreeMap, mem, sync::Arc};
use strip::Strip;

const GUTTER: i32 = 79;
pub(super) const STRIP_HEIGHT: u32 = 164;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Toggle,
    Inspector,
    Seek(u32),
    None,
}

#[derive(Clone, Copy)]
pub struct Layout {
    w: i32,
    h: i32,
    panel: i32,
    left: i32,
    right: i32,
    total: u32,
}

impl Layout {
    pub fn new((w, h): (u32, u32), total_frames: u32) -> Self {
        let w = w.clamp(1, i32::MAX as u32) as i32;
        let h = h.clamp(1, i32::MAX as u32) as i32;
        let left = GUTTER.min(w / 4);
        Self {
            w,
            h,
            panel: (h - STRIP_HEIGHT as i32).max(0),
            left,
            right: (w - 16).max(left + 1).min(w),
            total: total_frames.max(1),
        }
    }

    pub fn frame_at(&self, x: i32) -> u32 {
        let span = (self.right - self.left - 1).max(1);
        let offset = (x - self.left).clamp(0, span);
        ((u64::from(self.total - 1) * offset as u64 + span as u64 / 2) / span as u64) as u32
    }

    fn x_at(&self, frame: u32) -> i32 {
        let span = (self.right - self.left - 1).max(0);
        let last = self.total.saturating_sub(1).max(1);
        self.left
            + ((u64::from(frame.min(last)) * span as u64 + u64::from(last) / 2) / u64::from(last))
                as i32
    }

    pub fn point_at(&self, frame: u32) -> (i32, i32) {
        (self.x_at(frame), self.panel + 92)
    }

    pub fn hit(&self, x: i32, y: i32) -> Hit {
        let y = y - self.panel;
        if (12..57).contains(&x) && (6..44).contains(&y) {
            Hit::Toggle
        } else if (self.w - 108..self.w - 12).contains(&x) && (6..44).contains(&y) {
            Hit::Inspector
        } else if (self.left..self.right).contains(&x) && (50..155).contains(&y) {
            Hit::Seek(self.frame_at(x))
        } else {
            Hit::None
        }
    }

    fn boundary(&self, frame: u32) -> f64 {
        let share = f64::from(frame) / f64::from(self.total);
        f64::from(self.left) + f64::from(self.right - self.left) * share
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Scale(f64, f64);

impl Scale {
    fn rect(self, x: f64, y: f64, w: f64, h: f64) -> SdlRect {
        let left = (x * self.0).round() as i32;
        let top = (y * self.1).round() as i32;
        let right = ((x + w) * self.0).round() as i32;
        let bottom = ((y + h) * self.1).round() as i32;
        SdlRect::new(
            left,
            top,
            (right - left).max(1) as u32,
            (bottom - top).max(1) as u32,
        )
    }
}

/// Something that is painted anew only when it has changed.
struct Sheet<T> {
    shown: Option<T>,
    is_due: bool,
}

impl<T> Default for Sheet<T> {
    fn default() -> Self {
        Self {
            shown: None,
            is_due: true,
        }
    }
}

impl<T> Sheet<T> {
    /// If this fails, what was shown stays, and the next call is another try.
    fn renew(&mut self, paint: impl FnOnce() -> Result<T>) -> Result<()> {
        if self.is_due {
            self.shown = Some(paint()?);
            self.is_due = false;
        }
        Ok(())
    }
}

pub struct Timeline<'a> {
    creator: &'a TextureCreator<WindowContext>,
    size: [u32; 2],
    film: Strip,
    thumbnails: BTreeMap<u32, Texture<'a>>,
    painter: InterfacePainter,
    strip: Sheet<Texture<'a>>,
    // Digits and the two transport icons are painted once per display scale.
    controls: Sheet<Texture<'a>>,
    last_geometry: Option<(i32, i32, Scale)>,
    /// Whether the last try to paint them failed.
    has_failed: bool,
}

impl<'a> Timeline<'a> {
    pub fn new(creator: &'a TextureCreator<WindowContext>, project: &Project) -> Result<Self> {
        Ok(Self {
            creator,
            size: project.size,
            film: Strip::new(project)?,
            thumbnails: BTreeMap::new(),
            painter: InterfacePainter::default(),
            strip: Sheet::default(),
            controls: Sheet::default(),
            last_geometry: None,
            has_failed: false,
        })
    }

    /// Show the project as it was read again. What paints goes on.
    pub fn reopen(&mut self, next: Self) {
        let painter = mem::take(&mut self.painter);
        *self = Self { painter, ..next };
    }

    pub fn set_thumbnail(&mut self, frame: u32, thumb: &Thumbnail) -> Result<()> {
        let [width, height] = thumb.size;
        let mut texture =
            self.creator
                .create_texture_static(PixelFormatEnum::RGBA32, width, height)?;
        texture.update(None, &thumb.rgba, width as usize * 4)?;
        texture.set_scale_mode(ScaleMode::Linear);
        self.thumbnails.insert(frame, texture);
        Ok(())
    }

    pub fn set_waveform(&mut self, peaks: Arc<[f32]>) {
        self.film.waveform = peaks;
        self.strip.is_due = true;
    }

    // The ruler, waveform and captions stay resident when background thumbnail jobs finish.
    // Each incoming thumbnail uploads only its own small texture.
    fn draw_filmstrip(
        &self,
        canvas: &mut WindowCanvas,
        layout: Layout,
        scale: Scale,
    ) -> Result<()> {
        for shot in &self.film.shots {
            let a = layout.boundary(shot.start);
            let b = layout.boundary(shot.end);
            let mut tiles = self.thumbnails.range(shot.start..shot.end).peekable();
            if tiles.peek().is_none() {
                continue;
            }
            let mut previous_edge = a + if shot.start == 0 { 0. } else { 2. };
            while let Some((frame, tile)) = tiles.next() {
                let center = layout.boundary(*frame);
                let next_edge = tiles
                    .peek()
                    .map_or(b, |(next, _)| (center + layout.boundary(**next)) * 0.5);
                // Leave distant, unsampled time empty as the filmstrip fills.
                let left = previous_edge.max(center - 76.);
                let right = next_edge.min(center + 76.);
                previous_edge = next_edge;
                if right - left < 1. {
                    continue;
                }
                let top = if shot.cameras.is_empty() { 76. } else { 90. };
                let panel = f64::from(layout.panel);
                let dst = scale.rect(left, panel + top, right - left, 118. - top);
                let source = tile.query();
                let fit = (dst.width() as f32 / source.width as f32)
                    .max(dst.height() as f32 / source.height as f32);
                let sw = (dst.width() as f32 / fit)
                    .round()
                    .clamp(1., source.width as f32) as u32;
                let sh = (dst.height() as f32 / fit)
                    .round()
                    .clamp(1., source.height as f32) as u32;
                let crop = SdlRect::new(
                    ((source.width - sw) / 2) as i32,
                    ((source.height - sh) / 2) as i32,
                    sw,
                    sh,
                );
                canvas.copy(tile, crop, dst).map_err(anyhow::Error::msg)?;
            }
            if let Some(width) = shot.name_width(b - a)
                && let Some(strip) = &self.strip.shown
            {
                let panel = f64::from(layout.panel);
                let source = scale.rect(a + 4., 99., width + 8., 16.);
                let dst = scale.rect(a + 4., panel + 99., width + 8., 16.);
                canvas
                    .copy(strip, source, dst)
                    .map_err(anyhow::Error::msg)?;
            }
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        canvas: &mut WindowCanvas,
        movie: Option<&Texture<'_>>,
        playhead: u32,
        displayed: Option<u32>,
        playing: bool,
        inspector_height: u32,
    ) -> Result<()> {
        let (w, h) = canvas.window().size();
        let (dw, dh) = canvas.output_size().map_err(anyhow::Error::msg)?;
        if w == 0 || h == 0 || dw == 0 || dh == 0 {
            return Ok(());
        }
        let layout = Layout::new((w, h), self.film.total);
        let scale = Scale(f64::from(dw) / f64::from(w), f64::from(dh) / f64::from(h));
        let geometry = (layout.w, layout.h, scale);
        if self.last_geometry != Some(geometry) {
            self.strip.is_due = true;
            self.controls.is_due |= self.last_geometry.is_none_or(|(_, _, old)| old != scale);
            self.last_geometry = Some(geometry);
        }
        let [w, panel_y] = [layout.w, layout.panel].map(f64::from);
        let panel = scale.rect(0., panel_y, w, f64::from(layout.h - layout.panel));
        self.paint(layout, scale, panel.size());
        canvas.set_draw_color(Color::RGB(15, 16, 18));
        canvas.clear();
        if let Some(movie) = movie {
            let available_w = (w - 24.).max(1.);
            let movie_bottom = (panel_y - f64::from(inspector_height)).max(1.);
            let available_h = (movie_bottom - 20.).max(1.);
            let [film_w, film_h] = self.size.map(f64::from);
            let fit = (available_w / film_w).min(available_h / film_h);
            let (mw, mh) = (film_w * fit, film_h * fit);
            canvas
                .copy(
                    movie,
                    None,
                    scale.rect((w - mw) / 2., (movie_bottom - mh) / 2., mw, mh),
                )
                .map_err(anyhow::Error::msg)?;
        }
        let copy = |r: std::result::Result<(), String>| r.map_err(anyhow::Error::msg);
        if let Some(strip) = &self.strip.shown {
            copy(canvas.copy(strip, None, panel))?;
        } else {
            canvas.set_draw_color(Color::RGB(32, 34, 38));
            copy(canvas.fill_rect(panel))?;
        }
        self.draw_filmstrip(canvas, layout, scale)?;
        self.draw_controls(canvas, layout, scale, playhead, playing)?;
        // A subdued cursor shows the actually displayed picture while a seek is still in flight.
        if let Some(frame) = displayed.filter(|f| *f != playhead) {
            canvas.set_draw_color(Color::RGB(165, 169, 174));
            let x = f64::from(layout.x_at(frame));
            copy(canvas.fill_rect(scale.rect(x, panel_y + 74., 1., 77.)))?;
        }
        let x = f64::from(layout.x_at(playhead));
        canvas.set_draw_color(Color::RGB(250, 192, 93));
        copy(canvas.fill_rect(scale.rect(x, panel_y + 67., 1.5, 85.)))?;
        for row in 0..5 {
            let half = f64::from(4 - row);
            copy(canvas.fill_rect(scale.rect(
                x - half,
                panel_y + 64. + f64::from(row),
                half * 2. + 1.,
                1.,
            )))?;
        }
        Ok(())
    }

    /// The icon of the button, the time and the number of the frame.
    fn draw_controls(
        &self,
        canvas: &mut WindowCanvas,
        layout: Layout,
        scale: Scale,
        playhead: u32,
        playing: bool,
    ) -> Result<()> {
        let Some(controls) = &self.controls.shown else {
            return Ok(());
        };
        let mut copy = |[x, y]: [f64; 2], [width, height]: [f64; 2], [to_x, to_y]: [f64; 2]| {
            let from = scale.rect(x, y, width, height);
            let to = scale.rect(to_x, f64::from(layout.panel) + to_y, width, height);
            canvas.copy(controls, from, to).map_err(anyhow::Error::msg)
        };
        let icon = if playing { 20. } else { 0. };
        copy([icon, 25.], [20., 22.], [24., 14.])?;
        let mut digits = |text: &str, mut x: f64, step: f64| -> Result<()> {
            for byte in text.bytes() {
                let (number, width) = match byte {
                    b'0'..=b'9' => (byte - b'0', step),
                    b':' => (10, 4.),
                    b'.' => (11, 4.),
                    _ => continue,
                };
                copy([f64::from(number) * 12., 0.], [width, 22.], [x, 12.])?;
                x += width;
            }
            Ok(())
        };
        digits(&self.film.time(playhead), strip::TIME_X, 10.)?;
        if layout.w > 510 {
            digits(&playhead.to_string(), self.film.length_x() + 148., 9.)?;
        }
        Ok(())
    }

    /// Paint what has changed. If that fails, the film goes on without it.
    fn paint(&mut self, layout: Layout, scale: Scale, panel: (u32, u32)) {
        let (creator, painter) = (self.creator, &mut self.painter);
        let mut texture = |items: &Items, (width, height): (u32, u32)| -> Result<_> {
            let pixels = painter.panel(items, [width, height])?;
            let mut texture =
                creator.create_texture_static(PixelFormatEnum::RGBA32, width, height)?;
            texture.update(None, &pixels, width as usize * 4)?;
            Ok(texture)
        };
        let painted = (self.strip)
            .renew(|| texture(&self.film.picture(layout, scale), panel))
            .and_then(|()| {
                let sheet = scale.rect(0., 0., 150., 52.).size();
                (self.controls).renew(|| texture(&self.film.controls([150., 52.], scale), sheet))
            });
        let had_failed = mem::replace(&mut self.has_failed, painted.is_err());
        if let Err(error) = painted
            && !had_failed
        {
            eprintln!("Timeline strip: {error:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;
    #[test]
    fn first_last_and_cut_share_the_cursor_transform() {
        let l = Layout::new((1080, 720), 300);
        for f in [0, 1, 149, 150, 299] {
            let (x, y) = l.point_at(f);
            assert_eq!(l.hit(x, y), Hit::Seek(f));
        }
        assert_eq!(l.frame_at(l.left - 200), 0);
        assert_eq!(l.frame_at(l.right + 200), 299);
        assert_eq!(l.hit(35, l.panel + 25), Hit::Toggle);
        assert_eq!(l.hit(80, l.panel - 1), Hit::None);
    }
    #[test]
    fn scales_and_single_frame_projects_keep_endpoints_in_bounds() {
        let l = Layout::new((475, 300), 1);
        assert_eq!(l.frame_at(l.right), 0);
        assert_eq!(l.hit(l.left, l.panel + 93), Hit::Seek(0));
        let r = Scale(2., 2.).rect(14., 9., 39., 31.);
        assert_eq!((r.x(), r.y(), r.width(), r.height()), (28, 18, 78, 62));
    }
    #[test]
    fn what_is_shown_stays_until_the_next_can_be_painted() {
        let mut sheet = Sheet::default();
        assert!(sheet.renew(|| bail!("the card is gone")).is_err());
        assert_eq!(sheet.shown, None);
        sheet.renew(|| Ok(1)).unwrap();
        sheet.renew(|| bail!("nothing has changed")).unwrap();
        sheet.is_due = true;
        assert!(sheet.renew(|| bail!("the card is gone")).is_err());
        assert_eq!(sheet.shown, Some(1));
        sheet.renew(|| Ok(2)).unwrap();
        assert_eq!(sheet.shown, Some(2));
    }
}

//! Native timeline geometry is expressed in window points. Only painting converts it to
//! drawable pixels, so high-DPI input and the playhead use exactly the same coordinate space.
mod strip;

use anyhow::{Context, Result};
use nothing_engine::{Project, interface::InterfacePainter, preview::Thumbnail};
use nothing_picture::Items;
use sdl2::{
    pixels::{Color, PixelFormatEnum},
    rect::Rect as SdlRect,
    render::{ScaleMode, Texture, TextureCreator, WindowCanvas},
    video::WindowContext,
};
use std::{collections::BTreeMap, sync::Arc};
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

pub struct Timeline<'a> {
    creator: &'a TextureCreator<WindowContext>,
    size: [u32; 2],
    film: Strip,
    thumbnails: BTreeMap<u32, Texture<'a>>,
    painter: InterfacePainter,
    strip: Option<Texture<'a>>,
    // Digits and the two transport icons are painted once per display scale.
    controls: Option<Texture<'a>>,
    last_geometry: Option<(i32, i32, Scale)>,
}

impl<'a> Timeline<'a> {
    pub fn new(creator: &'a TextureCreator<WindowContext>, project: &Project) -> Result<Self> {
        Ok(Self {
            creator,
            size: project.size,
            film: Strip::new(project)?,
            thumbnails: BTreeMap::new(),
            painter: InterfacePainter::default(),
            strip: None,
            controls: None,
            last_geometry: None,
        })
    }

    /// Show the project as it was read again. What paints goes on.
    pub fn reopen(&mut self, next: Self) {
        let painter = std::mem::take(&mut self.painter);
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
        self.strip = None;
    }

    // The ruler, waveform and captions stay resident when background thumbnail jobs finish.
    // Each incoming thumbnail uploads only its own small texture.
    fn draw_filmstrip(
        &self,
        canvas: &mut WindowCanvas,
        layout: Layout,
        scale: Scale,
        strip: &Texture<'_>,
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
            if let Some(width) = shot.name_width(b - a) {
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
            self.strip = None;
            if self.last_geometry.is_none_or(|(_, _, old)| old != scale) {
                self.controls = None;
            }
            self.last_geometry = Some(geometry);
        }
        let [w, panel_y] = [layout.w, layout.panel].map(f64::from);
        let panel = scale.rect(0., panel_y, w, f64::from(layout.h - layout.panel));
        if self.strip.is_none() {
            let strip = self.film.picture(layout, scale);
            self.strip = Some(self.texture(&strip, panel.size())?);
        }
        if self.controls.is_none() {
            let sheet = scale.rect(0., 0., 150., 52.);
            let controls = self.film.controls([150., 52.], scale);
            self.controls = Some(self.texture(&controls, sheet.size())?);
        }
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
        let strip = self.strip.as_ref().unwrap();
        copy(canvas.copy(strip, None, panel))?;
        self.draw_filmstrip(canvas, layout, scale, strip)?;
        let controls = self.controls.as_ref().unwrap();
        let icon_x = if playing { 20. } else { 0. };
        copy(canvas.copy(
            controls,
            scale.rect(icon_x, 25., 20., 22.),
            scale.rect(24., panel_y + 14., 20., 22.),
        ))?;
        let digits = |renderer: &mut WindowCanvas, text: &str, x: f64, step: f64| -> Result<()> {
            let mut left = x;
            for b in text.bytes() {
                let g = match b {
                    b'0'..=b'9' => b - b'0',
                    b':' => 10,
                    b'.' => 11,
                    _ => continue,
                };
                let advance = if b.is_ascii_digit() { step } else { 4. };
                copy(renderer.copy(
                    controls,
                    scale.rect(f64::from(g) * 12., 0., advance, 22.),
                    scale.rect(left, panel_y + 12., advance, 22.),
                ))?;
                left += advance;
            }
            Ok(())
        };
        digits(canvas, &self.film.time(playhead), strip::TIME_X, 10.)?;
        if w > 510. {
            let frame_x = self.film.length_x() + 148.;
            digits(canvas, &playhead.to_string(), frame_x, 9.)?;
        }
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

    /// The upper left part of a picture, in pixels.
    fn texture(&mut self, items: &Items, (width, height): (u32, u32)) -> Result<Texture<'a>> {
        let pixels = self
            .painter
            .panel(items, [width, height])
            .context("paint native timeline")?;
        let mut texture =
            self.creator
                .create_texture_static(PixelFormatEnum::RGBA32, width, height)?;
        texture.update(None, &pixels, width as usize * 4)?;
        Ok(texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}

//! What the strip under the film shows: its length, the ruler, the shots with
//! their cameras and names, and the sound. It is described in window points.
use super::{Layout, STRIP_HEIGHT, Scale};
use anyhow::{Context, Result, ensure};
use nothing_engine::{
    FrameRate, Project, Shot,
    camera::CameraCut,
    interface::{InterfaceFont, Text, filled, rgb},
};
use nothing_picture::{Bounds, Color, Group, Items, Mask, Outline, Pen, Place, Rule};
use std::sync::Arc;

/// Where the time of the film stands.
pub(super) const TIME_X: f64 = 66.;

const PANEL: Color = rgb(32, 34, 38);
const EDGE: Color = rgb(61, 64, 70);
const BUTTON: Color = rgb(59, 64, 70);
const TEXT: Color = rgb(233, 236, 238);
const MUTED: Color = rgb(163, 169, 177);

const LARGE: f64 = 12.;
const SMALL: f64 = 10.5;

/// A film on the strip.
pub(super) struct Strip {
    fps: FrameRate,
    pub(super) total: u32,
    pub(super) shots: Vec<ShotBand>,
    has_audio: bool,
    /// How loud the film is, from its beginning to its end.
    pub(super) waveform: Arc<[f32]>,
    font: InterfaceFont,
}

pub(super) struct ShotBand {
    pub(super) start: u32,
    pub(super) end: u32,
    name: Text,
    pub(super) cameras: Vec<CameraCut>,
}

impl ShotBand {
    /// How wide its name is on the strip, if the shot is wide enough for one. A
    /// long name is cut off.
    pub(super) fn name_width(&self, shot_width: f64) -> Option<f64> {
        (shot_width > 65.).then(|| self.name.width().min(shot_width - 12.))
    }
}

impl Strip {
    pub(super) fn new(project: &Project) -> Result<Self> {
        let total = project.duration()?;
        ensure!(total > 0, "timeline requires at least one frame");
        let font = InterfaceFont::installed(Some("Arial"))
            .context("resolve an installed timeline UI font")?;
        let mut start = 0;
        let mut shots = Vec::new();
        for (index, shot) in project.shots.iter().enumerate() {
            let end = start + shot.duration;
            let cameras = if shot.camera_cuts.is_empty() {
                shot.camera
                    .iter()
                    .map(|id| CameraCut {
                        start: 0,
                        end: shot.duration,
                        camera: id.clone(),
                    })
                    .collect()
            } else {
                shot.camera_cuts.clone()
            };
            shots.push(ShotBand {
                start,
                end,
                name: font.text(&shot_name(shot, index), SMALL),
                cameras,
            });
            start = end;
        }
        Ok(Self {
            fps: project.fps,
            total,
            shots,
            has_audio: !project.audio.is_empty(),
            waveform: Arc::from([]),
            font,
        })
    }

    pub(super) fn time(&self, frame: u32) -> String {
        timestamp(frame, self.fps)
    }

    /// Where the length of the film stands, behind the time.
    pub(super) fn length_x(&self) -> f64 {
        TIME_X + time_width(&self.time(self.total)) + 10.
    }

    /// Everything that stays while the film plays, without pictures of it.
    pub(super) fn picture(&self, layout: Layout, scale: Scale) -> Items {
        let [w, left, right] = [layout.w, layout.left, layout.right].map(f64::from);
        let [large, small] =
            [LARGE, SMALL].map(|size| move |text: &str| self.font.text(text, size));
        let mut sheet = Sheet::new([w, f64::from(STRIP_HEIGHT)], scale);
        sheet.fill([0., 0., w, 1.], EDGE);
        sheet.rounded([14., 9., 39., 31.], 6., BUTTON);
        let length = format!("/  {}", self.time(self.total));
        let length_x = self.length_x();
        sheet.write(&large(&length), [length_x, 29.], MUTED);
        if w > 510. {
            sheet.write(&small("FRAME"), [length_x + 103., 28.], MUTED);
        }
        let hints = large("Space  Play / pause     ← →  Step");
        if w - hints.width() - 120. > length_x + 250. {
            sheet.write(&hints, [w - hints.width() - 126., 29.], MUTED);
        }
        sheet.rounded([w - 108., 9., 96., 31.], 5., rgb(56, 60, 66));
        sheet.write(&large("Inspector   I"), [w - 94., 29.], TEXT);
        sheet.fill([0., 49., w, 1.], EDGE);

        let span = (right - left).max(1.);
        self.ruler(&mut sheet, left, span);
        sheet.write(&large("Picture"), [14., 100.], TEXT);
        sheet.write(&large("Mix"), [14., 139.], TEXT);
        sheet.fill([left, 74., span, 44.], rgb(54, 58, 73));
        for (index, shot) in self.shots.iter().enumerate() {
            self.shot(&mut sheet, layout, index, shot);
        }

        sheet.fill([left, 122., span, 29.], rgb(34, 61, 58));
        sheet.fill([left, 136., span, 1.], rgb(66, 102, 94));
        if !self.waveform.is_empty() {
            self.sound(&mut sheet, left, span, scale);
        } else if !self.has_audio {
            sheet.write(&small("No audio"), [left + 8., 141.], MUTED);
        }
        sheet.items
    }

    fn ruler(&self, sheet: &mut Sheet, left: f64, span: f64) {
        let seconds = f64::from(self.total) * f64::from(self.fps.1) / f64::from(self.fps.0);
        let wanted = seconds * 90. / span;
        let decade = 10_f64.powf(wanted.max(0.001).log10().floor());
        let step = [1., 2., 5., 10.]
            .into_iter()
            .map(|n| n * decade)
            .find(|v| *v >= wanted)
            .unwrap_or(10. * decade);
        let tick_count = (seconds / step).floor() as u32;
        for i in 0..=tick_count {
            let t = f64::from(i) * step;
            let x = left + span * (t / seconds);
            sheet.fill([x, 68., 1., 4.], EDGE);
            let caption = if step < 1. {
                format!("{t:.1}s")
            } else {
                format!("{}:{:02}", t as u64 / 60, t as u64 % 60)
            };
            let caption = self.font.text(&caption, SMALL);
            if x + caption.width() < left + span {
                sheet.write(&caption, [x + 2., 64.], MUTED);
            }
        }
    }

    fn shot(&self, sheet: &mut Sheet, layout: Layout, index: usize, shot: &ShotBand) {
        let [a, b] = [shot.start, shot.end].map(|frame| layout.boundary(frame));
        if b <= a {
            return;
        }
        // Shots meet between two pixels, so none shows through another one.
        let [first, last] = [a, b].map(|x| sheet.between_pixels(x));
        let within = |[x, y, width, height]: [f64; 4]| {
            let [from, to] = [x, x + width].map(|x| x.clamp(first, last));
            [from, y, to - from, height]
        };
        let ground = if index.is_multiple_of(2) {
            rgb(52, 58, 74)
        } else {
            rgb(59, 64, 80)
        };
        sheet.fill(within([a, 74., b - a, 44.]), ground);
        sheet.fill(within([a, 74., b - a, 2.]), rgb(148, 159, 208));
        for cut in &shot.cameras {
            let x = layout.boundary(shot.start + cut.start);
            let width = layout.boundary(shot.start + cut.end) - x;
            sheet.fill(within([x, 76., width.max(1.), 14.]), rgb(65, 59, 46));
            sheet.fill(within([x, 76., 1., 14.]), rgb(213, 182, 120));
            let cue = self.font.text(&format!("CAM  {}", cut.camera), SMALL);
            if width >= cue.width() + 8. {
                sheet.write(&cue, [x + 4., 87.], TEXT);
            }
        }
        if let Some(width) = shot.name_width(b - a) {
            let ground = Color {
                alpha: 220. / 255.,
                ..rgb(26, 28, 34)
            };
            sheet.rounded([a + 4., 99., width + 8., 16.], 3., ground);
            sheet.cut_off([a + 8., a + 8. + width], |sheet| {
                sheet.write(&shot.name, [a + 8., 111.], TEXT);
            });
        }
        if index > 0 {
            sheet.fill(within([a, 74., 2., 44.]), PANEL);
        }
    }

    /// A line for each point, as high as the loudest moment in it.
    fn sound(&self, sheet: &mut Sheet, left: f64, span: f64, Scale(across, _): Scale) {
        let loudest = |peaks: &[f32]| peaks.iter().copied().fold(0., f32::max);
        let most = loudest(&self.waveform).max(0.001);
        let bins = self.waveform.len();
        let width = span as usize;
        // It lies between two pixels and shows in both, half as strong. Where
        // two neighbors share a pixel both count, so they stand in two outlines.
        let ink = Color {
            alpha: 0.5,
            ..rgb(110, 189, 165)
        };
        for first in [0, 1] {
            let mut pen = Pen::default();
            for column in (first..width).step_by(2) {
                let start = column * bins / width;
                let end = ((column + 1) * bins / width).max(start + 1).min(bins);
                let share = (loudest(&self.waveform[start..end]) / most).clamp(0., 1.);
                let height = f64::from(share) * 11.;
                let x = left + column as f64 - 1. / across;
                let line = bounds([x, 136. - height, 2. / across, 1. + 2. * height]);
                pen.polygon(line.corners());
            }
            let lines = Outline::Trace(pen.finish(Rule::NonZero));
            sheet.outline(lines, ink);
        }
    }

    /// The digits, twelve points apart, and below them the two icons of the
    /// button.
    pub(super) fn controls(&self, size: [f64; 2], scale: Scale) -> Items {
        let mut sheet = Sheet::new(size, scale);
        for (index, digit) in "0123456789:.".chars().enumerate() {
            let digit = self.font.text(digit.encode_utf8(&mut [0; 4]), 15.);
            sheet.write(&digit, [index as f64 * 12., 17.], TEXT);
        }
        sheet.fill([0., 25., 40., 23.], BUTTON);
        let mut pen = Pen::default();
        pen.polygon([[4., 28.], [4., 43.], [16., 35.5]]);
        sheet.outline(Outline::Trace(pen.finish(Rule::NonZero)), TEXT);
        sheet.fill([24., 28., 4., 15.], TEXT);
        sheet.fill([31., 28., 4., 15.], TEXT);
        sheet.items
    }
}

/// A picture in window points.
struct Sheet {
    items: Items,
    /// From points to pixels.
    place: Place,
}

impl Sheet {
    /// A sheet in the color of the panel.
    fn new([width, height]: [f64; 2], Scale(across, down): Scale) -> Self {
        let mut sheet = Self {
            items: Items::default(),
            place: Place::scaled([across, down]),
        };
        // Its last pixels can go a little further than the points do.
        sheet.fill([0., 0., width + 1., height + 1.], PANEL);
        sheet
    }

    fn outline(&mut self, outline: Outline, color: Color) {
        self.items.push(self.place, filled(outline, color));
    }

    /// A box by its left and upper side, its width and its height.
    fn fill(&mut self, sides: [f64; 4], color: Color) {
        self.rounded(sides, 0., color);
    }

    fn rounded(&mut self, sides: [f64; 4], radius: f64, color: Color) {
        let bounds = bounds(sides);
        let radii = [[radius; 2]; 4];
        self.outline(Outline::Box { bounds, radii }, color);
    }

    /// A text that stands on a line and begins at a point of it.
    fn write(&mut self, text: &Text, from: [f64; 2], color: Color) {
        let place = self.place.after(&Place::HERE.moved(from));
        text.write(&mut self.items, &place, color);
    }

    /// The place between two pixels that is closest to one across.
    fn between_pixels(&self, x: f64) -> f64 {
        let across = self.place.across[0];
        (x * across).round() / across
    }

    /// What is put on the sheet meanwhile shows only between two places across.
    fn cut_off(&mut self, [from, to]: [f64; 2], put: impl FnOnce(&mut Self)) {
        let group = self.items.open();
        put(self);
        let [from, to] = [from, to].map(|x| self.between_pixels(x));
        let height = f64::from(STRIP_HEIGHT);
        let mask = Mask::Outline {
            place: self.place,
            outline: Outline::from(bounds([from, 0., to - from, height])).into(),
        };
        let about = Group {
            mask: Some(mask),
            ..Group::default()
        };
        self.items.close(group, Place::HERE, about);
    }
}

fn bounds([x, y, width, height]: [f64; 4]) -> Bounds {
    Bounds {
        min: [x, y],
        max: [x + width, y + height],
    }
}

fn shot_name(shot: &Shot, index: usize) -> String {
    if let Some(name) = &shot.name {
        return name.clone();
    }
    shot.source
        .as_ref()
        .and_then(|path| path.file_name())
        .map_or_else(
            || format!("Shot {}", index + 1),
            |name| name.to_string_lossy().into_owned(),
        )
}

fn timestamp(frame: u32, fps: FrameRate) -> String {
    let millis = u128::from(frame) * u128::from(fps.1) * 1000 / u128::from(fps.0);
    format!(
        "{:02}:{:02}.{:03}",
        millis / 60_000,
        millis / 1000 % 60,
        millis % 1000
    )
}

/// How wide a time is with digits of ten points.
fn time_width(text: &str) -> f64 {
    text.bytes()
        .map(|b| if b.is_ascii_digit() { 10. } else { 4. })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_engine::interface::InterfacePainter;
    use serde_json::{Value, json};

    /// A film of 300 frames. In a window 395 points wide it begins at 79, and
    /// each frame has a point.
    fn film(shots: Value) -> Strip {
        let project = json!({"fps": [10, 1], "size": [16, 16], "shots": shots});
        Strip::new(&serde_json::from_value(project).unwrap()).unwrap()
    }

    /// A strip with so many pixels for each point.
    struct Painted {
        pixels: Vec<u8>,
        width: u32,
        density: f64,
    }

    impl Painted {
        fn of(film: &Strip, density: f64) -> Self {
            let layout = Layout::new((395, 600), film.total);
            let [width, height] = [395., 164.].map(|side: f64| (side * density).round() as u32);
            let items = film.picture(layout, Scale(density, density));
            let pixels = InterfacePainter::default().panel(&items, [width, height]);
            Self {
                pixels: pixels.unwrap(),
                width,
                density,
            }
        }

        /// The color of the pixel right and below of a point.
        fn at(&self, [x, y]: [f64; 2]) -> [u8; 3] {
            let [x, y] = [x, y].map(|at| (at * self.density).round() as usize);
            self.pixels[(y * self.width as usize + x) * 4..][..3]
                .try_into()
                .unwrap()
        }

        /// Whether some pixel in a box is about as bright as letters are.
        fn has_letters(&self, [from, to]: [f64; 2], [top, bottom]: [f64; 2]) -> bool {
            let steps = |from: f64, to: f64| {
                let count = ((to - from) * self.density).round() as usize;
                (0..count).map(move |step| from + step as f64 / self.density)
            };
            steps(top, bottom).any(|y| steps(from, to).any(|x| self.at([x, y])[1] > 150))
        }
    }

    const PANEL: [u8; 3] = [32, 34, 38];

    #[test]
    fn a_shot_stays_where_it_is_however_short() {
        let film = film(json!([
            {"duration": 100, "background": {"color": [0, 0, 0]}},
            {"duration": 1, "background": {"color": [0, 0, 0]}, "camera": "short"},
            {"duration": 199, "background": {"color": [0, 0, 0]}, "camera_cuts": [
                {"start": 0, "end": 60, "camera": "wide"},
                {"start": 60, "end": 199, "camera": "close"},
            ]},
        ]));
        for density in [1., 2.] {
            let strip = Painted::of(&film, density);
            let across = |y: f64| [178., 179., 180., 181., 182.].map(|x| strip.at([x, y]));
            let [ground, light, camera] = [[52, 58, 74], [148, 159, 208], [65, 59, 46]];
            assert_eq!(across(95.), [ground, PANEL, PANEL, PANEL, ground]);
            assert_eq!(across(75.), [light, PANEL, PANEL, PANEL, light]);
            assert_eq!(across(80.), [ground, PANEL, PANEL, PANEL, camera]);
            let across = [239., 240., 241.].map(|x| strip.at([x, 80.]));
            assert_eq!(across, [camera, [213, 182, 120], camera]);
            assert!(strip.has_letters([184., 239.], [78., 89.]));
            assert!(strip.has_letters([244., 370.], [78., 89.]));
        }
    }

    #[test]
    fn a_long_name_ends_before_its_shot_does() {
        let film = film(json!([
            {"duration": 80, "background": {"color": [0, 0, 0]}, "name": "A name that is far too long"},
            {"duration": 220, "background": {"color": [0, 0, 0]}, "name": "Short"},
        ]));
        for density in [1., 1.25, 2.] {
            let strip = Painted::of(&film, density);
            assert!(strip.has_letters([87., 155.], [101., 113.]));
            assert!(!strip.has_letters([156., 161.], [101., 113.]));
            assert!(strip.has_letters([167., 200.], [101., 113.]));
            assert!(!strip.has_letters([200., 379.], [101., 113.]));
        }
    }

    #[test]
    fn the_sound_is_as_high_as_it_is_loud() {
        let mut film = film(json!([{"duration": 300, "background": {"color": [0, 0, 0]}}]));
        assert!(Painted::of(&film, 1.).has_letters([87., 130.], [132., 143.]));
        film.waveform = [[0.; 100], [0.4; 100], [0.2; 100]].concat().into();
        let ground: [f64; 3] = [34., 61., 58.];
        let ink = [110., 189., 165.];
        for (density, strength) in [(1., 0.75), (2., 0.5)] {
            let strip = Painted::of(&film, density);
            assert!(!strip.has_letters([87., 130.], [132., 136.]));
            let sound = [0, 1, 2].map(|part| ground[part] + (ink[part] - ground[part]) * strength);
            let is_sound = |x: f64, y: f64| {
                let color = strip.at([x, y]).map(f64::from);
                let is =
                    |other: [f64; 3]| (0..3).all(|part| (color[part] - other[part]).abs() < 1.5);
                assert!(is(sound) || is(ground), "{color:?} at {x} {y}");
                is(sound)
            };
            let rows = |x: f64, rows: [f64; 4]| rows.map(|y| is_sound(x, y));
            // The loudest part reaches 11 points up and down.
            assert_eq!(rows(130., [131., 135., 137., 142.]), [false; 4]);
            assert_eq!(
                rows(230., [124., 125., 147., 148.]),
                [false, true, true, false]
            );
            assert_eq!(
                rows(330., [129., 131., 141., 143.]),
                [false, true, true, false]
            );
        }
    }

    #[test]
    fn nothing_shines_through_a_panel() {
        let film = film(json!([{"duration": 300, "background": {"color": [0, 0, 0]}}]));
        for density in [1., 1.25, 1.3] {
            let strip = Painted::of(&film, density);
            assert!(strip.pixels.chunks(4).all(|pixel| pixel[3] == 255));
        }
    }

    #[test]
    fn strip_labels_follow_the_edit() {
        for (shot, label) in [
            (
                json!({"duration":1,"background":{"color":[5,5,5]},"name":"Wing underside"}),
                "Wing underside",
            ),
            (
                json!({"duration":1,"source":"media/camera.mov","name":"Interview"}),
                "Interview",
            ),
            (
                json!({"duration":1,"source":"media/camera.mov"}),
                "camera.mov",
            ),
            (
                json!({"duration":1,"background":{"color":[5,5,5]}}),
                "Shot 3",
            ),
        ] {
            assert_eq!(shot_name(&serde_json::from_value(shot).unwrap(), 2), label);
        }
    }
}

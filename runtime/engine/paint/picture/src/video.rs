//! The colors of a video.
//!
//! A movie holds how bright a pixel is, and for every two by two pixels how blue
//! and how red they are, all in BT.709. Whoever shows a frame at the size that it
//! has turns that into stored sRGB in here, or does the same on a device. FFmpeg's
//! filters do it for every other size. A thumbnail should have the colors of its
//! film, so this counts in the same whole numbers as the filters `colorspace` and
//! `scale`, and leaves the same bytes for every color that there is.
use std::sync::LazyLock;

/// White, in the numbers that tones and light are counted in. There is room for
/// what is a little brighter than white and a little darker than black.
const WHITE: f64 = 28672.;
const ALL: usize = 1 << 15;
const BELOW_BLACK: i32 = 2048;
const BRIGHTEST: i32 = ALL as i32 - 1 - BELOW_BLACK;

/// What each tone of BT.709 is as one of sRGB, from the darkest on. Two curves in
/// a row: the first gives the light, the second stores it. Below black both go on
/// as they do above it, only downward.
static TONES: LazyLock<[i32; ALL]> = LazyLock::new(|| {
    let light = |tone: f64| match tone {
        ..0.081 => tone / 4.5,
        _ => ((tone + 0.099) / 1.099).powf(1. / 0.45),
    };
    let stored = |light: f64| match light {
        ..0.0031308 => light * 12.92,
        _ => 1.055 * light.powf(1. / 2.4) - 0.055,
    };
    let along = |curve: fn(f64) -> f64, number: f64| {
        let tone = number / WHITE;
        (curve(tone.abs()).copysign(tone) * WHITE).round_ties_even()
    };
    std::array::from_fn(|number| {
        let tone = f64::from(number as i32 - BELOW_BLACK);
        let light = along(light, tone).min(BRIGHTEST.into());
        along(stored, light) as i32
    })
});

/// All tones that [`video_color`] looks up, for a device that does the same.
pub fn video_tones() -> &'static [i32] {
    &*TONES
}

/// The stored sRGB of a pixel, from the three bytes of a movie that say how
/// bright, how blue and how red it is.
pub fn video_color([bright, blue, red]: [u8; 3]) -> [u8; 3] {
    let from = |byte: u8, zero: i32| i32::from(byte) - zero;
    let [bright, blue, red] = [from(bright, 16), from(blue, 128), from(red, 128)];
    let tone = |tone: i32| {
        let tone = ((tone + 64) >> 7).clamp(-BELOW_BLACK, BRIGHTEST);
        TONES[(tone + BELOW_BLACK) as usize]
    };
    let gray = bright * 16758;
    let r = tone(gray + red * 25802);
    let g = tone(gray - blue * 3069 - red * 7670);
    let b = tone(gray + blue * 30402);
    // The filters hand the color on the way a movie holds it, in twelve bits.
    let short = |sum: i32| (sum + (1 << 16)) >> 17;
    let bright = short(r * 3980 + g * 13389 + b * 1352).clamp(0, 4095);
    let blue = short(b * 9360 - r * 2145 - g * 7215).clamp(-2048, 2047);
    let red = short(r * 9360 - g * 8502 - b * 858).clamp(-2048, 2047);
    let gray = bright * 8192;
    let color = [red * 12901, -blue * 1534 - red * 3835, blue * 15201];
    color.map(|more| short(gray + more).clamp(0, 255) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All 16.7 million of them, added up. The sum on the right is what the filters
    /// of FFmpeg 9.0.1 leave.
    #[test]
    fn every_color_is_the_one_of_the_filters() {
        let color = |number: u32| {
            let [_, bright, blue, red] = number.to_be_bytes();
            let [r, g, b] = video_color([bright, blue, red]);
            u64::from(u32::from_be_bytes([0, r, g, b])) * u64::from(2 * number + 1)
        };
        let sum = (0..1 << 24).map(color).fold(0, u64::wrapping_add);
        assert_eq!(sum, 0x0df2_b009_488c_17b4);
    }

    #[test]
    fn grays_stay_gray_and_keep_their_order() {
        let grays: Vec<_> = (0..=255)
            .map(|bright| video_color([bright, 128, 128]))
            .collect();
        assert!(grays.iter().all(|[r, g, b]| r == g && g == b));
        assert!(grays.is_sorted());
        assert_eq!([grays[16], grays[235]], [[0; 3], [255; 3]]);
        // Darker than black and brighter than white show as black and white.
        assert_eq!([grays[0], grays[255]], [[0; 3], [255; 3]]);
    }
}

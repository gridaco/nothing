//! Adapter checks kept small enough to run on software devices in CI.
use super::*;
use ncf_image::svg::parse;

fn picture(content: &str) -> Result<Picture> {
    let xml = format!(r#"<svg width="24" height="16">{content}</svg>"#);
    compile(&parse(xml.as_bytes())?, [24, 16])
}

#[test]
fn coincident_strokes_leave_no_fringe_of_the_covered_color() -> Result<()> {
    let stroke = |color: &str| {
        format!(r#"<path d="M2 14L11 2L22 13" fill="none" stroke="{color}" stroke-width="1.25"/>"#)
    };
    let upper = stroke("green");
    let single = picture(&upper)?;
    let both = picture(&(stroke("red") + &upper))?;
    let mut gpu = Replay::new()?;
    for quality in [Quality::Draft, Quality::Finished] {
        gpu.quality = quality;
        let bytes = gpu.render("both strokes", &both)?;
        assert_eq!(bytes, gpu.render("upper stroke", &single)?);
        assert!(bytes.chunks_exact(4).all(|p| p[0] == 0));
        assert!(bytes.chunks_exact(4).any(|p| p[3] > 0 && p[3] < 255));
    }
    Ok(())
}

#[test]
fn filtered_grids_repeat_at_either_quality_and_match_device_free_queries() -> Result<()> {
    let mut gpu = Replay::new()?;
    let primitives = [
        r#"<feGaussianBlur stdDeviation="4 1"/>"#,
        r#"<feOffset in="SourceAlpha" dx="3" result="m"/><feComposite in="SourceGraphic" in2="m" operator="out"/>"#,
        r#"<feColorMatrix type="saturate" values="0.4"/><feComponentTransfer><feFuncG type="gamma" amplitude="1" exponent="2"/></feComponentTransfer>"#,
        r#"<feFlood flood-color="red" flood-opacity="0.6" result="a"/><feBlend in="a" in2="SourceGraphic" mode="soft-light"/>"#,
        r#"<feMorphology operator="dilate" radius="2 1"/><feDropShadow dx="-1" dy="2" stdDeviation="1"/>"#,
        r#"<feFlood flood-color="red" result="m"/><feDisplacementMap in="SourceGraphic" in2="m" scale="-3" xChannelSelector="R" yChannelSelector="G"/>"#,
        r#"<feTurbulence type="fractalNoise" seed="5" baseFrequency="0.17" numOctaves="2" stitchTiles="stitch"/>"#,
        r#"<feConvolveMatrix order="3 1" kernelMatrix="1 2 0" edgeMode="wrap"/>"#,
        r#"<feDiffuseLighting><feDistantLight elevation="35"/></feDiffuseLighting>"#,
        r#"<feSpecularLighting specularExponent="4"><fePointLight x="16" y="6" z="10"/></feSpecularLighting>"#,
        r#"<feFlood x="1" y="2" width="6" height="3" flood-color="blue" result="a"/><feTile in="a" result="b"/><feMerge><feMergeNode in="b"/><feMergeNode in="SourceGraphic"/></feMerge>"#,
        r##"<feImage href="#mark" x="1" y="3" width="12" height="10"/>"##,
    ];
    for content in primitives {
        let art = picture(&format!(
            r##"
            <defs>
              <rect id="mark" width="12" height="8" fill="lime"/>
              <filter id="f" x="0" y="0" width="24" height="16" color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse">{content}</filter>
            </defs>
            <rect x="3" y="3" width="14" height="8" filter="url(#f)" fill="#B47226"/>"##
        ))?;
        for quality in [Quality::Draft, Quality::Finished] {
            gpu.quality = quality;
            let bytes = gpu.render("filtered grid", &art)?;
            assert_eq!(gpu.render("same grid", &art)?, bytes);
            gpu.painter.clear();
            assert_eq!(gpu.render("fresh grid", &art)?, bytes);
            assert!(bytes.iter().any(|v| *v != 0), "{content}");
            for (x, y) in [
                (0, 0),
                (1, 3),
                (3, 5),
                (11, 8),
                (15, 9),
                (17, 11),
                (21, 9),
                (23, 15),
            ] {
                let at = (y * 24 + x) * 4;
                let got = &bytes[at..at + 4];
                let want = art
                    .at([x as f64 + 0.5, y as f64 + 0.5])
                    .map(|v| (v * 255.).round() as u8);
                assert!(
                    got.iter().zip(want).all(|(&a, b)| a.abs_diff(b) <= 2),
                    "{content} at {x},{y}, {got:?} vs {want:?}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn transfer_intervals_use_whole_byte_boundaries_even_before_amplification() -> Result<()> {
    // Every opaque white texel is at the last point of the last interval.
    // Choosing even a slightly earlier point erases the red channel.
    let art = picture(
        r##"
      <filter id="f" color-interpolation-filters="sRGB">
        <feComponentTransfer>
          <feFuncR type="gamma" amplitude="-57384.26171875" exponent="1" offset="57384.265625"/>
        </feComponentTransfer>
        <feComponentTransfer>
          <feFuncR type="linear" slope="255"/>
        </feComponentTransfer>
      </filter>
      <rect width="24" height="16" fill="white" filter="url(#f)"/>"##,
    )?;
    assert_eq!(art.at([5.5, 6.5]), [1.; 4]);
    let mut gpu = Replay::new()?;
    for quality in [Quality::Draft, Quality::Finished] {
        gpu.quality = quality;
        let data = gpu.render("last interval", &art)?;
        assert!(data.iter().all(|&channel| channel == 255));
    }
    Ok(())
}

#[test]
fn nearest_pattern_edges_at_pixel_centers_keep_the_same_phase_when_picked() -> Result<()> {
    // A ten-pixel tile with the first five pixels painted. The fractional
    // translation puts the tile boundary at the center of column two.
    let art = picture(
        r##"<pattern id="p" x="1" width="4" height="4" patternUnits="userSpaceOnUse">
              <rect width="2" height="4" fill="red"/>
            </pattern>
            <rect transform="scale(2.5)" width="10" height="7" fill="url(#p)"/>"##,
    )?;
    let mut gpu = Replay::new()?;
    let actual = gpu.render("offset pattern", &art)?;
    for x in 0..24 {
        let expected = if (2..7).contains(&(x % 10)) { 255 } else { 0 };
        let a = art.at([x as f64 + 0.5, 5.5])[3];
        assert_eq!(actual[(5 * 24 + x) * 4 + 3], expected, "device x={x}");
        assert_eq!((255. * a).round() as u8, expected, "query x={x}");
    }
    Ok(())
}

#[test]
fn selection_reads_the_stored_channels_of_a_nested_luminance_mask() -> Result<()> {
    use nothing_picture::{
        Blend, Bounds, Drawing, Fill, ImagePaint, Ink, Items, Kind, Outline, Place, Shape,
    };
    let art = picture(
        r##"<mask id="a"><rect width="24" height="16" fill="#010101"/></mask>
            <mask id="b"><rect width="24" height="16" fill="#009000" mask="url(#a)"/></mask>
            <rect width="24" height="16" fill="white" mask="url(#b)"/>"##,
    )?;
    // The first mask leaves 144/255 of a green byte, stored as one.
    // Its luminance is then 0.7152 of a byte, above the pick threshold.
    let mut items = Items::default();
    let size = art.size;
    items.push(
        Place::HERE,
        Kind::Drawing(Drawing {
            shape: Shape::Outline(Outline::from(Bounds::of(size.map(f64::from))).into()),
            inks: vec![Ink {
                fill: Fill::Image(ImagePaint::new(art, Place::HERE)),
                blend: Blend::Normal,
            }],
        }),
    );
    let sampled = Picture::of(size, items);
    let mut gpu = Replay::new()?;
    let image = gpu.render("masked artwork", &sampled)?;
    assert_eq!(image[(5 * 24 + 4) * 4 + 3], 1);
    assert_eq!(sampled.at([4.5, 5.5])[3], 1. / 255.);
    Ok(())
}

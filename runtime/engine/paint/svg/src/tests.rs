//! Small original inputs with independent expected points. These tests
//! exercise the production static-image policy and need no graphics device.
use super::*;
use ncf_image::svg::parse;

fn scene(content: &str, size: [u32; 2]) -> Result<Picture> {
    let [w, h] = size;
    let xml = format!(r#"<svg width="{w}" height="{h}">{content}</svg>"#);
    let svg = parse(xml.as_bytes())?;
    let fit = svg.texture_fit(size)?;
    let mut document = Document::new(svg.tree(fit.bounds)?);
    document.picture(size, fit.transform, &mut |_| {
        bail!("unexpected raster image")
    })
}

fn pixel(picture: &Picture, x: u32, y: u32) -> [u8; 4] {
    picture
        .at([f64::from(x) + 0.5, f64::from(y) + 0.5])
        .map(|v| (v * 255.).round() as u8)
}

#[test]
fn closed_edges_dashes_and_stroke_first_have_distinct_interiors() -> Result<()> {
    let picture = scene(
        r#"
        <g transform="translate(2 1)">
          <rect x="2" y="2" width="12" height="6" fill="blue" stroke="red" stroke-width="4" paint-order="stroke fill"/>
          <path d="M0 14H20" stroke="red" stroke-width="2" stroke-dasharray="2 3" stroke-dashoffset="-1"/>
        </g>"#,
        [24, 18],
    )?;
    assert_eq!(pixel(&picture, 2, 4), [255, 0, 0, 255]);
    assert_eq!(pixel(&picture, 4, 4), [0, 0, 255, 255]);
    for x in 0..20 {
        assert_eq!(
            pixel(&picture, 2 + x, 15)[3] == 255,
            (1..3).contains(&(x % 5))
        );
    }
    Ok(())
}

#[test]
fn a_nearly_straight_cubic_keeps_its_end_tangents_and_a_tight_turn() -> Result<()> {
    // At each end the tangent is horizontal. A straight line replacement
    // would cut off both of these points with diagonal butt caps.
    for x in ["10.0001", "10.1"] {
        let picture = scene(
            &format!(
                r#"<path d="M10 70 C{x} 70 70 10 70.1 10" stroke="red" stroke-width="20" fill="none"/>"#
            ),
            [84, 84],
        )?;
        assert_eq!(pixel(&picture, 11, 78)[3], 255);
        assert_eq!(pixel(&picture, 68, 1)[3], 255);
        assert_eq!(pixel(&picture, 11, 81)[3], 0);
    }
    // The curve has already turned left when it meets the horizontal line.
    // Cutting a bevel across the outside would remove this part of the bend.
    let turn = scene(
        r#"<path d="M60 10 C60 15 60.1 60 60 60 H5" stroke="green" stroke-width="20" stroke-linejoin="bevel" fill="none"/>"#,
        [72, 72],
    )?;
    assert_eq!(pixel(&turn, 66, 66)[3], 255);
    assert_eq!(pixel(&turn, 68, 68)[3], 0);
    Ok(())
}

#[test]
fn a_repeated_tile_wraps_each_tap_and_retains_the_user_space_phase() -> Result<()> {
    let picture = scene(
        r##"
        <pattern id="p" x="1" y="0" width="4" height="4" patternUnits="userSpaceOnUse">
          <rect width="2" height="4" fill="blue"/>
          <rect x="2" width="2" height="4" fill="red"/>
        </pattern>
        <rect width="12" height="4" fill="url(#p)" fill-opacity="0.5"/>"##,
        [12, 4],
    )?;
    for x in 0..12 {
        let color = pixel(&picture, x, 1);
        assert!((127..=128).contains(&color[3]));
        assert_eq!(color[2] > color[0], (1..3).contains(&(x % 4)));
        assert_eq!(color, pixel(&picture, x % 4, 1));
    }
    Ok(())
}

#[test]
fn gradient_stop_interpolation_and_linear_luminance_are_independent() -> Result<()> {
    let picture = scene(
        r##"
        <linearGradient id="r" color-interpolation="linearRGB"><stop/><stop offset="1" stop-color="white"/></linearGradient>
        <linearGradient id="s"><stop/><stop offset="1" stop-color="white"/></linearGradient>
        <mask id="m" color-interpolation="linearRGB"><rect width="9" height="3" fill="#808080"/></mask>
        <rect width="9" height="1" fill="url(#r)"/>
        <rect y="1" width="9" height="1" fill="url(#s)"/>
        <rect y="2" width="9" height="1" mask="url(#m)"/>"##,
        [9, 3],
    )?;
    assert_eq!(pixel(&picture, 4, 0), [188, 188, 188, 255]);
    assert_eq!(pixel(&picture, 4, 1), [128, 128, 128, 255]);
    assert_eq!(pixel(&picture, 4, 2)[3], 55);
    Ok(())
}

#[test]
fn a_clipped_filter_branch_can_supply_a_second_reader_and_an_ordered_merge() -> Result<()> {
    let source = r##"
        <filter id="f" x="0" y="0" width="32" height="12" filterUnits="userSpaceOnUse">
          <feFlood x="2" width="6" flood-color="red" result="one"/>
          <feOffset in="one" dx="12" x="0" width="32" result="two"/>
          <feMerge><feMergeNode in="two"/><feMergeNode in="one"/><feMergeNode in="SourceGraphic"/></feMerge>
        </filter>
        <rect x="4" y="2" width="12" height="8" fill="blue" filter="url(#f)"/>"##;
    let picture = scene(source, [32, 12])?;
    // Without an explicit subregion the offset inherits the six-pixel
    // flood cell, clipping away the shifted result.
    let clipped = scene(
        &source.replace(r#" x="0" width="32" result="two""#, r#" result="two""#),
        [32, 12],
    )?;
    assert_eq!(pixel(&clipped, 18, 6), [0; 4]);
    for x in 0..32 {
        let expected = match x {
            2..4 | 16..20 => [255, 0, 0, 255],
            4..16 => [0, 0, 255, 255],
            _ => [0; 4],
        };
        assert_eq!(pixel(&picture, x, 6), expected, "column {x}");
    }
    Ok(())
}

#[test]
fn a_blur_stays_on_its_own_axes_and_a_shadow_keeps_the_source() -> Result<()> {
    let picture = scene(
        r##"
        <filter id="f" x="0" y="0" width="28" height="15" filterUnits="userSpaceOnUse">
          <feDropShadow stdDeviation="2 0" dx="12" dy="0" flood-color="red"/>
        </filter>
        <rect x="4" y="4" width="8" height="6" fill="blue" filter="url(#f)"/>"##,
        [28, 15],
    )?;
    assert_eq!(pixel(&picture, 7, 6), [0, 0, 255, 255]);
    let edge = pixel(&picture, 15, 6);
    assert_eq!(edge[0], edge[3]);
    assert!((90..110).contains(&edge[0]));
    assert_eq!(pixel(&picture, 20, 3), [0; 4]);
    Ok(())
}

#[test]
fn a_collapsed_gradient_resolves_before_its_transform() -> Result<()> {
    let art = scene(
        r##"
        <defs>
          <linearGradient id="pad" x1="0.5" x2="0.5">
            <stop offset="0.25" stop-color="red"/>
            <stop offset="0.75" stop-color="blue"/>
          </linearGradient>
          <linearGradient id="repeat" href="#pad" spreadMethod="repeat"/>
          <linearGradient id="reflect" href="#pad" spreadMethod="reflect" color-interpolation="linearRGB"/>
          <radialGradient id="same" href="#pad" fr="50%" r="50%"/>
          <radialGradient id="empty" href="#same" spreadMethod="repeat"/>
        </defs>
        <rect width="10" height="2" fill="url(#pad)"/>
        <rect width="10" height="2" y="2" fill="url(#repeat)"/>
        <rect width="10" height="2" y="4" fill="url(#reflect)"/>
        <rect width="10" height="10" y="6" fill="url(#same)"/>
        <rect width="10" height="10" y="16" fill="url(#empty)"/>"##,
        [10, 26],
    )?;
    assert_eq!(pixel(&art, 1, 1), [0, 0, 255, 255]);
    assert_eq!(pixel(&art, 3, 3), [128, 0, 128, 255]);
    let mixed = pixel(&art, 3, 5);
    // Half the domain is constant. The other half transitions in light.
    assert_eq!(mixed, [152, 0, 152, 255]);
    assert_eq!(pixel(&art, 4, 10), [255, 0, 0, 255]);
    assert_eq!(pixel(&art, 0, 6), [0, 0, 255, 255]);
    assert_eq!(pixel(&art, 4, 20), [0; 4]);
    Ok(())
}

#[test]
fn invalid_resolved_dashes_and_excessive_work_are_distinct() -> Result<()> {
    // Each dash is representable, but a complete period is not.
    let invalid = scene(
        r#"<path d="M2 3H14" stroke="red" stroke-width="2" stroke-dasharray="0 3.4e38 0 3.4e38"/>"#,
        [16, 6],
    )?;
    assert_eq!(pixel(&invalid, 9, 3), [255, 0, 0, 255]);
    let excessive = scene(
        r#"<path d="M2 3H14" stroke="red" stroke-width="2" stroke-dasharray=".000001 .000001"/>"#,
        [16, 6],
    );
    assert!(excessive.unwrap_err().to_string().contains("dash count"));
    Ok(())
}

#[test]
fn a_dash_can_start_at_the_corner_that_begins_the_closing_edge() -> Result<()> {
    // The third edge ends at distance 40, exactly at the next ink run.
    // Its round cap projects below the corner. The second subpath starts
    // its own run even though the first ends four units into the pattern.
    let art = scene(
        r#"<path d="M6 6H20V18H6Z M28 10H42" stroke="red" stroke-width="4"
            stroke-dasharray="4 4" stroke-linecap="round" fill="none"/>"#,
        [48, 24],
    )?;
    assert_eq!(pixel(&art, 5, 19)[3], 255);
    assert_eq!(pixel(&art, 4, 19)[3], 0);
    assert_eq!(pixel(&art, 26, 10)[3], 255);
    assert_eq!(pixel(&art, 25, 10)[3], 0);
    Ok(())
}

#[test]
fn an_opaque_source_hides_the_shadow_from_a_bounded_query() -> Result<()> {
    let art = scene(
        r##"<filter id="f" x="0" y="0" width="96" height="96" filterUnits="userSpaceOnUse">
              <feDropShadow stdDeviation="12" dx="0" dy="0" flood-color="blue"/>
            </filter>
            <rect x="16" y="16" width="64" height="64" fill="red" filter="url(#f)"/>"##,
        [96; 2],
    )?;
    assert_eq!(art.at_with_limit([48.5; 2], 8192), Some([1., 0., 0., 1.]));
    // Just beyond the rectangle the same query needs the whole blur.
    assert_eq!(art.at_with_limit([80.5, 48.5], 8192), None);
    let edge = pixel(&art, 80, 48);
    assert_eq!(edge[2], edge[3]);
    assert!((100..140).contains(&edge[2]));
    Ok(())
}

#[test]
fn a_pending_displacement_map_does_not_request_a_speculative_blur() -> Result<()> {
    let art = scene(
        r##"<filter id="f" x="0" y="0" width="96" height="96" filterUnits="userSpaceOnUse">
              <feGaussianBlur stdDeviation="12" result="soft"/>
              <feFlood flood-color="white" result="map"/>
              <feDisplacementMap in="soft" in2="map" scale="80" xChannelSelector="R" yChannelSelector="G"/>
            </filter>
            <rect width="96" height="96" fill="red" filter="url(#f)"/>"##,
        [96; 2],
    )?;
    // White reads 40 pixels ahead. Treating a pending tap as transparent
    // would first request a costly blur 40 pixels behind the pointer.
    assert_eq!(art.at_with_limit([72.5; 2], 8192), Some([0.; 4]));
    assert_eq!(art.at_with_limit([32.5; 2], 8192), None);
    assert!(pixel(&art, 32, 32)[3] > 200);
    Ok(())
}

#[test]
fn an_erosion_only_clears_a_whole_axis_if_its_window_cannot_fit() -> Result<()> {
    let filtered = |op, radius| {
        scene(
            &format!(
                r##"<filter id="f" x="0" y="0" width="65" height="65" filterUnits="userSpaceOnUse">
                        <feMorphology operator="{op}" radius="{radius}"/>
                      </filter>
                      <rect width="65" height="65" fill="red" filter="url(#f)"/>"##
            ),
            [65; 2],
        )
    };
    for radius in ["33 1", "1 33", "9999"] {
        let art = filtered("erode", radius)?;
        assert_eq!(art.at_with_limit([32.5; 2], 8192), Some([0.; 4]));
    }
    let exact = filtered("erode", "32 1")?;
    assert_eq!(pixel(&exact, 32, 32), [255, 0, 0, 255]);
    assert_eq!(pixel(&exact, 31, 32), [0; 4]);
    let larger = filtered("dilate", "33 1")?;
    assert_eq!(pixel(&larger, 32, 32), [255, 0, 0, 255]);
    Ok(())
}

#[test]
fn a_neighborhood_uses_each_gradient_center_and_crisp_corner_within_a_block() -> Result<()> {
    let art = scene(
        r##"
        <linearGradient id="g">
            <stop stop-opacity="0"/><stop offset="1"/>
        </linearGradient>
        <filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width="16" height="16">
            <feMorphology radius="2 1" operator="dilate"/>
        </filter>
        <g filter="url(#f)">
            <rect width="16" height="8" fill="url(#g)"/>
            <rect x="12" y="11" width="1" height="1" shape-rendering="crispEdges"/>
        </g>"##,
        [16, 16],
    )?;
    // At (3,3) the rightmost center of the dilation is 5.5 / 16.
    assert_eq!(pixel(&art, 3, 3)[3], 88);
    assert_eq!(pixel(&art, 10, 10)[3], 255);
    assert_eq!(pixel(&art, 9, 10)[3], 0);
    assert_eq!(pixel(&art, 14, 12)[3], 255);
    assert_eq!(pixel(&art, 14, 13)[3], 0);
    // Exhausting the sample budget is distinct from transparent black.
    let at = [9.5, 10.5];
    assert_eq!(art.at_with_limit(at, 0), None);
    assert_eq!(art.at_with_limit(at, 64 << 10), Some([0.; 4]));
    Ok(())
}

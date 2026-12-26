//! What a text element shows: its copy in the styles of its spans, set in
//! lines, as one outline and one for each fill of its own.
#[cfg(feature = "host-audio")]
pub(super) mod edit;
pub(super) mod measure;
pub(super) mod outlines;
mod paragraph;
mod requests;
mod shape;

#[cfg(feature = "host-audio")]
pub(super) use edit::editor_layout;
pub(super) use paragraph::validate_base_fonts;
pub(super) use requests::{collect_missing_fonts, prepare_font_inputs};

use super::{Element, moment::Moment};
use anyhow::Result;
use nothing_picture::{Bounds, Outline, Shared};
use paragraph::positioned;

pub(super) struct TextGeometry<'a, 'input> {
    pub(super) region: Shared<Outline>,
    pub(super) fills: Vec<(Shared<Outline>, Element<'a, 'input>)>,
    pub(super) bounds: Bounds,
}

pub(super) fn geometry<'a, 'input>(
    ctx: &Moment<'_>,
    node: Element<'a, 'input>,
    appearance: bool,
) -> Result<TextGeometry<'a, 'input>> {
    let replacement = ctx.copy(node);
    let layout = positioned(ctx, node, appearance, replacement)?;
    let paragraph = &layout.paragraph;
    // The glyphs that each fill covers, if there are several fills.
    let mut ink = vec![Vec::new(); paragraph.fills.len()];
    let mut build = || {
        let glyphs = outlines::glyphs(ctx, &layout, &mut ink, appearance, replacement.is_some())?;
        Ok(Shared::new(outlines::joined(glyphs)))
    };
    let region = match ctx.kept.filter(|_| appearance && replacement.is_none()) {
        Some(kept) => kept.outlines.resolve(&layout, build)?,
        None => build()?,
    };
    // Without a fill override the one paint covers the complete glyph outline.
    let fills = if appearance && let [Some(node)] = paragraph.fills.as_slice() {
        vec![(region.clone(), *node)]
    } else {
        ink.into_iter()
            .zip(&paragraph.fills)
            .filter_map(|(glyphs, node)| Some((glyphs, (*node)?)))
            .map(|(glyphs, node)| (Shared::new(outlines::joined(glyphs)), node))
            .collect()
    };
    Ok(TextGeometry {
        region,
        fills,
        bounds: layout.bounds,
    })
}

#[cfg(test)]
mod tests {
    use crate::render::ncf::Scene;
    use anyhow::Result;
    use nothing_format::{fonts::FontBindings, ncf::NcfDocument};
    use std::sync::Arc;

    #[test]
    fn rig_text_and_span_targets_move_and_wrap_the_same_copy() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let source = r##"<scene width="200" height="120" frame-rate="24" background="#FFFFFFFF">
  <group>
    <morph id="move">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="hold"/>
        <key frame="1" value="2" ease="hold"/>
        <key frame="2" value="1"/>
      </animate>
    </morph>
    <shape>
      <text x="10" y="30" font-family="NCF Arithmetic" font-size="20" inline-size="120" line-height="24">A<span font-size="20">B<morph-target morph="move" font-size="30"/></span> C<morph-target morph="move" x="50" y="40" font-size="24" inline-size="68" line-height="36"/></text>
      <fill><paint><solid color="#000000FF"/></paint></fill>
    </shape>
  </group>
</scene>"##;
        let prepare = |source: String| {
            Scene::prepare(
                Arc::new(NcfDocument::parse(root.join("caption.nothing"), source)?),
                Arc::new(FontBindings::load(root, &mut |_| {})?),
                &mut |_| unreachable!(),
                &mut |_| {},
            )
        };
        let scene = prepare(source.into())?;
        let paint = |scene: &Scene, frame| -> Result<_> { Ok(scene.paint_own_size(frame)?.rgba) };
        // Arithmetic advances by 0.6 em per letter and space. The span's B
        // rises above its neighbors. At frame 1 the width shrinks to 16 and
        // C wraps to the next baseline, y = 50 + 48 = 98.
        let channel = |rgba: &[u8], x: usize, y: usize| rgba[4 * (y * 200 + x)];
        let rest = paint(&scene, 0)?;
        assert_eq!(channel(&rest, 16, 22), 0);
        assert_eq!(channel(&rest, 39, 22), 255);
        assert_eq!(channel(&rest, 53, 22), 0);
        let wrap = paint(&scene, 1)?;
        assert_eq!(channel(&wrap, 16, 22), 255);
        assert_eq!(channel(&wrap, 100, 42), 0);
        assert_eq!(channel(&wrap, 124, 29), 0);
        assert_eq!(channel(&wrap, 100, 90), 0);
        let moved = paint(&scene, 2)?;
        assert_eq!(channel(&moved, 58, 32), 0);
        assert_eq!(channel(&moved, 80, 24), 0);
        assert_eq!(channel(&moved, 90, 32), 255);
        assert_eq!(channel(&moved, 108, 32), 0);

        // A positive endpoint can extrapolate to zero. Refuse just the
        // offending sample, locating the target on the text or on its span.
        for (size, column) in [("30", 129), ("24", 181)] {
            let caption = source.replace(&format!(r#"font-size="{size}""#), r#"font-size="10""#);
            let scene = prepare(caption)?;
            let err = paint(&scene, 1).unwrap_err();
            let expected = format!("11:{column}: <morph-target>: font-size reaches 0 at frame 1");
            assert!(format!("{err:#}").contains(&expected), "{err:#}");
            paint(&scene, 2)?;
            assert!(paint(&scene, 0)? == rest);
        }
        Ok(())
    }
}

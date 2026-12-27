use super::*;
use anyhow::Result;
use std::path::Path;

#[test]
fn each_script_keeps_to_its_own_rules_in_one_font() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let font = "fixtures/fonts/Noto_Sans_Arabic/NotoSansArabic-VariableFont_wdth,wght.ttf";
    let bytes = std::fs::read(root.join(font))?;
    let face = ResolvedFace::new("Arabic".into(), bytes.into(), 0).unwrap();
    let mut results = Vec::new();
    for _ in 0..2 {
        for (script, rtl) in [
            (Script::Arabic, true),
            (Script::Arabic, false),
            (Script::Latin, true),
        ] {
            let kept = Shaper { script, rtl }.shape(&face, "سلام", "", "");
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str("سلام");
            buffer
                .set_direction([Direction::LeftToRight, Direction::RightToLeft][usize::from(rtl)]);
            buffer.set_script(script.short_name().parse().unwrap());
            buffer.set_language(language());
            buffer.set_flags(BufferFlags::REMOVE_DEFAULT_IGNORABLES);
            let anew = rustybuzz::shape(face.face(), &[], buffer);
            let [kept, anew] = [kept, anew].map(|it| format!("{it:?}"));
            assert_eq!(kept, anew);
            results.push(kept);
        }
    }
    assert_eq!(results[..3], results[3..]);
    assert!(results[0] != results[1] && results[0] != results[2]);
    Ok(())
}

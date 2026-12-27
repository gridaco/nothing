use super::*;
use crate::render::ncf::{testing::text_scene_in, text::paragraph::positioned};
use anyhow::Result;
use std::{cell::Cell, path::Path};

thread_local! {
    /// How many bytes of text the shaper was given.
    pub(super) static SHAPED: Cell<usize> = const { Cell::new(0) };
}

fn read(path: &str) -> Result<Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Ok(std::fs::read(root.join(path))?)
}

/// Each text in a Latin font with pairs that stand closer together. Letters that
/// it lacks come from the others.
fn each(texts: &[String], test: impl FnMut(&Moment<'_>, &Paragraph<'_, '_>)) -> Result<()> {
    let latin = read("runtime/fixtures/fonts/Aileron-Black.otf")?;
    let korean = read("fixtures/fonts/Noto_Sans_KR/NotoSansKR-VariableFont_wght.ttf")?;
    let arabic = "fixtures/fonts/Noto_Sans_Arabic/NotoSansArabic-VariableFont_wdth,wght.ttf";
    let hebrew = "fixtures/fonts/Noto_Sans_Hebrew/NotoSansHebrew-VariableFont_wdth,wght.ttf";
    let (arabic, hebrew) = (read(arabic)?, read(hebrew)?);
    let fonts = [
        ("Latin", &latin[..]),
        ("Korean", &korean),
        ("Arabic", &arabic),
        ("Hebrew", &hebrew),
    ];
    each_in(&fonts, texts, test)
}

/// Each text in the font called Latin.
fn each_in(
    fonts: &[(&str, &[u8])],
    texts: &[String],
    mut test: impl FnMut(&Moment<'_>, &Paragraph<'_, '_>),
) -> Result<()> {
    let texts = texts.iter().map(|text| {
        format!(r#"<shape><text font-family="Latin" font-size="20">{text}</text></shape>"#)
    });
    let scene = text_scene_in(fonts, &texts.collect::<String>())?;
    scene.visit_base_text(&scene.file, |ctx, node| {
        test(ctx, &positioned(ctx, node, false, None)?.paragraph);
        Ok(())
    })
}

/// The lines of a text without hard breaks, by what a line is: it goes on to the
/// last place where the text can be divided and still fits, or else to the first.
fn by_definition(
    ctx: &Moment<'_>,
    paragraph: &Paragraph<'_, '_>,
    width: f64,
    level: Level,
) -> Vec<Line> {
    let text = &paragraph.copy;
    let places: Vec<_> = LineSegmenter::new_dictionary(Default::default())
        .segment_str(text)
        .collect();
    let mut lines: Vec<Line> = Vec::new();
    loop {
        let from = lines.last().map_or(0, |line| line.next);
        let up_to = |&to: &usize| {
            let end = if to < text.len() {
                text[..to].trim_end_matches(' ').len().max(from)
            } else {
                to
            };
            // Nothing is known from the places before.
            let passage = Passage::new(text, 0, level);
            let mut line = paragraph.shape(ctx, &passage, from..end);
            line.next = to;
            line
        };
        let after = places.iter().filter(|&&to| to > from);
        let mut candidates: Vec<_> = after.map(up_to).collect();
        if candidates.is_empty() {
            return lines;
        }
        let fits = candidates.iter().rposition(|line| line.width <= width);
        lines.push(candidates.swap_remove(fits.unwrap_or(0)));
    }
}

/// All that is seen of a line, and where the next one begins.
fn seen(line: &Line) -> impl PartialEq + std::fmt::Debug + use<> {
    let glyph = |glyph: &Glyph| {
        let (font, at) = (glyph.face.family.clone(), [glyph.x, glyph.y, glyph.scale]);
        (font, glyph.id.0, glyph.missing, glyph.cluster.clone(), at)
    };
    let glyphs: Vec<_> = line.glyphs.iter().map(glyph).collect();
    (glyphs, line.width, line.next)
}

#[test]
fn a_line_ends_at_the_last_place_where_it_fits() -> Result<()> {
    const FOUND: &[&str] = &["AV", "To", "office", "W", "Ye", "-", "(", ")", "12", "Ty."];
    const LACKED: &[&str] = &[
        "e\u{301}",
        "\u{200b}",
        "한국어",
        "글자",
        "없는",
        "글꼴이",
        "漢字",
        "かな",
        "カタカナ",
        "、",
        "。",
        "「",
        "」",
        "…",
        "—",
        "שלום",
        "سلام",
        "العربية",
        "لا",
        "ᠮᠣᠩ",
        "ᠭᠣᠯ",
        "ሰላም",
        "\u{1f600}",
    ];
    let mut random = 7_u32;
    let mut pick = |below: usize| {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 8) as usize % below
    };
    let mixed = [FOUND, LACKED].concat();
    let texts: Vec<_> = (0..120)
        .map(|number| {
            // As people do, each text keeps to a few of them. The font has all
            // letters of every fourth one.
            let from = if number % 4 == 0 { FOUND } else { &mixed };
            let parts = [0; 6].map(|_| from[pick(from.len())]);
            let pieces = 1 + pick(18);
            (0..pieces)
                .map(|_| parts[pick(6)].to_owned() + ["", "", " ", " ", "  "][pick(5)])
                .collect::<String>()
        })
        .collect();
    let [mut divided, mut found, mut without_search] = [0; 3];
    each(&texts, |ctx, paragraph| {
        let copy = &paragraph.copy;
        for level in [Level::ltr(), Level::rtl()] {
            let width = (20 + pick(300)) as f64;
            let lines = paragraph.lines(ctx, Some(width), level);
            let expected = by_definition(ctx, paragraph, width, level);
            let [lines, expected] = [&lines, &expected].map(|lines| {
                let lines = lines.iter().map(seen);
                lines.collect::<Vec<_>>()
            });
            assert_eq!(lines, expected, "{copy:?} within {width}");
            if lines.len() > 1 {
                let passage = Passage::new(copy, 0, level);
                let whole = paragraph.shape(ctx, &passage, 0..copy.len());
                let lacks = whole.glyphs.iter().any(|it| it.face.family != "Latin");
                let searches = passage.bidi.has_rtl() || whole.requires_wrap_search;
                divided += 1;
                found += usize::from(!lacks);
                without_search += usize::from(lacks && !searches);
            }
        }
    })?;
    // Both ways to find the place were taken, and the shortest one.
    let searched = divided - found - without_search;
    assert!(
        found > 30 && without_search > 15 && searched > 50,
        "{found} found, {without_search} without a search, {searched} with one"
    );
    Ok(())
}

/// A font with a table for Apple's rules, although an empty one. For such a font
/// the shaper does nothing by itself, whatever the script.
fn with_apples_rules(font: &[u8]) -> Vec<u8> {
    const RULES: [u8; 8] = [0, 2, 0, 0, 0, 0, 0, 0];
    let count = u16::from_be_bytes([font[4], font[5]]);
    let (head, tables) = font.split_at(12 + 16 * usize::from(count));
    let mut head = head.to_vec();
    head[4..6].copy_from_slice(&(count + 1).to_be_bytes());
    for record in head[12..].chunks_exact_mut(16) {
        let at = u32::from_be_bytes(record[8..12].try_into().unwrap()) + 16;
        record[8..12].copy_from_slice(&at.to_be_bytes());
    }
    head.extend(*b"morx\0\0\0\0");
    head.extend((font.len() as u32 + 16).to_be_bytes());
    head.extend((RULES.len() as u32).to_be_bytes());
    [&head, tables, &RULES].concat()
}

/// A dash and the Thai vowel after it count as one letter, so one font stands in
/// for both. In the one here they have no width. But a line can end between them,
/// and the Latin font has a dash.
#[test]
fn a_line_can_end_in_the_middle_of_a_letter() -> Result<()> {
    let latin = with_apples_rules(&read("runtime/fixtures/fonts/Aileron-Black.otf")?);
    let blank = with_apples_rules(&read("fixtures/fonts/Adobe_Blank/AdobeBlank.ttf")?);
    let fonts = [("Latin", &latin[..]), ("Blank", &blank)];
    each_in(
        &fonts,
        &["To —\u{e33} be".to_owned()],
        |ctx, paragraph| {
            for width in 1..100 {
                let width = f64::from(width);
                let lines = paragraph.lines(ctx, Some(width), Level::ltr());
                let expected = by_definition(ctx, paragraph, width, Level::ltr());
                let [lines, expected] = [lines, expected].map(|lines| {
                    let lines = lines.iter().map(seen);
                    lines.collect::<Vec<_>>()
                });
                assert_eq!(lines, expected, "within {width}");
            }
        },
    )
}

#[test]
fn a_text_that_its_font_lacks_takes_as_long_as_it_has_letters() -> Result<()> {
    let texts = [10, 20].map(|times| "한국어 글자가 없는 글꼴".repeat(times));
    let mut shaped = Vec::new();
    each(&texts, |ctx, paragraph| {
        SHAPED.set(0);
        let lines = paragraph.lines(ctx, Some(200.), Level::ltr());
        assert!(lines.len() > 9);
        shaped.push(SHAPED.get());
    })?;
    assert!(shaped[1] < shaped[0] * 21 / 10, "{shaped:?}");
    Ok(())
}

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

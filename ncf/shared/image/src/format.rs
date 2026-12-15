//! Filename checks also run in document-only readers, before assets exist.
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Png,
    Jpeg,
    WebP,
    Gif,
    Svg,
}

impl Format {
    pub fn for_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?;
        [
            ("png", Self::Png),
            ("jpg", Self::Jpeg),
            ("jpeg", Self::Jpeg),
            ("webp", Self::WebP),
            ("gif", Self::Gif),
            ("svg", Self::Svg),
        ]
        .into_iter()
        .find_map(|(name, format)| ext.eq_ignore_ascii_case(name).then_some(format))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::WebP => "WebP",
            Self::Gif => "GIF",
            Self::Svg => "SVG",
        }
    }
}

pub fn reference(href: &str) -> Result<Format, &'static str> {
    let path = Path::new(href);
    if !path.is_relative() || href.contains(':') || href.starts_with('\\') {
        return Err("expected a local relative reference");
    }
    Format::for_path(path)
        .ok_or("expected a PNG, JPEG, static WebP, single-image GIF or static SVG")
}

#[test]
fn references_use_the_authored_relative_name() {
    assert_eq!(reference("../art/Hand.JpEg"), Ok(Format::Jpeg));
    assert_eq!(reference("a.JPG"), Ok(Format::Jpeg));
    for path in [
        "/a.png",
        "file:a.gif",
        "https://x/a.svg",
        "a.bmp",
        "a",
        "C:\\a.webp",
    ] {
        assert!(reference(path).is_err(), "{path}");
    }
}

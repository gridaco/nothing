//! The scene's side of an author's shader: the link and its controls. Both
//! readers check it alike. Neither opens the WGSL file here.
use super::xml::UnqualifiedAttributes;
use roxmltree::Node;
use std::path::Path;

/// The value of a control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    /// Straight and encoded channels from 0 to 1, as the scene spells them.
    Color([f64; 4]),
}

impl Value {
    /// Shaders compute in single precision, so a number has to be finite there.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let expected = || format!("expected a finite number or #RRGGBBAA, got {raw:?}");
        if let Some(digits) = raw.strip_prefix('#') {
            if digits.len() != 8 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(expected());
            }
            let rgba = u32::from_str_radix(digits, 16).map_err(|_| expected())?;
            return Ok(Self::Color(
                rgba.to_be_bytes().map(|byte| f64::from(byte) / 255.),
            ));
        }
        raw.parse::<f64>()
            .ok()
            .filter(|number| (*number as f32).is_finite())
            .map(Self::Number)
            .ok_or_else(expected)
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Number(_) => "a number",
            Self::Color(_) => "a color",
        }
    }
}

/// Check a `<shader>` or a `<param>`.
pub fn check(node: Node) -> Result<(), String> {
    let kind = node.tag_name().name();
    let required = |name| {
        node.unqualified_attribute(name)
            .ok_or_else(|| format!("missing required attribute {name}"))
    };
    if kind == "shader" {
        only(node, &["href"])?;
        return reference(required("href")?);
    }
    only(node, &["name", "value"])?;
    let name = required("name")?;
    check_name(name)?;
    if node.prev_siblings().skip(1).any(|other| {
        other.has_tag_name("param") && other.unqualified_attribute("name") == Some(name)
    }) {
        return Err(format!("this shader already has a control named {name:?}"));
    }
    required("value")
        .and_then(|value| Value::parse(value).map(|_| ()))
        .map_err(|error| format!("control {name:?}: {error}"))
}

/// Check one key of a control, which holds the kind of value its base has.
pub fn check_key(param: Node, value: &str) -> Result<(), String> {
    let name = param.unqualified_attribute("name").unwrap_or_default();
    let error = |error| format!("control {name:?}: {error}");
    let base = Value::parse(param.unqualified_attribute("value").unwrap_or_default());
    let (base, key) = (base.map_err(error)?, Value::parse(value).map_err(error)?);
    if base.kind() != key.kind() {
        return Err(format!(
            "control {name:?} holds {}, but this key {}",
            base.kind(),
            key.kind()
        ));
    }
    Ok(())
}

/// An attribute that means nothing yet is a mistake here, not a host's label.
fn only(node: Node, names: &[&str]) -> Result<(), String> {
    match node
        .attributes()
        .find(|a| a.namespace().is_none() && !names.contains(&a.name()))
    {
        Some(other) => Err(format!(
            "attribute {:?} does not belong on <{}>",
            other.name(),
            node.tag_name().name()
        )),
        None => Ok(()),
    }
}

fn reference(href: &str) -> Result<(), String> {
    // A path drops a slash at its end, but that names a folder.
    let file = Path::new(href.rsplit('/').next().unwrap_or_default());
    if Path::new(href).has_root()
        || href.contains(':')
        || href.starts_with('\\')
        || !file
            .extension()
            .is_some_and(|suffix| suffix.eq_ignore_ascii_case("wgsl"))
    {
        return Err(format!(
            "expected a local relative reference to a .wgsl file, got {href:?}"
        ));
    }
    Ok(())
}

/// A control is an input of a WGSL function, so its name has to be one there.
pub fn check_name(name: &str) -> Result<(), String> {
    let mut letters = name.chars();
    let first = letters.next();
    if !first.is_some_and(|c| c == '_' || unicode_ident::is_xid_start(c))
        || !letters.all(unicode_ident::is_xid_continue)
        || name == "_"
    {
        return Err(format!(
            "{name:?} cannot name a control. Begin with a letter and go on with letters, digits and underscores"
        ));
    }
    if name.starts_with("__") || RESERVED.split_ascii_whitespace().any(|word| word == name) {
        return Err(format!(
            "{name:?} cannot name a control, because WGSL reserves it"
        ));
    }
    if name.starts_with("nothing_") {
        return Err(format!(
            "{name:?} cannot name a control. Names that begin with nothing_ are the engine's"
        ));
    }
    if matches!(name, "p" | "color" | "source" | "bounds") {
        return Err(format!(
            "{name:?} cannot name a control. A shader finds the point, the color there, the picture and its box under p, color, source and bounds"
        ));
    }
    Ok(())
}

/// Keywords and reserved words of <https://www.w3.org/TR/WGSL/#keyword-summary>.
const RESERVED: &str = "alias break case const const_assert continue continuing default diagnostic \
    discard else enable false fn for if let loop override requires return \
    struct switch true var while NULL Self abstract active alignas alignof as \
    asm asm_fragment async attribute auto await become cast catch class \
    co_await co_return co_yield coherent column_major common compile \
    compile_fragment concept const_cast consteval constexpr constinit crate \
    debugger decltype delete demote demote_to_helper do dynamic_cast enum \
    explicit export extends extern external fallthrough filter final finally \
    friend from fxgroup get goto groupshared highp impl implements import \
    inline instanceof interface layout lowp macro macro_rules match mediump \
    meta mod module move mut mutable namespace new nil noexcept noinline \
    nointerpolation non_coherent noncoherent noperspective null nullptr of \
    operator package packoffset partition pass patch pixelfragment precise \
    precision premerge priv protected pub public readonly ref regardless \
    register reinterpret_cast require resource restrict self set shared sizeof \
    smooth snorm static static_assert static_cast std subroutine super target \
    template this thread_local throw trait try type typedef typeid typename \
    typeof union unless unorm unsafe unsized use using varying virtual \
    volatile wgsl where with writeonly yield";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_is_a_finite_number_or_a_whole_color() {
        assert_eq!(Value::parse("-.5e1"), Ok(Value::Number(-5.)));
        assert_eq!(
            Value::parse("#FF000033"),
            Ok(Value::Color([1., 0., 0., 0.2]))
        );
        for raw in [
            "",
            " 1",
            "NaN",
            "inf",
            "1e999",
            "1e39",
            "1px",
            "red",
            "#fff",
            "#FF0000",
            "#+F000033",
            "#FF0000330",
            "#FF00003G",
        ] {
            assert!(Value::parse(raw).is_err(), "{raw:?}");
        }
    }

    #[test]
    fn a_shader_is_a_file_that_is_found_from_the_scene() {
        for href in ["a.wgsl", "./A.WGSL", "../looks/a.b.wgsl", "두께/a b.wgsl"] {
            assert_eq!(reference(href), Ok(()), "{href:?}");
        }
        for href in [
            "",
            "a",
            "a.glsl",
            ".wgsl",
            "looks/.wgsl",
            "a.wgsl/",
            "a.wgsl/.",
            "/a.wgsl",
            "c:/a.wgsl",
            "https://example.com/a.wgsl",
        ] {
            assert!(reference(href).is_err(), "{href:?}");
        }
    }

    #[test]
    fn a_name_is_one_that_wgsl_lets_a_function_take() {
        for name in [
            "amount",
            "x",
            "_x",
            "sm00th",
            "두께",
            "épaisseur",
            "mix",
            "f32",
            "reach",
            "nothing",
            "Nothing_x",
            "from_nothing_",
        ] {
            assert_eq!(check_name(name), Ok(()), "{name}");
        }
        for (name, reason) in [
            ("", "Begin with a letter"),
            ("_", "Begin with a letter"),
            ("2nd", "Begin with a letter"),
            ("line-width", "Begin with a letter"),
            ("a b", "Begin with a letter"),
            ("__a", "reserves it"),
            ("filter", "reserves it"),
            ("Self", "reserves it"),
            ("p", "the point"),
            ("color", "the point"),
            ("source", "the point"),
            ("bounds", "the point"),
            ("nothing_", "begin with nothing_"),
            ("nothing_ink", "begin with nothing_"),
        ] {
            assert!(check_name(name).unwrap_err().contains(reason), "{name:?}");
        }
    }
}

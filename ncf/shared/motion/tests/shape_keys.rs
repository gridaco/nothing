//! Exercise the first 100 owner/property pairs in spec/type-model.md through the
//! public evaluator. These fragments isolate a single property. The reader
//! suites check full scenes, including placement and paint.
use ncf_motion::{Sample, diagnostic, seconds, validate};
use roxmltree::Document;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Range {
    Free,
    Nonnegative,
    Unit,
    Positive,
    Skew,
    Contour,
}

// None means the basis must be authored. The caller supplies fixed defaults.
const DRAWABLES: &str = "shape group sequence";
const SHADOWS: &str = "drop-shadow inner-shadow box-shadow";
const SCALARS: &[(&str, &str, Option<f64>, Range)] = &[
    (
        DRAWABLES,
        "translate-x translate-y pivot-x pivot-y rotate",
        Some(0.),
        Range::Free,
    ),
    (DRAWABLES, "scale-x scale-y", Some(1.), Range::Free),
    (DRAWABLES, "skew-x", Some(0.), Range::Skew),
    (DRAWABLES, "opacity", Some(1.), Range::Unit),
    (DRAWABLES, "u v", None, Range::Free),
    (DRAWABLES, "along vertex", None, Range::Contour),
    ("sequence", "gain", Some(1.), Range::Nonnegative),
    ("rect", "width height", None, Range::Nonnegative),
    ("rect", "corner-radius", Some(0.), Range::Nonnegative),
    (
        "rect",
        "corner-top-left-radius corner-top-right-radius corner-bottom-right-radius corner-bottom-left-radius",
        None,
        Range::Nonnegative,
    ),
    (
        "rect circle ellipse",
        "anchor-u anchor-v",
        Some(0.5),
        Range::Free,
    ),
    (
        "rect circle ellipse",
        "offset-x offset-y",
        Some(0.),
        Range::Free,
    ),
    ("circle", "r", None, Range::Nonnegative),
    ("ellipse", "rx ry", None, Range::Nonnegative),
    ("line", "x1 y1 x2 y2", None, Range::Free),
    ("stroke", "stroke-width", None, Range::Nonnegative),
    ("stroke", "stroke-miterlimit", Some(4.), Range::Free),
    ("trim", "start end", None, Range::Contour),
    ("gradient", "cx cy x1 y1 x2 y2", None, Range::Free),
    ("gradient", "r rx ry", None, Range::Positive),
    ("stop", "offset", None, Range::Unit),
    ("blur", "sigma", Some(0.), Range::Nonnegative),
    (SHADOWS, "sigma", Some(0.), Range::Nonnegative),
    (SHADOWS, "dx dy", Some(0.), Range::Free),
    ("box-shadow", "spread", Some(0.), Range::Free),
    ("text", "x y", Some(0.), Range::Free),
    ("text span", "font-size", None, Range::Positive),
    ("text", "inline-size line-height", None, Range::Positive),
];

fn source(owner: &str, name: &str, base: Option<&str>, target: &str) -> String {
    let attr = base.map_or_else(String::new, |value| format!(r#" {name}="{value}""#));
    format!(
        r#"<scene frame-rate="1">
<group>
<morph id="m"><animate attributeName="weight" fill="freeze">
<key frame="0" value="-1" ease="linear"/><key frame="6" value="2"/>
</animate></morph>
<{owner}{attr}>
<morph-target morph="m" {name}="{target}"/>
</{owner}>
</group>
</scene>"#
    )
}

fn check_for_missing_basis(owner: &str, name: &str, target: &str) {
    let src = source(owner, name, None, target);
    let doc = Document::parse(&src).unwrap();
    let error = validate(&doc).unwrap_err();
    assert_eq!(
        error,
        format!("7:1: <morph-target>: {name} needs an authored base on <{owner}>")
    );
}

fn target_owner<'a, 'i>(doc: &'a Document<'i>) -> roxmltree::Node<'a, 'i> {
    doc.descendants()
        .find(|n| n.has_tag_name("morph-target"))
        .unwrap()
        .parent_element()
        .unwrap()
}

#[test]
fn scalar_bases_blends_and_ranges() {
    let mut seen = BTreeSet::new();
    for &(owners, names, default, range) in SCALARS {
        for owner in owners.split_whitespace() {
            for name in names.split_whitespace() {
                assert!(seen.insert((owner, name)));
                check_scalar(owner, name, default, range);
            }
        }
    }
    assert_eq!(seen.len(), 97);
}

fn check_scalar(owner: &str, name: &str, default: Option<f64>, range: Range) {
    // Weights at seconds 0, 3, 6 are -1, 1/2 and 2. A missing expectation
    // is a sample refusal. Check recovery on the very same prepared scene.
    let (basis, target, expected) = match range {
        Range::Free if name == "stroke-miterlimit" => {
            ("2", "3.5", [Some(0.5), Some(2.75), Some(5.)])
        }
        Range::Free => ("1", "3", [Some(-1.), Some(2.), Some(5.)]),
        Range::Nonnegative => ("1", "3", [Some(0.), Some(2.), Some(5.)]),
        Range::Unit => ("0.25", "0.75", [Some(0.), Some(0.5), Some(1.)]),
        Range::Positive => ("1", "2", [None, Some(1.5), Some(3.)]),
        Range::Skew => ("-30", "30", [None, Some(0.), None]),
        Range::Contour => ("0.25", "0.75", [None, Some(0.5), None]),
    };
    let src = source(owner, name, Some(basis), target);
    let doc = Document::parse(&src).unwrap();
    let node = target_owner(&doc);
    let sample = Sample::new(&doc, None, &[]).unwrap();
    let context = format!("{owner}.{name}");
    assert_eq!(
        sample.scalar(node, name, default).unwrap(),
        basis.parse::<f64>().unwrap(),
        "{context}"
    );
    for (time, want) in ["0s", "3s", "6s"].into_iter().zip(expected) {
        let at = sample.at(Some(seconds(time).unwrap()));
        let result = if matches!(range, Range::Contour) {
            // Closed contour values wrap at the consumer. An open one can
            // require a different range, supplied by its own geometry.
            assert_eq!(
                at.scalar(node, name, default).unwrap(),
                match time {
                    "0s" => -0.25,
                    "3s" => 0.5,
                    _ => 1.25,
                }
            );
            at.scalar_checked(node, name, default, |v| (0. ..=1.).contains(&v))
        } else {
            at.scalar(node, name, default)
        };
        match want {
            Some(value) => assert_eq!(result, Ok(value), "{context} at {time}"),
            None => {
                let error = diagnostic(node, &result.unwrap_err(), time);
                assert!(
                    error.starts_with(&format!("7:1: <morph-target>: {name} reaches "))
                        && error.contains(&format!(" at {time}")),
                    "{context} {error}"
                );
            }
        }
    }
    if let Some(value) = default {
        let src = source(owner, name, None, target);
        let doc = Document::parse(&src).unwrap();
        let node = target_owner(&doc);
        let at = Sample::new(&doc, Some(seconds("3s").unwrap()), &[]).unwrap();
        assert_eq!(
            at.scalar(node, name, default).unwrap(),
            (value + target.parse::<f64>().unwrap()) / 2.,
            "{context}"
        );
    } else {
        check_for_missing_basis(owner, name, target);
    }
}

#[test]
fn point_lists_and_path_data_blend_all_coordinates_and_preserve_arc_flags() {
    let points = "2,4 6,8 10,12";
    for owner in ["polyline", "polygon"] {
        check_for_missing_basis(owner, "points", points);
        let src = source(owner, "points", Some("0,0 2,2 4,4"), points);
        let doc = Document::parse(&src).unwrap();
        let node = doc.descendants().find(|n| n.has_tag_name(owner)).unwrap();
        let at = Sample::new(&doc, Some(seconds("3s").unwrap()), &[]).unwrap();
        assert_eq!(at.points(node).unwrap(), [(1., 2.), (4., 5.), (7., 8.)]);
        assert_eq!(
            at.at(Some(seconds("6s").unwrap())).points(node).unwrap(),
            [(4., 8.), (10., 14.), (16., 20.)]
        );
    }
    let target = "M2 4 A8 5 40 0 1 14 12";
    check_for_missing_basis("path", "d", target);
    let src = source("path", "d", Some("M0 0 A2 1 0 0 1 10 0"), target);
    let doc = Document::parse(&src).unwrap();
    let node = doc.descendants().find(|n| n.has_tag_name("path")).unwrap();
    let at = Sample::new(&doc, Some(seconds("3s").unwrap()), &[]).unwrap();
    assert_eq!(at.path_data(node).unwrap(), "M 1 2A 5 3 20 0 1 12 6");
    // At weight -1 the raw radii are -4 and -3. Read their magnitudes.
    assert_eq!(
        at.at(Some(seconds("0s").unwrap())).path_data(node).unwrap(),
        "M -2 -4A 4 3 -40 0 1 6 -12"
    );
}

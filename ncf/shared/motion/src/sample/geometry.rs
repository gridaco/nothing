//! Geometry keys interpolate authored coordinates before bounds or contours are measured.
use super::{Result, Sample, at, lerp};
pub(super) use crate::painted::rest_points as points;
use crate::path_data::PathData;
use crate::xml::UnqualifiedAttributes;
use roxmltree::Node;

type Points = Vec<(f64, f64)>;

impl Sample {
    /// A contour or mesh after shape keys and skinning. Warp lattices have no skin.
    pub fn points(&self, owner: Node) -> Result<Points> {
        crate::skin::points(self, owner, self.contour_points(owner)?)
    }

    fn contour_points(&self, owner: Node) -> Result<Points> {
        let base = points(owner.unqualified_attribute("points").unwrap_or(""))
            .map_err(|e| at(owner, e))?;
        if let Some(blended) = self.morphed_points(owner, &base)? {
            return Ok(blended);
        }
        self.property(
            owner,
            "points",
            base,
            |s, _| points(s),
            Some(|a, b, u| {
                a.iter()
                    .zip(b)
                    .map(|(&(ax, ay), &(bx, by))| (lerp(ax, bx, u), lerp(ay, by, u)))
                    .collect()
            }),
            |a, b| a.len() == b.len(),
        )
    }

    /// An SVG path after shape keys and skinning.
    pub fn path_data(&self, owner: Node) -> Result<String> {
        crate::skin::path_data(self, owner, self.contour_path(owner)?)
    }

    fn contour_path(&self, owner: Node) -> Result<String> {
        let base = PathData::parse(owner.unqualified_attribute("d").unwrap_or(""))
            .map_err(|e| at(owner, e))?;
        if let Some(blended) = self.morphed_path(owner, &base)? {
            return Ok(blended);
        }
        self.property(
            owner,
            "d",
            base,
            |s, _| PathData::parse(s),
            Some(PathData::interpolate),
            PathData::compatible,
        )
        .map(PathData::into_source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{rate, seconds};
    use roxmltree::Document;

    #[test]
    fn structured_keys_require_matching_parts_only_for_continuous_segments() {
        let at_half = Sample {
            time: Some(seconds("0.5s").unwrap()),
            rate: Some(rate("24").unwrap()),
            ..Sample::base(None)
        };
        let xml = r#"<polyline points="0,0"><animate attributeName="points"><key frame="0" value="0,0 20,0" ease="linear"/><key frame="24" value="2,6 30,4"/></animate></polyline>"#;
        let doc = Document::parse(xml).unwrap();
        assert_eq!(
            at_half.points(doc.root_element()).unwrap(),
            [(1., 3.), (25., 2.)]
        );
        let mismatch = xml.replace("2,6 30,4", "2,6");
        let doc = Document::parse(&mismatch).unwrap();
        assert!(
            at_half
                .points(doc.root_element())
                .unwrap_err()
                .contains("matching structure")
        );
        let hold = mismatch.replace("linear", "hold");
        let doc = Document::parse(&hold).unwrap();
        assert_eq!(
            at_half.points(doc.root_element()).unwrap(),
            [(0., 0.), (20., 0.)]
        );
    }

    #[test]
    fn path_keys_expand_implicit_commands_and_interpolate_arc_flags() {
        let a = PathData::parse("M0,0 2,4a6,2 0 00 8,0z").unwrap();
        let b = PathData::parse("M2 2L4 8a8 4 30 11 4 6Z").unwrap();
        assert!(PathData::compatible(&a, &b));
        assert_eq!(
            PathData::interpolate(&a, &b, 0.5).into_source(),
            "M 1 1L 3 6a 7 3 15 1 1 6 3Z"
        );
        let rel = PathData::parse("m2 2l4 8a8 4 30 11 4 6Z").unwrap();
        assert!(!PathData::compatible(&a, &rel));
    }
}

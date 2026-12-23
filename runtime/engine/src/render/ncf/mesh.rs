//! Painted meshes: a picture bent over the points of a grid.
use anyhow::{Result, ensure};
use nothing_picture::{Bent, Grid, Pixels};
use std::sync::Arc;

/// The points come in the units of what the picture is painted in. The rest
/// points of the grid stay in the picture's pixels, even when the first key
/// has moved the mesh.
pub(super) fn bent(image: Pixels, grid: &Arc<Grid>, points: Vec<[f64; 2]>) -> Result<Bent> {
    ensure!(points.len() == grid.rest.len(), "mesh point count changed");
    ensure!(
        points
            .as_flattened()
            .iter()
            .chain(grid.rest.as_flattened())
            .all(|&v| (v as f32).is_finite()),
        "mesh exceeds native coordinates"
    );
    for &index in grid.triangles.as_flattened() {
        ensure!(index < points.len(), "mesh index {index} out of range");
    }
    Ok(Bent {
        image,
        grid: Arc::clone(grid),
        points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Alpha, Format};

    #[test]
    fn a_mesh_reports_what_no_painter_could_place() -> Result<()> {
        let bytes = Arc::new(vec![255; 4]);
        let image = Pixels::new([1, 1], Format::Color(Alpha::Opaque), bytes).unwrap();
        let rest = vec![[0., 0.], [4., 0.], [0., 4.]];
        let grid = |last| {
            Arc::new(Grid {
                rest: rest.clone(),
                triangles: vec![[0, 1, last]],
            })
        };
        let report = |grid: &Arc<Grid>, points: Vec<[f64; 2]>| {
            bent(image.clone(), grid, points).unwrap_err().to_string()
        };
        assert_eq!(bent(image.clone(), &grid(2), rest.clone())?.points, rest);
        assert_eq!(report(&grid(3), rest.clone()), "mesh index 3 out of range");
        assert_eq!(
            report(&grid(2), rest[..2].to_vec()),
            "mesh point count changed"
        );
        let far = vec![[0., 0.], [f64::MAX, 0.], [0., 4.]];
        assert_eq!(report(&grid(2), far), "mesh exceeds native coordinates");
        Ok(())
    }
}

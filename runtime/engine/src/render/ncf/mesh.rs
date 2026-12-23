//! Painted meshes: an image bent over the points of a grid.
use anyhow::{Context, Result, ensure};
use nothing_picture::{Grid, Mesh, Shared};

/// The points come in the units of what the image is painted in. The rest
/// points of the grid stay in the image's pixels, even when the first key
/// has moved the mesh.
pub(super) fn over(grid: &Shared<Grid>, points: Vec<[f64; 2]>) -> Result<Mesh> {
    let mesh = Mesh::new(grid.clone(), points).context("mesh point count changed")?;
    let mut numbers = mesh.points().iter().chain(grid.rest()).flatten();
    ensure!(
        numbers.all(|&v| (v as f32).is_finite()),
        "mesh exceeds native coordinates"
    );
    Ok(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mesh_reports_what_no_painter_could_place() -> Result<()> {
        let rest = vec![[0., 0.], [4., 0.], [0., 4.]];
        let grid = Shared::new(Grid::new(rest.clone(), vec![[0, 1, 2]]).unwrap());
        let report = |points: &[[f64; 2]]| over(&grid, points.to_vec()).unwrap_err().to_string();
        assert_eq!(over(&grid, rest.clone())?.points(), rest);
        assert_eq!(report(&rest[..2]), "mesh point count changed");
        let far = [[0., 0.], [f64::MAX, 0.], [0., 4.]];
        assert_eq!(report(&far), "mesh exceeds native coordinates");
        Ok(())
    }
}

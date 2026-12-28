//! Sampled pictures are dependencies of the window that first reads them.
//! Finish their own dependencies first and bind the resulting textures
//! directly. They use the same painter, quality, device and texture budget.
use super::{Painter, Quality, Room};
use anyhow::{Result, ensure};
use nothing_picture::{Artwork, Content, Fill, ImageSource, Kind, Shared};
use std::collections::HashSet;

impl Painter {
    /// Register all nested grids before the window sizes its own textures.
    /// Keep the dependency order for supply, including if the budget forces
    /// this window to split and try again.
    pub(super) fn reserve_grids(&mut self) -> Result<()> {
        // The same grid can be a direct dependency as well as a tile or a
        // filter input. Keep their order independent of the first encounter.
        let mut todo = std::mem::take(&mut self.textures.grids)
            .into_iter()
            .map(|(id, art)| (id, art, false))
            .collect::<Vec<_>>();
        let mut active = HashSet::new();
        let mut planned = HashSet::new();
        while let Some((id, art, finish)) = todo.pop() {
            if self.textures.ready(id) || planned.contains(&id) {
                continue;
            }
            if !finish {
                ensure!(active.insert(id), "cycle in sampled pictures");
                todo.push((id, art.clone(), true));
                inputs(&art, |input| {
                    let (number, _) = self.textures.grid(input);
                    todo.push((number, input.clone(), false));
                });
                continue;
            }
            active.remove(&id);
            planned.insert(id);
            self.textures.grids.push((id, art));
        }
        Ok(())
    }

    pub(super) fn supply(&mut self, quality: Quality, name: &str, room: Room) -> Result<()> {
        ensure!(
            self.textures.grid_bytes() <= room.bytes,
            "sampled pictures exceed the texture budget"
        );
        for (id, art) in std::mem::take(&mut self.textures.grids) {
            let texture = self.render(&art.picture, art.picture.size, quality, name, room)?;
            let texture = self.filter(&art, texture, room, name)?;
            self.textures.store(id, &self.tools.bindings, &texture);
        }
        Ok(())
    }
}

/// Only reached for a cache miss. Placed scenes and masks are part of
/// this picture, sampled artwork starts a new grid.
fn inputs<'a>(art: &'a Artwork, mut visit: impl FnMut(&Shared<Artwork>)) {
    for step in art.filters.steps() {
        if let nothing_picture::filter::Operation::Image(other) = &step.operation {
            visit(other);
        }
    }
    let mut scenes = vec![&art.picture.scene];
    let mut seen = HashSet::new();
    let mut image = |source: &ImageSource| {
        if let ImageSource::Artwork(grid) = source {
            visit(grid);
        }
    };
    while let Some(scene) = scenes.pop() {
        if !seen.insert(std::ptr::from_ref(scene)) {
            continue;
        }
        let mut scan = |items: &'a nothing_picture::Items| {
            for item in items.iter().deep() {
                match &item.kind {
                    Kind::Drawing(drawing) => {
                        for ink in &drawing.inks {
                            if let Fill::Image(paint) = &ink.fill {
                                image(&paint.source);
                            }
                        }
                    }
                    Kind::Bent(bent) => image(&bent.image),
                    Kind::Group(group) => {
                        if let Some(clip) = &group.clip {
                            for bent in &clip.by {
                                image(&bent.image);
                            }
                        }
                    }
                    Kind::Scene(scene) => scenes.push(&**scene),
                    Kind::BoxShadow(_) | Kind::Footage(_) => {}
                }
            }
        };
        match &scene.content {
            Content::Flat { items, .. } => scan(items),
            Content::Space(space) => space.planes.iter().for_each(|plane| scan(&plane.items)),
        }
    }
}

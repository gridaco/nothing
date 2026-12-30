//! What painting a frame took.
use serde::Serialize;

#[derive(Default, Clone, Debug, Serialize)]
pub struct PaintStats {
    /// Physical final compositor attachment size in pixels.
    pub final_target_size: [u32; 2],
    /// Physical texture copy extent, including neither staging nor row padding.
    pub readback_size: [u32; 2],
    /// Physical bytes per row in the aligned GPU readback buffer.
    pub readback_row_pitch: u32,
    /// Largest NCF raster extent on each axis, including retained pictures.
    pub ncf_artwork_extent: [u32; 2],
    /// GPU submission, completion, and transfer into tightly packed host pixels.
    pub submit_and_readback_us: u64,
    /// How long the graphics card worked on its longest pass, where the system
    /// tells. What that waited for others doesn't count. The card gives up on one
    /// that takes much too long.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longest_pass_us: Option<u64>,
    /// NCF scenes newly painted for this frame.
    pub ncf_paints: u32,
    /// NCF scenes that were still there from another frame.
    pub ncf_hits: u32,
    /// First parts of painted scenes that stay as they are and were described
    /// before.
    #[serde(skip_serializing_if = "is_zero")]
    pub ncf_part_hits: u32,
    /// NCF scenes shown as a draft, newly painted or not.
    #[serde(skip_serializing_if = "is_zero")]
    pub ncf_drafts: u32,
    pub spatial_passes: u32,
    /// Largest real-time spatial attachment extent used on each axis.
    pub spatial_render_extent: [u32; 2],
    pub mesh_uploads: u32,
    pub temporal_samples: u32,
    /// Path-traced scenes composited from a finished Final picture.
    #[serde(skip_serializing_if = "is_zero")]
    pub path_traced_final: u32,
    /// Of these completed pictures, how many use N3's recipe.
    #[serde(skip_serializing_if = "is_zero")]
    pub n3_final: u32,
    /// Path-traced scenes drawn as Draft because their Final is not rendered yet.
    #[serde(skip_serializing_if = "is_zero")]
    pub path_traced_draft: u32,
    /// Of these Drafts, how many came from N3's live picture.
    #[serde(skip_serializing_if = "is_zero")]
    pub n3_live: u32,
    /// Live pictures that needed a first sample with complete material shaders.
    #[serde(skip_serializing_if = "is_zero")]
    pub n3_warmup: u32,
    /// Path-traced scenes composited from intermediate samples.
    #[serde(skip_serializing_if = "is_zero")]
    pub path_traced_preview: u32,
}

impl PaintStats {
    /// Whether a better picture of the same moment can follow.
    pub(crate) fn shows_draft(&self) -> bool {
        self.ncf_drafts + self.path_traced_draft + self.path_traced_preview > 0
    }
}

/// Raise each side to at least this one.
pub(crate) fn grow(extent: &mut [u32; 2], texture: &wgpu::Texture) {
    for (side, other) in extent.iter_mut().zip([texture.width(), texture.height()]) {
        *side = (*side).max(other);
    }
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

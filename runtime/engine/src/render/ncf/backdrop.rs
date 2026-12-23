//! Backdrop blur replaces pixels already painted in the current destination.
use super::{
    Element,
    bounds::drawable_bounds,
    child,
    draw::{begin_mask_layer, geometry_path},
    moment::Moment,
};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use skia_safe::{
    AlphaType, BlendMode, Canvas, ClipOp, Color, Color4f, ColorSpace, ColorType, FilterMode, IRect,
    ImageInfo, Matrix, Paint, Path, Rect, RoundOut, Shader, Surface, TileMode,
    canvas::{SaveLayerFlags, SaveLayerRec},
    color_filters, image_filters, shaders,
};

pub(super) const SUPPORT_SIGMAS: f32 = 4.;
const ANTIALIAS_MARGIN: f32 = 4.;

struct MaskCoverage {
    path: Path,
    bounds: IRect,
}

pub(super) fn active_sigma(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    adjustment: Element<'_, '_>,
    geometry: Option<&Path>,
) -> Result<Option<f32>> {
    let sigma = sigma(ctx, adjustment)?;
    Ok(
        (sigma != 0. && !geometry.is_some_and(Path::is_empty) && !canvas.is_clip_empty())
            .then_some(sigma),
    )
}

/// Keep the replacement layers open while the owner draws its ordinary source.
pub(super) fn begin(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    sigma: f32,
    geometry: Option<&Path>,
    owner: Element<'_, '_>,
    opacity: f32,
    painted: Option<MaskSurface>,
) -> Result<()> {
    let mut replace = Paint::default();
    replace.set_blend_mode(BlendMode::Src);
    let mask = child(owner, "mask");
    let clip = child(owner, "clip");
    // Only a shape supplies a path for the optional blur bounds. A mesh
    // supplies coverage through begin_replacement just like any other mask.
    let mask_geometry = if let Some(mask) = mask.filter(|_| geometry.is_none())
        && ctx.string(mask, "type", "")? == "geometry"
        && let Some(source) = child(mask, "shape")
    {
        Some(geometry_path(ctx, source)?)
    } else {
        None
    };
    // The blur can read past the clip's edge. Gate only the replacement
    // containing the adjusted backdrop and the owner's painted source.
    if let Some(painted) = painted {
        painted.apply(canvas, ctx, clip, opacity)?;
    } else {
        begin_replacement(canvas, ctx, mask, clip, opacity, None)?;
    }

    blur_geometry(
        canvas,
        geometry,
        geometry.or(mask_geometry.as_ref()),
        sigma,
        &replace,
    )
}

pub(super) fn begin_group_replacement(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    owner: Element<'_, '_>,
    mask: Option<Element<'_, '_>>,
    opacity: f32,
) -> Result<()> {
    let clip = child(owner, "clip");
    if owner.has_tag_name("group")
        && mask.is_none()
        && clip.is_none()
        && opacity < 1.
        // This hint can only reduce the clip. A hidden ancestor may have
        // emptied it already. Still open the replacement and sample the group.
        && !canvas.is_clip_empty()
        && !owner.descendants().any(|node| {
            matches!(
                node.tag_name().name(),
                "backdrop-filter" | "box-shadow" | "filter" | "mask" | "mesh" | "sequence" | "text"
            )
        })
        && let Ok(Some(bounds)) = drawable_bounds(ctx, owner)
    {
        // The original backdrop changes only within the children's painted bounds.
        // Mesh vertices, including those under warps, have no such bounds here.
        // A mask or clip still needs a viewport if every child moves offscreen.
        // A layer initialized from the backdrop can ignore its bounds hint.
        clip_device_bounds(canvas, bounds);
    }
    let coverage = mask.and_then(|mask| bounded_group_mask(canvas, ctx, owner, mask));
    begin_replacement(canvas, ctx, mask, clip, opacity, coverage.as_ref())
}

fn bounded_group_mask(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    owner: Element<'_, '_>,
    mask: Element<'_, '_>,
) -> Option<MaskCoverage> {
    if !owner.has_tag_name("group")
        || !canvas.is_clip_rect()
        || ctx.string(mask, "type", "").ok()? != "geometry"
        || owner
            .descendants()
            .any(|node| match node.tag_name().name() {
                "backdrop-filter" | "filter" | "box-shadow" | "text" => true,
                "sequence" => node
                    .unqualified_attribute("href")
                    .is_some_and(|href| !ctx.file.media.contains_key(href)),
                _ => false,
            })
    {
        return None;
    }
    let path = geometry_path(ctx, child(mask, "shape")?).ok()?;
    let local = canvas.local_to_device_as_3x3();
    if path.is_empty()
        || path.is_inverse_fill_type()
        || local.has_perspective()
        || local.invert().is_none()
    {
        return None;
    }
    let clip = Rect::from_irect(canvas.device_clip_bounds()?);
    let mut bounds = local
        .map_rect(path.bounds())
        .0
        .with_outset((ANTIALIAS_MARGIN, ANTIALIAS_MARGIN));
    if !bounds.is_finite() || !bounds.intersect(clip) {
        return None;
    }
    Some(MaskCoverage {
        path,
        bounds: bounds.round_out(),
    })
}

/// Draw against the original backdrop, then replace it through owner coverage.
fn begin_replacement(
    canvas: &Canvas,
    ctx: &Moment<'_>,
    mask: Option<Element<'_, '_>>,
    clip: Option<Element<'_, '_>>,
    opacity: f32,
    coverage: Option<&MaskCoverage>,
) -> Result<()> {
    if let Some(mask) = mask {
        let mut surface = MaskSurface::new(canvas, coverage.map(|c| c.bounds))?;
        let source = begin_mask_layer(
            surface.canvas(),
            ctx,
            mask,
            BlendMode::Src,
            coverage.map(|c| &c.path),
        )?;
        ensure!(
            source.is_none(),
            "painted masks are scheduled by draw_owner"
        );
        return surface.apply(canvas, ctx, clip, opacity);
    } else if clip.is_some() {
        let mut surface = MaskSurface::new(canvas, None)?;
        surface.canvas().clear(Color::WHITE);
        return surface.apply(canvas, ctx, clip, opacity);
    } else if opacity < 1. {
        canvas.clip_shader(with_opacity(shaders::color(Color::WHITE), opacity)?, None);
    } else {
        return Ok(());
    }

    save_replacement(canvas);
    Ok(())
}

fn save_replacement(canvas: &Canvas) {
    // The clip gates the restore exactly once. Keep the content layer extent
    // so Graphite still samples fractional image transforms on the same grid.
    let mut replace = Paint::default();
    replace.set_blend_mode(BlendMode::Src);
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(&replace)
            .flags(SaveLayerFlags::INIT_WITH_PREVIOUS),
    );
}

pub(super) fn sigma(ctx: &Moment<'_>, adjustment: Element<'_, '_>) -> Result<f32> {
    let blur = child(adjustment, "blur").context("backdrop-filter needs a blur")?;
    ctx.scalar(blur, "sigma", 0.)
}

fn blur_geometry(
    canvas: &Canvas,
    geometry: Option<&Path>,
    blur_region: Option<&Path>,
    sigma: f32,
    replace: &Paint,
) -> Result<()> {
    let filter = image_filters::blur((sigma, sigma), None, None, None)
        .context("create Gaussian backdrop blur")?;
    let linear = ColorSpace::new_srgb_linear();
    let state = canvas.save();
    if let Some(path) = blur_region {
        let support = SUPPORT_SIGMAS * sigma;
        clip_device_bounds(canvas, path.bounds().with_outset((support, support)));
    }
    // Work in linear light both for the Gaussian and for coverage at the
    // geometry edge. Return to the normal compositing space before drawing S.
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(replace)
            .flags(SaveLayerFlags::F16_COLOR_TYPE | SaveLayerFlags::INIT_WITH_PREVIOUS)
            .color_space(&linear),
    );
    canvas.save();
    if let Some(path) = geometry {
        canvas.clip_path(path, ClipOp::Intersect, true);
    }
    // Skia requests the Gaussian's input neighborhood from the previous device.
    // Only the restore is clipped by the panel geometry.
    canvas.save_layer(
        &SaveLayerRec::default()
            .paint(replace)
            .flags(SaveLayerFlags::F16_COLOR_TYPE)
            .color_space(&linear)
            .backdrop(&filter)
            .backdrop_tile_mode(TileMode::Clamp),
    );
    canvas.restore_to_count(state);
    Ok(())
}

fn clip_device_bounds(canvas: &Canvas, bounds: Rect) {
    // Keep an antialiasing margin in device pixels, independent of the current transform.
    let bounds = canvas
        .local_to_device()
        .to_m33()
        .map_rect(bounds)
        .0
        .with_outset((ANTIALIAS_MARGIN, ANTIALIAS_MARGIN));
    if bounds.is_finite() {
        clip_device_rect(canvas, bounds.round_out());
    }
}

fn clip_device_rect(canvas: &Canvas, clip: Rect) {
    let local = canvas.local_to_device();
    canvas.reset_matrix();
    canvas.clip_rect(clip, ClipOp::Intersect, false);
    canvas.set_matrix(&local);
}

fn with_opacity(coverage: Shader, opacity: f32) -> Result<Shader> {
    if opacity == 1. {
        return Ok(coverage);
    }
    let scale = color_filters::blend_with_color_space(
        Color4f::new(1., 1., 1., opacity),
        None,
        BlendMode::DstIn,
    )
    .context("scale backdrop coverage")?;
    Ok(coverage.with_color_filter(scale))
}

pub(super) struct MaskSurface {
    surface: Surface,
    coverage_to_local: Matrix,
    state: usize,
}

impl MaskSurface {
    pub(super) fn new(canvas: &Canvas, bounds: Option<IRect>) -> Result<Self> {
        let bounds = bounds
            .or_else(|| canvas.device_clip_bounds())
            .context("backdrop mask has no viewport")?;
        let local = canvas.local_to_device_as_3x3();
        let to_local = local
            .invert()
            .context("backdrop mask transform is singular")?;
        let origin = (bounds.left as f32, bounds.top as f32);
        let coverage_to_local = Matrix::concat(&to_local, &Matrix::translate(origin));
        let info = ImageInfo::new(
            (bounds.width(), bounds.height()),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let mut surface = canvas
            .new_surface(&info, None)
            .context("allocate backdrop mask")?;
        let mask_canvas = surface.canvas();
        mask_canvas.clear(Color::TRANSPARENT);
        mask_canvas.translate((-origin.0, -origin.1));
        mask_canvas.concat(&local);
        let state = mask_canvas.save_count();
        Ok(Self {
            surface,
            coverage_to_local,
            state,
        })
    }

    pub(super) fn canvas(&mut self) -> &Canvas {
        self.surface.canvas()
    }

    pub(super) fn apply(
        mut self,
        canvas: &Canvas,
        ctx: &Moment<'_>,
        clip: Option<Element<'_, '_>>,
        opacity: f32,
    ) -> Result<()> {
        self.surface.canvas().restore_to_count(self.state);
        // Pass-through children must blend into the original destination.
        // Intersect clip and mask before gating that replacement once.
        if let Some(clip) = clip {
            crate::render::skia::clip(
                self.surface.canvas(),
                ctx.skia,
                &super::rig::clip(ctx, clip)?,
            )?;
        }
        let coverage = self
            .surface
            .image_snapshot()
            .to_shader(
                Some((TileMode::Decal, TileMode::Decal)),
                FilterMode::Nearest,
                &self.coverage_to_local,
            )
            .context("sample backdrop mask coverage")?;
        canvas.clip_shader(with_opacity(coverage, opacity)?, None);
        save_replacement(canvas);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;
    use crate::render::ncf::testing::*;
    use crate::render::{
        ncf::{Scene, attach, draw::draw_children, view_rect},
        path::rasterize_in,
    };
    use nothing_format::ncf::{NcfDocument, Sample};
    use std::cell::RefCell;
    use std::{path::PathBuf, sync::Arc};

    #[test]
    fn clipped_backdrop_reads_beyond_the_mesh_and_gates_blur_and_fill_once() -> Result<()> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/clips/window.nothing");
        let render = |owner: &str, frame| -> Result<Vec<u8>> {
            let xml = format!(
                r##"<scene width="40" height="24" frame-rate="24" background="#000000FF">
                    <shape>
                      <animate attributeName="translate-x" fill="freeze">
                        <key frame="0" value="30" ease="hold"/><key frame="1" value="18"/>
                      </animate>
                      <rect width="2" height="24" anchor-u="0" anchor-v="0"/>
                      <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                    </shape>
                    <mesh id="pane" opacity="0" href="half.png" x="10" y="2"
                      points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/>
                    {owner}
                </scene>"##
            );
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(&path, xml)?),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            Ok(scene.paint_rig_cpu(frame, FrameRate(24, 1))?.1)
        };
        let lens = r##"<rect width="40" height="24" anchor-u="0" anchor-v="0"/>
            <backdrop-filter><blur sigma="2"/></backdrop-filter>
            <fill><paint><solid color="#FF000080"/></paint></fill>"##;
        let clip = "<clip by='pane'/>";
        let mask = r##"<mask type="alpha"><shape>
            <rect width="40" height="24" anchor-u="0" anchor-v="0"/>
            <fill><paint><solid color="#FFFFFF80"/></paint></fill>
        </shape></mask>"##;
        let direct = format!("<shape>{clip}{lens}</shape>");
        let through = format!("<group>{clip}<shape>{lens}</shape></group>");
        let masked = format!("<shape opacity='0.5'>{clip}{mask}{lens}</shape>");
        for frame in [0, 1] {
            let plain = render("", frame)?;
            let all = render(&format!("<shape>{lens}</shape>"), frame)?;
            let pane = render(&direct, frame)?;
            let faded = render(&masked, frame)?;
            assert!(pane == render(&through, frame)?);
            // At frame 0 the white stripe lies entirely outside the pane.
            // The green at x=29 can only come from the blur sampling across it.
            let offset = |x: usize| 4 * (12 * 40 + x);
            if frame == 0 {
                assert!(pane[offset(29) + 1] > 0);
            }
            for (x, alpha) in [
                (8, 0.),
                (15, 1.),
                (18, 1.),
                (25, 128. / 255.),
                (29, 128. / 255.),
                (31, 0.),
            ] {
                for (actual, weight) in [(&pane, alpha), (&faded, alpha * 0.5 * 128. / 255.)] {
                    for i in offset(x)..offset(x) + 4 {
                        let expected =
                            f64::from(plain[i]) * (1. - weight) + f64::from(all[i]) * weight;
                        assert!(
                            (f64::from(actual[i]) - expected).abs() <= 2.,
                            "frame {frame}, x={x}, weight={weight}, expected {expected}, got {}",
                            actual[i]
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn pass_through_group_clips_its_layer_without_changing_pixels() -> Result<()> {
        let document = NcfDocument::parse(
            PathBuf::from("opacity.nothing"),
            r##"<scene width="96" height="72">
                <group opacity="0.5">
                    <shape blend-mode="multiply">
                        <path d="M0 7Q5 -2 13 3" />
                        <stroke stroke-width="3" stroke-linecap="round">
                            <paint><solid color="#DD764DC0" /></paint>
                        </stroke>
                    </shape>
                </group>
            </scene>"##
                .into(),
        )?;
        let scene = Scene::prepare(
            Arc::new(document),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let xml = scene.file.doc.xml();
        let owner = xml.root_element().first_element_child().unwrap();
        let viewport = [96., 72.];
        let host = attach::Host::scene(view_rect(viewport)?);
        let ctx = Moment {
            skia: &crate::render::skia::Kept::default(),
            to_pixels: &skia_safe::M44::new_identity(),
            brushes: None,
            layers: Default::default(),
            file: &scene.file,
            fonts: &scene.fonts,
            sample: Sample {
                time: None,
                rate: None,
            },
            viewport,
            host: &host,
            reader: None,
            rig: None,
            inputs: &[],
            pose: None,
        };
        let paint = |bounded| {
            rasterize_in([96, 72], [0; 2], Some(ColorSpace::new_srgb()), |canvas| {
                canvas.clear(Color::from_argb(255, 49, 70, 96));
                let mut stripe = Paint::default();
                stripe.set_color(Color::from_argb(255, 124, 155, 180));
                canvas.draw_rect(Rect::from_xywh(37., 0., 34., 72.), &stripe);
                let save = canvas.save();
                canvas.translate((31.25, 22.75));
                canvas.rotate(18., None);
                if bounded {
                    begin_group_replacement(canvas, &ctx, owner, None, 0.5)?;
                    let clip = canvas.device_clip_bounds().context("group clip is empty")?;
                    assert!(clip.width() < 32 && clip.height() < 32, "{clip:?}");
                } else {
                    begin_replacement(canvas, &ctx, None, None, 0.5, None)?;
                }
                draw_children(canvas, &ctx, owner)?;
                canvas.restore_to_count(save);
                Ok(())
            })
        };
        assert_eq!(paint(true)?.rgba, paint(false)?.rgba);
        Ok(())
    }

    #[test]
    fn geometry_mask_bounds_preserve_clipped_antialiasing_and_backdrop_reads() -> Result<()> {
        let paint = |bounded, with_backdrop| -> Result<(Vec<u8>, IRect, IRect)> {
            let effect = if with_backdrop {
                r#"<backdrop-filter><blur sigma="3"/></backdrop-filter>"#
            } else {
                ""
            };
            let document = NcfDocument::parse(
                PathBuf::from("geometry-coverage.nothing"),
                format!(
                    r##"<scene width="96" height="72">
                    <group opacity="0.6">
                        <mask type="geometry">
                            <shape><rect anchor-u="0" anchor-v="0" width="30.5" height="20.25"/></shape>
                        </mask>
                        <shape blend-mode="multiply">
                            <rect anchor-u="0" anchor-v="0" width="54" height="36"/>
                            {effect}
                            <fill><paint><solid color="#DD764DC0"/></paint></fill>
                        </shape>
                    </group>
                </scene>"##
                ),
            )?;
            let scene = Scene::prepare(
                Arc::new(document),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            let xml = scene.file.doc.xml();
            let owner = xml.root_element().first_element_child().unwrap();
            let mask = child(owner, "mask");
            let viewport = [96., 72.];
            let host = attach::Host::scene(view_rect(viewport)?);
            let ctx = Moment {
                skia: &crate::render::skia::Kept::default(),
                to_pixels: &skia_safe::M44::new_identity(),
                brushes: None,
                layers: Default::default(),
                file: &scene.file,
                fonts: &scene.fonts,
                sample: Sample {
                    time: None,
                    rate: None,
                },
                viewport,
                host: &host,
                reader: None,
                rig: None,
                inputs: &[],
                pose: None,
            };
            let mut clip = IRect::default();
            let mut scratch = IRect::default();
            let raster = rasterize_in([96, 72], [0; 2], Some(ColorSpace::new_srgb()), |canvas| {
                canvas.clear(Color::from_argb(255, 49, 70, 96));
                let mut stripe = Paint::default();
                stripe.set_color(Color::from_argb(255, 124, 155, 180));
                canvas.draw_rect(Rect::from_xywh(48., 0., 23., 72.), &stripe);
                let save = canvas.save();
                canvas.clip_rect(Rect::from_xywh(42., 0., 38., 72.), ClipOp::Intersect, false);
                canvas.translate((31.25, 22.75));
                canvas.rotate(18., None);
                let incoming = canvas
                    .device_clip_bounds()
                    .context("incoming clip is empty")?;
                scratch = incoming;
                if bounded {
                    if let Some(coverage) =
                        mask.and_then(|mask| bounded_group_mask(canvas, &ctx, owner, mask))
                    {
                        scratch = coverage.bounds;
                    }
                    begin_group_replacement(canvas, &ctx, owner, mask, 0.6)?;
                } else {
                    begin_replacement(canvas, &ctx, mask, None, 0.6, None)?;
                }
                clip = canvas.device_clip_bounds().context("group clip is empty")?;
                draw_children(canvas, &ctx, owner)?;
                canvas.restore_to_count(save);
                Ok(())
            })?;
            Ok((raster.rgba, clip, scratch))
        };

        let (rgba, clip, scratch) = paint(true, false)?;
        let (reference, full_clip, full_scratch) = paint(false, false)?;
        let difference = rgba
            .chunks_exact(4)
            .zip(reference.chunks_exact(4))
            .position(|(actual, expected)| actual != expected);
        assert_eq!(difference, None, "first changed pixel in the clipped mask");
        assert_eq!(clip, full_clip, "preserve the content layer extent");
        assert_eq!(
            scratch.left, full_scratch.left,
            "the incoming clip cuts the mask"
        );
        assert!(
            scratch.width() < full_scratch.width() && scratch.height() < full_scratch.height(),
            "{scratch:?}"
        );

        let with_backdrop = paint(true, true)?;
        assert!(
            with_backdrop == paint(false, true)?,
            "backdrop-dependent output"
        );
        assert_eq!(
            with_backdrop.2, full_scratch,
            "backdrop reads need the original clip"
        );
        assert_ne!(
            with_backdrop.0, rgba,
            "the backdrop filter changes the output"
        );
        Ok(())
    }

    #[test]
    fn backdrop_clamps_at_a_rotated_references_own_viewport() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let child = folder.path().join("window.nothing");
        std::fs::write(
            &child,
            r##"<scene width="24" height="20" background="#FFFFFF80">
              <shape><rect anchor-u="0" anchor-v="0" width="24" height="20"/>
                <backdrop-filter><blur sigma="4"/></backdrop-filter>
              </shape>
            </scene>"##,
        )?;
        let document = Arc::new(NcfDocument::parse(
            folder.path().join("master.nothing"),
            r#"<scene width="64" height="64" frame-rate="24">
              <sequence href="window.nothing" begin="0f" dur="1f" source-start="0s"
                        rotate="45" translate-x="30" translate-y="10"/>
            </scene>"#
                .to_owned(),
        )?);
        let scene = Scene::prepare(
            document,
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let raster = scene.paint_frame(
            [64, 64],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        // A constant translucent plate stays constant, including pixels one
        // unit in from its scene edge after the placement rotates it.
        assert_eq!(pixel(&raster, 29, 13), [128; 4]);
        assert_eq!(pixel(&raster, 16, 10), [0; 4]);
        Ok(())
    }

    #[test]
    fn backdrop_kernel_follows_rotation_and_shear() -> Result<()> {
        let render = |transform| {
            source(&format!(
                r##"<scene width="64" height="64" background="#000000FF">
                  <shape><rect anchor-u="0" anchor-v="0" offset-x="30" offset-y="30" width="4" height="4"/>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                  </shape>
                  <shape pivot-x="32" pivot-y="32" {transform}>
                    <rect anchor-u="0" anchor-v="0" width="64" height="64"/>
                    <backdrop-filter><blur sigma="3"/></backdrop-filter>
                  </shape>
                </scene>"##,
            ))?
            .paint_frame(
                [64, 64],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )
        };
        let rotated = render(r#"scale-x="3" rotate="90""#)?;
        assert!(pixel(&rotated, 31, 39)[0] > 2 * pixel(&rotated, 39, 31)[0]);

        let sheared = render(r#"skew-x="45""#)?;
        assert!(pixel(&sheared, 36, 36)[0] > 2 * pixel(&sheared, 27, 36)[0]);
        Ok(())
    }
}

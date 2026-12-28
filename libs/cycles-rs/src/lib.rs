//! Embed a long-lived standalone Cycles session.
//!
//! Supply evaluated geometry, materials, lights and a camera, then render one picture
//! at a time. Geometry is right-handed, Y-up and measured in meters. Pixels run top
//! row first. Rendered color is scene-linear, premultiplied RGBA.
use anyhow::{Context, Result, ensure};
use std::ffi::{CStr, CString, c_void};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

mod sys;

type PreviewFn<'a> = dyn FnMut(&[f32]) + 'a;

// Cycles stores object pass IDs as floats. Above this value some adjacent IDs
// would compare equal when the material evaluates a coverage mask.
const MAX_OBJECT_PASS_ID: u32 = 1 << 24;

/// Identity of the pinned renderer and its pixel behavior.
///
/// Callers can include this in the identity of persisted pictures. Revise it whenever
/// the bridge or the pinned Cycles build changes how equivalent inputs are rendered.
pub const REVISION: &str = "cycles 5.3.0, cycles-rs bridge 3";

/// Whether this build links a provisioned native bundle.
pub const fn available() -> bool {
    cfg!(cycles_sdk)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Handle {
    owner: u64,
    index: i32,
}

/// A texture created by the session that owns the handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageId(Handle);

/// A material created by the session that owns the handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialId(Handle);

/// An object created by the session that owns the handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObjectId(Handle);

/// A light created by the session that owns the handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightId {
    handle: Handle,
    rectangular: bool,
}

/// A scalar channel of an RGBA image.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Red = 0,
    Green = 1,
    Blue = 2,
    Alpha = 3,
}

/// An optional texture layer on a material.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SurfaceTexture {
    #[default]
    None,
    /// Overlay the image on the existing base color with its alpha, then light the result.
    BaseColor(ImageId),
    /// Use the image as the surface emission. Camera rays see `scale`; other rays see
    /// `scale * glow`.
    Emission {
        image: ImageId,
        scale: f32,
        glow: f32,
    },
}

/// Parameters for the built-in Principled material. Color constants are scene-linear.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub specular_ior_level: f32,
    pub coat_weight: f32,
    pub coat_roughness: f32,
    pub emission: [f32; 3],
    pub base_image: Option<ImageId>,
    pub normal_image: Option<ImageId>,
    pub roughness_image: Option<(ImageId, Channel)>,
    pub metallic_image: Option<(ImageId, Channel)>,
    pub surface: SurfaceTexture,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            base_color: [0.18; 3],
            metallic: 0.,
            roughness: 0.5,
            specular_ior_level: 0.5,
            coat_weight: 0.,
            coat_roughness: 0.01,
            emission: [0.; 3],
            base_image: None,
            normal_image: None,
            roughness_image: None,
            metallic_image: None,
            surface: SurfaceTexture::None,
        }
    }
}

/// One rigid object's indexed triangles. Supply per-vertex normals and UVs or leave
/// their slices empty. UV origin is the lower left. Each triangle names one index
/// into the material list supplied to [Session::object].
#[derive(Clone, Copy, Debug)]
pub struct TriangleMesh<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub uvs: &'a [[f32; 2]],
    pub triangles: &'a [[u32; 3]],
    pub triangle_materials: &'a [u32],
}

/// Sampling and integration settings for a single render.
#[derive(Clone, Debug)]
pub struct Recipe {
    pub samples: u32,
    pub max_bounces: u32,
    pub clamp_indirect: f32,
    pub denoise: bool,
    pub seed: u32,
}

/// Timing of a completed render, in elapsed seconds.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// Applying pending scene edits and resetting the native renderer.
    pub sync_seconds: f64,
    /// Tracing, including Cycles scene preparation and any denoising.
    pub render_seconds: f64,
    pub total_seconds: f64,
    pub samples: u32,
}

/// An image and the passes produced when a render completes.
#[derive(Debug)]
pub struct Frame {
    pub size: [u32; 2],
    /// Scene-linear premultiplied RGBA.
    pub color: Vec<f32>,
    /// One visible coverage layer per requested mask, in request order.
    pub masks: Vec<Vec<f32>>,
    /// Camera-space depth per pixel, when requested. Cycles does not antialias this pass.
    pub depth: Option<Vec<f32>>,
    /// Cryptomatte asset layers, each RGBA holding two (ID, coverage) pairs, when requested.
    pub cryptomatte: Vec<Vec<f32>>,
    pub timing: Timing,
}

/// Optional outputs beyond color, and a stop flag scoped to this render.
#[derive(Clone, Copy, Debug, Default)]
pub struct Outputs<'a> {
    /// Request visible coverage for each object pass ID in `0..=16_777_216`.
    /// `u32::MAX` requests an empty mask.
    pub mask_pass_ids: &'a [u32],
    pub depth: bool,
    pub cryptomatte: bool,
    /// A flag already set at call time cancels the render before it starts. The
    /// caller owns and clears this flag. The monitor can also cancel a render.
    pub stop: Option<&'a AtomicBool>,
}

/// The render was stopped. A subsequent render can reuse the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("render cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// A mutable render session owned and used on a single thread. Use [Monitor] on
/// another thread to observe progress or cancel a render.
pub struct Session {
    raw: NonNull<sys::CyclesHandle>,
    owner: u64,
    snapshots: bool,
    shared: Arc<Shared>,
}

struct Shared {
    control: Mutex<Control>,
    stop: AtomicBool,
}

struct Control {
    session: Option<NonNull<sys::CyclesHandle>>,
    rendering: bool,
}

// SAFETY: The mutex prevents monitor calls during destruction. The only native
// operation invoked by a monitor is Cycles' thread-safe progress query. Scene
// operations and destruction stay on the thread that owns the Session.
unsafe impl Send for Control {}

/// Observe or stop a render while its session is blocked in a render call. A
/// monitor can outlive its session, after which it reports zero progress.
#[derive(Clone)]
pub struct Monitor(Arc<Shared>);

impl Monitor {
    /// Request stopping the render in flight. An idle session is unaffected.
    pub fn cancel(&self) {
        let control = self.0.control.lock().unwrap();
        if control.rendering {
            self.0.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Render progress in 0..=1. An idle session reports zero.
    pub fn progress(&self) -> f32 {
        let control = self.0.control.lock().unwrap();
        if let Some(raw) = control.session.filter(|_| control.rendering) {
            // The mutex is held across the query so the session cannot be destroyed.
            unsafe { sys::cycles_rs_progress(raw.as_ptr()) }
        } else {
            0.
        }
    }
}

struct ActiveRender<'a>(&'a Shared);

impl<'a> ActiveRender<'a> {
    fn new(shared: &'a Shared) -> Self {
        let mut control = shared.control.lock().unwrap();
        shared.stop.store(false, Ordering::Relaxed);
        control.rendering = true;
        Self(shared)
    }
}

impl Drop for ActiveRender<'_> {
    fn drop(&mut self) {
        self.0.control.lock().unwrap().rendering = false;
    }
}

struct StopFlags<'a> {
    monitor: &'a AtomicBool,
    caller: Option<&'a AtomicBool>,
}

unsafe extern "C" fn stop_requested(flags: *mut c_void) -> i32 {
    // SAFETY: The blocking native call borrows both flags until its workers stop.
    let flags = unsafe { &*flags.cast::<StopFlags<'_>>() };
    i32::from(
        flags.monitor.load(Ordering::Relaxed)
            || flags
                .caller
                .is_some_and(|flag| flag.load(Ordering::Relaxed)),
    )
}

fn last_error() -> String {
    // The native error is thread-local and valid until the calling thread's next failure.
    unsafe { CStr::from_ptr(sys::cycles_rs_last_error()) }
        .to_string_lossy()
        .into_owned()
}

fn check_status(status: i32) -> Result<()> {
    ensure!(status == 0, "{}", last_error());
    Ok(())
}

/// Validate native dimensions and the length of the corresponding RGBA buffer.
fn rgba_size(size: [u32; 2]) -> Result<([i32; 2], usize)> {
    let [width, height] = size;
    let count = width
        .checked_mul(height)
        .and_then(|count| count.checked_mul(4))
        .filter(|&count| count > 0 && i32::try_from(count).is_ok())
        .context("RGBA dimensions exceed the native range or contain zero")?;
    Ok(([width as i32, height as i32], count as usize))
}

fn check_rect(edge_u: [f32; 3], edge_v: [f32; 3]) -> Result<()> {
    let [ux, uy, uz] = edge_u;
    let [vx, vy, vz] = edge_v;
    let [x, y, z] = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    let area_squared = x * x + y * y + z * z;
    ensure!(
        area_squared.is_finite() && area_squared > 0.,
        "a rectangular light needs a finite, nonzero area"
    );
    Ok(())
}

fn checked_pass_id(id: u32) -> Result<i32> {
    ensure!(
        id <= MAX_OBJECT_PASS_ID,
        "object pass ID exceeds 16,777,216"
    );
    Ok(id as i32)
}

impl Session {
    /// Open a session that renders to completion. `device` is "CPU" or "METAL".
    /// A thread count of zero lets Cycles select it.
    pub fn new(device: &str, threads: u32) -> Result<Self> {
        Self::create(device, threads, false)
    }

    /// Open a session with progressive captures enabled. Readbacks can lengthen
    /// the render. Denoising for the completed picture follows the recipe.
    pub fn with_snapshots(device: &str, threads: u32) -> Result<Self> {
        Self::create(device, threads, true)
    }

    fn create(device: &str, threads: u32, snapshots: bool) -> Result<Self> {
        static NEXT_OWNER: AtomicU64 = AtomicU64::new(0);

        let name = CString::new(device)?;
        let threads = i32::try_from(threads).context("thread count exceeds the native range")?;
        let owner = NEXT_OWNER
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.checked_add(1)
            })
            .ok()
            .context("session ID space is exhausted")?;
        let raw = NonNull::new(unsafe {
            sys::cycles_rs_create(name.as_ptr(), threads, i32::from(snapshots))
        })
        .with_context(last_error)?;
        Ok(Self {
            raw,
            owner,
            snapshots,
            shared: Arc::new(Shared {
                control: Mutex::new(Control {
                    session: Some(raw),
                    rendering: false,
                }),
                stop: AtomicBool::new(false),
            }),
        })
    }

    fn created_handle(&self, index: i32) -> Result<Handle> {
        ensure!(index >= 0, "{}", last_error());
        Ok(Handle {
            owner: self.owner,
            index,
        })
    }

    fn index(&self, handle: Handle) -> Result<i32> {
        ensure!(
            handle.owner == self.owner,
            "handle belongs to a different session"
        );
        Ok(handle.index)
    }

    /// Native device description.
    pub fn device(&self) -> String {
        unsafe { CStr::from_ptr(sys::cycles_rs_device_description(self.raw.as_ptr())) }
            .to_string_lossy()
            .into_owned()
    }

    /// Upload top-row-first unassociated RGBA8. With `srgb`, only RGB is decoded.
    pub fn image(&mut self, size: [u32; 2], srgb: bool, rgba: &[u8]) -> Result<ImageId> {
        let ([width, height], count) = rgba_size(size)?;
        ensure!(rgba.len() == count, "image byte count");
        let index = unsafe {
            sys::cycles_rs_image_create(
                self.raw.as_ptr(),
                width,
                height,
                i32::from(srgb),
                rgba.as_ptr(),
            )
        };
        Ok(ImageId(self.created_handle(index)?))
    }

    /// Replace an image's pixels and size; bindings and color interpretation are kept.
    pub fn update_image(&mut self, image: ImageId, size: [u32; 2], rgba: &[u8]) -> Result<()> {
        let ([width, height], count) = rgba_size(size)?;
        ensure!(rgba.len() == count, "image byte count");
        let index = self.index(image.0)?;
        check_status(unsafe {
            sys::cycles_rs_image_update(self.raw.as_ptr(), index, width, height, rgba.as_ptr())
        })
    }

    fn material_description(&self, material: &Material) -> Result<sys::BridgeMaterial> {
        let image_id = |image: Option<ImageId>| match image {
            Some(image) => self.index(image.0),
            None => Ok(-1),
        };
        let channel_id = |binding: Option<(ImageId, Channel)>| match binding {
            Some((image, channel)) => Ok((self.index(image.0)?, channel as i32)),
            None => Ok::<_, anyhow::Error>((-1, 0)),
        };
        let (roughness_image, roughness_channel) = channel_id(material.roughness_image)?;
        let (metallic_image, metallic_channel) = channel_id(material.metallic_image)?;
        let (artwork_image, artwork_role, emission_scale, glow_scale) = match material.surface {
            SurfaceTexture::None => (-1, 0, 1., 1.),
            SurfaceTexture::BaseColor(image) => (self.index(image.0)?, 1, 1., 1.),
            SurfaceTexture::Emission { image, scale, glow } => {
                (self.index(image.0)?, 2, scale, glow)
            }
        };
        Ok(sys::BridgeMaterial {
            base_color: material.base_color,
            metallic: material.metallic,
            roughness: material.roughness,
            specular_ior_level: material.specular_ior_level,
            coat_weight: material.coat_weight,
            coat_roughness: material.coat_roughness,
            emission: material.emission,
            base_image: image_id(material.base_image)?,
            normal_image: image_id(material.normal_image)?,
            roughness_image,
            roughness_channel,
            metallic_image,
            metallic_channel,
            artwork_image,
            artwork_role,
            emission_scale,
            glow_scale,
        })
    }

    /// Create a material. All bound images must belong to this session.
    pub fn material(&mut self, material: &Material) -> Result<MaterialId> {
        let desc = self.material_description(material)?;
        let index = unsafe { sys::cycles_rs_material_create(self.raw.as_ptr(), &desc) };
        Ok(MaterialId(self.created_handle(index)?))
    }

    /// Replace the parameters and texture bindings of an existing material.
    pub fn update_material(&mut self, id: MaterialId, material: &Material) -> Result<()> {
        let index = self.index(id.0)?;
        let desc = self.material_description(material)?;
        check_status(unsafe { sys::cycles_rs_material_update(self.raw.as_ptr(), index, &desc) })
    }

    pub fn monitor(&self) -> Monitor {
        Monitor(Arc::clone(&self.shared))
    }

    /// Create one rigid object. Objects sharing a pass ID contribute to the same
    /// mask. Use zero for the default group, or give objects distinct positive
    /// IDs up to 16,777,216 to address them individually.
    pub fn object(
        &mut self,
        name: &str,
        mesh: &TriangleMesh<'_>,
        materials: &[MaterialId],
        pass_id: u32,
    ) -> Result<ObjectId> {
        let name = CString::new(name)?;
        let pass_id = checked_pass_id(pass_id)?;
        let vertices = mesh.positions.len();
        let triangles = mesh.triangles.len();
        let flat_limit = (i32::MAX / 3) as usize;
        ensure!((1..=flat_limit).contains(&vertices), "invalid vertex count");
        ensure!(
            (1..=flat_limit).contains(&triangles),
            "invalid triangle count"
        );
        ensure!(
            mesh.normals.is_empty() || mesh.normals.len() == vertices,
            "one normal per vertex"
        );
        ensure!(
            mesh.uvs.is_empty() || mesh.uvs.len() == vertices,
            "one UV per vertex"
        );
        ensure!(
            mesh.triangle_materials.len() == triangles,
            "one material per triangle"
        );
        ensure!(
            mesh.triangles
                .iter()
                .flatten()
                .all(|&i| (i as usize) < vertices),
            "triangle vertex index is out of bounds"
        );
        ensure!(
            mesh.triangle_materials
                .iter()
                .all(|&i| (i as usize) < materials.len()),
            "triangle material index is out of bounds"
        );
        let material_count =
            i32::try_from(materials.len()).context("material count exceeds the native range")?;
        let materials = materials
            .iter()
            .map(|id| self.index(id.0))
            .collect::<Result<Vec<_>>>()?;
        let normals = if mesh.normals.is_empty() {
            ptr::null()
        } else {
            mesh.normals.as_ptr().cast()
        };
        let uvs = if mesh.uvs.is_empty() {
            ptr::null()
        } else {
            mesh.uvs.as_ptr().cast()
        };
        // Nested fixed-size arrays have flat element layout and all native indexing was
        // checked above. The bridge copies the borrowed data before returning.
        let index = unsafe {
            sys::cycles_rs_object_create(
                self.raw.as_ptr(),
                name.as_ptr(),
                vertices as i32,
                mesh.positions.as_ptr().cast(),
                normals,
                uvs,
                triangles as i32,
                mesh.triangles.as_ptr().cast(),
                mesh.triangle_materials.as_ptr(),
                material_count,
                materials.as_ptr(),
                pass_id,
            )
        };
        Ok(ObjectId(self.created_handle(index)?))
    }

    /// Set the row-major 3x4 object-to-world matrix.
    pub fn transform(&mut self, object: ObjectId, rows: &[f32; 12]) -> Result<()> {
        let index = self.index(object.0)?;
        check_status(unsafe {
            sys::cycles_rs_object_transform(self.raw.as_ptr(), index, rows.as_ptr())
        })
    }

    /// Change visibility to camera rays.
    pub fn camera_visible(&mut self, object: ObjectId, visible: bool) -> Result<()> {
        let index = self.index(object.0)?;
        check_status(unsafe {
            sys::cycles_rs_object_camera_visible(self.raw.as_ptr(), index, i32::from(visible))
        })
    }

    /// A rectangle spanning two full edge vectors, emitting radiance along their cross
    /// product. Radiance is scene-linear in W sr⁻¹ m⁻² per channel.
    pub fn rect_light(
        &mut self,
        center: [f32; 3],
        edge_u: [f32; 3],
        edge_v: [f32; 3],
        radiance: [f32; 3],
        camera_visible: bool,
    ) -> Result<LightId> {
        check_rect(edge_u, edge_v)?;
        let index = unsafe {
            sys::cycles_rs_light_rect(
                self.raw.as_ptr(),
                center.as_ptr(),
                edge_u.as_ptr(),
                edge_v.as_ptr(),
                radiance.as_ptr(),
                i32::from(camera_visible),
            )
        };
        Ok(LightId {
            handle: self.created_handle(index)?,
            rectangular: true,
        })
    }

    /// Replace a rectangle light's placement and radiance.
    pub fn update_rect_light(
        &mut self,
        light: LightId,
        center: [f32; 3],
        edge_u: [f32; 3],
        edge_v: [f32; 3],
        radiance: [f32; 3],
    ) -> Result<()> {
        ensure!(light.rectangular, "expected a rectangle light");
        check_rect(edge_u, edge_v)?;
        let index = self.index(light.handle)?;
        check_status(unsafe {
            sys::cycles_rs_light_rect_update(
                self.raw.as_ptr(),
                index,
                center.as_ptr(),
                edge_u.as_ptr(),
                edge_v.as_ptr(),
                radiance.as_ptr(),
            )
        })
    }

    /// Light travelling along `direction`, with the supplied scene-linear irradiance
    /// in W m⁻² per channel on a facing surface.
    pub fn distant_light(
        &mut self,
        direction: [f32; 3],
        irradiance: [f32; 3],
        angle_degrees: f32,
    ) -> Result<LightId> {
        let length_squared = direction
            .iter()
            .map(|component| component * component)
            .sum::<f32>();
        ensure!(
            length_squared.is_finite() && length_squared > 0.,
            "expected a finite, nonzero light direction"
        );
        let index = unsafe {
            sys::cycles_rs_light_distant(
                self.raw.as_ptr(),
                direction.as_ptr(),
                irradiance.as_ptr(),
                angle_degrees,
            )
        };
        Ok(LightId {
            handle: self.created_handle(index)?,
            rectangular: false,
        })
    }

    /// Set scene-linear environment radiance and whether camera rays see its background.
    pub fn background(&mut self, radiance: [f32; 3], transparent_film: bool) {
        unsafe {
            sys::cycles_rs_background(
                self.raw.as_ptr(),
                radiance.as_ptr(),
                i32::from(transparent_film),
            )
        };
    }

    /// Set a perspective camera by position, right/up/forward unit axes, field of
    /// view in degrees across the shorter frame side, and near clip in meters.
    /// Far clip is 1,000 meters.
    pub fn camera(
        &mut self,
        position: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        forward: [f32; 3],
        fov_degrees: f32,
        near_clip: f32,
    ) -> Result<()> {
        ensure!(
            fov_degrees > 0. && fov_degrees < 180.,
            "camera field of view must be within 0 and 180 degrees"
        );
        ensure!(
            near_clip > 0. && near_clip < 1000.,
            "camera near clip must be within 0 and 1,000 meters"
        );
        unsafe {
            sys::cycles_rs_camera(
                self.raw.as_ptr(),
                position.as_ptr(),
                right.as_ptr(),
                up.as_ptr(),
                forward.as_ptr(),
                fov_degrees,
                near_clip,
            )
        };
        Ok(())
    }

    /// Render one frame of the current scene to completion.
    pub fn render(
        &mut self,
        size: [u32; 2],
        recipe: &Recipe,
        mask_pass_ids: &[u32],
    ) -> Result<Frame> {
        self.render_with(
            size,
            recipe,
            Outputs {
                mask_pass_ids,
                ..Default::default()
            },
        )
    }

    /// Render and return the completed image and any elected passes.
    pub fn render_with(
        &mut self,
        size: [u32; 2],
        recipe: &Recipe,
        outputs: Outputs<'_>,
    ) -> Result<Frame> {
        self.render_frame(size, recipe, outputs, None)
    }

    /// Render with intermediate color callbacks and return the completed result.
    /// Create this session using [Session::with_snapshots]. The callback runs
    /// synchronously on the calling thread and borrows transient pixels for that call.
    /// Additional passes are available on the completed frame.
    pub fn render_progressive(
        &mut self,
        size: [u32; 2],
        recipe: &Recipe,
        outputs: Outputs<'_>,
        preview: &mut dyn FnMut(&[f32]),
    ) -> Result<Frame> {
        ensure!(
            self.snapshots,
            "open the session with snapshots to render progressively"
        );
        self.render_frame(size, recipe, outputs, Some(preview))
    }

    fn render_frame(
        &mut self,
        size: [u32; 2],
        recipe: &Recipe,
        outputs: Outputs<'_>,
        preview: Option<&mut PreviewFn<'_>>,
    ) -> Result<Frame> {
        let ([width, height], rgba_count) = rgba_size(size)?;
        let samples =
            i32::try_from(recipe.samples).context("sample count exceeds the native range")?;
        ensure!(samples > 0, "a render requires at least one sample");
        let max_bounces =
            i32::try_from(recipe.max_bounces).context("bounce count exceeds the native range")?;
        let mask_count = i32::try_from(outputs.mask_pass_ids.len())
            .context("mask count exceeds the native range")?;
        let ids = outputs
            .mask_pass_ids
            .iter()
            .map(|&id| {
                if id == u32::MAX {
                    Ok(-1)
                } else {
                    checked_pass_id(id)
                }
            })
            .collect::<Result<Vec<_>>>()?;
        let active = ActiveRender::new(&self.shared);
        let stop = StopFlags {
            monitor: &active.0.stop,
            caller: outputs.stop,
        };
        let request = sys::BridgeRender {
            width,
            height,
            samples,
            max_bounces,
            clamp_indirect: recipe.clamp_indirect,
            denoise: i32::from(recipe.denoise),
            seed: recipe.seed as i32,
            mask_count,
            mask_pass_ids: ids.as_ptr(),
            depth: i32::from(outputs.depth),
            cryptomatte: i32::from(outputs.cryptomatte),
            stop: Some(stop_requested),
            stop_user: ptr::from_ref(&stop).cast_mut().cast(),
        };
        let raw = self.raw.as_ptr();
        let mut timing = sys::BridgeTiming::default();
        let status = if let Some(callback) = preview {
            let mut preview = PreviewCallback {
                callback,
                panic: None,
            };
            // The bridge calls back synchronously on this thread without retaining the pointer.
            let status = unsafe {
                sys::cycles_rs_render_progressive(
                    raw,
                    &request,
                    &mut timing,
                    show_preview,
                    ptr::from_mut(&mut preview).cast(),
                )
            };
            if let Some(panic) = preview.panic {
                std::panic::resume_unwind(panic);
            }
            status
        } else {
            unsafe { sys::cycles_rs_render(raw, &request, &mut timing) }
        };
        check_status(status)?;
        if timing.cancelled != 0 {
            return Err(Cancelled.into());
        }
        let pixel_count = rgba_count / 4;
        let mut color = vec![0.; rgba_count];
        check_status(unsafe {
            sys::cycles_rs_read_color(raw, color.as_mut_ptr(), rgba_count as i64)
        })?;
        let mut masks = Vec::with_capacity(ids.len());
        for i in 0..mask_count {
            let mut mask = vec![0.; pixel_count];
            check_status(unsafe {
                sys::cycles_rs_read_mask(raw, i, mask.as_mut_ptr(), pixel_count as i64)
            })?;
            masks.push(mask);
        }
        let depth = if outputs.depth {
            let mut depth = vec![0.; pixel_count];
            check_status(unsafe {
                sys::cycles_rs_read_depth(raw, depth.as_mut_ptr(), pixel_count as i64)
            })?;
            Some(depth)
        } else {
            None
        };
        let mut cryptomatte = Vec::new();
        if outputs.cryptomatte {
            for layer in 0..3 {
                let mut pairs = vec![0.; rgba_count];
                check_status(unsafe {
                    sys::cycles_rs_read_cryptomatte(
                        raw,
                        layer,
                        pairs.as_mut_ptr(),
                        rgba_count as i64,
                    )
                })?;
                cryptomatte.push(pairs);
            }
        }
        Ok(Frame {
            size,
            color,
            masks,
            depth,
            cryptomatte,
            timing: Timing {
                sync_seconds: timing.sync_seconds,
                render_seconds: timing.render_seconds,
                total_seconds: timing.total_seconds,
                samples: timing.samples as u32,
            },
        })
    }

    /// Peak native device memory across this session, in bytes.
    pub fn peak_device_memory(&self) -> u64 {
        unsafe { sys::cycles_rs_peak_memory(self.raw.as_ptr()) as u64 }
    }
}

struct PreviewCallback<'a> {
    callback: &'a mut PreviewFn<'a>,
    panic: Option<Box<dyn std::any::Any + Send>>,
}

unsafe extern "C" fn show_preview(user: *mut c_void, rgba: *const f32, len: i64) -> i32 {
    // The callback state and pixels are valid for this call. Catch panics before they can
    // cross the C ABI. The render call resumes unwinding after native workers have stopped.
    let preview = unsafe { &mut *user.cast::<PreviewCallback<'_>>() };
    let rgba = unsafe { std::slice::from_raw_parts(rgba, len as usize) };
    preview.panic =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (preview.callback)(rgba))).err();
    i32::from(preview.panic.is_some())
}

impl Drop for Session {
    fn drop(&mut self) {
        // Once the pointer is withdrawn, new monitor calls cannot reach the session.
        self.shared.control.lock().unwrap().session = None;
        unsafe { sys::cycles_rs_destroy(self.raw.as_ptr()) }
    }
}

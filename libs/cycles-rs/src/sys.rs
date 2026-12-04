use std::ffi::{c_char, c_void};
pub type Preview = unsafe extern "C" fn(*mut c_void, *const f32, i64) -> i32;
#[repr(C)]
pub struct N4Cycles {
    _private: [u8; 0],
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct N4Material {
    pub base_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub specular_ior_level: f32,
    pub coat_weight: f32,
    pub coat_roughness: f32,
    pub emission: [f32; 3],
    pub base_image: i32,
    pub normal_image: i32,
    pub roughness_image: i32,
    pub roughness_channel: i32,
    pub metallic_image: i32,
    pub metallic_channel: i32,
    pub artwork_image: i32,
    pub artwork_role: i32,
    pub emission_scale: f32,
    pub glow_scale: f32,
}
#[repr(C)]
pub struct N4Render {
    pub width: i32,
    pub height: i32,
    pub samples: i32,
    pub max_bounces: i32,
    pub clamp_indirect: f32,
    pub denoise: i32,
    pub seed: i32,
    pub mask_count: i32,
    pub mask_pass_ids: *const i32,
    pub depth: i32,
    pub cryptomatte: i32,
    pub stop: Option<unsafe extern "C" fn(*mut std::ffi::c_void) -> i32>,
    pub stop_user: *mut std::ffi::c_void,
}
#[repr(C)]
#[derive(Default, Clone, Copy, Debug)]
pub struct N4Timing {
    pub sync_seconds: f64,
    pub render_seconds: f64,
    pub total_seconds: f64,
    pub samples: i32,
    pub cancelled: i32,
}
#[cfg(cycles_sdk)]
unsafe extern "C" {
    pub fn n4c_create(device: *const c_char, threads: i32, snapshots: i32) -> *mut N4Cycles;
    pub fn n4c_destroy(s: *mut N4Cycles);
    pub fn n4c_last_error() -> *const c_char;
    pub fn n4c_device_description(s: *mut N4Cycles) -> *const c_char;
    pub fn n4c_image_create(s: *mut N4Cycles, w: i32, h: i32, srgb: i32, rgba: *const u8) -> i32;
    pub fn n4c_image_update(s: *mut N4Cycles, image: i32, w: i32, h: i32, rgba: *const u8) -> i32;
    pub fn n4c_material_create(s: *mut N4Cycles, m: *const N4Material) -> i32;
    pub fn n4c_material_update(s: *mut N4Cycles, material: i32, m: *const N4Material) -> i32;
    pub fn n4c_object_create(
        s: *mut N4Cycles,
        name: *const c_char,
        vertex_count: i32,
        positions: *const f32,
        normals: *const f32,
        uvs: *const f32,
        triangle_count: i32,
        indices: *const u32,
        tri_material: *const u32,
        material_count: i32,
        materials: *const i32,
        pass_id: i32,
    ) -> i32;
    pub fn n4c_object_transform(s: *mut N4Cycles, object: i32, m3x4: *const f32) -> i32;
    pub fn n4c_object_camera_visible(s: *mut N4Cycles, object: i32, visible: i32) -> i32;
    pub fn n4c_light_rect(
        s: *mut N4Cycles,
        c: *const f32,
        u: *const f32,
        v: *const f32,
        radiance: *const f32,
        camera_visible: i32,
    ) -> i32;
    pub fn n4c_light_rect_update(
        s: *mut N4Cycles,
        light: i32,
        c: *const f32,
        u: *const f32,
        v: *const f32,
        radiance: *const f32,
    ) -> i32;
    pub fn n4c_light_distant(
        s: *mut N4Cycles,
        direction: *const f32,
        irradiance: *const f32,
        angle_degrees: f32,
    ) -> i32;
    pub fn n4c_background(s: *mut N4Cycles, radiance: *const f32, transparent_film: i32);
    pub fn n4c_camera(
        s: *mut N4Cycles,
        p: *const f32,
        r: *const f32,
        u: *const f32,
        f: *const f32,
        fov_y_degrees: f32,
        near_clip: f32,
    );
    pub fn n4c_render(s: *mut N4Cycles, r: *const N4Render, timing: *mut N4Timing) -> i32;
    pub fn n4c_render_progressive(
        s: *mut N4Cycles,
        r: *const N4Render,
        timing: *mut N4Timing,
        preview: Preview,
        user: *mut c_void,
    ) -> i32;
    pub fn n4c_read_color(s: *mut N4Cycles, rgba: *mut f32, count: i64) -> i32;
    pub fn n4c_read_mask(s: *mut N4Cycles, i: i32, coverage: *mut f32, count: i64) -> i32;
    pub fn n4c_peak_memory(s: *mut N4Cycles) -> i64;
    pub fn n4c_read_depth(s: *mut N4Cycles, depth: *mut f32, count: i64) -> i32;
    pub fn n4c_read_cryptomatte(s: *mut N4Cycles, layer: i32, rgba: *mut f32, count: i64) -> i32;
    pub fn n4c_progress(s: *mut N4Cycles) -> f32;
}
// Without the bundle `n4c_create` fails, so nothing below it is ever reached.
#[cfg(not(cycles_sdk))]
mod absent {
    use super::*;
    pub unsafe fn n4c_create(
        _device: *const c_char,
        _threads: i32,
        _snapshots: i32,
    ) -> *mut N4Cycles {
        std::ptr::null_mut()
    }
    pub unsafe fn n4c_destroy(_s: *mut N4Cycles) {}
    pub unsafe fn n4c_last_error() -> *const c_char {
        c"Cycles is not provisioned in this build. Provision the native SDK and rebuild.".as_ptr()
    }
    pub unsafe fn n4c_device_description(_s: *mut N4Cycles) -> *const c_char {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_image_create(
        _s: *mut N4Cycles,
        _w: i32,
        _h: i32,
        _srgb: i32,
        _rgba: *const u8,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_image_update(
        _s: *mut N4Cycles,
        _image: i32,
        _w: i32,
        _h: i32,
        _rgba: *const u8,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_material_create(_s: *mut N4Cycles, _m: *const N4Material) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_material_update(
        _s: *mut N4Cycles,
        _material: i32,
        _m: *const N4Material,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    // This SDK-free stub mirrors the private native function signature.
    #[allow(clippy::too_many_arguments)]
    pub unsafe fn n4c_object_create(
        _s: *mut N4Cycles,
        _name: *const c_char,
        _vertex_count: i32,
        _positions: *const f32,
        _normals: *const f32,
        _uvs: *const f32,
        _triangle_count: i32,
        _indices: *const u32,
        _tri_material: *const u32,
        _material_count: i32,
        _materials: *const i32,
        _pass_id: i32,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_object_transform(_s: *mut N4Cycles, _object: i32, _m3x4: *const f32) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_object_camera_visible(_s: *mut N4Cycles, _object: i32, _visible: i32) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_light_rect(
        _s: *mut N4Cycles,
        _c: *const f32,
        _u: *const f32,
        _v: *const f32,
        _radiance: *const f32,
        _camera_visible: i32,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_light_rect_update(
        _s: *mut N4Cycles,
        _light: i32,
        _c: *const f32,
        _u: *const f32,
        _v: *const f32,
        _radiance: *const f32,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_light_distant(
        _s: *mut N4Cycles,
        _direction: *const f32,
        _irradiance: *const f32,
        _angle_degrees: f32,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_background(_s: *mut N4Cycles, _radiance: *const f32, _transparent_film: i32) {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_camera(
        _s: *mut N4Cycles,
        _p: *const f32,
        _r: *const f32,
        _u: *const f32,
        _f: *const f32,
        _fov_y_degrees: f32,
        _near_clip: f32,
    ) {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_render(
        _s: *mut N4Cycles,
        _r: *const N4Render,
        _timing: *mut N4Timing,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_read_color(_s: *mut N4Cycles, _rgba: *mut f32, _count: i64) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_render_progressive(
        _s: *mut N4Cycles,
        _r: *const N4Render,
        _timing: *mut N4Timing,
        _preview: Preview,
        _user: *mut c_void,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_read_mask(
        _s: *mut N4Cycles,
        _i: i32,
        _coverage: *mut f32,
        _count: i64,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_peak_memory(_s: *mut N4Cycles) -> i64 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_read_depth(_s: *mut N4Cycles, _depth: *mut f32, _count: i64) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_read_cryptomatte(
        _s: *mut N4Cycles,
        _layer: i32,
        _rgba: *mut f32,
        _count: i64,
    ) -> i32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
    pub unsafe fn n4c_progress(_s: *mut N4Cycles) -> f32 {
        unreachable!("no Cycles session can exist without the bundle")
    }
}
#[cfg(not(cycles_sdk))]
pub use absent::*;

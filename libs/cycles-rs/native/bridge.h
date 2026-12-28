/* C interface between the Rust crate and a pinned Cycles build.
 * All coordinates are right-handed, Y-up, meters.
 * Pixel buffers returned to the caller are top row first. */
#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif
#pragma GCC visibility push(default)

typedef struct CyclesHandle CyclesHandle;

typedef struct {
  float base_color[3];
  float metallic;
  float roughness;
  float specular_ior_level;
  float coat_weight;
  float coat_roughness;
  float emission[3];
  /* Image ids from cycles_rs_image_create, or -1. */
  int32_t base_image;
  int32_t normal_image;
  int32_t roughness_image;
  int32_t roughness_channel; /* 0..3 */
  int32_t metallic_image;
  int32_t metallic_channel;
  /* Artwork on the surface. role 0 none, 1 base colour (composited over paint by alpha), 2 emission. */
  int32_t artwork_image;
  int32_t artwork_role;
  float emission_scale; /* radiance multiplier for role 2 as seen by the camera */
  float glow_scale;     /* extra multiplier on paths that do not start at the camera */
} BridgeMaterial;

/* device: "METAL" or "CPU". With `snapshots`, Cycles reads back intermediate samples during a
 * render, limited to four captures per second. Returns null on failure; cycles_rs_last_error explains. */
CyclesHandle *cycles_rs_create(const char *device, int32_t threads, int32_t snapshots);
void cycles_rs_destroy(CyclesHandle *s);
const char *cycles_rs_last_error(void);
const char *cycles_rs_device_description(CyclesHandle *s);

/* Images: rgba8 unassociated, top row first. srgb selects the colour interpretation. */
int32_t cycles_rs_image_create(CyclesHandle *s, int32_t width, int32_t height, int32_t srgb, const uint8_t *rgba);
/* Replace pixels (and optionally size) of an existing image; materials using it are refreshed. */
int32_t cycles_rs_image_update(CyclesHandle *s, int32_t image, int32_t width, int32_t height, const uint8_t *rgba);

int32_t cycles_rs_material_create(CyclesHandle *s, const BridgeMaterial *m);
int32_t cycles_rs_material_update(CyclesHandle *s, int32_t material, const BridgeMaterial *m);

/* One rigid object. positions/normals are per vertex (3 floats), uvs per vertex (2 floats, origin
 * lower left), indices per triangle corner, tri_material per triangle indexing `materials`.
 * pass_id > 0 makes the object addressable by masks. */
int32_t cycles_rs_object_create(CyclesHandle *s, const char *name, int32_t vertex_count, const float *positions,
                          const float *normals, const float *uvs, int32_t triangle_count,
                          const uint32_t *indices, const uint32_t *tri_material,
                          int32_t material_count, const int32_t *materials, int32_t pass_id);
/* Row-major 3x4 object-to-world. */
int32_t cycles_rs_object_transform(CyclesHandle *s, int32_t object, const float *m3x4);
int32_t cycles_rs_object_camera_visible(CyclesHandle *s, int32_t object, int32_t visible);

/* Rect light centred at `center`, spanning +-edge_u/2 and +-edge_v/2, emitting along cross(u, v).
 * `radiance` is the emitted scene-linear radiance (W sr^-1 m^-2 per channel). */
int32_t cycles_rs_light_rect(CyclesHandle *s, const float *center, const float *edge_u, const float *edge_v,
                       const float *radiance, int32_t camera_visible);
int32_t cycles_rs_light_rect_update(CyclesHandle *s, int32_t light, const float *center, const float *edge_u,
                              const float *edge_v, const float *radiance);
/* Distant light travelling along `direction`, with irradiance on a facing surface. */
int32_t cycles_rs_light_distant(CyclesHandle *s, const float *direction, const float *irradiance, float angle_degrees);
void cycles_rs_background(CyclesHandle *s, const float *radiance, int32_t transparent_film);

/* position, then right/up/forward unit axes of the view; fov_y in degrees. */
void cycles_rs_camera(CyclesHandle *s, const float *position, const float *right, const float *up,
                const float *forward, float fov_y_degrees, float near_clip);

typedef struct {
  int32_t width, height;
  int32_t samples;
  int32_t max_bounces;
  float clamp_indirect;
  int32_t denoise;
  int32_t seed;
  /* Object pass ids to produce visible-coverage masks for. */
  int32_t mask_count;
  const int32_t *mask_pass_ids;
  int32_t depth;       /* also capture camera distance per pixel */
  int32_t cryptomatte; /* also capture three Cryptomatte asset layers */
  /* Optional. Polled from Cycles' threads throughout this render, starting before the scene
   * is synchronised; a non-zero answer stops it and the render reports `cancelled`. */
  int32_t (*stop)(void *user);
  void *stop_user;
} BridgeRender;

typedef struct {
  double sync_seconds;   /* our scene edits + Session::reset */
  double render_seconds; /* start() to completion, includes Cycles scene update and denoise */
  double total_seconds;
  int32_t samples;
  int32_t cancelled;
} BridgeTiming;

/* Blocking render of one frame with the current scene. */
int32_t cycles_rs_render(CyclesHandle *s, const BridgeRender *r, BridgeTiming *timing);
/* Like cycles_rs_render, with transient snapshots delivered on the calling thread. The pixels are
 * valid for the callback only. Return nonzero to stop. Use a session created with snapshots. */
typedef int32_t (*BridgePreview)(void *user, const float *rgba, int64_t count);
int32_t cycles_rs_render_progressive(CyclesHandle *s, const BridgeRender *r, BridgeTiming *timing,
                               BridgePreview preview, void *user);
/* Each read fails unless `count`, the number of floats the buffer holds, is the pass's size.
 * rgba: width*height*4 floats, scene-linear, premultiplied, top row first. */
int32_t cycles_rs_read_color(CyclesHandle *s, float *rgba, int64_t count);
/* Latest intermediate colour, separate from the completed colour pass. */
int32_t cycles_rs_read_preview(CyclesHandle *s, float *rgba, int64_t count);
/* One float per pixel, coverage 0..1, for mask index i of the last render. */
int32_t cycles_rs_read_mask(CyclesHandle *s, int32_t i, float *coverage, int64_t count);
/* Camera-space depth, one float per pixel; not antialiased by Cycles. */
int32_t cycles_rs_read_depth(CyclesHandle *s, float *depth, int64_t count);
/* Cryptomatte asset layer 0..2: width*height*4 floats holding two (id, coverage) pairs per pixel. */
int32_t cycles_rs_read_cryptomatte(CyclesHandle *s, int32_t layer, float *rgba, int64_t count);
/* Stop the render in flight; without one it does nothing. Safe from another thread. */
void cycles_rs_cancel(CyclesHandle *s);
float cycles_rs_progress(CyclesHandle *s);
/* Number of in-progress pictures captured so far in the current render. */
int32_t cycles_rs_snapshot_count(CyclesHandle *s);
/* Peak device memory in bytes, for receipts. */
int64_t cycles_rs_peak_memory(CyclesHandle *s);

#pragma GCC visibility pop
#ifdef __cplusplus
}
#endif

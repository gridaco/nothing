// How much ink lies at a point. Where copies of a brush lie over each other,
// their densities add up: if one lets half of the light through, two of them
// let a quarter through.

// Nothing shines through as much as that.
const SOLID: f32 = 8.0;

// How dense ink is that covers so much.
fn density_of(cover: f32) -> f32 {
    return min(-log(max(1.0 - cover, 1e-6)), SOLID);
}

// How much ink of such a density covers.
fn cover_of(density: f32) -> f32 {
    return select(1.0 - exp(-density), 1.0, density >= SOLID);
}

// Each pass paints everything once more, moved by a part of a pixel. Several
// passes go side by side onto one sheet, each on a tile of its own.

struct Tiles {
    size: vec2u,
    columns: u32,
    count: u32,
}

struct Turn {
    // The sheet that is painted.
    here: Tiles,
    // The sheet with the images that it shows.
    shown: Tiles,
    // The sheet with the images that show it.
    below: Tiles,
    // From pixels of the sheet to its corners at -1 and 1.
    scale: vec2f,
    // What one sample counts for.
    share: f32,
    // How far through all passes this turn is, from 0 to 1.
    through: f32,
    // How far each pass moves everything, from 0 to 1.
    shifts: array<vec4f, 64>,
}

@group(0) @binding(0) var<uniform> turn: Turn;

// Where the four samples of a pixel lie on every device.
const SAMPLES = array(
    vec2f(0.375, 0.125),
    vec2f(0.875, 0.375),
    vec2f(0.125, 0.625),
    vec2f(0.625, 0.875),
);

// The corner of a tile on its sheet.
fn corner(tiles: Tiles, number: u32) -> vec2u {
    return tiles.size * vec2u(number % tiles.columns, number / tiles.columns);
}

// A sample counts for the pixel that it really lies in, once the shift is taken
// back. That can be the one before.
fn before(number: u32, sample: u32) -> vec2f {
    return floor(SAMPLES[sample] - turn.shifts[number].xy);
}

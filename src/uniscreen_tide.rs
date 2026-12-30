//! Integer reference for the Ember tide canvas in Vesper paint.comp.
use super::scanline;

// Two parabolic half cycles. One turn is 8192 units, with peaks at ±4096.
fn wave(angle: i32) -> i32 {
    let t = angle & 4095;
    let value = (t * (4096 - t)) >> 10;
    if angle & 4096 == 0 { value } else { -value }
}

fn bloom(distance: i32) -> i32 {
    let a = (4096 - distance.abs()).max(0);
    (a * a) >> 16
}

// A steep face, longer tail and fine contours on each ridge. Distances
// are in sixteenths of a pixel. Clamp the bloom before squaring so even
// a full-width off-ridge sample stays inside the signed 32-bit path.
fn silk(distance: i32, twist: i32) -> i32 {
    let fold = if distance < 0 {
        -distance * 4
    } else {
        distance
    };
    let light = bloom(fold);
    let line = wave(distance * 38 + twist) + 4096;
    let ridge = (line * line) >> 14;
    let filament = (ridge * ridge) >> 16;
    ((light * (112 + filament)) >> 8) + (bloom(distance * 12) >> 2)
}

// RGB rows hold the base level and signed edge, glow, middle and cool
// weights. Each pair is dark then light. Keep Vesper's paint.comp in sync.
type coefficients = [[i32; 5]; 3];
const palettes: [[coefficients; 2]; 3] = [
    // Copper
    [
        [
            [20, 175, 36, 15, 0],
            [19, 66, 10, 37, 10],
            [24, 29, 9, 41, 18],
        ],
        [
            [240, 9, 0, -44, -24],
            [234, -48, -23, 0, -9],
            [224, -59, -32, 10, 0],
        ],
    ],
    // Lagoon
    [
        [
            [9, 12, 0, 33, 12],
            [21, 154, 23, 60, 6],
            [34, 136, 33, 123, 15],
        ],
        [
            [222, -92, -21, -68, 0],
            [244, -12, -13, -39, 0],
            [241, -25, -14, 3, 0],
        ],
    ],
    // Iris
    [
        [
            [23, 112, 32, 156, 10],
            [14, 51, 7, 48, 6],
            [38, 178, 39, 53, 11],
        ],
        [
            [245, -36, -10, 8, 0],
            [232, -82, -22, -57, 0],
            [248, 5, -9, -50, 0],
        ],
    ],
];

fn pixel(x: i32, y: i32, t: i32, colours: &coefficients) -> [u8; 3] {
    // Warp the three ribbons together, then offset the two outer
    // crests independently. All angles advance by whole turns per loop.
    let a = wave(6 * x + 2 * y + t + 3700);
    let b = wave(3 * x - 4 * y - t + 700);
    let swirl = wave(3 * y - 2 * x + (a >> 2) + 4600);
    let u = 16 * y + 5 * x - 8512 + (a >> 1) + (b >> 2);
    let upper = u + 3536 + (swirl >> 1);
    let lower = u - 3568 + (wave(8 * x + (b >> 1) + t) >> 2);
    let edge = silk(upper, 6 * x + t) + silk(-lower, 3 * x - t);
    let middle = silk(u, 5 * y + t);
    let glow = bloom(upper >> 1) + bloom(lower >> 1);
    let cool = bloom((u + swirl) >> 1);
    // Screen-anchored fractional RGB8 rounding avoids temporal noise.
    let dither = ((x * 171 + y * 231) ^ (x * y * 13)) & 255;
    colours.map(|[base, e, g, m, c]| {
        let value = base * 256 + e * edge + g * glow + m * middle + c * cool;
        ((value + dither) >> 8).clamp(0, 255) as u8
    })
}

pub(super) fn paint(row: i64, pixels: &mut scanline, phase: i64, light: i64, palette: i64) {
    let colours = &palettes[palette as usize][light as usize];
    let t = (phase as i32 & 511) * 16;
    for (x, dst) in pixels.chunks_exact_mut(3).enumerate() {
        dst.copy_from_slice(&pixel(x as i32, row as i32, t, colours));
    }
}

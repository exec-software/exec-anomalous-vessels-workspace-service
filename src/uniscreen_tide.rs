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

fn pixel(x: i32, y: i32, t: i32, light: bool) -> [u8; 3] {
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
    let colour = if light {
        [
            240 * 256 + 9 * edge - 44 * middle - 24 * cool,
            234 * 256 - 48 * edge - 23 * glow - 9 * cool,
            224 * 256 - 59 * edge - 32 * glow + 10 * middle,
        ]
    } else {
        [
            20 * 256 + 175 * edge + 36 * glow + 15 * middle,
            19 * 256 + 66 * edge + 10 * glow + 37 * middle + 10 * cool,
            24 * 256 + 29 * edge + 9 * glow + 41 * middle + 18 * cool,
        ]
    };
    colour.map(|v| ((v + dither) >> 8).clamp(0, 255) as u8)
}

pub(super) fn paint(row: i64, pixels: &mut scanline, phase: i64, light: i64) {
    for (x, dst) in pixels.chunks_exact_mut(3).enumerate() {
        dst.copy_from_slice(&pixel(
            x as i32,
            row as i32,
            (phase as i32 & 511) * 16,
            light != 0,
        ));
    }
}

//! Every texture, painted in code at startup: no image files.
//!
//! A texture holds bumps, brightness and polish, not colour: the colour comes
//! from whatever is drawn with it, so one brick texture makes red, purple and
//! yellow walls. All of them tile.
//!
//! You can swap any of them for your own picture: put `brick.png`,
//! `asphalt.png`, `carpet.png`... (the names in `Tex::label`) in
//! `~/.local/share/clownpunk/textures/`. Square pictures that tile look best.
//! Its light and dark is used, and its bumps are worked out from that.

/// What a surface is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tex {
    Plain,
    Asphalt,
    Pavement,
    Concrete,
    Brick,
    Glass,
    Carpet,
    Marble,
    Wood,
    Metal,
    Paint,
}

/// How a material takes light.
pub struct Look {
    /// Metres one copy of the picture covers.
    pub metres: f32,
    pub gloss: f32,
    /// How much floors made of it mirror the room (0 = not at all).
    pub mirror: f32,
    pub bump: f32,
    pub puddles: f32,
}

impl Tex {
    pub const ALL: [Tex; 11] = [Tex::Plain, Tex::Asphalt, Tex::Pavement, Tex::Concrete, Tex::Brick, Tex::Glass, Tex::Carpet, Tex::Marble, Tex::Wood, Tex::Metal, Tex::Paint];

    pub fn label(self) -> &'static str {
        match self {
            Tex::Plain => "plain",
            Tex::Asphalt => "asphalt",
            Tex::Pavement => "pavement",
            Tex::Concrete => "concrete",
            Tex::Brick => "brick",
            Tex::Glass => "glass",
            Tex::Carpet => "carpet",
            Tex::Marble => "marble",
            Tex::Wood => "wood",
            Tex::Metal => "metal",
            Tex::Paint => "paint",
        }
    }

    /// The numbers to play with if you want it wetter, shinier or rougher.
    pub fn look(self) -> Look {
        let (metres, gloss, mirror, bump, puddles) = match self {
            Tex::Plain => (4.0, 0.15, 0.0, 0.0, 0.0),
            Tex::Asphalt => (4.0, 0.55, 0.85, 0.35, 1.0),
            Tex::Pavement => (4.0, 0.35, 0.45, 0.5, 0.6),
            Tex::Concrete => (6.0, 0.15, 0.0, 0.5, 0.0),
            Tex::Brick => (3.0, 0.12, 0.0, 0.9, 0.0),
            Tex::Glass => (6.0, 1.0, 0.0, 0.25, 0.0),
            Tex::Carpet => (2.0, 0.0, 0.0, 0.7, 0.0),
            Tex::Marble => (4.0, 0.9, 0.55, 0.08, 0.0),
            Tex::Wood => (3.0, 0.5, 0.3, 0.3, 0.0),
            Tex::Metal => (2.0, 0.8, 0.0, 0.15, 0.0),
            Tex::Paint => (4.0, 0.9, 0.0, 0.0, 0.0),
        };
        Look { metres, gloss, mirror, bump, puddles }
    }

    /// (height 0..1, brightness with 0.5 = unchanged, polish 0..1) at u, v in 0..1.
    fn sample(self, u: f32, v: f32) -> (f32, f32, f32) {
        let n = |scale: u32, seed: u32| fbm(u, v, scale, seed);
        match self {
            Tex::Plain | Tex::Paint => (0.5, 0.5, 1.0),
            Tex::Asphalt => {
                let grit = noise(u, v, 128, 1);
                let patches = n(3, 7);
                let crack = 1.0 - smooth(0.0, 0.02, (n(5, 3) - 0.5).abs()) * 0.9;
                (grit * 0.7 - crack * 0.5, 0.36 + grit * 0.22 + (patches - 0.5) * 0.2 - crack * 0.10, patches)
            }
            Tex::Pavement => {
                // Two slabs each way, every one its own shade.
                let joint = edge(u * 2.0).min(edge(v * 2.0));
                let slab = hash((u * 2.0) as u32, (v * 2.0) as u32, 5);
                let k = smooth(0.0, 0.03, joint);
                (k + n(32, 2) * 0.25, (0.40 + slab * 0.08 + n(16, 4) * 0.12) * (0.55 + 0.45 * k), n(3, 9))
            }
            Tex::Concrete => {
                let joint = edge(u * 2.0).min(edge(v * 2.0));
                let k = smooth(0.0, 0.015, joint);
                let stain = n(4, 11);
                (k + n(40, 12) * 0.3, (0.36 + stain * 0.28) * (0.6 + 0.4 * k), 0.5 + stain * 0.5)
            }
            Tex::Brick => {
                let row = (v * 12.0) as u32;
                let x = u * 4.0 + if row.is_multiple_of(2) { 0.0 } else { 0.5 };
                let k = smooth(0.0, 0.05, edge(x)) * smooth(0.0, 0.16, edge(v * 12.0));
                let shade = hash(x as u32 % 4, row, 21);
                (k + n(48, 22) * 0.3, 0.24 + k * (0.12 + shade * 0.24) + n(24, 23) * 0.1, k)
            }
            Tex::Glass => {
                // Panes in dark frames, each tilted a hair so they catch different light.
                let (px, py) = ((u * 4.0) as u32, (v * 2.0) as u32);
                let k = smooth(0.02, 0.05, edge(u * 4.0)) * smooth(0.01, 0.03, edge(v * 2.0));
                let tilt = (hash(px, py, 31) - 0.5) * (u * 4.0).fract() * 0.8 + (hash(px, py, 32) - 0.5) * (v * 2.0).fract() * 0.8;
                (k * 0.3 + tilt, 0.25 + k * (0.16 + 0.22 * hash(px, py, 33)), 0.2 + 0.8 * k)
            }
            Tex::Carpet => {
                let tuft = noise(u, v, 96, 41);
                let swirl = ((u * TAU * 2.0).sin() * (v * TAU * 2.0).cos()).abs();
                let ring = 1.0 - smooth(0.0, 0.12, (swirl - 0.5).abs());
                (tuft, 0.38 + tuft * 0.18 + ring * 0.22, 0.0)
            }
            Tex::Marble => {
                let warp = n(3, 51) * 1.6;
                let vein = ((u + v) * TAU * 1.0 + warp * TAU).sin().abs();
                let thin = 1.0 - smooth(0.0, 0.10, vein);
                let joint = smooth(0.0, 0.008, edge(u * 2.0).min(edge(v * 2.0)));
                (joint, (0.52 + n(4, 52) * 0.08 - thin * 0.20) * (0.7 + 0.3 * joint), 0.4 + 0.6 * joint)
            }
            Tex::Wood => {
                let plank = (v * 8.0) as u32;
                let k = smooth(0.0, 0.05, edge(v * 8.0));
                let shade = hash(plank, 0, 61);
                let grain = noise_xy(u, v, 6, 128, 62) * 0.6 + noise_xy(u, v, 16, 64, 63) * 0.4;
                (k + grain * 0.3, (0.34 + shade * 0.14 + grain * 0.14) * (0.5 + 0.5 * k), 0.6 + 0.4 * grain)
            }
            Tex::Metal => {
                let brushed = noise_xy(u, v, 4, 160, 71);
                (brushed, 0.44 + brushed * 0.12, 0.7 + 0.3 * brushed)
            }
        }
    }
}

const TAU: f32 = std::f32::consts::TAU;
/// Pixels along one side of a painted texture.
pub const SIZE: usize = 256;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Distance to the nearest whole number: 0 on a joint, 0.5 in the middle.
fn edge(x: f32) -> f32 {
    let f = x - x.floor();
    f.min(1.0 - f)
}
fn hash(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}
/// Smooth noise that repeats after `sx` by `sy` cells, so the picture tiles.
fn noise_xy(u: f32, v: f32, sx: u32, sy: u32, seed: u32) -> f32 {
    let (x, y) = (u * sx as f32, v * sy as f32);
    let (ix, iy) = (x as u32, y as u32);
    let (fx, fy) = (smooth(0.0, 1.0, x.fract()), smooth(0.0, 1.0, y.fract()));
    let at = |dx: u32, dy: u32| hash((ix + dx) % sx, (iy + dy) % sy, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (low - top) * fy
}
fn noise(u: f32, v: f32, cells: u32, seed: u32) -> f32 {
    noise_xy(u, v, cells, cells, seed)
}
/// Four layers of noise, coarse to fine.
fn fbm(u: f32, v: f32, cells: u32, seed: u32) -> f32 {
    (0..4).map(|k| noise(u, v, cells << k, seed + k) * 0.533 / (1 << k) as f32).sum()
}

/// RGBA pixels: bumps in r and g, brightness in b, polish in a.
fn pack(size: usize, px: &[(f32, f32, f32)]) -> Vec<u8> {
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let h = |dx: usize, dy: usize| px[(y + dy) % size * size + (x + dx) % size].0;
            let (hx, hy) = (h(size - 1, 0) - h(1, 0), h(0, size - 1) - h(0, 1));
            let (_, bright, polish) = px[y * size + x];
            out.extend([byte(0.5 + hx * 0.5), byte(0.5 + hy * 0.5), byte(bright), byte(polish)]);
        }
    }
    out
}

pub fn paint(tex: Tex) -> Vec<u8> {
    let at = |i: usize| (i as f32 + 0.5) / SIZE as f32;
    let px: Vec<_> = (0..SIZE * SIZE).map(|i| tex.sample(at(i % SIZE), at(i / SIZE))).collect();
    pack(SIZE, &px)
}

/// Turn your own picture (RGBA, any size) into a texture: bright = high.
pub fn from_picture(rgba: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return None;
    }
    let mut lum: Vec<f32> = (0..SIZE * SIZE)
        .map(|i| {
            // Upside down: textures count rows from the bottom.
            let (x, y) = (i % SIZE * w / SIZE, (SIZE - 1 - i / SIZE) * h / SIZE);
            let c = &rgba[(y * w + x) * 4..];
            (c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11) / 255.0
        })
        .collect();
    // Even out the overall brightness so the game's colours stay as they are.
    let mean = lum.iter().sum::<f32>() / lum.len() as f32;
    lum.iter_mut().for_each(|l| *l = *l * 0.5 / mean.max(0.05));
    let px: Vec<_> = lum.iter().map(|l| (*l, *l, *l)).collect();
    Some(pack(SIZE, &px))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_texture_keeps_the_colour_it_is_drawn_with_and_tiles() {
        for t in Tex::ALL {
            let p = paint(t);
            assert_eq!(p.len(), SIZE * SIZE * 4);
            let mean = p.chunks(4).map(|c| c[2] as f32).sum::<f32>() / (SIZE * SIZE) as f32 / 255.0;
            assert!((0.33..0.62).contains(&mean), "{t:?} is too dark or too bright: {mean}");
            // The seam is no rougher than twice the roughest neighbouring columns inside.
            let gap = |a: usize, b: usize| (0..SIZE).map(|y| (p[(y * SIZE + a) * 4 + 2] as f32 - p[(y * SIZE + b) * 4 + 2] as f32).abs()).sum::<f32>();
            let inside = (0..SIZE - 1).map(|x| gap(x, x + 1)).fold(0.0, f32::max);
            assert!(gap(SIZE - 1, 0) <= inside * 2.0 + 1.0, "{t:?} doesn't tile");
        }
    }

    #[test]
    fn your_own_picture_becomes_a_texture() {
        let half: Vec<u8> = (0..16).flat_map(|i| if i % 4 < 2 { [200, 200, 200, 255] } else { [40, 40, 40, 255] }).collect();
        let p = from_picture(&half, 4, 4).unwrap();
        assert!(p[2] > 150 && p[(SIZE - 1) * 4 + 2] < 60, "left bright, right dark");
        assert!(from_picture(&half, 5, 5).is_none(), "too little data");
        assert!(from_picture(&[], 0, 0).is_none());
    }
}

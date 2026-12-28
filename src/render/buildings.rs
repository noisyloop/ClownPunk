//! The hotels and casinos along the Strip: real windows, entrances, balconies,
//! roofs and neon signs. Every choice comes from the building's own random
//! number, so it looks the same in every frame.
use super::letters::{draw_letters, wide};
use super::*;

const WORDS: [&str; 20] = [
    "CASINO", "HOTEL", "LUCKY 7", "JACKPOT", "SLOTS", "BUFFET", "MOTEL", "POKER", "DINER", "LOUNGE", "PAWN", "TATTOO", "PIZZA", "KARAOKE", "MAGIC", "CIRCUS", "NOODLES", "SHOWS", "ROYAL", "STARDUST",
];
const BLADES: [&str; 8] = ["HOTEL", "SLOTS", "BAR", "MOTEL", "SHOWS", "DINER", "OPEN", "CLUB"];

pub(super) fn word(t: Theme) -> &'static str {
    match t {
        Theme::Casino => "CASINO",
        Theme::Club => "CLUB",
        Theme::Arcade => "ARCADE",
        Theme::Coffee => "COFFEE",
        Theme::Bowling => "BOWLING",
        Theme::SkatePark => "SKATE",
        Theme::Bank => "BANK",
        Theme::Donut => "DONUTS",
        Theme::Chapel => "CHAPEL",
        Theme::Balloon => "BALLOONS",
        Theme::Haunted => "HAUNTED",
        Theme::PetShop => "PETS",
        Theme::Museum => "MUSEUM",
        Theme::Jewelry => "JEWELS",
        Theme::Sphere => "SPHERE",
    }
}

/// Neon with its own colour kept, not burnt out to white.
fn soft(c: Color, k: f32) -> Color {
    c.scale(k)
}

pub(super) fn draw_buildings(w: &World, cam: Vec3, t: f32) {
    // Doors know their building; the sign above says what's inside.
    for (bi, b) in w.buildings.iter().enumerate() {
        let far = (b.pos.x - cam.x).abs();
        if far < 340.0 {
            let door = w.doors.iter().find(|d| d.building == bi && d.theme != Theme::Sphere);
            Facade::new(b, bi, far).draw(b, door.map(|d| d.theme), t);
        }
    }
}

/// A building seen from the road: `u` runs along the front, `n` points at you.
struct Facade {
    face: Vec3,
    u: Vec3,
    n: Vec3,
    m: Mat3,
    seed: f32,
    far: f32,
}

/// A sign with words `tall` metres high, or a video wall if it has none.
struct Sign {
    text: Option<(&'static str, f32)>,
    y: f32,
    h: f32,
}

impl Sign {
    /// Would something between these heights stick out through the sign?
    fn covers(&self, low: f32, high: f32) -> bool {
        high > self.y - self.h * 0.5 - 0.4 && low < self.y + self.h * 0.5 + 0.4
    }
}

const SCREEN_H: f32 = 8.0;

impl Facade {
    fn new(b: &Building, bi: usize, far: f32) -> Facade {
        let n = Vec3::new(b.front.x, 0.0, b.front.y);
        let u = Vec3::new(-b.front.y, 0.0, b.front.x);
        Facade { face: Vec3::from_xz(b.pos, 0.0) + n * (b.size[2] * 0.5), u, n, m: Mat3 { x: u, y: Y, z: n }, seed: bi as f32 * 7.31 + (b.style % 977) as f32, far }
    }
    fn at(&self, a: f32, y: f32, o: f32) -> Vec3 {
        self.face + self.u * a + Y * y + self.n * o
    }
    /// A box at (along the front, height, out from the front).
    fn put(&self, a: f32, y: f32, o: f32, size: Vec3, col: Color, mat: Mat) {
        p::draw_box(self.at(a, y, o), size, &self.m, col, mat);
    }
    /// A flat panel facing the road.
    fn pane(&self, a: f32, y: f32, o: f32, w: f32, h: f32, col: Color, mat: Mat) {
        p::draw_panel(self.at(a, y, o), self.u * (w * 0.5), Y * (h * 0.5), col, mat);
    }
    /// How clearly to draw small trim: 1 up close, fading to 0 at `end` metres. Trim that
    /// is thinner than a pixel breaks up into crawling lines, so it blends into the wall
    /// before it gets that small, and nothing pops in as you fly closer.
    fn detail(&self, end: f32) -> f32 {
        ((end - self.far) / (end * 0.6)).clamp(0.0, 1.0)
    }
    /// A neon tube at least as thick as a pixel, however far away it is.
    fn tube(&self, thick: f32) -> f32 {
        thick.max(self.far * 0.003)
    }
    /// The big sign or video wall on the front.
    fn sign(&self, door: Option<Theme>, width: f32, step: f32) -> Option<Sign> {
        if door.is_some() || (width > 13.0 && self.dice(2.0) < 0.62) {
            let text = door.map_or(WORDS[(self.dice(3.0) * WORDS.len() as f32) as usize % WORDS.len()], word);
            let tall = ((width * 0.74) / wide(text)).min(2.7);
            let h = tall + 1.7;
            Some(Sign { text: Some((text, tall)), y: (step * 0.5).clamp(9.3 + h * 0.5, 15.0).min(step - h * 0.5 - 0.5), h })
        } else if step > 20.0 && width > 13.0 {
            Some(Sign { text: None, y: (step * 0.55).min(17.0), h: SCREEN_H })
        } else {
            None
        }
    }
    fn dice(&self, k: f32) -> f32 {
        hash01(self.seed + k * 1.37)
    }

    fn draw(&self, b: &Building, door: Option<Theme>, t: f32) {
        let [width, h, depth] = b.size;
        let (na, nb) = (neon(b.neon_a), neon(b.neon_b));
        let near = self.far < 150.0;
        let kind = (b.style >> 14) % 4;
        let (body, skin) = match kind {
            0 => (b.body.lerp(Color::rgb(0.42, 0.20, 0.17), 0.65), Tex::Brick),
            1 => (b.body.lerp(Color::rgb(0.40, 0.37, 0.40), 0.65), Tex::Concrete),
            _ => (b.body.lerp(Color::rgb(0.10, 0.16, 0.28), 0.5), Tex::Glass),
        };
        // Tall ones step in towards the top.
        let step = if h > 32.0 { h * (0.55 + 0.2 * self.dice(1.0)) } else { h };
        let sign = self.sign(door, width, step);
        self.put(0.0, step * 0.5, -depth * 0.5, Vec3::new(width, step, depth), body, Mat::Of(skin));
        self.windows(width, 7.0, step - 1.6, 0.0, kind, near, body, sign.as_ref());
        if step < h {
            let (w2, back) = (width * 0.74, 2.2);
            self.put(0.0, (step + h) * 0.5, -depth * 0.5 - 1.0, Vec3::new(w2, h - step, depth - 2.4), body.scale(1.08), Mat::Of(skin));
            self.windows(w2, step + 1.6, h - 1.4, -back, kind, near, body, sign.as_ref());
            self.put(0.0, step + 0.1, 0.1, Vec3::new(width + 0.1, self.tube(0.35), 0.3), nb, Mat::Glow);
        }
        let top_w = if step < h { width * 0.74 } else { width };
        let top_o = if step < h { -2.1 } else { 0.0 };
        self.put(0.0, h - 0.1, top_o + 0.15, Vec3::new(top_w + 0.2, self.tube(0.4), 0.35), na, Mat::Glow);
        // Neon up the corners of some, stone up the others.
        for s in [-1.0f32, 1.0] {
            let a = s * (width * 0.5 - 0.35);
            if (b.style >> 3) & 1 == 1 {
                self.put(a, step * 0.5, 0.15, Vec3::new(self.tube(0.28), step, 0.3), na, Mat::Glow);
            } else {
                self.put(a, step * 0.5, 0.1, Vec3::new(0.9, step, 0.4), body.scale(1.35), Mat::Of(Tex::Concrete));
            }
        }
        if near {
            for s in [-1.0f32, 1.0] {
                p::add_light(self.at(s * width * 0.45, 3.5, 2.0), 13.0, na.scale(0.75));
            }
            p::add_light(self.at(0.0, (h * 0.62).clamp(7.0, 16.0), 5.0), 20.0, nb.scale(0.7));
            self.street_level(width, door.is_some(), body, na, nb, t);
            self.roof(b, h, top_w, depth, na, nb, t);
        }
        self.signs(b, sign, width, step, na, nb, t);
    }

    /// Rows and rows of windows, some with somebody in.
    #[allow(clippy::too_many_arguments)]
    fn windows(&self, width: f32, y0: f32, y1: f32, o: f32, kind: u32, near: bool, body: Color, sign: Option<&Sign>) {
        let (pitch, floor, w, h) = match kind {
            0 => (2.5, 3.4, 1.25, 1.75),
            1 => (3.3, 3.5, 2.2, 1.9),
            _ => (2.2, 3.6, 2.0, 2.7),
        };
        let cols = (((width - 1.8) / pitch) as i32).max(1);
        let rows = ((y1 - y0) / floor) as i32;
        let close = self.far < 75.0;
        let (fine, bold) = (self.detail(75.0), self.detail(150.0));
        let stone = |k: f32| body.lerp(body.scale(k), fine);
        let steel = |c: Color| body.lerp(c, bold * 0.45);
        for r in 0..rows {
            let y = y0 + (r as f32 + 0.5) * floor;
            for c in 0..cols {
                let a = (c as f32 - (cols - 1) as f32 * 0.5) * pitch;
                let k = self.dice(r as f32 * 31.7 + c as f32 * 3.9 + o);
                if k < 0.46 {
                    // Lamp light, a television, or curtains drawn.
                    let warm = Color::rgb(0.95, 0.66, 0.34);
                    let col = match (k * 100.0) as u32 % 7 {
                        0 => Color::rgb(0.35, 0.55, 0.85),
                        1 => Color::rgb(0.75, 0.32, 0.36),
                        2 => Color::rgb(0.95, 0.85, 0.66),
                        _ => warm,
                    };
                    self.pane(a, y, o + 0.05, w, h, col.scale(0.42 + 0.75 * k), Mat::Glow);
                    if close {
                        // Half-open curtains and a sash.
                        let pane = col.scale(0.42 + 0.75 * k);
                        let shade = pane.lerp(col.scale(0.22), fine);
                        self.pane(a - w * 0.38, y, o + 0.07, w * 0.24, h, shade, Mat::Glow);
                        self.pane(a + w * 0.38, y, o + 0.07, w * 0.24, h, shade, Mat::Glow);
                    }
                } else if kind < 2 {
                    self.pane(a, y, o + 0.05, w, h, Color::rgb(0.09, 0.12, 0.18), Mat::Of(Tex::Glass));
                }
                if close && kind < 2 {
                    self.put(a, y - h * 0.5 - 0.08, o + 0.12, Vec3::new(w + 0.3, 0.16, 0.3), stone(1.7), Mat::Of(Tex::Concrete));
                    self.put(a, y + h * 0.5 + 0.1, o + 0.08, Vec3::new(w + 0.2, 0.2, 0.18), stone(1.5), Mat::Of(Tex::Concrete));
                }
            }
            let slab = y - h * 0.5 - 0.2;
            if near && kind == 1 && !sign.is_some_and(|s| o == 0.0 && s.covers(slab, slab + 0.8)) {
                // Balconies with solid fronts. None behind the sign: they would cut through it.
                let paint = |k: f32| body.lerp(body.scale(k), bold);
                self.put(0.0, slab, o + 0.5, Vec3::new(width * 0.92, 0.16, 1.0), paint(1.5), Mat::Of(Tex::Concrete));
                self.put(0.0, slab + 0.38, o + 0.95, Vec3::new(width * 0.92, 0.76, 0.1), paint(1.25), Mat::Of(Tex::Concrete));
            } else if near && kind >= 2 && r % 4 == 3 {
                self.put(0.0, y + floor * 0.5, o + 0.08, Vec3::new(width, 0.22, 0.2), steel(Color::rgb(0.5, 0.53, 0.6)), Mat::Of(Tex::Metal));
            }
        }
        if near && kind >= 2 {
            for c in 0..=cols / 2 {
                self.put((c as f32 * 2.0 - cols as f32 * 0.5) * pitch, (y0 + y1) * 0.5, o + 0.14, Vec3::new(0.12, y1 - y0, 0.26), steel(Color::rgb(0.42, 0.45, 0.53)), Mat::Of(Tex::Metal));
            }
        }
    }

    /// Shop windows, columns, and a lit canopy over the doors.
    fn street_level(&self, width: f32, has_arch: bool, body: Color, na: Color, nb: Color, t: f32) {
        let stone = Color::rgb(0.42, 0.38, 0.42);
        self.put(0.0, 5.9, 0.35, Vec3::new(width, 0.7, 0.9), stone, Mat::Of(Tex::Marble));
        self.put(0.0, 0.35, 0.2, Vec3::new(width, 0.7, 0.5), body.lerp(stone, 0.5), Mat::Of(Tex::Marble));
        let bays = ((width / 4.2) as i32).max(3) | 1; // odd, so there's a middle one
        let bay = width / bays as f32;
        for k in 0..bays {
            let a = (k as f32 - (bays - 1) as f32 * 0.5) * bay;
            self.put(a - bay * 0.5, 3.0, 0.35, Vec3::new(0.55, 5.4, 0.7), stone.scale(1.15), Mat::Of(Tex::Marble));
            let middle = k == bays / 2;
            if middle && has_arch {
                continue; // the glowing door stands here
            }
            // Light from inside: brighter near the floor, dark at the top.
            let glow = [Color::rgb(0.95, 0.7, 0.4), Color::rgb(0.55, 0.7, 0.95), Color::rgb(0.9, 0.45, 0.6), Color::rgb(0.6, 0.85, 0.65)][(self.dice(k as f32 + 90.0) * 4.0) as usize % 4];
            for (y, tall, l) in [(1.6, 1.8, 0.62), (3.2, 1.4, 0.45), (4.6, 1.4, 0.28)] {
                self.pane(a, y, 0.08, bay - 0.8, tall, glow.scale(l), Mat::Glow);
            }
            if middle {
                // Double doors with brass handles.
                for s in [-1.0f32, 1.0] {
                    self.put(s * 0.75, 1.9, 0.2, Vec3::new(1.4, 2.5, 0.08), Color::rgb(0.10, 0.08, 0.10), Mat::Of(Tex::Glass));
                    self.put(s * 0.18, 1.8, 0.28, Vec3::new(0.06, 0.9, 0.08), YELLOW.scale(0.8), Mat::Of(Tex::Metal));
                }
            } else {
                // Something on show, and a mullion.
                let c = Color::rgb(0.12, 0.09, 0.13);
                self.pane(a, 2.7, 0.12, 0.09, 4.2, c, Mat::Lit);
                self.pane(a - bay * 0.2, 1.25, 0.12, bay * 0.16, 1.1 + 0.9 * self.dice(k as f32), c, Mat::Lit);
                self.pane(a + bay * 0.2, 1.1, 0.12, bay * 0.2, 0.8 + 0.7 * self.dice(k as f32 + 5.0), c, Mat::Lit);
            }
        }
        if !has_arch {
            // The canopy, with bulbs running round its edge.
            let w = bay * 1.7;
            self.put(0.0, 4.7, 1.2, Vec3::new(w, 0.5, 2.3), Color::rgb(0.10, 0.07, 0.12), Mat::Of(Tex::Metal));
            self.pane(0.0, 4.7, 2.37, w, 0.42, na.scale(0.75), Mat::Glow);
            p::draw_panel(self.at(0.0, 4.42, 1.2), self.u * (w * 0.46), self.n * 0.95, Color::rgb(0.85, 0.65, 0.42), Mat::Glow);
            self.bulbs(0.0, 4.7, 2.42, w - 0.4, 0.0, YELLOW.lerp(nb, 0.2), t);
            for s in [-1.0f32, 1.0] {
                self.put(s * (w * 0.5 - 0.15), 2.35, 2.15, Vec3::new(0.16, 4.7, 0.16), YELLOW.scale(0.7), Mat::Of(Tex::Metal));
            }
            p::add_light(self.at(0.0, 3.6, 2.4), 10.0, Color::rgb(0.9, 0.65, 0.4));
        }
    }

    /// A ring of light bulbs with a slow wave running round it (one row, if `h` is 0).
    #[allow(clippy::too_many_arguments)]
    fn bulbs(&self, a: f32, y: f32, o: f32, w: f32, h: f32, col: Color, t: f32) {
        if self.far > 95.0 {
            return;
        }
        let nx = (w / 0.8).round().max(2.0) as i32;
        let ny = (h / 0.8).round().max(1.0) as i32;
        let put = |x: f32, yy: f32, k: f32| {
            let lit = pulse(t, 5.0, -k * 0.9);
            self.pane(a + x, y + yy, o, 0.24, 0.24, col.scale(0.3 + 0.7 * lit), Mat::Glow);
        };
        for i in 0..=nx {
            let x = -w * 0.5 + w * i as f32 / nx as f32;
            put(x, h * 0.5, i as f32);
            if h > 0.0 {
                put(x, -h * 0.5, (nx - i) as f32 + (nx + ny) as f32);
            }
        }
        for i in 1..ny {
            let yy = h * 0.5 - h * i as f32 / ny as f32;
            put(w * 0.5, yy, (nx + i) as f32);
            put(-w * 0.5, yy, (2 * nx + ny + (ny - i)) as f32);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn signs(&self, b: &Building, sign: Option<Sign>, width: f32, step: f32, na: Color, nb: Color, t: f32) {
        let dark = Color::rgb(0.05, 0.03, 0.09);
        if let Some(Sign { text: Some((text, tall)), y, h }) = sign {
            let w = wide(text) * tall + 1.8;
            self.put(0.0, y, 0.45, Vec3::new(w + 0.5, h + 0.5, 0.6), soft(na, 0.85), Mat::Glow);
            self.put(0.0, y, 0.8, Vec3::new(w, h, 0.25), dark, Mat::Lit);
            draw_letters(text, self.at(0.0, y, 1.0), -self.n, tall, nb.lerp(WHITE, 0.15));
            self.bulbs(0.0, y, 1.0, w - 0.5, h - 0.5, YELLOW, t);
        } else if let Some(s) = sign {
            self.screen(width * 0.7, s.y, na, nb, t);
        }
        // A blade sign over the sidewalk, read from down the road.
        if (b.style >> 20) & 1 == 1 && step > 15.0 {
            let text = BLADES[(self.dice(4.0) * 8.0) as usize % 8];
            let tall = 1.25;
            let h = text.len() as f32 * (tall + 0.35) + 0.9;
            let y = 7.6 + h * 0.5;
            let a = -width * 0.5 + 0.8;
            self.put(a, y, 1.35, Vec3::new(0.35, h + 0.3, 2.0), nb, Mat::Glow);
            self.put(a, y, 1.35, Vec3::new(0.5, h, 1.7), dark, Mat::Lit);
            for (k, c) in text.chars().enumerate() {
                let yy = y + h * 0.5 - 0.45 - (k as f32 + 0.5) * (tall + 0.35);
                for s in [-1.0f32, 1.0] {
                    draw_letters(c.encode_utf8(&mut [0; 4]), self.at(a + s * 0.27, yy, 1.35), self.u * -s, tall, na.lerp(WHITE, 0.2));
                }
            }
        }
    }

    /// A big video wall, with a slow show on it.
    fn screen(&self, w: f32, y: f32, na: Color, nb: Color, t: f32) {
        let h = SCREEN_H;
        self.put(0.0, y, 0.3, Vec3::new(w + 0.6, h + 0.6, 0.5), Color::rgb(0.06, 0.06, 0.08), Mat::Of(Tex::Metal));
        let (nx, ny) = if self.far < 90.0 { (22, 12) } else { (11, 6) };
        let (dx, dy) = (w / nx as f32, h / ny as f32);
        for i in 0..nx {
            for j in 0..ny {
                let (x, v) = ((i as f32 + 0.5) / nx as f32 * 2.0 - 1.0, (j as f32 + 0.5) / ny as f32 * 2.0 - 1.0);
                let r = (x * x * 2.6 + v * v).sqrt();
                let wave = 0.5 + 0.5 * (r * 7.0 - t * 1.6 + self.seed).sin();
                let swirl = 0.5 + 0.5 * (x * 3.0 + (v * 2.0 + t * 0.7).sin() * 1.5 + self.seed).sin();
                let far_col = if na == nb { neon(4) } else { nb };
                self.pane(x * w * 0.5, y + v * h * 0.5, 0.58, dx * 0.92, dy * 0.92, na.lerp(far_col, swirl).scale(0.15 + 0.6 * wave), Mat::Glow);
            }
        }
    }

    /// Water tanks, air conditioning, domes, masts and searchlights.
    #[allow(clippy::too_many_arguments)]
    fn roof(&self, b: &Building, h: f32, w: f32, depth: f32, na: Color, nb: Color, t: f32) {
        let metal = Color::rgb(0.34, 0.35, 0.4);
        for k in 0..3 {
            let a = (self.dice(k as f32 + 20.0) - 0.5) * w * 0.7;
            self.put(a, h + 0.7, -depth * (0.3 + 0.2 * k as f32), Vec3::new(2.0, 1.4, 1.7), metal, Mat::Of(Tex::Metal));
        }
        match (b.style >> 21) % 4 {
            0 => {
                let c = self.at(w * 0.2, h + 3.6, -depth * 0.4);
                // A round wooden tank, near enough: two square ones, one turned, under a lid.
                let wood = Color::rgb(0.36, 0.22, 0.14);
                p::draw_box(c, Vec3::new(2.7, 2.6, 2.7), &self.m, wood, Mat::Of(Tex::Wood));
                p::draw_box(c, Vec3::new(2.7, 2.6, 2.7), &self.m.mul(&Mat3::rot_y(PI / 4.0)), wood, Mat::Of(Tex::Wood));
                p::draw_blob(c + Y * 1.3, Vec3::new(2.0, 0.8, 2.0), &self.m, wood.scale(0.7), Mat::Of(Tex::Metal));
                for (x, z) in [(-1.1, -1.1), (-1.1, 1.1), (1.1, -1.1), (1.1, 1.1)] {
                    p::draw_box(c + self.m.mul_vec(Vec3::new(x, -2.4, z)), Vec3::new(0.16, 2.6, 0.16), &self.m, metal, Mat::Of(Tex::Metal));
                }
            }
            1 => {
                p::draw_blob(self.at(0.0, h, -depth * 0.5), Vec3::new(w * 0.3, w * 0.26, w * 0.3), &self.m, YELLOW.lerp(na, 0.3).scale(0.6), Mat::Of(Tex::Metal));
                self.put(0.0, h + w * 0.26 + 1.2, -depth * 0.5, Vec3::new(0.2, 2.6, 0.2), nb, Mat::Glow);
            }
            2 => {
                self.put(0.0, h + 5.0, -depth * 0.5, Vec3::new(0.35, 10.0, 0.35), metal, Mat::Of(Tex::Metal));
                p::draw_ball(self.at(0.0, h + 10.2, -depth * 0.5), 0.4, RED.scale(0.35 + 0.65 * pulse(t, 1.6, self.seed)));
            }
            _ => {
                // A searchlight sweeping the sky.
                let a = t * 0.25 + self.seed;
                let from = self.at(0.0, h + 0.5, -depth * 0.5);
                let to = from + Vec3::new(a.cos() * 28.0, 95.0, a.sin() * 28.0);
                let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 5.0;
                p::draw_fan(from, &[to - side, to + side], Color::rgba(0.8, 0.85, 1.0, 0.22), Color::rgba(0.8, 0.85, 1.0, 0.0));
            }
        }
    }
}

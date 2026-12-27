//! Drawing the big wheel and the Sphere, outside and in.
use super::letters::draw_letters;
use super::*;
use crate::sights::{gondola, BALLOON_R, GONDOLAS, HUB_Y, ORB, ORB_R, WHEEL_R, WHEEL_SPOT, WHEEL_X, WHEEL_Z};

const STEEL: Color = Color::rgb(0.62, 0.64, 0.72);

/// Once round the rainbow as `k` goes from 0 to 1.
fn rainbow(k: f32) -> Color {
    let c = |o: f32| 0.5 + 0.5 * ((k + o) * TAU).cos();
    Color::rgb(c(0.0), c(0.67), c(0.33))
}

pub(super) fn draw_sights(g: &Game, cam: Vec3, low: bool, t: f32) {
    if (WHEEL_X - cam.x).abs() < 420.0 {
        draw_wheel(g, t);
    }
    if (ORB.x - cam.x).abs() < 460.0 {
        draw_orb(cam, g.orb_is_yours(), low, t);
    }
}

fn paved(x: f32, z: f32, wide: f32, deep: f32) {
    p::draw_aabb(Vec3::new(x, -0.04, z), Vec3::new(wide, 0.14, deep), Color::rgb(0.40, 0.36, 0.42), Mat::Of(Tex::Marble));
}

// ------------------------------------------------------------- wheel ---

fn draw_wheel(g: &Game, t: f32) {
    let turn = g.wheel.turn;
    let mine = g.wheel.ride.as_ref().map(|r| r.gondola);
    let hub = Vec3::new(WHEEL_X, HUB_Y, WHEEL_Z);
    paved(WHEEL_X, WHEEL_Z + 6.0, 74.0, 24.0);
    // Legs, on both sides, wide apart.
    for z in [-3.2f32, 3.2] {
        for x in [-15.0f32, 15.0] {
            bar(hub + Vec3::new(0.0, 0.0, z), Vec3::new(WHEEL_X + x, 0.0, WHEEL_Z + z * 1.5), 1.1, STEEL, Mat::Of(Tex::Metal));
        }
        bar(Vec3::new(WHEEL_X - 7.6, HUB_Y * 0.5, WHEEL_Z + z * 1.25), Vec3::new(WHEEL_X + 7.6, HUB_Y * 0.5, WHEEL_Z + z * 1.25), 0.6, STEEL, Mat::Of(Tex::Metal));
        p::draw_blob(hub + Vec3::new(0.0, 0.0, z * 0.9), Vec3::new(2.4, 2.4, 0.5), &Mat3::IDENTITY, neon(0).scale(0.75), Mat::Glow);
        p::draw_blob(hub + Vec3::new(0.0, 0.0, z), Vec3::new(1.5, 1.5, 0.5), &Mat3::IDENTITY, YELLOW.scale(0.8), Mat::Glow);
    }
    // Two rims, lit in a slow rainbow, and the spokes between.
    let on = |a: f32, r: f32, z: f32| hub + Vec3::new(a.sin() * r, -a.cos() * r, z);
    let n = 64;
    for z in [-1.7f32, 1.7] {
        for k in 0..n {
            let (a, b) = (turn + k as f32 * TAU / n as f32, turn + (k + 1) as f32 * TAU / n as f32);
            let col = rainbow(k as f32 / n as f32 * 2.0 + t * 0.08);
            // Thin where it passes your own basket, so you can see out.
            let close = mine.is_some_and(|i| (gondola(turn, i) - on(a, WHEEL_R, 0.0)).len() < 9.0);
            bar(on(a, WHEEL_R, z), on(b, WHEEL_R, z), if close { 0.07 } else { 0.34 }, col.scale(0.8), Mat::Glow);
            bar(on(a, WHEEL_R - 2.4, z), on(b, WHEEL_R - 2.4, z), 0.26, STEEL, Mat::Of(Tex::Metal));
            if k % 2 == 0 {
                bar(on(a, WHEEL_R, z), on(b, WHEEL_R - 2.4, z), 0.14, STEEL, Mat::Of(Tex::Metal));
            }
        }
        for k in 0..GONDOLAS {
            let a = turn + k as f32 * TAU / GONDOLAS as f32;
            bar(on(a, 1.5, z), on(a, WHEEL_R - 2.4, z), 0.16, STEEL, Mat::Of(Tex::Metal));
            // Strips of light running out along the spokes.
            for j in 0..6 {
                let lit = pulse(t, 2.2, -(j as f32) * 0.9);
                let r = 5.0 + j as f32 * 4.4;
                bar(on(a, r, z * 1.06), on(a, r + 2.6, z * 1.06), 0.2, rainbow(j as f32 / 6.0 + t * 0.08).scale(0.2 + 0.6 * lit), Mat::Glow);
            }
        }
    }
    for k in 0..GONDOLAS {
        let at = gondola(turn, k);
        let a = turn + k as f32 * TAU / GONDOLAS as f32;
        bar(on(a, WHEEL_R, -1.7), on(a, WHEEL_R, 1.7), 0.3, STEEL, Mat::Of(Tex::Metal));
        draw_gondola(at, k, mine == Some(k));
    }
    for (k, x) in [-24.0f32, 0.0, 24.0].into_iter().enumerate() {
        p::add_light(Vec3::new(WHEEL_X + x, 6.0, WHEEL_Z - 4.0), 24.0, rainbow(k as f32 * 0.33 + t * 0.08).lerp(WHITE, 0.2).scale(0.8));
    }
    // Ticket gate, sign, and where to stand.
    let gate = Vec3::from_xz(WHEEL_SPOT, 0.0);
    for x in [-3.6f32, 3.6] {
        p::draw_aabb(gate + Vec3::new(x, 2.7, 2.0), Vec3::new(0.5, 5.4, 0.5), STEEL, Mat::Of(Tex::Metal));
        p::draw_aabb(gate + Vec3::new(x, 2.7, 1.72), Vec3::new(0.16, 5.2, 0.08), neon(1), Mat::Glow);
    }
    p::draw_aabb(gate + Vec3::new(0.0, 6.3, 2.0), Vec3::new(11.6, 2.4, 0.5), neon(1).scale(0.8), Mat::Glow);
    p::draw_aabb(gate + Vec3::new(0.0, 6.3, 1.8), Vec3::new(11.1, 1.9, 0.3), Color::rgb(0.05, 0.03, 0.1), Mat::Lit);
    draw_letters("BIG WHEEL", gate + Vec3::new(0.0, 6.3, 1.6), Vec3::new(0.0, 0.0, 1.0), 1.25, YELLOW);
    p::draw_aabb(gate + Vec3::new(0.0, 0.06, 0.4), Vec3::new(5.0, 0.04, 2.6), neon(1).scale(0.4 + 0.25 * pulse(t, 2.5, 0.0)), Mat::Glow);
    // Steps up to the lowest gondola.
    p::draw_aabb(Vec3::new(WHEEL_X, 0.45, WHEEL_Z), Vec3::new(9.0, 0.9, 5.0), Color::rgb(0.3, 0.28, 0.36), Mat::Of(Tex::Metal));
    if let Some(r) = &g.wheel.ride {
        for (k, b) in r.balloons.iter().enumerate() {
            let c = *b + Y * (t * 1.4 + k as f32).sin() * 0.25;
            p::draw_blob(c, Vec3::new(BALLOON_R * 0.88, BALLOON_R, BALLOON_R * 0.88), &Mat3::IDENTITY, Color::rgb(1.0, 0.76, 0.16), Mat::Of(Tex::Paint));
            p::draw_ball(c + Vec3::new(-0.25, 0.45, 0.45), 0.17, WHITE);
            p::draw_aabb(c - Y * (BALLOON_R + 0.9), Vec3::new(0.03, 1.8, 0.03), WHITE.scale(0.7), Mat::Lit);
        }
    }
}

/// An open basket with a roof. Yours is drawn without what would block your view.
fn draw_gondola(at: Vec3, k: usize, mine: bool) {
    let col = neon(k);
    let paint = col.lerp(WHITE, 0.15).scale(0.75);
    p::draw_aabb(at - Y * 0.08, Vec3::new(2.8, 0.16, 2.4), Color::rgb(0.3, 0.3, 0.36), Mat::Of(Tex::Metal));
    let side = if mine { 0.7 } else { 0.95 };
    for s in [-1.0f32, 1.0] {
        p::draw_aabb(at + Vec3::new(0.0, side * 0.5, s * 1.2), Vec3::new(2.8, side, 0.08), paint, Mat::Of(Tex::Paint));
        p::draw_aabb(at + Vec3::new(s * 1.4, side * 0.5, 0.0), Vec3::new(0.08, side, 2.4), paint, Mat::Of(Tex::Paint));
        p::draw_aabb(at + Vec3::new(0.0, side, s * 1.2), Vec3::new(2.9, 0.07, 0.12), col, Mat::Glow);
        for z in [-1.2f32, 1.2] {
            p::draw_aabb(at + Vec3::new(s * 1.38, 1.2, z), Vec3::new(0.08, 2.4, 0.08), STEEL, Mat::Of(Tex::Metal));
        }
    }
    p::draw_blob(at + Y * 2.45, Vec3::new(1.75, 0.4, 1.5), &Mat3::IDENTITY, paint, Mat::Of(Tex::Paint));
}

// ------------------------------------------------------------ sphere ---

/// A picture on the Sphere. `u` and `v` are angles from its middle, right and up.
fn picture(show: usize, u: f32, v: f32, t: f32) -> Color {
    let r = (u * u + v * v).sqrt();
    let blob = |x: f32, y: f32, w: f32, h: f32| ((u - x) / w).powi(2) + ((v - y) / h).powi(2) < 1.0;
    match show {
        // An eye.
        0 => {
            // Looks about a little, and blinks.
            let (x, y) = (u - 0.18 * (t * 0.7).sin(), v - 0.10 * (t * 0.45).cos());
            let d = (x * x + y * y).sqrt();
            let lid = 1.25 - 1.3 * (1.0 - ((t % 6.0) - 0.25).abs() / 0.25).max(0.0);
            if v.abs() > lid {
                return Color::rgb(0.55, 0.16, 0.30);
            }
            if ((x + 0.13).powi(2) + (y - 0.16).powi(2)).sqrt() < 0.075 {
                WHITE
            } else if d < 0.24 {
                Color::rgb(0.01, 0.01, 0.03)
            } else if d < 0.56 {
                let rays = 0.5 + 0.5 * (y.atan2(x) * 26.0).sin();
                Color::rgb(0.05, 0.45, 0.75).lerp(Color::rgb(0.2, 0.9, 0.75), rays).scale(0.55 + 0.5 * (d - 0.24) / 0.32)
            } else if d < 0.61 {
                Color::rgb(0.02, 0.10, 0.22)
            } else {
                let vein = ((y.atan2(x) * 9.0 + (d * 14.0).sin() * 0.5).sin() > 0.94) as u8 as f32 * ((d - 0.75) * 1.6).clamp(0.0, 0.7);
                Color::rgb(0.82, 0.80, 0.78).scale(1.05 - 0.25 * r).lerp(Color::rgb(0.75, 0.1, 0.12), vein)
            }
        }
        // A laughing clown.
        1 => {
            let laugh = 0.05 * (t * 7.0).sin().abs();
            let v2 = v + laugh * 0.5;
            let hair = |s: f32| ((u - s * 1.05).powi(2) + (v2 - 0.38).powi(2)).sqrt() < 0.40 + 0.04 * ((v2 - 0.38).atan2(u - s * 1.05) * 9.0).sin();
            let eye = |s: f32| {
                let (x, y) = (u - s * 0.36, v2 - 0.33);
                if (x * x + (y * 0.8).powi(2)).sqrt() < 0.085 {
                    Some(Color::rgb(0.02, 0.02, 0.05))
                } else if (x.abs() / 0.17).powf(0.75) + (y.abs() / 0.34).powf(0.75) < 1.0 {
                    Some(Color::rgb(0.10, 0.35, 0.95))
                } else {
                    None
                }
            };
            if (u * u + (v2 - 0.03).powi(2)).sqrt() < 0.19 {
                let hi = ((u + 0.06).powi(2) + (v2 - 0.10).powi(2)).sqrt() < 0.045;
                return if hi { WHITE } else { RED };
            }
            if let Some(c) = eye(-1.0).or_else(|| eye(1.0)) {
                return c;
            }
            // The mouth: a big smile that opens as he laughs.
            let my = v2 + 0.30 - u * u * 0.55;
            let gape = 0.20 + laugh * 2.0;
            if u.abs() < 0.62 && my < 0.05 && my > -gape * (1.0 - (u / 0.62).powi(2)) - 0.07 {
                let deep = my < -0.03 && my > -gape * (1.0 - (u / 0.62).powi(2));
                return if !deep {
                    RED.scale(0.9)
                } else if my > -0.11 {
                    WHITE
                } else {
                    Color::rgb(0.18, 0.01, 0.04)
                };
            }
            if hair(-1.0) || hair(1.0) || blob(0.0, 1.12, 0.45, 0.20) {
                return Color::rgb(1.0, 0.36, 0.05).scale(0.8 + 0.2 * ((u + v) * 22.0).sin());
            }
            if blob(-0.62, -0.05, 0.16, 0.13) || blob(0.62, -0.05, 0.16, 0.13) {
                return Color::rgb(1.0, 0.55, 0.60);
            }
            if blob(0.0, 0.05, 0.98, 1.02) {
                return Color::rgb(0.88, 0.86, 0.86);
            }
            // Behind him: slow circus rays.
            if (v.atan2(u) * 8.0 + t * 0.4).sin() > 0.0 { Color::rgb(0.45, 0.05, 0.25) } else { Color::rgb(0.75, 0.5, 0.08) }
        }
        // Slow waves of colour.
        2 => {
            let k = (u * 2.2 + (v * 2.0 + t * 0.5).sin() * 1.2).sin() + (v * 3.1 - t * 0.6 + (u * 1.7).cos()).sin();
            rainbow(k * 0.22 + t * 0.03).scale(0.28 + 0.4 * (0.5 + 0.25 * k))
        }
        // A planet in space, turning.
        _ => {
            if r < 0.95 {
                let z = (1.0 - (r / 0.95).powi(2)).sqrt();
                let lon = (u / 0.95).atan2(z) + t * 0.25;
                let band = (v * 9.0 + (lon * 3.0).sin() * 0.5).sin();
                let spot = ((lon.sin() - 0.4).powi(2) + (v + 0.3).powi(2) * 5.0) < 0.06;
                let c = if spot { Color::rgb(0.8, 0.2, 0.1) } else { Color::rgb(0.85, 0.5, 0.25).lerp(Color::rgb(0.95, 0.85, 0.65), 0.5 + 0.5 * band) };
                c.scale(0.2 + 0.75 * (z * 0.7 + u * 0.35).clamp(0.0, 1.0))
            } else if ((u * 0.5 + v * 2.6).abs() < 0.16) && r < 1.6 {
                Color::rgb(0.6, 0.5, 0.75)
            } else {
                Color::rgb(0.02, 0.02, 0.09)
            }
        }
    }
}

fn draw_orb(cam: Vec3, yours: bool, low: bool, t: f32) {
    // Everything on it faces you, wherever you are.
    let to = Vec3::new(cam.x - ORB.x, (cam.y - ORB.y).clamp(-30.0, 30.0) * 0.5, cam.z - ORB.z).norm();
    let right = Y.cross(to).norm();
    let up = to.cross(right);
    let dist = (cam - ORB).len();
    let (nu, nv) = if low || dist > 300.0 { (40, 24) } else if dist > 160.0 { (60, 36) } else { (84, 50) };
    let secs = 11.0;
    let show = |k: f32| if yours { 1 } else { [0, 2, 1, 3][k as usize % 4] };
    let k = (t / secs).floor();
    let fade = ((t / secs - k) * secs - (secs - 1.2)).max(0.0) / 1.2;
    let (now, next) = (show(k), show(k + 1.0));
    let (half_u, half_v) = (1.52f32, 1.42f32);
    let (du, dv) = (half_u / nu as f32, half_v / nv as f32);
    let dir = |u: f32, v: f32| to * (u.cos() * v.cos()) + right * (u.sin() * v.cos()) + up * v.sin();
    p::draw_blob(ORB, Vec3::new(ORB_R - 0.5, ORB_R - 0.5, ORB_R - 0.5), &Mat3::IDENTITY, Color::rgb(0.03, 0.03, 0.05), Mat::Of(Tex::Metal));
    for i in 0..nu {
        for j in 0..nv {
            let (u, v) = (-half_u + (2 * i + 1) as f32 * du, -half_v + (2 * j + 1) as f32 * dv);
            let d = dir(u, v);
            if ORB.y + d.y * ORB_R < 0.0 {
                continue;
            }
            let mut c = picture(now, u, v, t);
            if fade > 0.0 {
                c = c.lerp(picture(next, u, v, t), fade);
            }
            let across = to * -u.sin() + right * u.cos();
            let along = d.cross(across).norm();
            p::draw_panel(ORB + d * ORB_R, across * (du * ORB_R * v.cos() * 1.04), along * (dv * ORB_R * 1.04), c.scale(0.62), Mat::Glow);
        }
    }
    let shine = match now {
        0 => Color::rgb(0.5, 0.65, 0.8),
        1 => Color::rgb(1.0, 0.6, 0.45),
        2 => rainbow(t * 0.03).scale(0.8),
        _ => Color::rgb(0.8, 0.5, 0.35),
    };
    for x in [-22.0f32, 0.0, 22.0] {
        p::add_light(Vec3::new(ORB.x + x, 9.0, -20.0), 26.0, shine);
    }
    let front = ORB.z + ORB_R;
    paved(ORB.x, front - 8.0, 70.0, 26.0);
    // Dancing fountains along the front.
    for k in 0..15 {
        let x = ORB.x + (k as f32 - 7.0) * 4.3;
        if (x - ORB.x).abs() < 5.0 {
            continue; // the way in
        }
        let tall = 2.2 + 3.4 * pulse(t, 1.3, k as f32 * 0.8) + 1.2 * pulse(t, 2.9, k as f32 * 2.1);
        let base = Vec3::new(x, 0.0, front + 1.8);
        p::draw_aabb(base + Y * 0.12, Vec3::new(1.6, 0.3, 1.6), Color::rgb(0.4, 0.4, 0.46), Mat::Of(Tex::Marble));
        let mist = Color::rgb(0.45, 0.75, 1.0).lerp(shine, 0.4);
        for s in 0..7 {
            let f = (s as f32 + 0.5) / 7.0;
            let wide = 0.10 + 0.34 * f * f;
            p::draw_blob(base + Y * (f * tall), Vec3::new(wide, tall / 9.0, wide), &Mat3::IDENTITY, mist.scale(0.85 - 0.5 * f), Mat::Glow);
        }
    }
}

/// Inside: a desert night all around you, with the glitches on it.
pub(super) fn draw_dome(c: Vec3, broken: f32, t: f32) {
    let r = interior::DOME_R;
    let (nu, nv) = (72, 20);
    let (du, dv) = (PI / nu as f32, FRAC_PI_2 * 0.5 / nv as f32);
    for i in 0..nu {
        for j in 0..nv {
            let (a, v) = ((2 * i + 1) as f32 * du, (2 * j + 1) as f32 * dv);
            let d = Vec3::new(a.cos() * v.cos(), v.sin(), a.sin() * v.cos());
            let hills = 0.11 + 0.05 * (a * 5.0).sin() + 0.03 * (a * 13.0 + 1.0).sin();
            let glow = (-(v - hills) * 5.0).exp().min(1.0);
            let col = if v < hills {
                Color::rgb(0.07, 0.03, 0.10)
            } else {
                let aurora = ((a * 3.0 + (v * 4.0 + t * 0.3).sin()).sin() * 0.5 + 0.5) * ((v - 0.3) * 3.0).clamp(0.0, 1.0) * (1.3 - v).max(0.0);
                let sky = Color::rgb(0.05, 0.03, 0.18).lerp(Color::rgb(0.95, 0.35, 0.25), glow);
                let star = hash01(i as f32 * 3.7 + j as f32 * 91.3) > 0.965;
                let base = sky.lerp(rainbow(a * 0.16 + t * 0.02), aurora * 0.55);
                if star && v > 0.4 { base.lerp(WHITE, 0.7) } else { base }
            };
            let across = Vec3::new(-a.sin(), 0.0, a.cos());
            let along = across.cross(d).norm();
            p::draw_panel(c + d * r, across * (du * r * v.cos() * 1.05), along * (dv * r * 1.05), col.scale(0.62).lerp(RED, broken * 0.25), Mat::Glow);
        }
    }
    // Floor: rings of polished tiles.
    p::draw_aabb(c - Y * 0.05, Vec3::new(54.0, 0.1, 54.0), Color::rgb(0.16, 0.13, 0.22), Mat::Of(Tex::Marble));
    for k in 0..48 {
        let a = k as f32 * TAU / 48.0;
        p::draw_box(c + Vec3::new(a.cos() * 23.6, 0.08, a.sin() * 23.6), Vec3::new(0.2, 0.16, 3.2), &Mat3::from_yaw(a), rainbow(k as f32 / 48.0 + t * 0.05).scale(0.7), Mat::Glow);
    }
    for (x, z) in [(-12.0, -12.0), (-12.0, 12.0), (12.0, -12.0), (12.0, 12.0), (0.0, 0.0)] {
        p::add_light(c + Vec3::new(x, 8.0, z), 24.0, Color::rgb(0.75, 0.45, 0.6));
    }
}

pub(super) fn draw_glitches(spots: &[act::Glitch], t: f32) {
    let mid = Vec3::from_xz(interior::CENTRE, 0.0);
    for (k, g) in spots.iter().enumerate() {
        let at = g.pos();
        let to = (mid + Y * 2.0 - at).norm();
        let right = to.cross(Y).norm();
        let up = right.cross(to);
        let size = act::GLITCH_R * (0.45 + 0.55 * g.age);
        // Blocks shuffling slowly, redder as it gets worse.
        for i in 0..5 {
            for j in 0..5 {
                let n = hash01((i * 5 + j) as f32 + k as f32 * 0.0 + (t * 4.0 + i as f32 * 0.37).floor() * 1.7);
                let (x, y) = ((i as f32 - 2.0) * 0.4, (j as f32 - 2.0) * 0.4);
                let col = if n < 0.2 { WHITE } else { RED.lerp(neon(1), if n > 0.8 { 0.8 } else { 0.0 }) };
                p::draw_panel(at + to * 0.3 + right * (x * size) + up * (y * size), right * (0.19 * size), up * (0.19 * size), col.scale(0.55 + 0.45 * g.age), Mat::Glow);
            }
        }
    }
}

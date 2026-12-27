//! What makes the rooms look lived in: panelling, pilasters, pictures, lamps,
//! chandeliers, plants and the name of the place on the wall. None of it is solid;
//! it all hugs the walls or hangs from the ceiling.
use super::letters::{draw_letters, wide};
use super::*;

pub(super) fn dress_room(it: &Interior, name: &str, t: f32) {
    let c = Vec3::from_xz(it.centre, 0.0);
    let (hx, hz, h) = (it.half.x, it.half.y, it.height);
    let col = neon(it.theme.neon());
    let th = it.theme;
    let grand = matches!(th, Theme::Casino | Theme::Bank | Theme::Museum | Theme::Jewelry | Theme::Chapel);
    let spooky = th == Theme::Haunted;
    let (panel, trim) = match th {
        Theme::Casino => (Color::rgb(0.30, 0.09, 0.10), Color::rgb(0.75, 0.55, 0.22)),
        Theme::Coffee | Theme::Bowling | Theme::Haunted => (Color::rgb(0.26, 0.15, 0.09), Color::rgb(0.34, 0.20, 0.11)),
        Theme::Donut | Theme::Balloon | Theme::PetShop => (Color::rgb(0.55, 0.42, 0.50), Color::rgb(0.85, 0.80, 0.82)),
        _ if grand => (Color::rgb(0.34, 0.30, 0.34), Color::rgb(0.72, 0.56, 0.28)),
        _ => (Color::rgb(0.13, 0.11, 0.17), Color::rgb(0.38, 0.38, 0.45)),
    };
    let wood = if grand { Tex::Marble } else { Tex::Wood };
    for s in [-1.0f32, 1.0] {
        let z = s * hz;
        // Panelling to waist height with a rail on top, and a cornice.
        p::draw_aabb(c + Vec3::new(0.0, 0.65, z - s * 0.06), Vec3::new(hx * 2.0, 1.3, 0.12), panel, Mat::Of(wood));
        p::draw_aabb(c + Vec3::new(0.0, 1.34, z - s * 0.09), Vec3::new(hx * 2.0, 0.1, 0.2), trim, Mat::Of(Tex::Wood));
        p::draw_aabb(c + Vec3::new(0.0, h - 0.2, z - s * 0.2), Vec3::new(hx * 2.0, 0.4, 0.4), trim, Mat::Of(Tex::Wood));
        let bays = (hx * 2.0 / 7.0) as i32;
        let bay = hx * 2.0 / bays as f32;
        for k in 0..bays {
            let x = -hx + (k as f32 + 0.5) * bay;
            if k > 0 {
                p::draw_aabb(c + Vec3::new(x - bay * 0.5, h * 0.5, z - s * 0.15), Vec3::new(0.7, h, 0.3), panel.lerp(trim, 0.25), Mat::Of(wood));
                p::draw_aabb(c + Vec3::new(x - bay * 0.5, h - 0.8, z - s * 0.2), Vec3::new(1.0, 0.5, 0.42), trim, Mat::Of(Tex::Wood));
                // A wall lamp throwing light up and down.
                let l = c + Vec3::new(x - bay * 0.5, 4.2, z - s * 0.45);
                let warm = if spooky { Color::rgb(0.35, 0.8, 0.4) } else { Color::rgb(1.0, 0.74, 0.42) };
                p::draw_blob(l, Vec3::new(0.16, 0.34, 0.16), &Mat3::IDENTITY, warm.scale(0.85), Mat::Glow);
                p::draw_aabb(l - Y * 0.38, Vec3::new(0.3, 0.1, 0.3), trim, Mat::Of(Tex::Metal));
            }
            // The bay's middle holds the name, once each side; the others hold pictures.
            if k != bays / 2 {
                hang_picture(th, c + Vec3::new(x, 5.4, z - s * 0.08), -s, k as f32 + s * 3.0, trim);
            }
        }
        let tall = (bay * 2.4 / wide(name)).min(1.3);
        draw_letters(name, c + Vec3::new((bays / 2) as f32 * bay - hx + bay * 0.5, 8.4, z - s * 0.4), Vec3::new(0.0, 0.0, s), tall, col.lerp(WHITE, 0.2));
    }
    // Beams across the ceiling.
    let n = (hx * 2.0 / 8.0) as i32;
    for k in 1..n {
        let x = -hx + k as f32 * hx * 2.0 / n as f32;
        p::draw_aabb(c + Vec3::new(x, h - 0.25, 0.0), Vec3::new(0.5, 0.5, hz * 2.0), panel.scale(0.8), Mat::Of(Tex::Wood));
    }
    if grand {
        for x in [-hx * 0.45, hx * 0.1, hx * 0.62] {
            chandelier(c + Vec3::new(x, h - 0.4, 0.0), t);
        }
    }
    if !spooky {
        for (x, z) in [(-hx + 1.1, -hz + 1.1), (-hx + 1.1, hz - 1.1), (hx - 1.1, -hz + 1.1), (hx - 1.1, hz - 1.1)] {
            plant(c + Vec3::new(x, 0.0, z));
        }
    }
    if th == Theme::Club {
        // A mirror ball and coloured beams.
        let ball = c + Y * (h - 1.8);
        p::draw_blob(ball, Vec3::new(1.0, 1.0, 1.0), &Mat3::from_yaw(t * 0.5), Color::rgb(0.75, 0.75, 0.82), Mat::Of(Tex::Metal));
        for k in 0..6 {
            let a = t * 0.35 + k as f32 * TAU / 6.0;
            let to = Vec3::from_xz(it.centre + Vec2::from_yaw(a) * 10.5, 0.06);
            let side = Vec3::new(-a.sin(), 0.0, a.cos()) * 1.2;
            let cl = neon(k);
            p::draw_fan(ball, &[to - side, to + side], Color::rgba(cl.r, cl.g, cl.b, 0.20), Color::rgba(cl.r, cl.g, cl.b, 0.03));
        }
    }
}

/// `out` is +1 when the room lies towards +z.
fn hang_picture(th: Theme, at: Vec3, out: f32, seed: f32, frame: Color) {
    let r = |k: f32| hash01(seed * 5.3 + k);
    let (w, h) = (2.2 + r(1.0) * 1.2, 1.8 + r(2.0) * 0.7);
    let front = |o: f32| at + Vec3::new(0.0, 0.0, out * o);
    let shop = matches!(th, Theme::Club | Theme::Arcade | Theme::Bowling | Theme::SkatePark | Theme::Donut | Theme::Balloon | Theme::PetShop | Theme::Coffee);
    p::draw_aabb(front(0.06), Vec3::new(w + 0.35, h + 0.35, 0.12), if shop { Color::rgb(0.08, 0.08, 0.1) } else { frame }, Mat::Of(if shop { Tex::Metal } else { Tex::Wood }));
    let (a, b) = (neon((r(3.0) * 6.0) as usize), neon((r(4.0) * 6.0) as usize + 1));
    let mat = if shop { Mat::Glow } else { Mat::Lit };
    let dim = if shop { 0.32 } else { 0.55 };
    let flat = |x: f32, y: f32, ww: f32, hh: f32, o: f32, c: Color| p::draw_panel(front(o) + Vec3::new(x, y, 0.0), Vec3::new(ww * 0.5, 0.0, 0.0), Y * (hh * 0.5), c, mat);
    flat(0.0, 0.0, w, h, 0.13, a.scale(dim * 0.6));
    match (r(5.0) * 3.0) as u32 {
        // A landscape: ground, sun, hills.
        0 => {
            flat(0.0, -h * 0.3, w, h * 0.4, 0.14, b.scale(dim * 0.5));
            p::draw_blob(front(0.14) + Vec3::new(w * 0.2, h * 0.15, 0.0), Vec3::new(0.3, 0.3, 0.02), &Mat3::IDENTITY, YELLOW.scale(dim + 0.2), mat);
            p::draw_blob(front(0.145) + Vec3::new(-w * 0.18, -h * 0.12, 0.0), Vec3::new(w * 0.26, h * 0.2, 0.02), &Mat3::IDENTITY, b.scale(dim * 0.7), mat);
        }
        // A portrait of somebody with a red nose.
        1 => {
            let head = front(0.14);
            p::draw_blob(head - Y * (h * 0.38), Vec3::new(w * 0.26, h * 0.16, 0.02), &Mat3::IDENTITY, b.scale(dim), mat);
            for s in [-1.0f32, 1.0] {
                p::draw_blob(head + Vec3::new(s * 0.42, 0.18, 0.0), Vec3::new(0.24, 0.24, 0.02), &Mat3::IDENTITY, Color::rgb(0.95, 0.35, 0.08).scale(dim + 0.2), mat);
            }
            p::draw_blob(head + Vec3::new(0.0, 0.0, out * 0.01), Vec3::new(0.42, 0.55, 0.02), &Mat3::IDENTITY, WHITE.scale(dim + 0.2), mat);
            p::draw_blob(head + Vec3::new(0.0, -0.05, out * 0.03), Vec3::new(0.12, 0.12, 0.02), &Mat3::IDENTITY, RED.scale(dim + 0.3), mat);
            for s in [-1.0f32, 1.0] {
                p::draw_blob(head + Vec3::new(s * 0.16, 0.16, out * 0.03), Vec3::new(0.05, 0.08, 0.02), &Mat3::IDENTITY, Color::rgb(0.02, 0.02, 0.05), mat);
            }
        }
        // Stripes.
        _ => (0..4).for_each(|k| flat((k as f32 - 1.5) * w * 0.22, 0.0, w * 0.1, h * (0.4 + 0.5 * r(k as f32 + 7.0)), 0.14, b.lerp(a, k as f32 / 4.0).scale(dim + 0.15))),
    }
}

fn chandelier(top: Vec3, t: f32) {
    let gold = Color::rgb(0.85, 0.62, 0.25);
    let c = top - Y * 1.9;
    p::draw_aabb(top - Y * 0.9, Vec3::new(0.08, 1.9, 0.08), gold, Mat::Of(Tex::Metal));
    for (ring, r, y) in [(10, 1.5, 0.0), (6, 0.8, 0.5)] {
        for k in 0..ring {
            let a = k as f32 * TAU / ring as f32;
            let at = c + Vec3::new(a.cos() * r, y, a.sin() * r);
            let next = a + TAU / ring as f32;
            bar(at, c + Vec3::new(next.cos() * r, y, next.sin() * r), 0.07, gold, Mat::Of(Tex::Metal));
            p::draw_blob(at + Y * 0.22, Vec3::new(0.08, 0.17, 0.08), &Mat3::IDENTITY, Color::rgb(1.0, 0.82, 0.52).scale(0.9 + 0.1 * pulse(t, 1.7, a)), Mat::Glow);
            // Crystal drops.
            p::draw_blob(at - Y * 0.25, Vec3::new(0.06, 0.2, 0.06), &Mat3::IDENTITY, Color::rgb(0.8, 0.88, 0.98), Mat::Of(Tex::Glass));
        }
    }
    p::draw_blob(c - Y * 0.5, Vec3::new(0.28, 0.45, 0.28), &Mat3::IDENTITY, Color::rgb(0.85, 0.75, 0.6), Mat::Glow);
    p::add_light(c - Y * 0.6, 14.0, Color::rgb(0.95, 0.72, 0.45));
}

fn plant(at: Vec3) {
    p::draw_blob(at + Y * 0.35, Vec3::new(0.38, 0.42, 0.38), &Mat3::IDENTITY, Color::rgb(0.55, 0.28, 0.18), Mat::Lit);
    for k in 0..9 {
        let a = k as f32 * 2.4;
        let m = Mat3::from_yaw(a).mul(&Mat3::rot_z(0.75 + 0.35 * (k % 3) as f32 * 0.8));
        let g = 0.34 + 0.12 * (k % 3) as f32;
        p::draw_blob(at + Y * 0.75 + m.mul_vec(Vec3::new(0.6, 0.0, 0.0)), Vec3::new(0.62, 0.035, 0.13), &m, Color::rgb(0.10, g, 0.16), Mat::Lit);
    }
}

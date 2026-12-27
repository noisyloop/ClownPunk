//! Pictures for street life and the police cars and chief: cash machines, the
//! truck, the pie stand, rings, races, gadgets, and their bits of the HUD.
use super::*;
use crate::heist::{Difficulty, Gadget, REEL, STYLES};
use crate::pursuit::{Chief, BOMB_R, LIGHT_R};
use crate::street::{self as st, Stand, Truck};

const GOLD: Color = Color::rgb(1.0, 0.78, 0.15);

/// A glowing ring you can go through. `yaw` is the way through it.
fn draw_hoop(c: Vec3, yaw: f32, r: f32, thick: f32, col: Color) {
    let m = Mat3::from_yaw(yaw);
    for k in 0..16 {
        let a = k as f32 * TAU / 16.0;
        let at = c + m.mul_vec(Vec3::new(0.0, a.sin() * r, a.cos() * r));
        p::draw_box(at, Vec3::new(thick, r * 0.42, thick), &m.mul(&Mat3::rot_x(-a)), col, Mat::Glow);
    }
}

/// A flat glowing circle on the ground.
fn draw_spot(at: Vec2, r: f32, col: Color) {
    for k in 0..20 {
        let a = k as f32 * TAU / 20.0;
        p::draw_box(Vec3::from_xz(at + Vec2::from_yaw(a) * r, 0.07), Vec3::new(0.18, 0.06, r * 0.3), &Mat3::from_yaw(a), col, Mat::Glow);
    }
}

pub(super) fn draw_street(g: &Game, cam: Vec3, t: f32) {
    let near = |x: f32, d: f32| (x - cam.x).abs() < d;
    let s = &g.street;
    for a in s.atms.iter().filter(|a| near(a.pos.x, 260.0)) {
        let m = Mat3::from_yaw(a.yaw);
        let put = |l: Vec3, sz: Vec3, col: Color, mat: Mat| p::draw_box(Vec3::from_xz(a.pos, 0.0) + m.mul_vec(l), sz, &m, col, mat);
        let ok = a.hp > 0.0;
        put(Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 2.0, 1.5), if ok { Color::rgb(0.15, 0.45, 0.4) } else { Color::rgb(0.1, 0.1, 0.1) }, Mat::Lit);
        put(Vec3::new(0.0, 2.25, 0.0), Vec3::new(1.1, 0.5, 1.6), if ok { neon(4) } else { Color::rgb(0.2, 0.2, 0.2) }, Mat::Glow);
        let screen = if ok { neon(1).scale(0.6 + 0.4 * pulse(t, 3.0, a.pos.x)) } else { Color::rgb(0.03, 0.03, 0.03) };
        put(Vec3::new(0.52, 1.45, 0.0), Vec3::new(0.06, 0.5, 0.9), screen, Mat::Glow);
        put(Vec3::new(0.55, 0.9, 0.0), Vec3::new(0.2, 0.08, 0.9), Color::rgb(0.7, 0.7, 0.75), Mat::Lit);
        if ok {
            p::draw_aabb(Vec3::from_xz(a.pos, 6.5), Vec3::new(0.2, 8.0, 0.2), neon(4).scale(0.4 + 0.3 * pulse(t, 3.0, a.pos.x)), Mat::Glow);
        }
    }
    for sp in &s.spills {
        draw_sack(sp.pos, 0.45, &Mat3::from_yaw(t * 6.0));
    }
    if let Some(tr) = s.truck.as_ref().filter(|tr| near(tr.x, 320.0)) {
        draw_truck(tr, t);
    }
    for (i, sd) in s.stands.iter().enumerate().filter(|(_, sd)| near(sd.pos.x, 260.0)) {
        draw_stand(sd, sd.open || s.game.as_ref().is_some_and(|pg| pg.stand == i), t);
        if let Some(pg) = s.game.as_ref().filter(|pg| pg.stand == i) {
            let m = Mat3::from_yaw(sd.front.y.atan2(sd.front.x));
            for f in &pg.faces {
                let c = st::face_pos(sd, f);
                let r = st::FACE_R;
                let look = if f.hit.is_some() { Color::rgb(1.0, 0.97, 0.88) } else { Color::rgb(1.0, 0.8, 0.65) };
                let put = |l: Vec3, sz: Vec3, col: Color| p::draw_blob(c + m.mul_vec(l), sz, &m, col, Mat::Lit);
                put(Vec3::ZERO, Vec3::new(0.15, r, r), look);
                if f.hit.is_none() {
                    put(Vec3::new(0.15, 0.0, 0.0), Vec3::new(0.2, 0.22, 0.22), RED);
                    for e in [-0.32f32, 0.32] {
                        put(Vec3::new(0.12, 0.3, e), Vec3::new(0.08, 0.14, 0.12), Color::rgb(0.05, 0.05, 0.1));
                    }
                    put(Vec3::new(0.12, -0.4, 0.0), Vec3::new(0.08, 0.12, 0.42), RED);
                }
            }
        }
    }
    for pie in &s.pies {
        draw_pie(pie.pos, 0.28);
    }
    for r in s.rings.iter().filter(|r| !r.taken && near(r.pos.x, 300.0)) {
        draw_hoop(r.pos, 0.0, st::RING_R, 0.3, GOLD.lerp(WHITE, 0.4 * pulse(t, 5.0, 0.0)));
    }
    for r in s.races.iter().filter(|r| !r.won && near(r.gates[0].x, 260.0)) {
        for (k, gate) in r.gates.iter().enumerate().skip(r.next) {
            if r.next == 0 && k > 0 {
                break; // only the start gate shows until you're racing
            }
            let next = k == r.next;
            let col = if next { neon(0).lerp(YELLOW, pulse(t, 6.0, 0.0)) } else { neon(2).scale(0.55) };
            draw_hoop(*gate, world::road_yaw(gate.x), st::GATE_R, if next { 0.28 } else { 0.14 }, col);
        }
    }
    for b in &s.bananas {
        let c = Vec3::from_xz(*b, 0.12);
        for k in 0..3 {
            let a = k as f32 * TAU / 3.0 + b.x;
            p::draw_blob(c + Vec3::from_xz(Vec2::from_yaw(a) * 0.22, 0.0), Vec3::new(0.3, 0.07, 0.12), &Mat3::from_yaw(a), YELLOW, Mat::Lit);
        }
        p::draw_ball(c + Vec3::new(0.0, 0.14, 0.0), 0.12, YELLOW);
    }
    for c in &s.smoke {
        // Lots of small puffs, so you can still see out from the middle.
        let k = (c.ttl / 1.5).min(1.0) * ((config::SMOKE_SECS - c.ttl) / 0.6).clamp(0.2, 1.0);
        for i in 0..34 {
            let a = i as f32 * 2.4 + t * 0.15;
            let r = config::SMOKE_RADIUS * (0.55 + 0.45 * hash01(i as f32 * 1.7)) * k;
            let y = 0.5 + 3.4 * hash01(i as f32 * 3.3) * k;
            let size = (0.9 + 0.9 * hash01(i as f32 * 5.1)) * k;
            p::draw_blob(Vec3::from_xz(c.pos + Vec2::from_yaw(a) * r, y), Vec3::new(size, size * 0.8, size), &Mat3::IDENTITY, Color::rgb(0.62, 0.6, 0.72).scale(0.7 + 0.3 * hash01(i as f32)), Mat::Lit);
        }
    }
    for d in &s.decoys {
        // A cardboard you, bouncing on a spring.
        let mut a = Ally::new(d.pos, true);
        a.yaw = t * 2.5;
        a.y = 0.35 + 0.25 * (t * 7.0).sin().abs();
        let (suit, _) = g.outfit().unwrap_or((BLUE, RED));
        a.suit = suit;
        a.hair = RED;
        draw_ally(&a, t);
        p::draw_aabb(Vec3::from_xz(d.pos, a.y * 0.5), Vec3::new(0.25, a.y, 0.25), Color::rgb(0.7, 0.7, 0.75), Mat::Lit);
    }
    for c in &g.pursuit.cruisers {
        draw_police_car(&c.car, t);
    }
    if let Some(c) = &g.pursuit.chief {
        draw_chief(c, t);
    }
}

fn draw_pie(c: Vec3, r: f32) {
    p::draw_blob(c - Vec3::new(0.0, r * 0.3, 0.0), Vec3::new(r, r * 0.35, r), &Mat3::IDENTITY, Color::rgb(0.8, 0.55, 0.25), Mat::Lit);
    p::draw_blob(c, Vec3::new(r * 0.85, r * 0.5, r * 0.85), &Mat3::IDENTITY, Color::rgb(1.0, 0.97, 0.9), Mat::Lit);
    p::draw_ball(c + Vec3::new(0.0, r * 0.5, 0.0), r * 0.4, RED);
}

fn draw_stand(s: &Stand, lit: bool, t: f32) {
    let m = Mat3::from_yaw(s.front.y.atan2(s.front.x));
    let base = Vec3::from_xz(s.pos, 0.0);
    let put = |l: Vec3, sz: Vec3, col: Color, mat: Mat| p::draw_box(base + m.mul_vec(l), sz, &m, col, mat);
    let k = if lit { 1.0 } else { 0.35 };
    for i in 0..6 {
        let col = if i % 2 == 0 { RED } else { WHITE };
        let z = -2.0 + i as f32 * 0.8;
        put(Vec3::new(0.0, 0.55, z), Vec3::new(1.6, 1.1, 0.8), col.scale(k), Mat::Lit);
        put(Vec3::new(0.2, 3.0, z), Vec3::new(2.2, 0.2, 0.8), col.scale(k), Mat::Lit);
    }
    for z in [-2.2f32, 2.2] {
        put(Vec3::new(0.6, 1.9, z), Vec3::new(0.12, 2.2, 0.12), Color::rgb(0.7, 0.7, 0.75), Mat::Lit);
    }
    if s.open {
        for z in [-1.4f32, 0.0, 1.4] {
            draw_pie(base + m.mul_vec(Vec3::new(0.2, 1.3, z)), 0.35);
        }
        p::draw_aabb(base + Vec3::new(0.0, 9.0, 0.0), Vec3::new(0.25, 11.0, 0.25), neon(0).scale(0.5 + 0.4 * pulse(t, 3.0, s.pos.x)), Mat::Glow);
    }
}

fn draw_truck(tr: &Truck, t: f32) {
    let m = Mat3::from_yaw(tr.yaw);
    let shake = if tr.hit_cd > 0.6 { (t * 60.0).sin() * 0.08 } else { 0.0 };
    let base = Vec3::from_xz(tr.pos(), shake);
    let put = |l: Vec3, sz: Vec3, col: Color, mat: Mat| p::draw_box(base + m.mul_vec(l), sz, &m, col, mat);
    p::draw_shadow(base, tr.yaw, 4.2, 2.2);
    let steel = Color::rgb(0.42, 0.46, 0.5);
    put(Vec3::new(0.0, 0.55, 0.0), Vec3::new(6.0, 0.5, 2.4), Color::rgb(0.1, 0.1, 0.12), Mat::Lit);
    put(Vec3::new(-0.9, 1.8, 0.0), Vec3::new(4.2, 2.1, 2.5), steel, Mat::Of(Tex::Paint));
    put(Vec3::new(2.1, 1.45, 0.0), Vec3::new(1.8, 1.4, 2.4), steel.scale(0.8), Mat::Of(Tex::Paint));
    put(Vec3::new(3.0, 1.7, 0.0), Vec3::new(0.1, 0.5, 2.0), Color::rgb(0.1, 0.2, 0.32), Mat::Lit);
    put(Vec3::new(-0.9, 1.2, 0.0), Vec3::new(4.24, 0.25, 2.54), GOLD, Mat::Glow);
    for z in [-1.28f32, 1.28] {
        p::draw_blob(base + m.mul_vec(Vec3::new(-0.9, 2.1, z)), Vec3::new(0.6, 0.6, 0.06), &m, GOLD, Mat::Glow);
        put(Vec3::new(-0.9, 2.1, z * 1.04), Vec3::new(0.12, 0.9, 0.06), Color::rgb(0.1, 0.3, 0.1), Mat::Lit);
        for dy in [-0.22f32, 0.0, 0.22] {
            put(Vec3::new(-0.9, 2.1 + dy, z * 1.05), Vec3::new(0.5, 0.1, 0.06), Color::rgb(0.1, 0.3, 0.1), Mat::Lit);
        }
    }
    // The back doors hang open once it's been hit.
    let open = tr.hp < config::TRUCK_HP;
    put(Vec3::new(-3.05, 1.8, 0.0), Vec3::new(0.06, 1.9, 2.1), if open { Color::rgb(0.03, 0.03, 0.03) } else { steel.scale(0.7) }, Mat::Lit);
    if open {
        for z in [-1.25f32, 1.25] {
            put(Vec3::new(-3.5, 1.8, z), Vec3::new(1.0, 1.9, 0.08), steel.scale(0.7), Mat::Lit);
        }
        draw_sack(base + m.mul_vec(Vec3::new(-2.8, 1.2, 0.2)), 0.45, &m);
    }
    for (x, z) in [(1.9, 1.2), (1.9, -1.2), (-2.0, 1.2), (-2.0, -1.2)] {
        let w = m.mul(&Mat3::rot_z(-tr.rolled / 0.5));
        p::draw_blob(base + m.mul_vec(Vec3::new(x, 0.5, z)), Vec3::new(0.52, 0.52, 0.2), &w, Color::rgb(0.05, 0.05, 0.07), Mat::Lit);
        p::draw_box(base + m.mul_vec(Vec3::new(x, 0.5, z * 1.14)), Vec3::new(0.5, 0.12, 0.05), &w, Color::rgb(0.6, 0.6, 0.6), Mat::Lit);
    }
    p::draw_aabb(base + Vec3::new(0.0, 9.0, 0.0), Vec3::new(0.3, 11.0, 0.3), GOLD.scale(0.5 + 0.4 * pulse(t, 5.0, 0.0)), Mat::Glow);
}

fn draw_chief(c: &Chief, t: f32) {
    let m = Mat3::from_yaw(c.yaw).mul(&Mat3::rot_z(-(c.vel.xz().len() * 0.012).min(0.3)));
    let put = |l: Vec3, sz: Vec3, col: Color, mat: Mat| p::draw_box(c.pos + m.mul_vec(l), sz, &m, col, mat);
    let blob = |l: Vec3, r: Vec3, col: Color, mat: Mat| p::draw_blob(c.pos + m.mul_vec(l), r, &m, col, mat);
    let paint = if c.flash > 0.0 { WHITE } else { Color::rgb(0.14, 0.22, 0.6) };
    blob(Vec3::ZERO, Vec3::new(2.3, 1.25, 1.2), paint, Mat::Lit);
    blob(Vec3::new(1.1, 0.25, 0.0), Vec3::new(1.2, 0.9, 1.0), Color::rgb(0.5, 0.85, 1.0), Mat::Glow);
    // The man himself: big hat, bigger moustache.
    blob(Vec3::new(1.5, 0.45, 0.0), Vec3::new(0.95, 0.5, 0.45), Color::rgb(0.95, 0.72, 0.58), Mat::Lit);
    put(Vec3::new(2.42, 0.36, 0.0), Vec3::new(0.1, 0.13, 0.8), Color::rgb(0.25, 0.13, 0.06), Mat::Lit);
    blob(Vec3::new(1.4, 1.05, 0.0), Vec3::new(0.75, 0.25, 0.65), Color::rgb(0.05, 0.07, 0.22), Mat::Lit);
    put(Vec3::new(2.05, 1.08, 0.0), Vec3::new(0.12, 0.25, 0.25), YELLOW, Mat::Glow);
    put(Vec3::new(-3.0, 0.3, 0.0), Vec3::new(3.6, 0.35, 0.3), paint, Mat::Lit);
    put(Vec3::new(-4.7, 0.9, 0.0), Vec3::new(0.7, 1.4, 0.12), WHITE, Mat::Lit);
    for z in [-0.9f32, 0.9] {
        put(Vec3::new(0.0, -1.6, z), Vec3::new(3.4, 0.12, 0.12), Color::rgb(0.6, 0.6, 0.65), Mat::Lit);
        put(Vec3::new(0.0, -1.25, z * 0.8), Vec3::new(0.12, 0.7, 0.12), Color::rgb(0.6, 0.6, 0.65), Mat::Lit);
    }
    let (red, blue) = police_lights(t);
    put(Vec3::new(-0.6, -1.1, 0.4), Vec3::new(0.4, 0.3, 0.4), red, Mat::Glow);
    put(Vec3::new(-0.6, -1.1, -0.4), Vec3::new(0.4, 0.3, 0.4), blue, Mat::Glow);
    put(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.2, 0.7, 0.2), Color::rgb(0.3, 0.3, 0.35), Mat::Lit);
    for k in 0..2 {
        let r = m.mul(&Mat3::rot_y(t * 27.0 + k as f32 * FRAC_PI_2));
        p::draw_box(c.pos + m.mul_vec(Vec3::new(0.0, 1.85, 0.0)), Vec3::new(8.4, 0.06, 0.32), &r, Color::rgb(0.65, 0.65, 0.72), Mat::Lit);
    }
    if c.falling {
        for k in 0..5 {
            let y = k as f32 * 0.9;
            p::draw_ball(c.pos + Vec3::new((t * 5.0 + y).sin() * 0.4, 1.5 + y, 0.0), 0.9 - 0.1 * k as f32, if k % 2 == 0 { Color::rgb(1.0, 0.5, 0.1) } else { Color::rgb(0.25, 0.25, 0.28) });
        }
        return;
    }
    // Searchlight: a spot on the road and the edges of the beam.
    let col = if c.sees { RED } else { Color::rgb(1.0, 1.0, 0.7) };
    draw_spot(c.light, LIGHT_R, col);
    let lamp = c.pos + m.mul_vec(Vec3::new(1.2, -1.2, 0.0));
    for k in 0..5 {
        let a = k as f32 * TAU / 5.0 + t * 0.6;
        beam(lamp, Vec3::from_xz(c.light + Vec2::from_yaw(a) * LIGHT_R, 0.1), 0.05, col.scale(0.55));
    }
    if let Some((at, left)) = c.bomb {
        // Get out of the circle!
        draw_spot(at, BOMB_R, RED.lerp(YELLOW, pulse(t, 18.0, 0.0)));
        draw_spot(at, BOMB_R * (left / 1.3).clamp(0.05, 1.0), RED);
        let y = 0.8 + left * 10.0;
        p::draw_blob(Vec3::from_xz(at, y), Vec3::new(0.8, 0.35, 0.8), &Mat3::rot_x(t * 6.0), neon(0), Mat::Lit);
        p::draw_blob(Vec3::from_xz(at, y), Vec3::new(0.28, 0.4, 0.28), &Mat3::rot_x(t * 6.0), Color::rgb(0.2, 0.08, 0.05), Mat::Lit);
    }
}

/// The museum's golden clown on its plinth (or an empty plinth).
pub(super) fn draw_statue(at: Vec3, gone: bool, t: f32) {
    p::draw_aabb(at + Vec3::new(0.0, 0.4, 0.0), Vec3::new(1.3, 0.8, 1.3), Color::rgb(0.8, 0.78, 0.75), Mat::Lit);
    draw_spot(at.xz(), 2.2, GOLD.scale(0.5 + 0.5 * pulse(t, 4.0, 0.0)));
    if gone {
        return;
    }
    let m = Mat3::from_yaw(t * 0.6);
    let part = |l: Vec3, r: Vec3, col: Color| p::draw_blob(at + Vec3::new(0.0, 0.8, 0.0) + m.mul_vec(l), r, &m, col, Mat::Lit);
    for z in [-0.18f32, 0.18] {
        part(Vec3::new(0.12, 0.1, z), Vec3::new(0.34, 0.12, 0.16), GOLD);
        part(Vec3::new(0.0, 0.4, z), Vec3::new(0.16, 0.36, 0.16), GOLD);
        part(Vec3::new(0.0, 1.25, z * 3.0), Vec3::new(0.13, 0.36, 0.13), GOLD);
        part(Vec3::new(0.0, 1.78, z * 1.7), Vec3::new(0.22, 0.22, 0.2), GOLD.scale(0.85));
    }
    part(Vec3::new(0.0, 0.98, 0.0), Vec3::new(0.34, 0.46, 0.4), GOLD);
    part(Vec3::new(0.0, 1.66, 0.0), Vec3::new(0.28, 0.3, 0.28), GOLD);
    part(Vec3::new(0.3, 1.64, 0.0), Vec3::new(0.1, 0.1, 0.1), RED);
}

pub(super) fn draw_jewels(smashed: &[bool], t: f32) {
    for (i, (x, z)) in interior::JEWEL_CASES.iter().enumerate() {
        let c = Vec3::from_xz(interior::CENTRE + Vec2::new(*x, *z), 1.75);
        if smashed[i] {
            for k in 0..6 {
                let a = k as f32 * 1.1 + i as f32;
                p::draw_box(Vec3::from_xz(c.xz() + Vec2::from_yaw(a) * (1.0 + 0.3 * (k % 3) as f32), 0.05), Vec3::new(0.3, 0.03, 0.2), &Mat3::from_yaw(a * 2.0), Color::rgb(0.6, 0.9, 1.0), Mat::Glow);
            }
        } else {
            let m = Mat3::from_yaw(t * 1.5 + i as f32).mul(&Mat3::rot_z(PI / 4.0)).mul(&Mat3::rot_x(PI / 4.0));
            p::draw_box(c, Vec3::new(0.42, 0.42, 0.42), &m, neon(i).lerp(WHITE, 0.25 + 0.35 * pulse(t, 5.0, i as f32)), Mat::Glow);
        }
    }
}

// --------------------------------------------------------------- 2D ---

fn tag(at: Vec3, cam: Vec3, reach: f32, text: &str, col: Color) {
    let dist = (at - cam).len();
    if dist > reach {
        return;
    }
    let Some(sp) = p::world_to_screen(at) else { return };
    let size = (30.0 * ui_scale() * (24.0 / dist.max(6.0)).clamp(0.55, 1.2)).max(14.0);
    let w = p::text_width(text, size);
    p::draw_rect(sp.x - w * 0.5 - 8.0, sp.y - size * 0.85, w + 16.0, size * 1.1, Color::rgba(0.0, 0.0, 0.0, 0.55));
    p::draw_text(text, sp.x - w * 0.5, sp.y, size, col);
}

pub(super) fn draw_street_labels(g: &Game) {
    if g.interior.is_some() {
        return;
    }
    let cam = g.camera().pos;
    for a in g.street.atms.iter().filter(|a| a.hp > 0.0) {
        tag(Vec3::from_xz(a.pos, 3.1), cam, 60.0, "SMASH ME!", neon(4));
    }
    for s in g.street.stands.iter().filter(|s| s.open) {
        tag(Vec3::from_xz(s.pos, 4.0), cam, 80.0, "PIE STAND", neon(0));
    }
    if let Some(t) = &g.street.truck {
        tag(Vec3::from_xz(t.pos(), 4.2), cam, 120.0, if g.drive.is_some() { "RAM IT!" } else { "$$$" }, GOLD);
    }
    if g.wheel.ride.is_none() {
        tag(Vec3::from_xz(crate::sights::WHEEL_SPOT, 3.4), cam, 80.0, "RIDE ME! (E)", YELLOW);
    }
    for r in g.street.races.iter().filter(|r| !r.won && r.next == 0) {
        tag(r.gates[0] + Vec3::new(0.0, 3.6, 0.0), cam, 90.0, if g.drone.active { "RACE START" } else { "DRONE RACE (Q)" }, YELLOW);
    }
}

pub(super) fn draw_street_hud(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    let cx = sz.x * 0.5;
    // Gadgets along the bottom.
    if !g.flying && !g.drone.active {
        let (w, h) = (118.0 * s, 46.0 * s);
        for (i, gd) in Gadget::ALL.iter().enumerate() {
            let n = g.save.gadgets[i];
            let x = cx + (i as f32 - 2.0) * (w + 8.0 * s);
            let y = sz.y - h - 14.0 * s;
            p::draw_rect(x, y, w, h, Color::rgba(0.04, 0.0, 0.1, 0.7));
            let col = if n > 0 { WHITE } else { Color::rgb(0.45, 0.4, 0.55) };
            let name = ["BANANA", "SMOKE", "DECOY", "PIE"][*gd as usize];
            p::draw_text(&format!("{} {name}", i + 1), x + 8.0 * s, y + 20.0 * s, 20.0 * s, col);
            p::draw_text(&format!("x{n}"), x + 8.0 * s, y + 40.0 * s, 22.0 * s, if n > 0 { YELLOW } else { col });
        }
    }
    // Police cars are behind you: say how far.
    if let Some(ci) = g.drive {
        let car = &g.cars[ci];
        let back = g.pursuit.cruisers.iter().filter(|c| (c.car.pos - car.pos).dot(car.forward()) < 0.0 && c.stun <= 0.0).map(|c| c.car.pos.dist(car.pos)).fold(f32::MAX, f32::min);
        if back < 90.0 {
            let (red, blue) = police_lights(g.anim_time);
            let col = if back < 15.0 { red.lerp(WHITE, 0.25) } else { blue.lerp(WHITE, 0.45) };
            shadow_text_c(&format!("POLICE {back:.0} m BEHIND"), cx, sz.y - 84.0 * s, 30.0 * s, col);
        }
    }
    if let Some(c) = g.pursuit.chief.as_ref().filter(|c| !c.falling) {
        let w = 460.0 * s;
        let y = 98.0 * s;
        p::draw_rect(cx - w * 0.5 - 3.0, y - 3.0, w + 6.0, 16.0 * s + 6.0, Color::rgba(0.0, 0.0, 0.0, 0.75));
        p::draw_rect(cx - w * 0.5, y, w * (c.hp / c.max_hp).clamp(0.0, 1.0), 16.0 * s, RED);
        shadow_text_c("THE CHIEF", cx, y - 8.0 * s, 26.0 * s, WHITE);
        if c.bomb.is_some() {
            shadow_text_c("DONUT BOMB! MOVE!", cx, sz.y * 0.42, 40.0 * s, RED.lerp(YELLOW, pulse(g.anim_time, 14.0, 0.0)));
        }
    }
    if let Some(r) = g.street.races.iter().find(|r| r.running()) {
        shadow_text_c(&format!("GATE {}/{}    {:.1}", r.next + 1, r.gates.len(), r.left), cx, sz.y * 0.2, 46.0 * s, if r.left < 5.0 { RED } else { YELLOW });
        // Point at the next gate when it's off screen.
        let to = r.gates[r.next] - g.drone.pos;
        let d = crate::math::angle_diff(to.z.atan2(to.x), g.drone.yaw);
        if d.abs() > 0.7 {
            shadow_text_c(if d > 0.0 { "GATE >>" } else { "<< GATE" }, cx + d.signum() * sz.x * 0.3, sz.y * 0.5, 36.0 * s, neon(0));
        }
    }
    if let Some(pg) = &g.street.game {
        shadow_text_c(&format!("PIES!  {:.0} s    {} HITS    ${}", pg.left.max(0.0).ceil(), pg.hits, pg.hits * config::PIE_CASH), cx, sz.y * 0.2, 42.0 * s, YELLOW);
    }
    if let Some(sp) = &g.street.spin {
        let (w, h) = (150.0 * s, 90.0 * s);
        for k in 0..3 {
            let stop = st::SPIN_SECS * (k as f32 + 1.0) / 3.0;
            let sym = if sp.t >= stop { sp.reels[k] } else { ((g.anim_time * 14.0) as usize + k * 2) % REEL.len() };
            let x = cx + (k as f32 - 1.5) * (w + 10.0 * s);
            panel(x, sz.y * 0.44, w, h, GOLD);
            shadow_text_c(REEL[sym], x + w * 0.5, sz.y * 0.44 + 56.0 * s, 34.0 * s, [RED, YELLOW, GOLD, neon(0), WHITE][sym]);
        }
        if sp.paid {
            let (txt, col) = if sp.win > 0 { (format!("WINNER! +${}", sp.win), YELLOW) } else { ("The house wins.".to_owned(), WHITE) };
            shadow_text_c(&txt, cx, sz.y * 0.44 + h + 44.0 * s, 42.0 * s, col);
        }
    }
}

/// The run's job, on the row at `y` (already scaled).
pub(super) fn draw_job(g: &Game, y: f32) {
    let s = ui_scale();
    let (what, pay) = g.job.label();
    let cash = g.bag.cash;
    let (have, need) = g.job.progress(&g.tally, cash);
    let done = have >= need;
    let count = if need > 1 { format!("  {}/{need}", have.min(need)) } else { String::new() };
    let line = format!("JOB +${pay}: {what}{count}");
    let size = 21.0 * s;
    let w = p::text_width(&line, size) + 18.0 * s;
    p::draw_rect(12.0 * s, y, w.max(330.0 * s), 28.0 * s, Color::rgba(0.04, 0.0, 0.1, 0.7));
    shadow_text(&line, 20.0 * s, y + 20.0 * s, size, if done { neon(4) } else { Color::rgb(0.85, 0.8, 0.95) });
}

/// "1 EASY   2 NORMAL   3 HARD", with the chosen one lit.
pub(super) fn draw_difficulty(g: &Game, y: f32) {
    let s = ui_scale();
    let cx = p::screen_size().x * 0.5;
    for (i, d) in Difficulty::ALL.iter().enumerate() {
        let on = *d == g.save.difficulty;
        let (w, h) = (200.0 * s, 42.0 * s);
        let x = cx + (i as f32 - 1.5) * (w + 14.0 * s) + 7.0 * s;
        panel(x, y, w, h, if on { YELLOW } else { Color::rgb(0.3, 0.25, 0.4) });
        shadow_text_c(&format!("{}  {}", i + 1, d.label().0), x + w * 0.5, y + 29.0 * s, 28.0 * s, if on { YELLOW } else { Color::rgb(0.6, 0.55, 0.7) });
    }
    shadow_text_c(g.save.difficulty.label().1, cx, y + 66.0 * s, 22.0 * s, WHITE);
}

/// The gadget and style pages of the shop: (name, blurb, tag, colour of the tag, affordable).
pub(super) fn shop_rows(g: &Game) -> Vec<(String, String, String, bool)> {
    let money = g.save.money;
    if g.shop_page == 1 {
        Gadget::ALL
            .iter()
            .enumerate()
            .map(|(i, gd)| {
                let (name, what) = gd.label();
                let n = g.save.gadgets[i];
                let full = n >= config::GADGET_MAX;
                (format!("{name}  x{n}"), what.to_owned(), if full { "FULL".to_owned() } else { format!("${}", config::GADGET_PRICE[i]) }, !full && money >= config::GADGET_PRICE[i])
            })
            .collect()
    } else {
        STYLES
            .iter()
            .enumerate()
            .map(|(i, (name, price, wear, _))| {
                let owned = g.save.owns(i);
                let on = g.save.worn[*wear as usize] == i as u32 + 1;
                let kind = ["what you wear", "honk with E in a car", "every car you take"][*wear as usize];
                let label = if on { "ON".to_owned() } else if owned { "OWNED".to_owned() } else { format!("${price}") };
                ((*name).to_owned(), kind.to_owned(), label, owned || money >= *price)
            })
            .collect()
    }
}

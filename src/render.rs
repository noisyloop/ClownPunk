//! Turns game state into pictures. Reads `Game` (never mutates it) and draws
//! through the `platform` API only - no macroquad here.
//!
//! Frame layout:
//!   1. 3D pass  : sky, ground, buildings, props, cars, zombies, effects,
//!      then the first-person "viewmodel" (hands/board/dashboard)
//!   2. 2D pass  : HUD, floating labels, and the menu/overlay screens
mod street;
use crate::allies::Ally;
use crate::car::{self, Car};
use crate::config;
use crate::cops::{Cop, CopState};
use crate::heist::Upgrade;
use crate::math::{Color, Mat3, Vec2, Vec3};
use crate::platform::{self as p, Mat, Tex};
use crate::player::Player;
use crate::ufo::{self, Kind, Ufo};
use crate::activity::{self as act, Activity, Phase, St};
use crate::interior::{self, FurnKind, Interior, Theme};
use crate::state::{CamView, Game, Mode, PickupKind, Weapon, Zone, LASER_RANGE, LASER_TTL, MAX_MISSILES};
use crate::world::{self, neon, Building, Prop, PropKind, World};
use crate::zombies::{ZState, Zombie};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const SKY: Color = Color::rgb(0.03, 0.01, 0.10);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);

// Clown palette.
const RED: Color = Color::rgb(0.95, 0.12, 0.15);
const YELLOW: Color = Color::rgb(1.0, 0.85, 0.1);
const BLUE: Color = Color::rgb(0.15, 0.35, 0.95);
const WHITE: Color = Color::rgb(0.96, 0.96, 0.98);
const LIME: Color = Color::rgb(0.55, 0.92, 0.18);

pub fn draw(game: &Game, quick: bool) {
    let cam = game.camera();
    p::begin_3d(SKY, cam.pos, cam.yaw, cam.pitch, cam.roll, cam.fov, game.interior.is_some(), quick || game.save.low_graphics == 1);
    let t = game.anim_time;

    draw_sky(cam.pos);
    draw_ground(cam.pos.x);
    if game.flying {
        draw_space_dust(cam.pos);
    }
    draw_ramps(&game.world, cam.pos.x, t);
    draw_lot_walls(&game.world);
    draw_buildings(&game.world, cam.pos, t);
    draw_props(&game.world, cam.pos, t);
    draw_doors(game, cam.pos, t);
    if let Some(it) = &game.interior {
        draw_interior(it, game.activity.as_ref(), t);
        if let Some(a) = &game.activity {
            draw_activity(a, t);
        }
    }
    draw_finish_arch(cam.pos.x, t);
    for (i, c) in game.cars.iter().enumerate() {
        if (c.pos.x - cam.pos.x).abs() < 340.0 {
            draw_car(c, game.drive == Some(i), t);
            if game.drive != Some(i) {
                draw_car_beacon(c, t);
            }
        }
    }
    for u in &game.saucers {
        if (u.pos.x - cam.pos.x).abs() < 400.0 {
            draw_ufo(u, t, false);
        }
    }
    if !game.flying && (game.ufo.pos - Vec2::new(cam.pos.x, cam.pos.z)).len() < 400.0 {
        draw_ufo(&game.ufo, t, true);
    }
    for b in &game.bolts {
        let tail = b.pos - b.vel * 0.06;
        beam(tail, b.pos, 0.35, Color::rgb(1.0, 0.35, 0.2));
        p::draw_ball(b.pos, 0.55, Color::rgb(1.0, 0.85, 0.5));
    }
    for rk in &game.rockets {
        let tail = rk.pos - rk.vel.norm() * 2.2;
        beam(tail, rk.pos, 0.35, Color::rgb(0.95, 0.95, 1.0));
        p::draw_ball(tail, 0.5 + 0.2 * (t * 40.0).sin().abs(), Color::rgb(1.0, 0.6, 0.15));
    }
    for pk in &game.pickups {
        let bob = (t * 2.5 + pk.pos.x).sin() * 0.4;
        let c = pk.pos + Vec3::new(0.0, bob, 0.0);
        let m = Mat3::from_yaw(t * 2.0);
        if pk.ttl < 5.0 && (t * 8.0).sin() < 0.0 {
            continue; // blink when about to vanish
        }
        match pk.kind {
            // A green plus sign.
            PickupKind::Repair => {
                let col = Color::rgb(0.3, 1.0, 0.45);
                p::draw_box(c, Vec3::new(3.6, 1.2, 1.2), &m, col, Mat::Glow);
                p::draw_box(c, Vec3::new(1.2, 3.6, 1.2), &m, col, Mat::Glow);
            }
            // A yellow missile crate with a white nose.
            PickupKind::Ammo => {
                p::draw_box(c, Vec3::new(1.6, 1.6, 4.0), &m, Color::rgb(1.0, 0.8, 0.2), Mat::Glow);
                p::draw_box(c + m.mul_vec(Vec3::new(0.0, 0.0, 2.3)), Vec3::new(0.8, 0.8, 0.8), &m, WHITE, Mat::Glow);
            }
        }
    }
    for b in &game.booms {
        draw_boom(b, t);
    }
    for z in &game.zombies {
        if (z.pos.x - cam.pos.x).abs() < 300.0 {
            p::draw_shadow(Vec3::from_xz(z.pos, 0.0), z.yaw, 0.75, 0.65);
            draw_zombie(z);
        }
    }
    for a in &game.allies {
        if (a.pos.x - cam.pos.x).abs() < 300.0 {
            if a.y < 1.0 {
                p::draw_shadow(Vec3::from_xz(a.pos, 0.0), a.yaw, 0.7, 0.65);
            }
            draw_ally(a, t);
        }
    }
    for c in &game.cops {
        if (c.pos.x - cam.pos.x).abs() < 300.0 {
            p::draw_shadow(Vec3::from_xz(c.pos, 0.0), c.yaw, 0.75, 0.7);
            // From the drone, only the cops that matter: close by, tagged or alarmed.
            let near = c.pos.dist(game.drone.pos.xz()) < 45.0 || c.tagged > 0.0 || c.state != CopState::Patrol;
            draw_cop(c, if game.drone.active { near } else { game.wanted.stars > 0 }, t);
        }
    }
    street::draw_street(game, cam.pos, t);
    if let Some(r) = &game.roadblock {
        r.cars.iter().for_each(|c| draw_police_car(c, t));
    }
    for pc in &game.parcels {
        if (pc.x - cam.pos.x).abs() < 300.0 {
            draw_parcel(*pc, t);
        }
    }
    for sk in &game.sacks {
        if (sk.x - cam.pos.x).abs() < 220.0 {
            let c = Vec3::from_xz(*sk, 0.55 + 0.1 * (t * 3.0 + sk.x).sin());
            draw_sack(c, 0.55, &Mat3::from_yaw(t * 1.5));
            p::draw_aabb(Vec3::from_xz(*sk, 3.4), Vec3::new(0.12, 4.0, 0.12), YELLOW.scale(0.5 + 0.4 * pulse(t, 4.0, sk.x)), Mat::Glow);
        }
    }
    if game.drone.active {
        draw_body(game, t);
    }
    for tr in &game.tracers {
        let k = (tr.ttl / 0.12).clamp(0.0, 1.0);
        let (beam_c, spark_c) = if tr.ally {
            (Color::rgb(0.5, 1.0, 1.0), Color::rgb(0.3, 0.8, 1.0))
        } else {
            (Color::rgb(1.0, 0.95, 0.5), Color::rgb(1.0, 0.6, 0.2))
        };
        beam(tr.from, tr.to, 0.035 * (0.4 + k), beam_c);
        p::draw_aabb(tr.to, Vec3::new(0.25, 0.25, 0.25), spark_c, Mat::Glow);
    }
    draw_laser_burst(game);
    if !matches!(game.mode, Mode::Title | Mode::Shop) {
        p::begin_hands();
        if game.drone.active {
            draw_viewmodel_drone(game, &cam);
        } else if game.flying {
            draw_viewmodel_ufo(game, &cam);
        } else {
            match game.drive {
                None => draw_viewmodel_foot(game, &cam),
                Some(ci) => draw_viewmodel_car(game, &game.cars[ci], &cam),
            }
        }
    }

    p::begin_ui();
    draw_labels(game);
    match game.mode {
        Mode::Title => draw_title(game),
        Mode::Shop => draw_shop(game),
        Mode::Playing => draw_hud(game),
        Mode::Paused => {
            draw_hud(game);
            draw_pause(game);
        }
        Mode::GameOver => {
            draw_hud(game);
            draw_game_over(game);
        }
        Mode::Won => draw_win(game),
    }
}

// =============================================================== helpers ===

/// Thin glowing box between two points (bullet tracer).
fn beam(a: Vec3, b: Vec3, thick: f32, color: Color) {
    bar(a, b, thick, color, Mat::Glow);
}

fn bar(a: Vec3, b: Vec3, thick: f32, color: Color, mat: Mat) {
    let d = b - a;
    let len = d.len();
    if len < 1e-3 {
        return;
    }
    let dir = d * (1.0 / len);
    let right = dir.cross(Y).norm();
    let up = right.cross(dir);
    let m = Mat3 { x: dir, y: up, z: right };
    p::draw_box((a + b) * 0.5, Vec3::new(len, thick, thick), &m, color, mat);
}

fn pulse(t: f32, speed: f32, phase: f32) -> f32 {
    0.5 + 0.5 * (t * speed + phase).sin()
}

// ================================================================== sky ===

fn hash01(n: f32) -> f32 {
    let v = (n * 12.9898).sin() * 43_758.547;
    v - v.floor()
}

/// Stars and a moon, drawn at a fixed offset from the camera so they never
/// get closer ("skybox without textures").
fn draw_sky(cam: Vec3) {
    for i in 0..110 {
        let f = i as f32;
        let a = hash01(f + 0.1) * TAU;
        let w = 0.06 + hash01(f * 1.7 + 3.0) * 0.9;
        let r = (1.0 - w * w).sqrt();
        let dir = Vec3::new(a.cos() * r, w, a.sin() * r);
        let size = 1.2 + hash01(f * 3.3) * 2.2;
        let c = match i % 4 {
            0 => Color::rgb(1.0, 0.8, 0.95),
            1 => Color::rgb(0.7, 0.95, 1.0),
            _ => WHITE,
        };
        p::draw_aabb(cam + dir * 520.0, Vec3::new(size, size, size), c, Mat::Sky);
    }
    let moon_dir = Vec3::new(0.55, 0.42, -0.72).norm();
    p::draw_ball(cam + moon_dir * 560.0, 26.0, Color::rgb(1.0, 0.95, 0.85));
    p::draw_ball(cam + moon_dir * 559.0 + Vec3::new(8.0, 4.0, 2.0), 22.0, Color::rgb(1.0, 0.98, 0.92));
}

/// Drifting specks around the camera so speed and direction read in the open
/// sky, where there is no ground or building to judge by. Faded in past the map edge.
fn draw_space_dust(cam: Vec3) {
    if !world::off_map(Vec2::new(cam.x, cam.z)) {
        return;
    }
    let cell = 36.0;
    let (cx, cy, cz) = ((cam.x / cell).floor() as i32, (cam.y / cell).floor() as i32, (cam.z / cell).floor() as i32);
    for ix in cx - 4..=cx + 4 {
        for iy in cy - 2..=cy + 2 {
            for iz in cz - 4..=cz + 4 {
                let seed = ix as f32 * 12.9898 + iy as f32 * 78.233 + iz as f32 * 37.719;
                let p0 = Vec3::new(
                    (ix as f32 + hash01(seed)) * cell,
                    (iy as f32 + hash01(seed * 1.7)) * cell,
                    (iz as f32 + hash01(seed * 2.9)) * cell,
                );
                let tint = match (hash01(seed * 4.1) * 3.0) as i32 {
                    0 => Color::rgb(0.6, 0.9, 1.0),
                    1 => Color::rgb(1.0, 0.6, 0.9),
                    _ => WHITE,
                };
                p::draw_aabb(p0, Vec3::new(0.35, 0.35, 0.35), tint, Mat::Glow);
            }
        }
    }
}

// ============================================================ interiors ===

/// Glowing doorway frame in a wall. `m` has local z pointing away from the wall into the open;
/// `at` is the base centre of the doorway.
fn draw_arch(at: Vec3, m: &Mat3, col: Color, t: f32, wide: f32, tall: f32) {
    let put = |a: f32, y: f32, o: f32, size: Vec3, c: Color, mat: Mat| p::draw_box(at + m.mul_vec(Vec3::new(a, y, o)), size, m, c, mat);
    let glow = col.scale(0.7 + 0.3 * pulse(t, 3.0, at.x));
    for s in [-1.0f32, 1.0] {
        put(s * wide * 0.5, tall * 0.5, 0.0, Vec3::new(0.7, tall, 0.9), Color::rgb(0.9, 0.9, 0.95), Mat::Lit);
        put(s * (wide * 0.5 - 0.3), tall * 0.5, 0.5, Vec3::new(0.25, tall, 0.2), glow, Mat::Glow);
    }
    put(0.0, tall + 0.4, 0.0, Vec3::new(wide + 0.7, 0.8, 0.9), Color::rgb(0.9, 0.9, 0.95), Mat::Lit);
    put(0.0, tall + 0.4, 0.5, Vec3::new(wide, 0.25, 0.2), glow, Mat::Glow);
    put(0.0, tall * 0.5, -0.15, Vec3::new(wide - 0.7, tall, 0.2), Color::rgb(0.02, 0.01, 0.05), Mat::Lit);
    put(0.0, tall + 1.7, 0.2, Vec3::new(wide, 1.2, 0.3), glow, Mat::Glow);
}

/// Doors along the Strip: an arch in the wall, a floor mat and a beacon you can see from afar.
fn draw_doors(g: &Game, cam: Vec3, t: f32) {
    if g.interior.is_some() {
        return;
    }
    for (i, d) in g.world.doors.iter().enumerate() {
        if (d.pos.x - cam.x).abs() > 260.0 {
            continue;
        }
        let col = if g.cleared[i] { neon(4) } else { neon(d.theme.neon()) };
        let n = Vec3::new(d.front.x, 0.0, d.front.y);
        let u = Vec3::new(-d.front.y, 0.0, d.front.x);
        let m = Mat3 { x: u, y: Y, z: n };
        let at = Vec3::new(d.pos.x, 0.0, d.pos.y);
        draw_arch(at, &m, col, t, 5.0, 5.0);
        p::draw_box(at + n * 1.8, Vec3::new(4.6, 0.04, 3.0), &m, col.scale(0.6), Mat::Glow);
        p::add_light(at + n * 2.0 + Y * 3.0, 11.0, col.scale(0.9));
        let k = 0.55 + 0.35 * pulse(t, 2.0, i as f32);
        p::draw_aabb(at + Y * 34.0, Vec3::new(0.5, 56.0, 0.5), col.scale(k), Mat::Glow);
    }
}

/// A whole building interior: floor, walls, ceiling and furniture.
fn draw_interior(it: &Interior, activity: Option<&Activity>, t: f32) {
    let c = Vec3::new(it.centre.x, 0.0, it.centre.y);
    let (hx, hz, h) = (it.half.x, it.half.y, it.height);
    let col = neon(it.theme.neon());
    // Walls in the building's own colour.
    let (wall, skin) = match it.theme {
        Theme::Club | Theme::SkatePark | Theme::Coffee => (Color::rgb(0.36, 0.20, 0.18), Tex::Brick),
        Theme::Bank | Theme::Museum | Theme::Jewelry | Theme::Chapel => (Color::rgb(0.42, 0.38, 0.40), Tex::Marble),
        Theme::Haunted => (Color::rgb(0.16, 0.13, 0.11), Tex::Wood),
        _ => (Color::rgb(0.20, 0.15, 0.28).lerp(col, 0.12), Tex::Concrete),
    };
    let dark = Color::rgb(0.12, 0.10, 0.17);
    // Floor.
    match it.theme {
        Theme::Casino => {
            // The vault: a big round door that swings open once cracked.
            let open = matches!(activity.map(|a| &a.st), None | Some(St::Heist { alarm: Some(_), .. }));
            let v = c + Vec3::new(hx, 3.0, 0.0);
            let steel = Color::rgb(0.6, 0.63, 0.7);
            p::draw_blob(v, Vec3::new(0.3, 3.0, 3.0), &Mat3::IDENTITY, if open { Color::rgb(0.05, 0.04, 0.02) } else { steel.scale(0.6) }, Mat::Of(Tex::Metal));
            if open {
                p::draw_ball(v - Vec3::new(0.3, 1.8, 0.0), 0.7, YELLOW);
            }
            let (dz, dx) = if open { (3.4, -2.4) } else { (0.0, -0.3) };
            let turn = if open { Mat3::from_yaw(1.2) } else { Mat3::IDENTITY };
            p::draw_blob(v + Vec3::new(dx, 0.0, dz), Vec3::new(0.3, 2.6, 2.6), &turn, steel, Mat::Of(Tex::Metal));
            p::draw_blob(v + Vec3::new(dx - 0.3, 0.0, dz), Vec3::new(0.2, 0.8, 0.8), &turn, YELLOW, Mat::Lit);
            let (nx, nz) = ((hx / 3.0) as i32, (hz / 3.0) as i32);
            for ix in 0..nx * 2 {
                for iz in 0..nz * 2 {
                    let a = (ix + iz) % 2 == 0;
                    let carpet = if a { Color::rgb(0.45, 0.07, 0.18) } else { Color::rgb(0.30, 0.04, 0.12) };
                    p::draw_aabb(c + Vec3::new(-hx + 1.5 + ix as f32 * 3.0, -0.05, -hz + 1.5 + iz as f32 * 3.0), Vec3::new(3.0, 0.1, 3.0), carpet, Mat::Of(Tex::Carpet));
                }
            }
        }
        Theme::Club => {
            p::draw_aabb(c + Vec3::new(0.0, -0.05, 0.0), Vec3::new(hx * 2.0, 0.1, hz * 2.0), Color::rgb(0.12, 0.10, 0.16), Mat::Of(Tex::Marble));
            // Pulsing dance floor (dimmer while the dance-off is on, so the lit tile stands out).
            let dim = if activity.is_some_and(|a| a.phase == Phase::Play) { 0.55 } else { 1.0 };
            for ix in 0..act::DANCE_NX {
                for iz in 0..act::DANCE_NZ {
                    let phase = t * 3.0 + ix as f32 * 0.7 + iz as f32 * 1.3;
                    let k = 0.5 + 0.5 * phase.sin();
                    let tile = neon(((ix + iz) as usize + (t * 1.5) as usize) % 6).scale((0.25 + 0.6 * k) * dim);
                    let l = act::dance_tile_local(ix, iz);
                    p::draw_aabb(c + Vec3::new(l.x, 0.02, l.y), Vec3::new(3.3, 0.06, 3.3), tile, Mat::Glow);
                }
            }
        }
        Theme::Coffee => {
            // Wooden planks.
            let mut z = -hz;
            let mut k = 0;
            while z < hz {
                let col = if k % 2 == 0 { Color::rgb(0.36, 0.22, 0.12) } else { Color::rgb(0.30, 0.18, 0.10) };
                p::draw_aabb(c + Vec3::new(0.0, -0.05, z + 1.0), Vec3::new(hx * 2.0, 0.1, 2.0), col, Mat::Of(Tex::Wood));
                z += 2.0;
                k += 1;
            }
        }
        Theme::Bowling => {
            p::draw_aabb(c + Vec3::new(0.0, -0.05, 0.0), Vec3::new(hx * 2.0, 0.1, hz * 2.0), Color::rgb(0.20, 0.12, 0.34), Mat::Of(Tex::Carpet));
            let fx = interior::FOUL_X;
            let len = hx - fx;
            let lane = |z: f32, ours: bool| {
                let wood = if ours { Color::rgb(0.75, 0.55, 0.3) } else { Color::rgb(0.55, 0.4, 0.22) };
                p::draw_aabb(c + Vec3::new(fx + len * 0.5, 0.0, z), Vec3::new(len, 0.06, interior::LANE_HALF * 2.0), wood, Mat::Of(Tex::Wood));
                for s in [-1.0f32, 1.0] {
                    p::draw_aabb(c + Vec3::new(fx + len * 0.5, -0.02, z + s * (interior::LANE_HALF + 0.35)), Vec3::new(len, 0.04, 0.7), Color::rgb(0.05, 0.05, 0.08), Mat::Lit);
                }
                // Aiming arrows.
                for k in -2..=2 {
                    p::draw_aabb(c + Vec3::new(fx + 5.0 + (k as f32).abs() * 0.8, 0.04, z + k as f32 * 0.5), Vec3::new(0.5, 0.02, 0.12), neon(1), Mat::Glow);
                }
            };
            lane(0.0, true);
            for z in [-6.5f32, 6.5, -12.5, 12.5] {
                lane(z, false);
                // Dummy pins on the neighbour lanes.
                for row in 0..4 {
                    for i in 0..=row {
                        let pz = z + (i as f32 - row as f32 * 0.5) * 0.62;
                        draw_pin(Vec3::new(c.x + interior::HEAD_PIN_X + row as f32 * 0.55, 0.0, c.z + pz), 0.0, 0.0);
                    }
                }
            }
            p::draw_aabb(c + Vec3::new(fx + 0.4, 0.05, 0.0), Vec3::new(0.12, 0.04, hz * 2.0), neon(0), Mat::Glow);
            // Pin-deck backdrop.
            p::draw_aabb(c + Vec3::new(hx - 1.5, 2.5, 0.0), Vec3::new(0.3, 3.0, hz * 2.0), Color::rgb(0.03, 0.02, 0.06), Mat::Lit);
            p::draw_aabb(c + Vec3::new(hx - 1.6, 4.1, 0.0), Vec3::new(0.2, 0.3, hz * 2.0), col.scale(0.8 + 0.2 * pulse(t, 3.0, 0.0)), Mat::Glow);
        }
        Theme::SkatePark => checker(c, hx, hz, 4.0, Color::rgb(0.36, 0.36, 0.4), Color::rgb(0.32, 0.32, 0.36), Tex::Concrete),
        Theme::Bank => {
            checker(c, hx, hz, 3.0, Color::rgb(0.75, 0.74, 0.7), Color::rgb(0.55, 0.53, 0.5), Tex::Marble);
            // The vault door in the east wall.
            let m = Mat3 { x: Vec3::new(0.0, 0.0, 1.0), y: Y, z: Vec3::new(-1.0, 0.0, 0.0) };
            let vc = c + Vec3::new(hx - 0.1, 4.0, 0.0);
            p::draw_box(vc, Vec3::new(7.5, 7.5, 0.3), &m, Color::rgb(0.6, 0.6, 0.65), Mat::Of(Tex::Metal));
            p::draw_blob(vc + Vec3::new(-0.3, 0.0, 0.0), Vec3::new(0.3, 3.2, 3.2), &Mat3::IDENTITY, Color::rgb(0.75, 0.7, 0.45), Mat::Lit);
            p::draw_blob(vc + Vec3::new(-0.6, 0.0, 0.0), Vec3::new(0.3, 1.0, 1.0), &Mat3::IDENTITY, Color::rgb(0.4, 0.4, 0.45), Mat::Lit);
            let spin = Mat3::rot_x(t * 0.8);
            for k in 0..3 {
                let r = Mat3::rot_x(k as f32 * PI / 3.0).mul(&spin);
                p::draw_box(vc + Vec3::new(-0.8, 0.0, 0.0), Vec3::new(0.15, 2.6, 0.2), &r, Color::rgb(0.9, 0.85, 0.5), Mat::Lit);
            }
            p::draw_aabb(c + Vec3::new(act::VAULT_X + 0.5, 0.03, 0.0), Vec3::new(0.3, 0.04, hz * 2.0), neon(4).scale(0.6 + 0.4 * pulse(t, 4.0, 0.0)), Mat::Glow);
        }
        Theme::Donut => checker(c, hx, hz, 2.0, Color::rgb(0.95, 0.55, 0.7), Color::rgb(0.95, 0.92, 0.9), Tex::Marble),
        Theme::Chapel => {
            checker(c, hx, hz, 3.0, Color::rgb(0.85, 0.82, 0.86), Color::rgb(0.75, 0.72, 0.8), Tex::Marble);
            p::draw_aabb(c + Vec3::new(-1.0, 0.01, 0.0), Vec3::new(hx * 2.0 - 6.0, 0.04, 3.0), Color::rgb(0.7, 0.05, 0.12), Mat::Lit);
            // Hearts window behind the altar.
            for (dz, dy) in [(-0.7f32, 0.0f32), (0.7, 0.0), (0.0, -0.9)] {
                p::draw_ball(c + Vec3::new(hx - 0.2, 8.5 + dy, dz), 0.9, neon(0).scale(0.7 + 0.3 * pulse(t, 2.0, 0.0)));
            }
            let flash = match activity.map(|a| &a.st) {
                Some(St::Bells { flash, .. }) => *flash,
                _ => [0.0; 4],
            };
            for k in 0..4 {
                draw_bell(act::bell_pos(k), k, flash[k], t);
            }
        }
        Theme::Balloon => checker(c, hx, hz, 2.5, Color::rgb(0.55, 0.85, 0.95), Color::rgb(0.95, 0.95, 0.75), Tex::Wood),
        Theme::Haunted => {
            checker(c, hx, hz, 3.0, Color::rgb(0.08, 0.12, 0.07), Color::rgb(0.06, 0.09, 0.05), Tex::Wood);
            // Ghostly mist puffs drifting along the floor.
            for k in 0..10 {
                let x = -hx + ((t * 0.8 + k as f32 * 6.3) % (hx * 2.0));
                let z = -hz + hash01(k as f32 * 3.1) * hz * 2.0;
                p::draw_blob(c + Vec3::new(x, 0.3, z), Vec3::new(2.2, 0.35, 1.4), &Mat3::IDENTITY, Color::rgb(0.25, 0.4, 0.3), Mat::Glow);
            }
        }
        Theme::PetShop => checker(c, hx, hz, 2.0, Color::rgb(0.55, 0.75, 0.3), Color::rgb(0.85, 0.75, 0.35), Tex::Concrete),
        Theme::Museum => {
            checker(c, hx, hz, 4.0, Color::rgb(0.62, 0.58, 0.52), Color::rgb(0.5, 0.45, 0.4), Tex::Marble);
            let gone = !matches!(activity.map(|a| &a.st), Some(St::Museum { got: false, .. }));
            street::draw_statue(c + Vec3::from_xz(interior::STATUE, 0.0), gone, t);
        }
        Theme::Jewelry => checker(c, hx, hz, 2.0, Color::rgb(0.2, 0.28, 0.42), Color::rgb(0.85, 0.88, 0.95), Tex::Marble),
        Theme::Arcade => {
            p::draw_aabb(c + Vec3::new(0.0, -0.05, 0.0), Vec3::new(hx * 2.0, 0.1, hz * 2.0), Color::rgb(0.14, 0.10, 0.30), Mat::Of(Tex::Carpet));
            // Shooting-gallery rails and a striped backdrop.
            for r in 0..3 {
                p::draw_aabb(c + Vec3::new(act::RAIL_X[r], act::RAIL_Y[r] - 1.05, 0.0), Vec3::new(0.25, 0.25, act::RAIL_Z * 2.0 + 2.0), neon(r + 1), Mat::Glow);
                p::draw_aabb(c + Vec3::new(act::RAIL_X[r] + 0.4, (act::RAIL_Y[r] - 1.05) * 0.5, 0.0), Vec3::new(0.3, act::RAIL_Y[r] - 1.05, act::RAIL_Z * 2.0 + 2.0), Color::rgb(0.12, 0.05, 0.2), Mat::Lit);
            }
            for k in 0..10 {
                let z = -hz + 2.2 + k as f32 * 4.4;
                p::draw_aabb(c + Vec3::new(hx - 0.1, 5.0, z), Vec3::new(0.1, 10.0, 2.2), if k % 2 == 0 { RED.scale(0.6) } else { WHITE.scale(0.7) }, Mat::Lit);
            }
            let g = col.scale(0.45);
            let mut x = -hx + 2.0;
            while x < hx {
                p::draw_aabb(c + Vec3::new(x, 0.02, 0.0), Vec3::new(0.12, 0.04, hz * 2.0), g, Mat::Glow);
                x += 4.0;
            }
            let mut z = -hz + 2.0;
            while z < hz {
                p::draw_aabb(c + Vec3::new(0.0, 0.02, z), Vec3::new(hx * 2.0, 0.04, 0.12), g, Mat::Glow);
                z += 4.0;
            }
        }
    }
    // Walls with neon trim at the base and the top.
    for (dx, dz, sx, sz) in [(-hx - 0.5, 0.0, 1.0, hz * 2.0 + 2.0), (hx + 0.5, 0.0, 1.0, hz * 2.0 + 2.0), (0.0, -hz - 0.5, hx * 2.0 + 2.0, 1.0), (0.0, hz + 0.5, hx * 2.0 + 2.0, 1.0)] {
        p::draw_aabb(c + Vec3::new(dx, h * 0.5, dz), Vec3::new(sx, h, sz), wall, Mat::Of(skin));
    }
    let trim = col.scale(0.75 + 0.25 * pulse(t, 2.0, 0.0));
    for y in [0.35, h - 0.6] {
        p::draw_aabb(c + Vec3::new(-hx + 0.05, y, 0.0), Vec3::new(0.1, 0.25, hz * 2.0), trim, Mat::Glow);
        p::draw_aabb(c + Vec3::new(hx - 0.05, y, 0.0), Vec3::new(0.1, 0.25, hz * 2.0), trim, Mat::Glow);
        p::draw_aabb(c + Vec3::new(0.0, y, -hz + 0.05), Vec3::new(hx * 2.0, 0.25, 0.1), trim, Mat::Glow);
        p::draw_aabb(c + Vec3::new(0.0, y, hz - 0.05), Vec3::new(hx * 2.0, 0.25, 0.1), trim, Mat::Glow);
    }
    // Ceiling and light strips.
    p::draw_aabb(c + Vec3::new(0.0, h + 0.5, 0.0), Vec3::new(hx * 2.0 + 2.0, 1.0, hz * 2.0 + 2.0), dark, Mat::Of(Tex::Concrete));
    for iz in [-1.0f32, 0.0, 1.0] {
        let mut x = -hx + 6.0;
        let mut k = 0.0;
        while x < hx {
            let on = 0.6 + 0.4 * (t * 2.0 + k + iz).sin();
            p::draw_aabb(c + Vec3::new(x, h - 0.05, iz * hz * 0.55), Vec3::new(3.0, 0.1, 0.5), neon(it.theme.neon() + (k as usize % 2) * 2).scale(on), Mat::Glow);
            if (k as usize).is_multiple_of(2) {
                let warm = Color::rgb(1.0, 0.86, 0.68);
                p::add_light(c + Vec3::new(x, h * 0.62, iz * hz * 0.55), h * 1.5, warm.lerp(neon(it.theme.neon()), 0.35).scale(if it.theme == Theme::Haunted { 0.3 } else { 0.62 }));
            }
            x += 8.0;
            k += 1.0;
        }
    }
    // Exit door in the west wall (opens into the room, so its local z points east).
    let m = Mat3 { x: Vec3::new(0.0, 0.0, 1.0), y: Y, z: Vec3::new(1.0, 0.0, 0.0) };
    draw_arch(c + Vec3::new(-hx, 0.0, 0.0), &m, neon(4), t, 5.0, 5.0);
    // Furniture.
    for fu in &it.furniture {
        draw_furniture(fu, it.height, t);
    }
}

fn draw_furniture(f: &crate::interior::Furn, ceiling: f32, t: f32) {
    let m = Mat3::from_yaw(f.yaw);
    let base = Vec3::new(f.pos.x, 0.0, f.pos.y);
    // Local x = front, z = across.
    let put = |l: Vec3, size: Vec3, col: Color, mat: Mat| p::draw_box(base + m.mul_vec(l), size, &m, col, mat);
    let nc = neon(f.col);
    let body = Color::rgb(0.14, 0.12, 0.2);
    match f.kind {
        FurnKind::Slot => {
            put(Vec3::new(0.0, 0.95, 0.0), Vec3::new(0.9, 1.9, 1.5), body.lerp(nc, 0.25), Mat::Of(Tex::Paint));
            let flick = 0.5 + 0.5 * (t * (3.0 + (f.col % 5) as f32) + f.col as f32 * 2.1).sin();
            put(Vec3::new(0.46, 1.4, 0.0), Vec3::new(0.08, 0.6, 1.1), neon(f.col + 1).scale(0.4 + 0.6 * flick), Mat::Glow);
            put(Vec3::new(0.0, 2.05, 0.0), Vec3::new(0.7, 0.25, 1.5), nc, Mat::Glow);
            put(Vec3::new(0.46, 0.8, 0.0), Vec3::new(0.08, 0.2, 0.5), Color::rgb(0.95, 0.85, 0.3), Mat::Glow);
        }
        FurnKind::Table => {
            put(Vec3::new(0.0, 0.45, 0.0), Vec3::new(2.2, 0.9, 2.2), Color::rgb(0.08, 0.45, 0.22), Mat::Of(Tex::Carpet));
            put(Vec3::new(0.0, 0.92, 0.0), Vec3::new(2.4, 0.08, 2.4), nc, Mat::Glow);
        }
        FurnKind::Pillar => {
            put(Vec3::new(0.0, ceiling * 0.5, 0.0), Vec3::new(1.2, ceiling, 1.2), body, Mat::Of(Tex::Marble));
            for y in [1.2, ceiling - 1.4] {
                put(Vec3::new(0.0, y, 0.0), Vec3::new(1.35, 0.25, 1.35), nc.scale(0.7 + 0.3 * pulse(t, 2.5, f.pos.x)), Mat::Glow);
            }
        }
        FurnKind::Bar => {
            put(Vec3::new(0.0, 0.6, 0.0), Vec3::new(1.8, 1.2, 20.0), Color::rgb(0.22, 0.1, 0.08), Mat::Of(Tex::Wood));
            put(Vec3::new(0.45, 1.22, 0.0), Vec3::new(0.2, 0.06, 20.0), nc, Mat::Glow);
            for k in 0..8 {
                let z = -8.75 + k as f32 * 2.5;
                put(Vec3::new(-0.6, 2.4, z), Vec3::new(0.3, 1.6, 1.8), neon(k + 1).scale(0.5 + 0.3 * pulse(t, 1.5, k as f32)), Mat::Glow);
            }
        }
        FurnKind::Booth => {
            put(Vec3::new(0.0, 0.65, 0.0), Vec3::new(3.0, 1.3, 6.0), body, Mat::Of(Tex::Paint));
            put(Vec3::new(0.0, 1.35, 0.0), Vec3::new(2.8, 0.1, 5.8), nc.scale(0.8), Mat::Glow);
            for k in 0..6 {
                put(Vec3::new(0.0, 1.5 + 0.9 * (0.5 + 0.5 * (t * 6.0 + k as f32).sin()), -2.5 + k as f32), Vec3::new(0.3, 1.0, 0.5), neon(k).scale(0.9), Mat::Glow);
            }
        }
        FurnKind::Speaker => {
            put(Vec3::new(0.0, 1.3, 0.0), Vec3::new(1.4, 2.6, 1.4), Color::rgb(0.06, 0.05, 0.08), Mat::Lit);
            let thump = 0.7 + 0.3 * (t * 8.0).sin().abs();
            put(Vec3::new(0.72, 0.8, 0.0), Vec3::new(0.06, 0.8 * thump, 0.8 * thump), nc, Mat::Glow);
            put(Vec3::new(0.72, 1.9, 0.0), Vec3::new(0.06, 0.5, 0.5), nc.scale(0.6), Mat::Glow);
        }
        FurnKind::Sofa => {
            put(Vec3::new(0.0, 0.3, 0.0), Vec3::new(1.1, 0.6, 2.6), nc.scale(0.45), Mat::Of(Tex::Carpet));
            put(Vec3::new(-0.45, 0.8, 0.0), Vec3::new(0.25, 0.9, 2.6), nc.scale(0.35), Mat::Of(Tex::Carpet));
        }
        FurnKind::Cabinet => {
            put(Vec3::new(0.0, 0.95, 0.0), Vec3::new(0.9, 1.9, 1.0), Color::rgb(0.08, 0.07, 0.14).lerp(nc, 0.2), Mat::Of(Tex::Paint));
            let flick = 0.5 + 0.5 * (t * (2.0 + (f.col % 4) as f32) + f.col as f32 * 1.7).sin();
            put(Vec3::new(0.46, 1.25, 0.0), Vec3::new(0.08, 0.7, 0.75), neon(f.col + 2).scale(0.35 + 0.65 * flick), Mat::Glow);
            put(Vec3::new(0.2, 0.85, 0.0), Vec3::new(0.5, 0.08, 0.9), nc.scale(0.6), Mat::Glow);
            put(Vec3::new(0.0, 1.95, 0.0), Vec3::new(0.9, 0.2, 1.0), nc, Mat::Glow);
        }
        FurnKind::Rail => {
            // Posts and a glowing top bar (the bowling ball rolls underneath).
            let (hx, hz) = (f.half.x, f.half.y);
            let mut z = -hz + 0.2;
            while z < hz {
                put(Vec3::new(0.0, 0.5, z), Vec3::new(0.15, 1.0, 0.15), body, Mat::Of(Tex::Metal));
                z += 3.0;
            }
            put(Vec3::new(0.0, 0.98, 0.0), Vec3::new(hx * 2.0, 0.14, hz * 2.0), Color::rgb(0.2, 0.18, 0.28), Mat::Of(Tex::Metal));
            put(Vec3::new(0.0, 1.07, 0.0), Vec3::new(hx * 1.2, 0.04, hz * 2.0), nc, Mat::Glow);
        }
        FurnKind::Counter => {
            let (hx, hz) = (f.half.x, f.half.y);
            put(Vec3::new(0.0, 0.55, 0.0), Vec3::new(hx * 2.0, 1.1, hz * 2.0), Color::rgb(0.45, 0.28, 0.15), Mat::Of(Tex::Wood));
            put(Vec3::new(0.0, 1.12, 0.0), Vec3::new(hx * 2.0 + 0.2, 0.06, hz * 2.0 + 0.2), Color::rgb(0.9, 0.88, 0.85), Mat::Of(Tex::Wood));
            put(Vec3::new(hx + 0.02, 0.6, 0.0), Vec3::new(0.04, 0.12, hz * 2.0), nc, Mat::Glow);
            put(Vec3::new(0.0, 1.35, hz - 0.5), Vec3::new(0.5, 0.4, 0.5), Color::rgb(0.2, 0.2, 0.25), Mat::Of(Tex::Wood));
        }
        FurnKind::Machine => {
            let col = station_color(f.col);
            put(Vec3::new(0.0, 0.95, 0.0), Vec3::new(1.2, 1.9, 2.2), Color::rgb(0.6, 0.6, 0.65), Mat::Of(Tex::Metal));
            put(Vec3::new(0.62, 1.3, 0.0), Vec3::new(0.06, 0.8, 1.6), col, Mat::Glow);
            put(Vec3::new(0.7, 0.75, 0.0), Vec3::new(0.3, 0.1, 0.8), Color::rgb(0.15, 0.15, 0.18), Mat::Of(Tex::Metal));
            put(Vec3::new(0.0, 2.05, 0.0), Vec3::new(1.0, 0.3, 2.0), col.scale(0.8), Mat::Glow);
        }
        FurnKind::QuarterPipe => {
            let hz = f.half.y;
            let ang = 0.75f32;
            let len = 3.4;
            let tilt = m.mul(&Mat3::rot_z(-ang));
            let mid = Vec3::new(-0.0, len * 0.5 * ang.sin(), 0.0);
            p::draw_box(base + m.mul_vec(mid), Vec3::new(len, 0.2, hz * 2.0), &tilt, Color::rgb(0.5, 0.5, 0.55), Mat::Of(Tex::Wood));
            put(Vec3::new(-1.3, 1.2, 0.0), Vec3::new(0.6, 2.4, hz * 2.0), Color::rgb(0.25, 0.25, 0.3), Mat::Of(Tex::Wood));
            put(Vec3::new(-1.2, 2.45, 0.0), Vec3::new(0.18, 0.18, hz * 2.0), nc, Mat::Glow);
        }
        FurnKind::FunBox => {
            let (hx, hz) = (f.half.x, f.half.y);
            put(Vec3::new(0.0, 0.4, 0.0), Vec3::new(hx * 2.0, 0.8, hz * 2.0), Color::rgb(0.3, 0.28, 0.34), Mat::Of(Tex::Concrete));
            for s in [-1.0f32, 1.0] {
                put(Vec3::new(s * hx, 0.82, 0.0), Vec3::new(0.08, 0.08, hz * 2.0), nc, Mat::Glow);
                put(Vec3::new(0.0, 0.82, s * hz), Vec3::new(hx * 2.0, 0.08, 0.08), nc, Mat::Glow);
            }
        }
        FurnKind::Pew => {
            let hz = f.half.y;
            let wood = Color::rgb(0.45, 0.25, 0.12);
            put(Vec3::new(0.0, 0.45, 0.0), Vec3::new(0.7, 0.12, hz * 2.0), wood, Mat::Of(Tex::Wood));
            put(Vec3::new(-0.3, 0.75, 0.0), Vec3::new(0.12, 0.6, hz * 2.0), wood, Mat::Of(Tex::Wood));
            for s in [-1.0f32, 1.0] {
                put(Vec3::new(0.0, 0.25, s * (hz - 0.1)), Vec3::new(0.7, 0.5, 0.12), wood.scale(0.8), Mat::Of(Tex::Wood));
                put(Vec3::new(-0.3, 1.1, s * (hz - 0.1)), Vec3::new(0.2, 0.2, 0.2), WHITE, Mat::Of(Tex::Wood));
            }
        }
        FurnKind::Altar => {
            put(Vec3::new(0.0, 0.6, 0.0), Vec3::new(1.6, 1.2, 5.0), WHITE, Mat::Of(Tex::Marble));
            put(Vec3::new(0.0, 1.22, 0.0), Vec3::new(1.7, 0.06, 5.1), Color::rgb(0.95, 0.8, 0.3), Mat::Glow);
            for z in [-2.0f32, -1.0, 1.0, 2.0] {
                put(Vec3::new(0.0, 1.5, z), Vec3::new(0.12, 0.5, 0.12), WHITE, Mat::Of(Tex::Marble));
                put(Vec3::new(0.0, 1.85 + 0.03 * (t * 9.0 + z).sin(), z), Vec3::new(0.08, 0.16, 0.08), Color::rgb(1.0, 0.7, 0.2), Mat::Glow);
            }
        }
        FurnKind::Desk => {
            put(Vec3::new(0.0, 0.6, 0.0), Vec3::new(1.2, 1.2, 5.0), Color::rgb(0.3, 0.18, 0.1), Mat::Of(Tex::Wood));
            put(Vec3::new(0.0, 1.22, 0.0), Vec3::new(1.25, 0.05, 5.05), nc, Mat::Glow);
            put(Vec3::new(-0.2, 1.55, 1.2), Vec3::new(0.1, 0.5, 0.8), neon(4).scale(0.7), Mat::Glow);
        }
        FurnKind::Display => {
            let hz = f.half.y;
            put(Vec3::new(0.0, 0.5, 0.0), Vec3::new(1.2, 1.0, hz * 2.0), Color::rgb(0.25, 0.2, 0.3), Mat::Of(Tex::Wood));
            put(Vec3::new(0.0, 1.28, 0.0), Vec3::new(1.2, 0.05, hz * 2.0), Color::rgb(0.6, 0.9, 1.0).scale(0.7), Mat::Glow);
            let mut z = -hz + 0.6;
            let mut k = f.col;
            while z < hz {
                put(Vec3::new(0.0, 1.1, z), Vec3::new(0.5, 0.3, 0.5), neon(k).lerp(WHITE, 0.2), Mat::Of(Tex::Wood));
                z += 1.0;
                k += 1;
            }
        }
        FurnKind::Coffin => {
            put(Vec3::new(0.0, 0.35, 0.0), Vec3::new(2.2, 0.7, 1.0), Color::rgb(0.25, 0.13, 0.08), Mat::Of(Tex::Wood));
            put(Vec3::new(0.15, 0.75, 0.05), Vec3::new(2.0, 0.08, 0.9), Color::rgb(0.32, 0.17, 0.1), Mat::Of(Tex::Wood));
            put(Vec3::new(0.4, 0.8, 0.05), Vec3::new(0.7, 0.03, 0.12), nc.scale(0.6 + 0.4 * pulse(t, 5.0, f.pos.x)), Mat::Glow);
            put(Vec3::new(0.7, 0.8, 0.05), Vec3::new(0.12, 0.03, 0.4), nc.scale(0.6 + 0.4 * pulse(t, 5.0, f.pos.x)), Mat::Glow);
        }
        FurnKind::Tomb => {
            put(Vec3::new(0.0, 0.65, 0.0), Vec3::new(0.4, 1.3, 1.2), Color::rgb(0.45, 0.45, 0.5), Mat::Of(Tex::Concrete));
            p::draw_blob(base + m.mul_vec(Vec3::new(0.0, 1.3, 0.0)), Vec3::new(0.2, 0.3, 0.6), &m, Color::rgb(0.45, 0.45, 0.5), Mat::Of(Tex::Concrete));
            put(Vec3::new(0.21, 0.9, 0.0), Vec3::new(0.02, 0.4, 0.1), Color::rgb(0.2, 0.2, 0.25), Mat::Of(Tex::Concrete));
            put(Vec3::new(0.21, 1.0, 0.0), Vec3::new(0.02, 0.1, 0.4), Color::rgb(0.2, 0.2, 0.25), Mat::Of(Tex::Concrete));
        }
        FurnKind::Cage => {
            for (x, z) in [(-0.7f32, -0.7f32), (-0.7, 0.7), (0.7, -0.7), (0.7, 0.7)] {
                put(Vec3::new(x, 0.8, z), Vec3::new(0.08, 1.6, 0.08), nc, Mat::Glow);
            }
            put(Vec3::new(0.0, 1.6, 0.0), Vec3::new(1.6, 0.08, 1.6), nc, Mat::Glow);
            put(Vec3::new(0.0, 0.05, 0.0), Vec3::new(1.6, 0.1, 1.6), Color::rgb(0.8, 0.7, 0.3), Mat::Lit);
            for k in 0..4 {
                let z = -0.45 + k as f32 * 0.3;
                put(Vec3::new(0.72, 0.8, z), Vec3::new(0.03, 1.5, 0.03), Color::rgb(0.75, 0.75, 0.8), Mat::Lit);
            }
        }
    }
}

/// A floor of alternating tiles.
fn checker(c: Vec3, hx: f32, hz: f32, tile: f32, a: Color, b: Color, tex: Tex) {
    let (nx, nz) = ((hx * 2.0 / tile).ceil() as i32, (hz * 2.0 / tile).ceil() as i32);
    for ix in 0..nx {
        for iz in 0..nz {
            let col = if (ix + iz) % 2 == 0 { a } else { b };
            p::draw_aabb(c + Vec3::new(-hx + (ix as f32 + 0.5) * tile, -0.05, -hz + (iz as f32 + 0.5) * tile), Vec3::new(tile, 0.1, tile), col, Mat::Of(tex));
        }
    }
}

/// Coffee station colours: espresso, milk, chocolate, whipped cream.
fn station_color(i: usize) -> Color {
    [Color::rgb(0.75, 0.45, 0.2), Color::rgb(0.95, 0.95, 1.0), Color::rgb(0.45, 0.25, 0.12), Color::rgb(1.0, 0.6, 0.8)][i % 4]
}

/// A bowling pin at `at` (its base), knocked over `fall` (0..1) toward `yaw`.
fn draw_pin(at: Vec3, yaw: f32, fall: f32) {
    let m = Mat3::from_yaw(yaw).mul(&Mat3::rot_z(-fall * FRAC_PI_2));
    let put = |y: f32, r: Vec3, col: Color| p::draw_blob(at + m.mul_vec(Vec3::new(0.0, y, 0.0)) + Y * (fall * act::PIN_R), r, &m, col, Mat::Lit);
    put(0.3, Vec3::new(0.2, 0.32, 0.2), WHITE);
    put(0.62, Vec3::new(0.11, 0.1, 0.11), RED);
    put(0.85, Vec3::new(0.13, 0.17, 0.13), WHITE);
}

fn draw_bell(at: Vec3, k: usize, flash: f32, t: f32) {
    let col = [Color::rgb(0.95, 0.3, 0.4), Color::rgb(1.0, 0.8, 0.2), Color::rgb(0.3, 0.9, 0.5), Color::rgb(0.3, 0.6, 1.0)][k];
    let swing = flash * (t * 18.0).sin() * 0.35;
    let m = Mat3::rot_x(swing);
    p::draw_aabb(at + Y * 3.4, Vec3::new(0.08, 5.0, 0.08), Color::rgb(0.6, 0.55, 0.4), Mat::Lit);
    let body = col.lerp(WHITE, flash * 0.6);
    p::draw_blob(at + m.mul_vec(Vec3::new(0.0, 0.25, 0.0)), Vec3::new(0.7, 0.8, 0.7), &m, body, if flash > 0.05 { Mat::Glow } else { Mat::Lit });
    p::draw_box(at + m.mul_vec(Vec3::new(0.0, -0.45, 0.0)), Vec3::new(1.7, 0.25, 1.7), &m, body.scale(0.9), Mat::Lit);
    p::draw_blob(at + m.mul_vec(Vec3::new(0.0, -0.75, 0.0)), Vec3::new(0.22, 0.22, 0.22), &m, Color::rgb(0.3, 0.25, 0.2), Mat::Lit);
    if flash > 0.05 {
        p::draw_ball(at, 1.3 + flash * 0.6, col.scale(0.35 * flash));
    }
}

/// A little clown standing still (the coffee customer).
fn draw_customer(at: Vec3, yaw: f32, t: f32) {
    let m = Mat3::from_yaw(yaw);
    let part = |c: Vec3, s: Vec3, col: Color| p::draw_blob(at + m.mul_vec(c), s * 0.56, &m, col, Mat::Lit);
    let tap = (t * 6.0).sin().max(0.0) * 0.05;
    part(Vec3::new(0.0, 0.4, 0.0), Vec3::new(0.4, 0.8, 0.6), BLUE);
    part(Vec3::new(0.0, 1.1, 0.0), Vec3::new(0.55, 0.8, 0.8), YELLOW);
    part(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.4, 0.14, 0.6), WHITE);
    part(Vec3::new(0.03, 1.8 + tap, 0.0), Vec3::new(0.46, 0.46, 0.46), WHITE);
    part(Vec3::new(0.26, 1.77 + tap, 0.0), Vec3::new(0.16, 0.16, 0.16), RED);
    part(Vec3::new(0.0, 2.05 + tap, 0.0), Vec3::new(0.5, 0.3, 0.6), neon(2));
}

/// Everything that moves in a building's activity.
fn draw_activity(a: &Activity, t: f32) {
    let c = Vec3::new(interior::CENTRE.x, 0.0, interior::CENTRE.y);
    let at = |v: Vec2, y: f32| Vec3::new(v.x, y, v.y);
    match &a.st {
        St::Haunted { .. } => {}
        St::Jewels { smashed } => street::draw_jewels(smashed, t),
        St::Museum { guards, .. } => {
            for g in guards {
                let mut c = Cop::new(g.pos, g.pos);
                c.yaw = g.yaw;
                c.phase = g.phase;
                c.vel = Vec2::from_yaw(g.yaw);
                draw_cop(&c, false, t);
                draw_cone(g.pos, g.yaw, act::GUARD_HALF, act::GUARD_RANGE, YELLOW.lerp(RED, g.alert));
            }
        }
        // A ring to stand in, then arrows of light all the way out.
        St::Heist { crack, alarm } => {
            if alarm.is_none() {
                let v = c + Vec3::from_xz(interior::CASINO_VAULT, 0.06);
                let k = (crack / act::CRACK_SECS).clamp(0.0, 1.0);
                for i in 0..24 {
                    let a = i as f32 * TAU / 24.0;
                    let lit = i as f32 / 24.0 < k;
                    let col = if lit { Color::rgb(0.3, 1.0, 0.45) } else { YELLOW.scale(0.4 + 0.4 * pulse(t, 5.0, 0.0)) };
                    p::draw_aabb(v + Vec3::new(a.cos() * 3.6, 0.0, a.sin() * 3.6), Vec3::new(0.5, 0.1, 0.5), col, Mat::Glow);
                }
            } else {
                for i in 0..20 {
                    let run = (t * 1.5 + i as f32 / 20.0 * 4.0).fract();
                    let (red, blue) = police_lights(t);
                    p::draw_aabb(c + Vec3::new(30.0 - i as f32 * 3.2, 0.06, 0.0), Vec3::new(1.4, 0.08, 0.3), neon(4).scale(1.0 - run * 0.7), Mat::Glow);
                    p::draw_aabb(c + Vec3::new(30.0 - i as f32 * 3.2, 9.0, if i % 2 == 0 { -6.0 } else { 6.0 }), Vec3::new(0.8, 0.3, 0.8), if i % 4 < 2 { red } else { blue }, Mat::Glow);
                }
            }
        }
        St::Dance { tile, beat, beat_len } => {
            if a.phase != Phase::Play {
                return;
            }
            let l = act::dance_tile_local(tile.0, tile.1);
            let urgent = (*beat / beat_len).clamp(0.0, 1.0);
            let col = YELLOW.lerp(RED, 1.0 - urgent).lerp(WHITE, 0.3 * pulse(t, 14.0, 0.0));
            p::draw_aabb(c + Vec3::new(l.x, 0.06, l.y), Vec3::new(3.4, 0.1, 3.4), col, Mat::Glow);
            p::draw_aabb(c + Vec3::new(l.x, 5.5, l.y), Vec3::new(0.25 + urgent * 0.6, 11.0, 0.25 + urgent * 0.6), col.scale(0.6), Mat::Glow);
            // A shrinking frame shows how much of the beat is left.
            let w = 3.4 * urgent;
            for s in [-1.0f32, 1.0] {
                p::draw_aabb(c + Vec3::new(l.x + s * w * 0.5, 0.15, l.y), Vec3::new(0.12, 0.12, w), WHITE, Mat::Glow);
                p::draw_aabb(c + Vec3::new(l.x, 0.15, l.y + s * w * 0.5), Vec3::new(w, 0.12, 0.12), WHITE, Mat::Glow);
            }
        }
        St::Gallery { targets, .. } => {
            for tg in targets {
                let pos = act::target_pos(tg);
                let k = tg.hit.map_or(1.0, |h| (1.0 - h * 2.5).max(0.05));
                let base = pos - Y * 0.85;
                p::draw_aabb(base + Y * (0.4 * k), Vec3::new(0.1, 0.8 * k, 0.1), Color::rgb(0.4, 0.4, 0.45), Mat::Lit);
                let head = base + Y * (1.2 * k);
                let m = Mat3::IDENTITY;
                if tg.zombie {
                    p::draw_box(head - Y * 0.15 * k, Vec3::new(0.12, 0.9 * k, 1.2), &m, Color::rgb(0.2, 0.55, 0.15), Mat::Lit);
                    p::draw_blob(head + Y * 0.45 * k, Vec3::new(0.1, 0.5 * k, 0.5), &m, LIME, Mat::Lit);
                    for s in [-1.0f32, 1.0] {
                        p::draw_aabb(head + Vec3::new(-0.1, 0.55 * k, s * 0.17), Vec3::new(0.04, 0.12 * k, 0.12), RED, Mat::Glow);
                    }
                } else {
                    p::draw_box(head - Y * 0.15 * k, Vec3::new(0.12, 0.9 * k, 1.2), &m, BLUE, Mat::Lit);
                    p::draw_blob(head + Y * 0.45 * k, Vec3::new(0.1, 0.5 * k, 0.5), &m, WHITE, Mat::Lit);
                    p::draw_blob(head + Vec3::new(-0.12, 0.42 * k, 0.0), Vec3::new(0.12, 0.14 * k, 0.14), &m, RED, Mat::Lit);
                    for s in [-1.0f32, 1.0] {
                        p::draw_blob(head + Vec3::new(0.0, 0.75 * k, s * 0.35), Vec3::new(0.12, 0.22 * k, 0.22), &m, neon(2), Mat::Lit);
                    }
                }
                // A target ring.
                if tg.hit.is_none() {
                    p::draw_aabb(head + Vec3::new(-0.12, 0.05, 0.0), Vec3::new(0.03, 0.3, 0.3), YELLOW, Mat::Glow);
                }
            }
        }
        St::Barista { order, cup, .. } => {
            let counter = c + Vec3::new(interior::COFFEE_COUNTER.x, 0.0, interior::COFFEE_COUNTER.y);
            draw_customer(counter + Vec3::new(1.6, 0.0, 0.0), PI, t);
            if a.phase != Phase::Play {
                return;
            }
            let steps = act::RECIPES[*order].1;
            // The cup on the counter, filled in layers.
            let cup_at = counter + Vec3::new(-0.2, 1.15, -1.0);
            p::draw_aabb(cup_at + Y * 0.25, Vec3::new(0.4, 0.5, 0.4), WHITE, Mat::Lit);
            for (i, s) in cup.iter().enumerate() {
                p::draw_aabb(cup_at + Y * (0.08 + i as f32 * 0.12), Vec3::new(0.42, 0.11, 0.42), station_color(*s), Mat::Lit);
            }
            // A light beam over where to go next.
            let next = if cup.len() < steps.len() { at(act::station_spot(steps[cup.len()]), 0.0) } else { at(act::serve_spot(), 0.0) };
            let k = 0.5 + 0.5 * pulse(t, 6.0, 0.0);
            p::draw_aabb(next + Y * 5.0, Vec3::new(0.4, 10.0, 0.4), YELLOW.scale(k), Mat::Glow);
            p::draw_aabb(next + Y * 0.05, Vec3::new(2.0, 0.05, 2.0), YELLOW.scale(0.4 + 0.4 * k), Mat::Glow);
        }
        St::Bowling { ball, pins, .. } => {
            for pin in pins {
                let yaw = if pin.down { pin.fall_yaw } else { 0.0 };
                draw_pin(at(pin.pos, 0.0), yaw, pin.fall);
            }
            if let Some(b) = ball {
                let m = Mat3::from_yaw(b.vel.y.atan2(b.vel.x)).mul(&Mat3::rot_z(-b.spin));
                p::draw_blob(at(b.pos, act::BALL_R), Vec3::new(act::BALL_R, act::BALL_R, act::BALL_R), &m, Color::rgb(0.2, 0.1, 0.7), Mat::Lit);
                p::draw_blob(at(b.pos, act::BALL_R) + m.mul_vec(Vec3::new(0.0, act::BALL_R * 0.8, 0.0)), Vec3::new(0.06, 0.06, 0.06), &m, neon(0), Mat::Glow);
            }
        }
        St::Tokens { tokens } => {
            for (i, (pos, got)) in tokens.iter().enumerate() {
                if *got {
                    continue;
                }
                let m = Mat3::from_yaw(t * 3.0 + i as f32);
                let bob = 1.3 + 0.2 * (t * 2.5 + i as f32).sin();
                p::draw_box(at(*pos, bob), Vec3::new(0.9, 0.9, 0.15), &m, YELLOW, Mat::Glow);
                p::draw_box(at(*pos, bob), Vec3::new(0.4, 0.4, 0.2), &m, Color::rgb(1.0, 0.55, 0.1), Mat::Glow);
                p::draw_aabb(at(*pos, 4.0), Vec3::new(0.12, 8.0, 0.12), YELLOW.scale(0.35), Mat::Glow);
            }
        }
        St::Lasers { beams, .. } => {
            for b in beams {
                if b.z1 <= b.z0 {
                    continue;
                }
                let (z0, z1) = (c.z + b.z0, c.z + b.z1);
                let x = c.x + b.x;
                let ys: &[f32] = if b.low { &[0.35] } else { &[0.35, 1.0, 1.65, 2.3] };
                let col = if b.on { Color::rgb(1.0, 0.1, 0.15).scale(0.8 + 0.2 * pulse(t, 20.0, b.x)) } else { Color::rgb(0.3, 0.05, 0.08) };
                let th = if b.on { 0.07 } else { 0.025 };
                for y in ys {
                    beam(Vec3::new(x, *y, z0), Vec3::new(x, *y, z1), th, col);
                }
                // Emitters on the wall ends.
                for z in [z0, z1] {
                    p::draw_aabb(Vec3::new(x, 1.3, z), Vec3::new(0.3, 2.6, 0.3), Color::rgb(0.25, 0.25, 0.3), Mat::Lit);
                }
            }
        }
        St::Donuts { donuts, .. } => {
            for d in donuts {
                // Shadow grows as it falls.
                let k = (1.0 - d.y / 10.5).clamp(0.1, 1.0);
                p::draw_aabb(at(d.pos, 0.03), Vec3::new(1.6 * k, 0.02, 1.6 * k), Color::rgb(0.1, 0.05, 0.1), Mat::Lit);
                let m = Mat3::from_yaw(d.spin);
                let (dough, icing) = if d.burnt { (Color::rgb(0.12, 0.07, 0.04), Color::rgb(0.05, 0.04, 0.03)) } else { (Color::rgb(0.85, 0.6, 0.3), Color::rgb(1.0, 0.5, 0.75)) };
                for i in 0..8 {
                    let ang = i as f32 * TAU / 8.0;
                    let o = m.mul_vec(Vec3::new(ang.cos() * 0.45, 0.0, ang.sin() * 0.45));
                    p::draw_blob(at(d.pos, d.y) + o, Vec3::new(0.25, 0.18, 0.25), &m, dough, Mat::Lit);
                    p::draw_blob(at(d.pos, d.y + 0.1) + o, Vec3::new(0.22, 0.08, 0.22), &m, icing, Mat::Lit);
                }
                if d.burnt {
                    p::draw_ball(at(d.pos, d.y + 0.7 + (t * 3.0).sin() * 0.1), 0.35, Color::rgb(0.25, 0.25, 0.25));
                } else {
                    for i in 0..5 {
                        let ang = i as f32 * 1.3 + d.spin;
                        p::draw_aabb(at(d.pos, d.y + 0.2) + Vec3::new(ang.cos() * 0.45, 0.0, ang.sin() * 0.45), Vec3::new(0.12, 0.05, 0.05), neon(i), Mat::Glow);
                    }
                }
            }
        }
        St::Bells { .. } => {} // drawn with the chapel
        St::Balloons { balloons, .. } => {
            for b in balloons {
                let c3 = act::balloon_pos(b);
                let col = if b.bomb { Color::rgb(0.08, 0.06, 0.1) } else { neon(b.col).lerp(WHITE, 0.15) };
                p::draw_blob(c3, Vec3::new(act::BALLOON_R * 0.85, act::BALLOON_R, act::BALLOON_R * 0.85), &Mat3::IDENTITY, col, Mat::Lit);
                p::draw_blob(c3 + Vec3::new(0.2, 0.3, -0.2), Vec3::new(0.12, 0.18, 0.12), &Mat3::IDENTITY, WHITE.lerp(col, 0.4), Mat::Glow);
                beam(c3 - Y * act::BALLOON_R, c3 - Y * (act::BALLOON_R + 1.4), 0.02, WHITE);
                if b.bomb {
                    // A skull: two eyes.
                    for s in [-1.0f32, 1.0] {
                        p::draw_ball(c3 + Vec3::new(-0.62, 0.15, s * 0.22), 0.1, WHITE);
                    }
                    p::draw_ball(c3 + Vec3::new(0.0, act::BALLOON_R + 0.1, 0.0), 0.12, Color::rgb(1.0, 0.5, 0.1));
                }
            }
        }
        St::Chickens { birds } => {
            for b in birds.iter().filter(|b| !b.caught) {
                let yaw = if b.vel.len() > 0.2 { b.vel.y.atan2(b.vel.x) } else { 0.0 };
                let m = Mat3::from_yaw(yaw);
                let hop = (b.flap.sin().abs()) * 0.15 * (b.vel.len() / 6.0).min(1.0);
                let o = at(b.pos, hop);
                let part = |l: Vec3, r: Vec3, col: Color| p::draw_blob(o + m.mul_vec(l), r, &m, col, Mat::Lit);
                let yel = Color::rgb(1.0, 0.9, 0.3);
                part(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.4, 0.3, 0.28), yel);
                part(Vec3::new(0.32, 0.85, 0.0), Vec3::new(0.16, 0.22, 0.14), yel);
                part(Vec3::new(0.32, 1.08, 0.0), Vec3::new(0.1, 0.08, 0.04), RED);
                part(Vec3::new(0.5, 0.86, 0.0), Vec3::new(0.1, 0.04, 0.05), Color::rgb(1.0, 0.5, 0.1));
                let wing = b.flap.sin() * 0.5;
                for s in [-1.0f32, 1.0] {
                    let wm = m.mul(&Mat3::rot_x(s * wing));
                    p::draw_blob(o + m.mul_vec(Vec3::new(-0.05, 0.55, s * 0.28)), Vec3::new(0.25, 0.08, 0.18), &wm, yel.scale(0.9), Mat::Lit);
                    part(Vec3::new(0.0, 0.12, s * 0.1), Vec3::new(0.03, 0.15, 0.03), Color::rgb(1.0, 0.5, 0.1));
                }
            }
        }
    }
}

// ============================================================== ground ===

fn draw_ground(cam_x: f32) {
    // --- Parking lot: 4x4 asphalt tiles (tiles keep vertex-fog accurate).
    let (lx0, lx1) = (world::LOT_MIN_X, world::STRIP_START);
    let (tw, td) = ((lx1 - lx0) / 4.0, 2.0 * world::LOT_HALF_Z / 4.0);
    for ix in 0..4 {
        for iz in 0..4 {
            let shade = if (ix + iz) % 2 == 0 { 0.19 } else { 0.21 };
            let c = Color::rgb(shade, shade, shade + 0.04);
            let cx = lx0 + tw * (ix as f32 + 0.5);
            let cz = -world::LOT_HALF_Z + td * (iz as f32 + 0.5);
            p::draw_aabb(Vec3::new(cx, -0.05, cz), Vec3::new(tw, 0.1, td), c, Mat::Of(Tex::Asphalt));
        }
    }
    // Painted bay lines along the north and south edges + a dashed centre aisle.
    let line = Color::rgb(0.9, 0.85, 0.5);
    for k in 0..10 {
        let x = -41.0 + k as f32 * 5.5;
        for zc in [-25.5, 25.5] {
            p::draw_aabb(Vec3::new(x, 0.01, zc), Vec3::new(0.14, 0.02, 7.0), line, Mat::Lit);
        }
    }
    for k in 0..9 {
        p::draw_aabb(Vec3::new(-40.0 + k as f32 * 7.0, 0.01, 0.0), Vec3::new(3.0, 0.02, 0.2), Color::rgb(0.8, 0.8, 0.85), Mat::Lit);
    }

    // --- The Strip: 8 m tiles laid along the (curving) centre line. Each tile
    // is a rotated box, slightly longer than its pitch so bends leave no gaps.
    let tile = 8.0;
    let reach = 250.0;
    let end_x = world::FINISH_X + 40.0;
    let first = (((cam_x - reach).max(world::STRIP_START - 12.0)) / tile).floor() as i32;
    let last = (((cam_x + reach).min(end_x)) / tile).ceil() as i32;
    for k in first..last {
        let x0 = k as f32 * tile;
        let xm = x0 + tile * 0.5;
        if xm < world::STRIP_START - 12.0 {
            continue;
        }
        let yaw = world::road_yaw(xm);
        let m = Mat3::from_yaw(yaw);
        let c = world::road_point(xm, 0.0);
        let fwd = Vec2::from_yaw(yaw);
        let right = fwd.right_of();
        // Point `a` along the road and `b` to the right of the centre line.
        let at = |a: f32, y: f32, b: f32| {
            let q = c + fwd * a + right * b;
            Vec3::new(q.x, y, q.y)
        };
        let len = tile + 0.8;
        p::draw_box(at(0.0, -0.05, 0.0), Vec3::new(len, 0.1, 26.0), &m, Color::rgb(0.17, 0.17, 0.20), Mat::Of(Tex::Asphalt));
        for s in [-1.0f32, 1.0] {
            p::draw_box(at(0.0, -0.03, s * 16.0), Vec3::new(len, 0.14, 6.0), &m, Color::rgb(0.36, 0.33, 0.40), Mat::Of(Tex::Pavement));
            let edge = if s > 0.0 { neon(1) } else { neon(0) };
            p::draw_box(at(0.0, 0.05, s * 13.0), Vec3::new(len, 0.05, 0.3), &m, edge, Mat::Glow);
            p::draw_box(at(0.0, 0.01, s * 0.3), Vec3::new(len, 0.02, 0.12), &m, YELLOW, Mat::Lit);
            p::draw_box(at(0.0, 0.01, s * 6.5), Vec3::new(4.0, 0.02, 0.2), &m, WHITE, Mat::Lit);
        }
    }
}

// ================================================================ ramps ===

/// Jump ramps: a glowing wedge with chevrons, two tall beacons so you can
/// see it coming, and a mint-green LANDING ZONE of striped bars past the end.
fn draw_ramps(w: &World, cam_x: f32, t: f32) {
    for (i, r) in w.ramps.iter().enumerate() {
        if (r.x0 - cam_x).abs() > 330.0 {
            continue;
        }
        let ang = (r.h / r.len).atan();
        let m = Mat3::rot_z(ang);
        let slab_len = (r.len * r.len + r.h * r.h).sqrt();
        let nrm = Vec3::new(-ang.sin(), ang.cos(), 0.0);
        let mid = Vec3::new(r.x0 + r.len * 0.5, r.h * 0.5, 0.0);
        let accent = neon(i + 3);
        // Surface slab + glowing rails.
        p::draw_box(mid - nrm * 0.2, Vec3::new(slab_len, 0.4, r.half_w * 2.0), &m, Color::rgb(0.22, 0.16, 0.34), Mat::Of(Tex::Metal));
        for s in [-1.0f32, 1.0] {
            p::draw_box(mid + nrm * 0.1 + Vec3::new(0.0, 0.0, s * (r.half_w - 0.12)), Vec3::new(slab_len, 0.14, 0.26), &m, accent, Mat::Glow);
        }
        // Chevron bars marching up the slope.
        for j in 0..5 {
            let u = (j as f32 + 0.6) / 5.2;
            let glow = pulse(t, 6.0, -(j as f32) * 0.9);
            let pos = Vec3::new(r.x0 + r.len * u, r.h * u, 0.0) + nrm * 0.07;
            p::draw_box(pos, Vec3::new(0.7, 0.06, r.half_w * 1.5), &m, YELLOW.scale(0.35 + 0.65 * glow), Mat::Glow);
        }
        // Solid fill under the slab (stepped, kept just inside the slab's width).
        let n = 8;
        for j in 0..n {
            let top = r.h * j as f32 / n as f32;
            if top > 0.1 {
                let sx = r.x0 + r.len * (j as f32 + 0.5) / n as f32;
                p::draw_aabb(Vec3::new(sx, top * 0.5, 0.0), Vec3::new(r.len / n as f32, top, r.half_w * 2.0 - 0.15), Color::rgb(0.14, 0.1, 0.22), Mat::Of(Tex::Metal));
            }
        }
        // Tall beacons at the entrance.
        for s in [-1.0f32, 1.0] {
            let k = 0.55 + 0.45 * pulse(t, 3.0, s);
            p::draw_aabb(Vec3::new(r.x0 - 2.0, 7.0, s * (r.half_w + 2.0)), Vec3::new(0.5, 14.0, 0.5), Color::rgb(1.0, 0.55, 0.1).scale(k), Mat::Glow);
        }
        // Landing zone: striped pad with edge lines.
        let pad0 = r.x0 + r.len + 10.0;
        for j in 0..9 {
            let g = pulse(t, 4.0, j as f32 * -0.7);
            p::draw_aabb(Vec3::new(pad0 + j as f32 * 5.5, 0.03, 0.0), Vec3::new(1.2, 0.03, 18.0), Color::rgb(0.2, 1.0, 0.5).scale(0.3 + 0.5 * g), Mat::Glow);
        }
        for s in [-1.0f32, 1.0] {
            p::draw_aabb(Vec3::new(pad0 + 22.0, 0.03, s * 9.0), Vec3::new(50.0, 0.03, 0.25), Color::rgb(0.2, 1.0, 0.5), Mat::Glow);
        }
    }
}

/// Low concrete perimeter around the parking lot with a glowing cap.
fn draw_lot_walls(w: &World) {
    for o in &w.lot_walls {
        let size = Vec3::new(o.half.x * 2.0, o.height, o.half.y * 2.0);
        let c = Vec3::from_xz(o.center, o.height * 0.5);
        p::draw_aabb(c, size, Color::rgb(0.34, 0.31, 0.42), Mat::Of(Tex::Concrete));
        p::draw_aabb(Vec3::new(c.x, o.height + 0.08, c.z), Vec3::new(size.x + 0.1, 0.16, size.z + 0.1), neon(0), Mat::Glow);
    }
}

// ============================================================ buildings ===

fn draw_buildings(w: &World, cam: Vec3, t: f32) {
    for (bi, b) in w.buildings.iter().enumerate() {
        let dx = (b.pos.x - cam.x).abs();
        if dx > 340.0 {
            continue;
        }
        draw_building(b, bi, dx < 150.0, t);
    }
}

fn draw_building(b: &Building, bi: usize, detailed: bool, t: f32) {
    let [sx, h, sz] = b.size;
    // Facade frame: local x runs along the facade, local z points out toward the road.
    let n = Vec3::new(b.front.x, 0.0, b.front.y);
    let u = Vec3::new(-b.front.y, 0.0, b.front.x);
    let (width, depth) = (sx, sz);
    let face = Vec3::new(b.pos.x, 0.0, b.pos.y) + n * (depth * 0.5);
    let m = Mat3 { x: u, y: Y, z: n };
    // Glass towers, brick blocks and concrete ones.
    let (body, skin) = match (b.style >> 14) % 4 {
        0 => (b.body.lerp(Color::rgb(0.42, 0.20, 0.17), 0.65), Tex::Brick),
        1 => (b.body.lerp(Color::rgb(0.36, 0.34, 0.40), 0.6), Tex::Concrete),
        _ => (b.body.lerp(Color::rgb(0.10, 0.16, 0.28), 0.5), Tex::Glass),
    };
    p::draw_box(Vec3::new(b.pos.x, h * 0.5, b.pos.y), Vec3::new(width, h, depth), &m, body, Mat::Of(skin));
    // Place a box at (along facade, height, out from facade).
    let put = |a: f32, y: f32, o: f32, size: Vec3, col: Color, mat: Mat| {
        p::draw_box(face + u * a + Y * y + n * o, size, &m, col, mat);
    };
    let na = neon(b.neon_a);
    let nb = neon(b.neon_b);

    // The neon lights up the pavement, the road and the wall it hangs on.
    if detailed {
        for s in [-1.0f32, 1.0] {
            p::add_light(face + u * (s * width * 0.45) + Y * 3.5 + n * 2.0, 13.0, na.scale(0.75));
        }
        p::add_light(face + Y * (h * 0.62).max(7.0).min(h - 3.0) + n * 5.0, 20.0, nb.scale(0.7));
    }
    // Neon corner columns and rooftop edge.
    for s in [-1.0f32, 1.0] {
        put(s * (width * 0.5 - 0.35), h * 0.5, 0.2, Vec3::new(0.5, h, 0.4), na, Mat::Glow);
    }
    put(0.0, h - 0.25, 0.25, Vec3::new(width, 0.5, 0.5), nb, Mat::Glow);

    // Big glowing sign: outer neon box, dark inner panel, glowing "letters".
    if width > 13.0 {
        let sy = (h * 0.62).max(7.0).min(h - 3.0);
        let flicker = if (b.style >> 5) & 1 == 1 { 0.75 + 0.25 * pulse(t, 7.0 + bi as f32, bi as f32) } else { 1.0 };
        put(0.0, sy, 0.45, Vec3::new(width * 0.72, 3.6, 0.7), na.scale(flicker), Mat::Glow);
        put(0.0, sy, 0.85, Vec3::new(width * 0.66, 2.6, 0.2), Color::rgb(0.04, 0.02, 0.09), Mat::Lit);
        let letters = 3 + (b.style as usize % 3);
        for i in 0..letters {
            let a = (i as f32 - (letters as f32 - 1.0) * 0.5) * width * 0.11;
            let lh = 1.3 + ((b.style >> (8 + i)) & 1) as f32 * 0.6;
            put(a, sy, 1.0, Vec3::new(width * 0.06, lh, 0.15), nb.scale(flicker), Mat::Glow);
        }
    }

    if !detailed {
        return;
    }
    // Lit window rows (about half of them are on).
    let mut row = 0;
    let mut y = 4.5;
    while y < h - 3.0 {
        if (b.style >> (row % 20)) & 1 == 1 {
            let c = if row % 3 == 0 { Color::rgb(1.0, 0.85, 0.5) } else { Color::rgb(0.55, 0.8, 1.0) };
            put(0.0, y, 0.06, Vec3::new(width * 0.82, 0.8, 0.12), c.scale(0.9), Mat::Glow);
        }
        row += 1;
        y += 3.6;
    }
    // Optional rooftop extras and a vertical blade sign.
    if (b.style >> 20) & 1 == 1 {
        put(-width * 0.5 + 1.0, h * 0.35 + 3.0, 1.6, Vec3::new(0.6, 7.0, 3.0), nb, Mat::Glow);
    }
    if (b.style >> 21) & 1 == 1 {
        p::draw_ball(Vec3::new(b.pos.x, h + width * 0.12, b.pos.y), width * 0.25, na.scale(0.55));
    }
    if (b.style >> 22) & 1 == 1 {
        p::draw_aabb(Vec3::new(b.pos.x, h + 6.0, b.pos.y), Vec3::new(0.8, 12.0, 0.8), nb, Mat::Glow);
    }
}

// ================================================================ props ===

fn draw_props(w: &World, cam: Vec3, t: f32) {
    for (i, pr) in w.props.iter().enumerate() {
        if (pr.pos.x - cam.x).abs() > 300.0 {
            continue;
        }
        match pr.kind {
            PropKind::Streetlight => draw_streetlight(pr),
            PropKind::Palm => draw_palm(pr),
            PropKind::Barrier => draw_barrier(pr, t, i),
            PropKind::TrafficBox => draw_traffic_box(pr, t, i),
            PropKind::Van => draw_van(pr),
        }
    }
}

fn draw_streetlight(pr: &Prop) {
    let m = Mat3::from_yaw(pr.yaw);
    let base = Vec3::from_xz(pr.pos, 0.0);
    let at = |l: Vec3| base + m.mul_vec(l);
    let dark = Color::rgb(0.2, 0.2, 0.28);
    p::draw_box(at(Vec3::new(0.0, 3.5, 0.0)), Vec3::new(0.25, 7.0, 0.25), &m, dark, Mat::Of(Tex::Metal));
    p::draw_box(at(Vec3::new(1.2, 6.9, 0.0)), Vec3::new(2.4, 0.18, 0.18), &m, dark, Mat::Of(Tex::Metal));
    p::draw_blob(at(Vec3::new(2.3, 6.78, 0.0)), Vec3::new(0.5, 0.17, 0.32), &m, pr.color, Mat::Glow);
    p::add_light(at(Vec3::new(2.4, 6.2, 0.0)), 15.0, pr.color.lerp(Color::rgb(1.0, 0.85, 0.6), 0.6).scale(0.95));
}

fn draw_palm(pr: &Prop) {
    let lean = Vec2::from_yaw(pr.yaw) * 0.18;
    let mut top = Vec3::from_xz(pr.pos, 0.0);
    for k in 0..5 {
        let kf = k as f32;
        let c = Vec3::new(pr.pos.x + lean.x * kf * kf * 0.25, 0.65 + kf * 1.25, pr.pos.y + lean.y * kf * kf * 0.25);
        let wdt = 0.55 - kf * 0.05;
        let shade = if k % 2 == 0 { 0.42 } else { 0.34 };
        p::draw_blob(c, Vec3::new(wdt * 0.55, 0.72, wdt * 0.55), &Mat3::IDENTITY, Color::rgb(shade, shade * 0.62, 0.17), Mat::Lit);
        top = c + Y * 0.65;
    }
    for j in 0..7 {
        let a = pr.yaw + j as f32 * TAU / 7.0;
        let m = Mat3::rot_y(-a).mul(&Mat3::rot_z(-0.5));
        let center = top + m.mul_vec(Vec3::new(1.65, 0.0, 0.0));
        let g = 0.55 + 0.15 * (j % 2) as f32;
        p::draw_blob(center, Vec3::new(1.7, 0.09, 0.5), &m, Color::rgb(0.08, g, 0.3), Mat::Lit);
    }
}

fn draw_barrier(pr: &Prop, t: f32, i: usize) {
    let m = Mat3::from_yaw(pr.yaw);
    let base = Vec3::from_xz(pr.pos, 0.0);
    for k in 0..5 {
        let col = if k % 2 == 0 { RED } else { WHITE };
        p::draw_box(base + m.mul_vec(Vec3::new(0.0, 0.45, (k as f32 - 2.0) * 0.68)), Vec3::new(0.8, 0.9, 0.67), &m, col, Mat::Of(Tex::Concrete));
    }
    let on = pulse(t, 6.0, i as f32) > 0.5;
    let c = if on { Color::rgb(1.0, 0.6, 0.1) } else { Color::rgb(0.4, 0.2, 0.05) };
    p::draw_box(base + m.mul_vec(Vec3::new(0.0, 1.05, 0.0)), Vec3::new(0.3, 0.2, 0.3), &m, c, Mat::Glow);
}

fn draw_traffic_box(pr: &Prop, t: f32, i: usize) {
    let m = Mat3::from_yaw(pr.yaw);
    let base = Vec3::from_xz(pr.pos, 0.0);
    let put = |l: Vec3, s: Vec3, c: Color, mat: Mat| p::draw_box(base + m.mul_vec(l), s, &m, c, mat);
    put(Vec3::new(0.0, 0.8, 0.0), Vec3::new(1.4, 1.6, 1.4), pr.color, Mat::Of(Tex::Metal));
    put(Vec3::new(0.72, 0.9, 0.0), Vec3::new(0.05, 1.1, 1.0), Color::rgb(0.25, 0.28, 0.33), Mat::Of(Tex::Metal));
    put(Vec3::new(0.75, 1.1, 0.0), Vec3::new(0.04, 0.4, 0.6), neon(1), Mat::Glow);
    let c = if pulse(t, 2.0, i as f32 * 1.3) > 0.5 { Color::rgb(1.0, 0.15, 0.15) } else { Color::rgb(0.2, 1.0, 0.3) };
    put(Vec3::new(0.0, 1.72, 0.0), Vec3::new(0.5, 0.25, 0.5), c, Mat::Glow);
}

fn draw_van(pr: &Prop) {
    let m = Mat3::from_yaw(pr.yaw);
    let base = Vec3::from_xz(pr.pos, 0.0);
    p::draw_shadow(base, pr.yaw, 3.6, 2.0);
    let put = |l: Vec3, s: Vec3, c: Color, mat: Mat| p::draw_box(base + m.mul_vec(l), s, &m, c, mat);
    put(Vec3::new(0.0, 0.5, 0.0), Vec3::new(5.2, 0.5, 2.2), Color::rgb(0.12, 0.12, 0.15), Mat::Of(Tex::Paint));
    put(Vec3::new(-0.9, 1.65, 0.0), Vec3::new(3.4, 1.9, 2.3), Color::rgb(0.85, 0.85, 0.92), Mat::Of(Tex::Paint));
    put(Vec3::new(-0.9, 1.45, 0.0), Vec3::new(3.42, 0.28, 2.34), pr.color, Mat::Glow);
    put(Vec3::new(1.75, 1.25, 0.0), Vec3::new(1.7, 1.5, 2.3), pr.color.scale(0.8), Mat::Of(Tex::Paint));
    put(Vec3::new(2.58, 1.55, 0.0), Vec3::new(0.12, 0.7, 1.9), Color::rgb(0.1, 0.2, 0.32), Mat::Of(Tex::Paint));
    for (x, z) in [(1.7, 1.15), (1.7, -1.15), (-1.7, 1.15), (-1.7, -1.15)] {
        put(Vec3::new(x, 0.45, z), Vec3::new(0.9, 0.9, 0.3), Color::rgb(0.07, 0.07, 0.09), Mat::Of(Tex::Paint));
    }
    for z in [-0.8, 0.8] {
        put(Vec3::new(-2.62, 1.0, z), Vec3::new(0.1, 0.3, 0.3), Color::rgb(1.0, 0.1, 0.1), Mat::Glow);
    }
}

fn draw_finish_arch(cam_x: f32, t: f32) {
    let fx = world::FINISH_X;
    if (fx - cam_x).abs() > 380.0 {
        return;
    }
    for s in [-1.0f32, 1.0] {
        p::draw_aabb(Vec3::new(fx, 8.0, s * 14.5), Vec3::new(2.2, 16.0, 2.2), Color::rgb(0.9, 0.9, 0.95), Mat::Of(Tex::Marble));
        p::draw_aabb(Vec3::new(fx - 1.2, 8.0, s * 14.5), Vec3::new(0.4, 16.0, 0.8), neon(if s > 0.0 { 0 } else { 1 }), Mat::Glow);
        let beam_c = neon(if s > 0.0 { 1 } else { 0 }).scale(0.55 + 0.35 * pulse(t, 3.0, s));
        p::draw_aabb(Vec3::new(fx, 38.0, s * 14.5), Vec3::new(0.7, 44.0, 0.7), beam_c, Mat::Glow);
    }
    for k in 0..14 {
        let z = -14.7 + 1.05 + k as f32 * 2.1;
        let c = if k % 2 == 0 { WHITE } else { neon(0) };
        p::draw_aabb(Vec3::new(fx, 14.5, z), Vec3::new(2.4, 3.0, 2.1), c, Mat::Glow);
    }
    p::draw_aabb(Vec3::new(fx, 17.2, 0.0), Vec3::new(1.6, 2.0, 30.0), neon(1).scale(0.6 + 0.4 * pulse(t, 4.0, 0.0)), Mat::Glow);
    p::add_light(Vec3::new(fx - 3.0, 11.0, 0.0), 26.0, neon(0));
    // Checkered finish line on the road.
    for k in 0..13 {
        for r in 0..2 {
            if (k + r) % 2 == 0 {
                p::draw_aabb(Vec3::new(fx - 1.0 + r as f32 * 2.0, 0.05, -12.0 + k as f32 * 2.0), Vec3::new(2.0, 0.04, 2.0), WHITE, Mat::Glow);
            }
        }
    }
}

// ================================================================= cars ===

/// A car's origin and orientation: heading, tipped nose-up by its pitch, lifted by its height.
fn car_frame(c: &Car) -> (Vec3, Mat3) {
    (Vec3::from_xz(c.pos, c.y), Mat3::from_yaw(c.yaw).mul(&Mat3::rot_z(c.pitch)))
}

fn draw_car(c: &Car, driven: bool, t: f32) {
    let (base, m) = car_frame(c);
    let put = |l: Vec3, s: Vec3, col: Color, mat: Mat| p::draw_box(base + m.mul_vec(l), s, &m, col, mat);
    let body = c.color;
    p::draw_shadow(Vec3::from_xz(c.pos, 0.0), c.yaw, 3.2, 1.9);
    if driven {
        // Headlights.
        p::add_light(base + m.mul_vec(Vec3::new(9.0, 1.6, 0.0)), 13.0, Color::rgb(1.0, 0.95, 0.75).scale(0.9));
    } else {
        p::add_light(base + m.mul_vec(Vec3::new(0.0, 0.3, 0.0)), 4.5, body.lerp(WHITE, 0.3).scale(0.8));
    }
    let dark = Color::rgb(0.07, 0.07, 0.09);

    put(Vec3::new(0.45, 0.65, 0.0), Vec3::new(3.5, 0.75, 2.0), body, Mat::Of(Tex::Paint));
    // Rear trunk bin: floor + side walls so the inside is visible when the lid opens.
    put(Vec3::new(-1.75, 0.5, 0.0), Vec3::new(0.9, 0.35, 2.0), body.scale(0.7), Mat::Of(Tex::Paint));
    for z in [-0.95, 0.95] {
        put(Vec3::new(-1.75, 0.85, z), Vec3::new(0.9, 0.4, 0.12), body, Mat::Of(Tex::Paint));
    }
    // Closed trunk lid.
    put(Vec3::new(-1.75, 1.03, 0.0), Vec3::new(0.9, 0.07, 2.0), body, Mat::Of(Tex::Paint));

    if !driven {
        // Cabin: glass block + roof. Skipped while driving so we can see out.
        let blob = |l: Vec3, r: Vec3, col: Color| p::draw_blob(base + m.mul_vec(l), r, &m, col, Mat::Of(Tex::Paint));
        blob(Vec3::new(-0.2, 1.36, 0.0), Vec3::new(1.3, 0.42, 0.93), Color::rgb(0.12, 0.2, 0.32));
        blob(Vec3::new(-0.2, 1.66, 0.0), Vec3::new(1.15, 0.16, 0.86), body);
    }
    // Door handle on the driver side (left, -Z) so you can see where to stand.
    put(Vec3::new(0.4, 0.95, -1.03), Vec3::new(0.3, 0.06, 0.05), YELLOW, Mat::Glow);

    // Bumpers, lights, neon underglow.
    put(Vec3::new(2.22, 0.45, 0.0), Vec3::new(0.2, 0.3, 2.05), dark, Mat::Lit);
    put(Vec3::new(-2.22, 0.45, 0.0), Vec3::new(0.2, 0.3, 2.05), dark, Mat::Lit);
    for z in [-0.7, 0.7] {
        put(Vec3::new(2.22, 0.78, z), Vec3::new(0.1, 0.22, 0.4), Color::rgb(1.0, 0.95, 0.7), Mat::Glow);
        put(Vec3::new(-2.22, 0.78, z), Vec3::new(0.1, 0.2, 0.4), Color::rgb(1.0, 0.1, 0.1), Mat::Glow);
    }
    put(Vec3::new(0.0, 0.12, 0.0), Vec3::new(3.9, 0.04, 1.7), body.lerp(WHITE, 0.3), Mat::Glow);

    // Wheels (front pair steers).
    for (x, z, front) in [(1.4, 0.95, true), (1.4, -0.95, true), (-1.4, 0.95, false), (-1.4, -0.95, false)] {
        let wm = if front { m.mul(&Mat3::rot_y(-c.steer * 0.45)) } else { m };
        let spin = Mat3::rot_z(-c.wheel_spin / 0.35);
        let wm2 = wm.mul(&spin);
        let wc = base + m.mul_vec(Vec3::new(x, 0.35, z));
        p::draw_blob(wc, Vec3::new(0.38, 0.38, 0.17), &wm2, dark, Mat::Lit);
        p::draw_box(wc + wm.mul_vec(Vec3::new(0.0, 0.0, z.signum() * 0.16)), Vec3::new(0.3, 0.3, 0.06), &wm2, YELLOW, Mat::Of(Tex::Paint));
    }

    // Turbo flames out of the back.
    if c.turbo_on {
        for z in [-0.6f32, 0.6] {
            let fl = 1.0 + 0.7 * pulse(t, 45.0, z * 3.0);
            put(Vec3::new(-2.35 - fl * 0.5, 0.5, z), Vec3::new(fl, 0.26, 0.26), Color::rgb(1.0, 0.45, 0.1), Mat::Glow);
            put(Vec3::new(-2.3 - fl * 0.3, 0.5, z), Vec3::new(fl * 0.6, 0.12, 0.12), Color::rgb(1.0, 0.95, 0.6), Mat::Glow);
        }
    }
    // In the air: a bright outline on the ground shows where the car will come down.
    if c.airborne {
        let gm = Mat3::from_yaw(c.yaw);
        let g = Vec3::from_xz(c.pos, 0.05);
        let glow = Color::rgb(0.3, 1.0, 0.5);
        for (dx, dz, sx, sz) in [(0.0, -1.2, 4.6, 0.12), (0.0, 1.2, 4.6, 0.12), (-2.4, 0.0, 0.12, 2.4), (2.4, 0.0, 0.12, 2.4)] {
            p::draw_box(g + gm.mul_vec(Vec3::new(dx, 0.0, dz)), Vec3::new(sx, 0.05, sz), &gm, glow, Mat::Glow);
        }
    }
}

/// Beacon so you can spot a car across the lot.
fn draw_car_beacon(c: &Car, t: f32) {
    let k = 0.55 + 0.45 * pulse(t, 4.0, 0.0);
    p::draw_aabb(Vec3::from_xz(c.pos, c.y + 7.0), Vec3::new(0.5, 10.0, 0.5), Color::rgb(0.3, 1.0, 0.4).scale(k), Mat::Glow);
}

/// Red and blue, taking turns.
fn police_lights(t: f32) -> (Color, Color) {
    let (r, b) = (Color::rgb(1.0, 0.1, 0.15), Color::rgb(0.15, 0.35, 1.0));
    if (t * 5.0) as i32 % 2 == 0 {
        (r, b.scale(0.3))
    } else {
        (r.scale(0.3), b)
    }
}

/// A roadblock car: blue body, white doors, flashing light bar.
fn draw_police_car(c: &Car, t: f32) {
    draw_car(c, false, t);
    let (base, m) = car_frame(c);
    let put = |l: Vec3, s: Vec3, col: Color, mat: Mat| p::draw_box(base + m.mul_vec(l), s, &m, col, mat);
    put(Vec3::new(0.1, 0.7, 0.0), Vec3::new(1.5, 0.6, 2.04), WHITE, Mat::Of(Tex::Paint));
    let (red, blue) = police_lights(t + c.pos.y * 0.03);
    p::add_light(base + Y * 3.0, 14.0, red.lerp(blue, 0.5).scale(1.6));
    put(Vec3::new(-0.2, 1.92, -0.4), Vec3::new(0.3, 0.22, 0.7), red, Mat::Glow);
    put(Vec3::new(-0.2, 1.92, 0.4), Vec3::new(0.3, 0.22, 0.7), blue, Mat::Glow);
}

/// A cop: blue uniform, peaked cap, big moustache. While you're wanted (or
/// watching from the drone) what they can see glows softly on the ground.
fn draw_cop(c: &Cop, show_cone: bool, t: f32) {
    let theta = c.tilt() * FRAC_PI_2;
    let m = Mat3::from_yaw(c.yaw).mul(&Mat3::rot_z(theta));
    let origin = Vec3::from_xz(c.pos, 0.2 * theta.sin());
    let moving = c.up() && c.vel.len() > 0.4;
    let swing = if moving { c.phase.sin() * 0.7 } else { 0.0 };
    let bob = if moving { (c.phase * 2.0).sin().abs() * 0.06 } else { 0.0 };
    let uniform = Color::rgb(0.16, 0.27, 0.75);
    let navy = Color::rgb(0.08, 0.1, 0.3);
    let skin = Color::rgb(0.95, 0.72, 0.58);
    let part = |c: Vec3, s: Vec3, col: Color| p::draw_blob(origin + m.mul_vec(c), s * 0.56, &m, col, Mat::Lit);
    let limb = |pivot: Vec3, ang: f32, w: f32, col: Color| {
        let r = Mat3::rot_z(ang);
        let c = pivot + r.mul_vec(Vec3::new(0.0, -0.36, 0.0));
        p::draw_blob(origin + m.mul_vec(c), Vec3::new(w, 0.72, w) * 0.56, &m.mul(&r), col, Mat::Lit);
    };
    limb(Vec3::new(0.0, 0.72, 0.16), swing, 0.3, navy);
    limb(Vec3::new(0.0, 0.72, -0.16), -swing, 0.3, navy);
    part(Vec3::new(0.03, 1.05 + bob, 0.0), Vec3::new(0.56, 0.74, 0.72), uniform); // well-fed on donuts
    part(Vec3::new(0.05, 0.8 + bob, 0.0), Vec3::new(0.56, 0.12, 0.7), Color::rgb(0.05, 0.05, 0.07));
    part(Vec3::new(0.3, 1.18 + bob, -0.16), Vec3::new(0.06, 0.16, 0.14), YELLOW);
    part(Vec3::new(0.03, 1.64 + bob, 0.0), Vec3::new(0.42, 0.44, 0.42), skin);
    part(Vec3::new(0.25, 1.55 + bob, 0.0), Vec3::new(0.1, 0.09, 0.32), Color::rgb(0.25, 0.13, 0.06));
    for z in [-0.1f32, 0.1] {
        part(Vec3::new(0.23, 1.7 + bob, z), Vec3::new(0.05, 0.08, 0.08), Color::rgb(0.05, 0.05, 0.1));
    }
    part(Vec3::new(0.0, 1.9 + bob, 0.0), Vec3::new(0.52, 0.2, 0.52), navy);
    part(Vec3::new(0.25, 1.84 + bob, 0.0), Vec3::new(0.3, 0.05, 0.42), Color::rgb(0.03, 0.03, 0.06));
    part(Vec3::new(0.25, 1.94 + bob, 0.0), Vec3::new(0.06, 0.12, 0.12), YELLOW);
    // Arms reach out to grab you in a chase.
    let reach = if c.state == CopState::Chase { FRAC_PI_2 - 0.2 } else { 0.0 };
    limb(Vec3::new(0.05, 1.32 + bob, 0.4), reach - swing, 0.22, uniform);
    limb(Vec3::new(0.05, 1.32 + bob, -0.4), reach + swing, 0.22, uniform);
    if !c.up() {
        // Seeing stars.
        let head = origin + m.mul_vec(Vec3::new(0.0, 1.7, 0.0));
        for k in 0..3 {
            let a = t * 4.0 + k as f32 * TAU / 3.0;
            p::draw_ball(head + Vec3::new(a.cos() * 0.5, 0.45, a.sin() * 0.5), 0.09, YELLOW);
        }
    } else if show_cone {
        let col = match c.state {
            CopState::Chase => RED,
            CopState::Investigate | CopState::Search(_) => YELLOW,
            _ => Color::rgb(0.4, 0.6, 1.0),
        };
        if c.blind <= 0.0 {
            draw_cone(c.pos, c.yaw, config::VIEW_HALF, c.view, col);
        }
    }
    if c.blind > 0.0 {
        part(Vec3::new(0.22, 1.66, 0.0), Vec3::new(0.2, 0.5, 0.52), Color::rgb(1.0, 0.97, 0.9));
        part(Vec3::new(0.32, 1.66, 0.0), Vec3::new(0.12, 0.16, 0.16), RED);
    }
}

/// What someone can see: a soft patch of light on the ground, brightest at their feet.
fn draw_cone(pos: Vec2, yaw: f32, half: f32, range: f32, col: Color) {
    const N: usize = 12;
    let centre = Vec3::from_xz(pos, 0.07);
    let rim: [Vec3; N + 1] = std::array::from_fn(|k| Vec3::from_xz(pos + Vec2::from_yaw(yaw + half * (k as f32 / N as f32 * 2.0 - 1.0)) * range, 0.07));
    p::draw_fan(centre, &rim, Color::rgba(col.r, col.g, col.b, 0.20), Color::rgba(col.r, col.g, col.b, 0.05));
}

/// A gift hanging from a balloon, over the road.
fn draw_parcel(at: Vec3, t: f32) {
    let c = at + Vec3::new(0.0, (t * 1.6 + at.x).sin() * 0.3, 0.0);
    draw_gift(c, t);
    p::draw_aabb(c + Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.04, 1.4, 0.04), WHITE, Mat::Glow);
    p::draw_ball(c + Vec3::new(0.0, 2.6, 0.0), 0.8, neon(at.x as usize));
}
fn draw_gift(c: Vec3, t: f32) {
    let m = Mat3::from_yaw(t);
    p::draw_box(c, Vec3::new(0.8, 0.8, 0.8), &m, YELLOW, Mat::Glow);
    p::draw_box(c, Vec3::new(0.84, 0.84, 0.2), &m, RED, Mat::Glow);
    p::draw_box(c, Vec3::new(0.2, 0.84, 0.84), &m, RED, Mat::Glow);
}

/// A tied money sack with a gold coin on each side.
fn draw_sack(c: Vec3, r: f32, m: &Mat3) {
    let cloth = Color::rgb(0.85, 0.66, 0.36);
    p::draw_blob(c, Vec3::new(r, r * 0.95, r), m, cloth, Mat::Lit);
    p::draw_blob(c + m.mul_vec(Vec3::new(0.0, r * 0.98, 0.0)), Vec3::new(r * 0.32, r * 0.2, r * 0.32), m, RED, Mat::Lit);
    p::draw_blob(c + m.mul_vec(Vec3::new(0.0, r * 1.25, 0.0)), Vec3::new(r * 0.5, r * 0.24, r * 0.5), m, cloth, Mat::Lit);
    for s in [-1.0f32, 1.0] {
        p::draw_blob(c + m.mul_vec(Vec3::new(s * r * 0.9, 0.0, 0.0)), Vec3::new(r * 0.2, r * 0.45, r * 0.45), m, YELLOW, Mat::Glow);
    }
}

/// You, seen from the drone.
fn draw_body(g: &Game, t: f32) {
    let mut a = Ally::new(g.player.pos, true);
    a.yaw = g.player.yaw;
    a.y = g.player.ground_y + g.player.hop + 0.15;
    (a.suit, a.hair) = g.outfit().unwrap_or((BLUE, RED));
    a.phase = 0.0;
    draw_ally(&a, t);
    let m = Mat3::from_yaw(a.yaw);
    p::draw_box(Vec3::from_xz(a.pos, a.y - 0.05), Vec3::new(1.4, 0.08, 0.45), &m, YELLOW, Mat::Lit);
}

/// The drone's own nose and front rotors, plus a gift slung underneath.
fn draw_viewmodel_drone(g: &Game, cam: &CamView) {
    let b = view_basis(cam);
    let place = |r: f32, u: f32, f: f32| cam.pos + b.z * r + b.y * u + b.x * f;
    p::draw_blob(place(0.0, -0.6, 0.75), Vec3::new(0.12, 0.05, 0.1), &b, RED, Mat::Lit);
    for s in [-1.0f32, 1.0] {
        bar(place(0.0, -0.6, 0.7), place(s * 0.62, -0.36, 0.95), 0.05, Color::rgb(0.25, 0.25, 0.35), Mat::Of(Tex::Paint));
        // Rotors turn far too fast to see: a steady see-through disc. (Drawn as
        // spinning blades they strobe against the screen's refresh rate.)
        let hub = place(s * 0.62, -0.31, 0.95);
        p::draw_blob(hub, Vec3::new(0.035, 0.03, 0.035), &b, WHITE, Mat::Lit);
        p::draw_disc(hub, b.x * 0.23, b.z * 0.23, Color::rgba(0.75, 0.85, 1.0, 0.10), Color::rgba(0.75, 0.85, 1.0, 0.30));
    }
    if g.drone.carrying.is_some() {
        draw_gift(g.drone.pos + Vec3::new(0.0, -1.5, 0.0) + Vec3::from_xz(Vec2::from_yaw(cam.yaw) * 1.6, 0.0), 0.0);
    }
}

// ================================================================ UFOs ===

/// A flying saucer: disc hull, glass dome, spinning rim lights, underglow.
/// `parked` adds a landing-pad glow and a beacon so you can spot it in the lot.
fn draw_ufo(u: &Ufo, t: f32, parked: bool) {
    let m = Mat3::rot_x(u.bank).mul(&Mat3::rot_z(u.tilt));
    let c = Vec3::from_xz(u.pos, u.y + if parked { (t * 1.6).sin() * 0.06 } else { (t * 1.3 + u.spin).sin() * 0.12 });
    let put = |l: Vec3, s: Vec3, col: Color, mat: Mat| p::draw_box(c + m.mul_vec(l), s, &m, col, mat);
    let blob = |l: Vec3, r: Vec3, col: Color, mat: Mat| p::draw_blob(c + m.mul_vec(l), r, &m, col, mat);
    let hull = u.color;
    let dark = Color::rgb(0.08, 0.08, 0.12);

    blob(Vec3::new(0.0, 0.0, 0.0), Vec3::new(ufo::RADIUS, 0.55, ufo::RADIUS), hull, Mat::Of(Tex::Paint));
    match u.kind {
        Kind::Heavy if u.free => blob(Vec3::new(0.0, 0.1, 0.0), Vec3::new(ufo::RADIUS * 1.25, 0.28, ufo::RADIUS * 1.25), dark, Mat::Of(Tex::Paint)),
        Kind::Hunter if u.free => {
            for s in [-1.0f32, 1.0] {
                put(Vec3::new(0.0, 0.3, s * 2.2), Vec3::new(2.4, 0.15, 0.9), Color::rgb(1.0, 0.2, 0.1), Mat::Glow);
            }
        }
        _ => {}
    }
    blob(Vec3::new(0.0, -0.25, 0.0), Vec3::new(1.5, 0.35, 1.5), dark, Mat::Of(Tex::Paint));
    blob(Vec3::new(0.0, 0.45, 0.0), Vec3::new(1.15, 0.8, 1.15), Color::rgb(0.45, 0.9, 1.0), Mat::Glow);
    blob(Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.8, 0.5, 0.8), Color::rgb(0.9, 1.0, 1.0), Mat::Glow);
    // Rim lights chase around the edge.
    for i in 0..10 {
        let a = i as f32 * TAU / 10.0 + u.spin;
        let k = 0.4 + 0.6 * pulse(t, 6.0, i as f32);
        let col = neon(i).scale(k);
        put(Vec3::new(a.cos() * 2.15, 0.0, a.sin() * 2.15), Vec3::new(0.22, 0.2, 0.22), col, Mat::Glow);
    }
    // Underglow disc.
    put(Vec3::new(0.0, -0.58, 0.0), Vec3::new(1.4, 0.05, 1.4), hull.lerp(WHITE, 0.4), Mat::Glow);
    // Landing legs when parked.
    if parked {
        for a in [0.8f32, 2.4, 4.0, 5.5] {
            put(Vec3::new(a.cos() * 1.6, -0.75, a.sin() * 1.6), Vec3::new(0.14, 0.7, 0.14), dark, Mat::Of(Tex::Paint));
            put(Vec3::new(a.cos() * 1.6, -1.1, a.sin() * 1.6), Vec3::new(0.45, 0.07, 0.45), dark, Mat::Of(Tex::Paint));
        }
        let k = 0.55 + 0.45 * pulse(t, 4.0, 1.0);
        p::draw_aabb(Vec3::from_xz(u.pos, 7.0), Vec3::new(0.5, 12.0, 0.5), Color::rgb(0.9, 0.3, 1.0).scale(k), Mat::Glow);
        p::draw_aabb(Vec3::from_xz(u.pos, 0.04), Vec3::new(6.0, 0.05, 6.0), Color::rgb(0.9, 0.3, 1.0).scale(0.3 + 0.3 * k), Mat::Glow);
    }
    // Warning flash while the avoidance AI is steering a wild saucer away.
    if !parked && u.avoiding > 0.15 {
        p::draw_aabb(c + Vec3::new(0.0, 1.8, 0.0), Vec3::new(0.35, 0.35, 0.35), Color::rgb(1.0, 0.4, 0.1).scale(u.avoiding), Mat::Glow);
    }
}

fn draw_boom(b: &crate::state::Boom, _t: f32) {
    p::add_light(b.pos, 22.0 * b.size.min(1.5), Color::rgb(1.0, 0.6, 0.25).scale(1.6));
    let k = 1.0 - (b.ttl / crate::state::BOOM_TTL).clamp(0.0, 1.0);
    p::draw_ball(b.pos, (0.8 + 3.5 * k) * b.size, Color::rgb(1.0, 0.55, 0.15).scale(1.0 - 0.6 * k));
    p::draw_ball(b.pos, (0.4 + 2.0 * k) * b.size, Color::rgb(1.0, 0.95, 0.6));
}

/// Inside the UFO: a canopy rim, twin cannons that recoil, a targeting
/// frame and a boost bar. Drawn in the camera frame like the other viewmodels.
fn draw_viewmodel_ufo(game: &Game, cam: &CamView) {
    let u = &game.ufo;
    let b = view_basis(cam);
    let place = |r: f32, up: f32, f: f32| cam.pos + b.z * r + b.y * up + b.x * f;
    let dark = Color::rgb(0.08, 0.08, 0.14);
    let kick = (u.shoot_cd / ufo::SHOT_COOLDOWN).clamp(0.0, 1.0);
    // Canopy rim: low dash and two side struts.
    p::draw_box(place(0.0, -0.62, 0.9), Vec3::new(0.5, 0.06, 2.0), &b, dark, Mat::Lit);
    for sd in [-1.0f32, 1.0] {
        p::draw_box(place(sd * 1.0, -0.1, 0.9), Vec3::new(0.12, 1.4, 0.1), &b, dark, Mat::Lit);
        // Cannon barrels at the bottom corners.
        let g = place(sd * 0.42, -0.34, 1.0 - kick * 0.1);
        p::draw_box(g, Vec3::new(0.7, 0.07, 0.07), &b, Color::rgb(0.55, 0.55, 0.65), Mat::Lit);
        p::draw_box(g + b.x * 0.36, Vec3::new(0.06, 0.1, 0.1), &b, hull_glow(u), Mat::Glow);
        if kick > 0.6 {
            p::draw_box(g + b.x * 0.5, Vec3::new(0.14, 0.14, 0.02), &b, Color::rgb(0.6, 1.0, 1.0), Mat::Glow);
        }
    }
    // Boost bar along the dash.
    let bar = 0.05 + 0.8 * u.turbo;
    let col = if u.turbo_on { Color::rgb(1.0, 0.6, 0.1) } else { neon(1) };
    p::draw_box(place(-0.45 + bar * 0.5, -0.57, 0.85), Vec3::new(0.03, 0.03, bar), &b, col, Mat::Glow);
}

fn hull_glow(u: &Ufo) -> Color {
    u.color.lerp(WHITE, 0.5)
}

// ============================================================== zombies ===

fn draw_zombie(z: &Zombie) {
    let tilt = z.tilt();
    let theta = tilt * FRAC_PI_2;
    // Body frame: face along yaw, then fall backwards about the feet.
    let m = Mat3::from_yaw(z.yaw).mul(&Mat3::rot_z(theta));
    let origin = Vec3::from_xz(z.pos, 0.18 * theta.sin());
    let walking = z.state == ZState::Walking;
    let bob = if walking { (z.phase * 2.0).sin().abs() * 0.07 } else { 0.0 };
    let swing = if walking { z.phase.sin() * 0.65 } else { 0.0 };

    let part = |c: Vec3, s: Vec3, col: Color| p::draw_blob(origin + m.mul_vec(c), s * 0.56, &m, col, Mat::Lit);
    // A limb hanging from `pivot`, rotated by `ang` about the body's side axis.
    let limb = |pivot: Vec3, len: f32, s: Vec3, ang: f32, col: Color| {
        let r = Mat3::rot_z(ang);
        let c = pivot + r.mul_vec(Vec3::new(0.0, -len * 0.5, 0.0));
        p::draw_blob(origin + m.mul_vec(c), s * 0.56, &m.mul(&r), col, Mat::Lit);
    };

    let skin = LIME;
    let pants = Color::rgb(0.28, 0.22, 0.45);
    // Legs swing opposite to each other.
    limb(Vec3::new(0.0, 0.72, 0.15), 0.72, Vec3::new(0.26, 0.72, 0.26), swing, pants);
    limb(Vec3::new(0.0, 0.72, -0.15), 0.72, Vec3::new(0.26, 0.72, 0.26), -swing, pants);
    // Torso (torn shirt) and head bob up and down.
    part(Vec3::new(0.0, 1.05 + bob, 0.0), Vec3::new(0.36, 0.7, 0.62), z.shirt);
    part(Vec3::new(0.18, 0.85 + bob, 0.0), Vec3::new(0.04, 0.16, 0.5), skin.scale(0.9)); // belly peeking out
    part(Vec3::new(0.04, 1.62 + bob, 0.0), Vec3::new(0.42, 0.42, 0.42), skin.lerp(WHITE, 0.12));
    part(Vec3::new(0.02, 1.86 + bob, 0.0), Vec3::new(0.3, 0.08, 0.3), Color::rgb(0.1, 0.4, 0.12));
    for s in [-1.0f32, 1.0] {
        part(Vec3::new(0.25, 1.68 + bob, s * 0.1), Vec3::new(0.04, 0.13, 0.13), WHITE);
        part(Vec3::new(0.27, 1.67 + bob, s * 0.08), Vec3::new(0.04, 0.07, 0.07), Color::rgb(0.8, 0.05, 0.05));
    }
    part(Vec3::new(0.25, 1.51 + bob, 0.0), Vec3::new(0.04, 0.07, 0.26), Color::rgb(0.2, 0.05, 0.12));
    // Arms stretched out in front, wobbling.
    for (k, s) in [-1.0f32, 1.0].iter().enumerate() {
        let wob = if walking { (z.phase * 2.0 + k as f32 * PI).sin() * 0.12 } else { 0.0 };
        limb(Vec3::new(0.05, 1.32 + bob, s * 0.38), 0.7, Vec3::new(0.2, 0.7, 0.2), FRAC_PI_2 - 0.1 + wob, skin.scale(0.88));
    }
}

// ================================================================ crew ===

/// A friendly clown: baggy suit, ruffle collar, white face, red nose, rainbow
/// hair and giant shoes. Waiting clowns wave and have a yellow "join me" beam.
fn draw_ally(a: &Ally, t: f32) {
    let m = Mat3::from_yaw(a.yaw);
    let origin = Vec3::from_xz(a.pos, a.y);
    let waiting = !a.recruited;
    let riding = a.seat.is_some();
    let moving = a.vel.len() > 0.5;
    let swing = if moving { a.phase.sin() * 0.65 } else { 0.0 };
    let bob = if moving { (a.phase * 2.0).sin().abs() * 0.06 } else { 0.0 };

    let part = |c: Vec3, s: Vec3, col: Color| p::draw_blob(origin + m.mul_vec(c), s * 0.56, &m, col, Mat::Lit);
    let limb = |pivot: Vec3, len: f32, s: Vec3, ang: f32, col: Color| {
        let r = Mat3::rot_z(ang);
        let c = pivot + r.mul_vec(Vec3::new(0.0, -len * 0.5, 0.0));
        p::draw_blob(origin + m.mul_vec(c), s * 0.56, &m.mul(&r), col, Mat::Lit);
    };
    let pants = a.suit.scale(0.75);
    limb(Vec3::new(0.0, 0.72, 0.17), 0.72, Vec3::new(0.34, 0.72, 0.34), swing, pants);
    limb(Vec3::new(0.0, 0.72, -0.17), 0.72, Vec3::new(0.34, 0.72, 0.34), -swing, pants);
    // Giant shoes.
    for z in [-0.17f32, 0.17] {
        part(Vec3::new(0.2, 0.08, z), Vec3::new(0.62, 0.2, 0.3), RED);
        part(Vec3::new(0.46, 0.1, z), Vec3::new(0.1, 0.12, 0.12), YELLOW);
    }
    // Baggy polka-dot torso with a ruffled collar.
    part(Vec3::new(0.0, 1.05 + bob, 0.0), Vec3::new(0.5, 0.74, 0.74), a.suit);
    for (dy, dz) in [(1.2f32, -0.22f32), (1.0, 0.12), (0.88, -0.1), (1.25, 0.25)] {
        part(Vec3::new(0.25, dy + bob, dz), Vec3::new(0.06, 0.14, 0.14), WHITE);
    }
    part(Vec3::new(0.0, 1.42 + bob, 0.0), Vec3::new(0.42, 0.14, 0.56), WHITE);
    // Head: white face, red nose, eyes, big smile, rainbow hair.
    part(Vec3::new(0.03, 1.68 + bob, 0.0), Vec3::new(0.44, 0.44, 0.44), WHITE);
    part(Vec3::new(0.25, 1.65 + bob, 0.0), Vec3::new(0.16, 0.16, 0.16), RED);
    for s in [-1.0f32, 1.0] {
        part(Vec3::new(0.24, 1.76 + bob, s * 0.11), Vec3::new(0.04, 0.09, 0.09), Color::rgb(0.05, 0.05, 0.1));
        part(Vec3::new(0.0, 1.9 + bob, s * 0.27), Vec3::new(0.3, 0.3, 0.3), a.hair);
    }
    part(Vec3::new(0.22, 1.55 + bob, 0.0), Vec3::new(0.04, 0.06, 0.3), RED);
    part(Vec3::new(-0.02, 2.0 + bob, 0.0), Vec3::new(0.34, 0.26, 0.44), a.hair.lerp(WHITE, 0.25));
    // Arms: pistol arm points when shooting; riders and waiting clowns wave.
    let wave = (t * 7.0 + a.phase).sin() * 0.3;
    if a.aim_t > 0.0 {
        limb(Vec3::new(0.05, 1.32 + bob, 0.4), 0.7, Vec3::new(0.22, 0.7, 0.22), FRAC_PI_2 - 0.05, a.suit.lerp(WHITE, 0.2));
        part(Vec3::new(0.8, 1.3 + bob, 0.4), Vec3::new(0.3, 0.2, 0.12), neon(1));
    } else if waiting || riding {
        limb(Vec3::new(0.05, 1.32 + bob, 0.4), 0.7, Vec3::new(0.22, 0.7, 0.22), PI * 0.82 + wave, a.suit.lerp(WHITE, 0.2));
    } else {
        limb(Vec3::new(0.05, 1.32 + bob, 0.4), 0.7, Vec3::new(0.22, 0.7, 0.22), -swing, a.suit.lerp(WHITE, 0.2));
    }
    let left = if riding { PI * 0.8 - wave } else { swing };
    limb(Vec3::new(0.05, 1.32 + bob, -0.4), 0.7, Vec3::new(0.22, 0.7, 0.22), left, a.suit.lerp(WHITE, 0.2));
    if waiting {
        let k = 0.5 + 0.5 * pulse(t, 3.0, a.phase);
        p::draw_aabb(origin + Vec3::new(0.0, 6.0, 0.0), Vec3::new(0.35, 10.0, 0.35), YELLOW.scale(k), Mat::Glow);
    }
}

/// The clown-laser burst: a spinning ring of rainbow spokes and a thick beam
/// from the clown to every zombie that got zapped.
fn draw_laser_burst(g: &Game) {
    if g.laser_burst <= 0.0 {
        return;
    }
    let k = (g.laser_burst / LASER_TTL).clamp(0.0, 1.0); // 1 -> 0
    // Beams start a couple of metres out and a bit below the eyes, so they
    // never fill the screen from inside the camera.
    let o = g.laser_origin - Vec3::new(0.0, 0.35, 0.0);
    for i in 0..16 {
        let a = i as f32 * TAU / 16.0 + (1.0 - k) * 4.0;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let reach = LASER_RANGE * (1.0 - 0.35 * k);
        let end = Vec3::new(o.x, o.y.max(0.4), o.z) + dir * reach;
        beam(o + dir * 2.2, end, 0.04 + 0.08 * k, neon(i));
    }
    for l in &g.lasers {
        let from = l.from - Vec3::new(0.0, 0.35, 0.0);
        let start = from + (l.to - from).norm() * 2.2;
        beam(start, l.to, 0.05 + 0.12 * k, neon(1).lerp(WHITE, 0.4));
        beam(start, l.to, 0.02 + 0.04 * k, WHITE);
        p::draw_ball(l.to, 0.25 + 0.7 * k, neon(0));
    }
}

// =========================================================== viewmodels ===

/// Camera-aligned frame: x forward, y up, z right, honouring camera roll.
fn view_basis(cam: &CamView) -> Mat3 {
    let fwd = Player::look_dir(cam.yaw, cam.pitch);
    let right0 = fwd.cross(Y).norm();
    let up0 = right0.cross(fwd);
    let up = up0 * cam.roll.cos() + right0 * cam.roll.sin();
    let right = fwd.cross(up);
    Mat3 { x: fwd, y: up, z: right }
}

/// First person on the board: board + clown shoes at the bottom, left hand
/// balancing, right hand holding the wobbly toy pistol.
fn draw_viewmodel_foot(game: &Game, cam: &CamView) {
    let pl = &game.player;
    let b = view_basis(cam);
    let place = |r: f32, u: f32, f: f32| cam.pos + b.z * r + b.y * u + b.x * f;
    let skate_bob = (pl.bob * 2.0).sin() * 0.006 * (pl.speed() / 10.0).min(1.0);

    // Board: nose-up a little so we see its top. Blue deck, black grip tape,
    // red nose, yellow tail, yellow wheels.
    let bm = b.mul(&Mat3::rot_z(0.10));
    let bc = place(0.0, -0.66 + skate_bob, 1.25);
    let on_board = |l: Vec3| bc + bm.mul_vec(l);
    p::draw_box(bc, Vec3::new(1.0, 0.045, 0.32), &bm, BLUE, Mat::Lit);
    p::draw_box(on_board(Vec3::new(0.0, 0.004, 0.0)), Vec3::new(0.74, 0.05, 0.26), &bm, Color::rgb(0.12, 0.12, 0.16), Mat::Lit);
    p::draw_box(on_board(Vec3::new(0.44, 0.003, 0.0)), Vec3::new(0.12, 0.049, 0.32), &bm, RED, Mat::Lit);
    p::draw_box(on_board(Vec3::new(-0.44, 0.003, 0.0)), Vec3::new(0.12, 0.049, 0.32), &bm, YELLOW, Mat::Lit);
    for (x, z) in [(0.3, 0.18), (0.3, -0.18), (-0.3, 0.18), (-0.3, -0.18)] {
        p::draw_blob(on_board(Vec3::new(x, -0.06, z)), Vec3::new(0.06, 0.055, 0.04), &bm, YELLOW, Mat::Lit);
    }
    // Giant clown shoes planted across the board.
    for (x, z) in [(0.17, 0.0), (-0.17, 0.0)] {
        p::draw_blob(on_board(Vec3::new(x, 0.08, z)), Vec3::new(0.09, 0.065, 0.18), &bm, RED, Mat::Lit);
        p::draw_blob(on_board(Vec3::new(x, 0.08, z + 0.17)), Vec3::new(0.07, 0.06, 0.05), &bm, YELLOW, Mat::Lit);
    }

    // Left hand: sleeve, cuff, white glove.
    let (sleeve, cuff) = game.outfit().unwrap_or((BLUE, RED));
    let lh = |l: Vec3| place(-0.30, -0.30 + skate_bob, 0.55) + b.mul_vec(l);
    p::draw_box(lh(Vec3::new(-0.22, -0.05, -0.04)), Vec3::new(0.3, 0.11, 0.11), &b, sleeve, Mat::Lit);
    p::draw_box(lh(Vec3::new(-0.07, -0.03, -0.02)), Vec3::new(0.04, 0.14, 0.14), &b, cuff, Mat::Lit);
    p::draw_blob(lh(Vec3::ZERO), Vec3::new(0.075, 0.075, 0.075), &b, WHITE, Mat::Lit);
    // Your loot, in the other hand: the fuller the bag, the bigger the sack.
    if game.bag.cash > 0 {
        let r = 0.045 + 0.035 * (game.bag.kg / game.bag.cap).clamp(0.0, 1.0);
        draw_sack(lh(Vec3::new(0.06, 0.05 - r * 0.2 + r, 0.0)), r, &b);
    }

    // Right hand + pistol. The gun rotates by the same wobble that perturbs the bullets.
    let (wy, wp) = pl.wobble();
    let kick = pl.recoil;
    let gm = b.mul(&Mat3::rot_y(-wy)).mul(&Mat3::rot_z(wp + kick * 0.5));
    let gc = place(0.24, -0.24 + skate_bob + kick * 0.03, 0.62 - kick * 0.1);
    let g = |l: Vec3, s: Vec3, c: Color, mat: Mat| p::draw_box(gc + gm.mul_vec(l), s, &gm, c, mat);
    p::draw_blob(gc + gm.mul_vec(Vec3::new(-0.03, -0.06, 0.0)), Vec3::new(0.075, 0.075, 0.075), &gm, WHITE, Mat::Lit);
    g(Vec3::new(-0.2, -0.07, 0.0), Vec3::new(0.28, 0.10, 0.10), sleeve, Mat::Lit);
    g(Vec3::new(-0.06, -0.06, 0.0), Vec3::new(0.04, 0.14, 0.14), cuff, Mat::Lit);
    g(Vec3::new(0.09, 0.03, 0.0), Vec3::new(0.2, 0.08, 0.07), RED, Mat::Lit);
    g(Vec3::new(0.26, 0.04, 0.0), Vec3::new(0.17, 0.05, 0.05), YELLOW, Mat::Lit);
    g(Vec3::new(0.0, -0.04, 0.0), Vec3::new(0.06, 0.11, 0.06), BLUE, Mat::Lit);
    g(Vec3::new(0.36, 0.04, 0.0), Vec3::new(0.035, 0.06, 0.06), Color::rgb(1.0, 0.5, 0.1), Mat::Glow);
    if pl.muzzle > 0.0 {
        g(Vec3::new(0.46, 0.04, 0.0), Vec3::new(0.2, 0.2, 0.03), Color::rgb(1.0, 0.95, 0.4), Mat::Glow);
        g(Vec3::new(0.46, 0.04, 0.0), Vec3::new(0.2, 0.03, 0.2), Color::rgb(1.0, 0.7, 0.2), Mat::Glow);
    }
}

/// Inside the car: dash, a clown-coloured steering wheel that turns with
/// A/D, gloved hands on it, A-pillars, and a glowing speed bar.
/// Everything is positioned in the CAR's frame (not the camera's) so it stays
/// put when you turn your head.
fn draw_viewmodel_car(game: &Game, c: &Car, _cam: &CamView) {
    let (base, m) = car_frame(c);
    let put = |l: Vec3, s: Vec3, col: Color, mat: Mat| p::draw_box(base + m.mul_vec(l), s, &m, col, mat);

    put(Vec3::new(0.95, 1.08, 0.0), Vec3::new(0.5, 0.12, 1.95), Color::rgb(0.1, 0.1, 0.16), Mat::Lit);
    if game.bag.cash > 0 {
        let r = 0.1 + 0.07 * (game.bag.kg / game.bag.cap).clamp(0.0, 1.0);
        draw_sack(base + m.mul_vec(Vec3::new(0.95, 1.13 + r, 0.55)), r, &m); // riding on the dash
    }
    let speed_t = (c.speed.abs() / car::TURBO_SPEED).clamp(0.0, 1.0);
    let bar = 0.1 + 0.7 * speed_t;
    let bar_col = if c.turbo_on { Color::rgb(1.0, 0.6, 0.1) } else { neon(1).lerp(neon(0), speed_t) };
    put(Vec3::new(0.72, 1.15, -0.85 + bar * 0.5), Vec3::new(0.03, 0.03, bar), bar_col, Mat::Glow);
    for s in [-1.0f32, 1.0] {
        put(Vec3::new(1.0, 1.6, s * 0.97), Vec3::new(0.1, 1.0, 0.1), Color::rgb(0.1, 0.1, 0.16), Mat::Lit);
        put(Vec3::new(0.75, 1.25, s * 1.1), Vec3::new(0.2, 0.12, 0.22), Color::rgb(0.12, 0.12, 0.18), Mat::Lit); // side mirrors
    }

    // Steering wheel: ring of 14 segments, tilted back toward the driver.
    let centre = Vec3::new(0.5, 1.0, -0.45);
    let wm = m.mul(&Mat3::rot_z(0.55));
    let wheel_angle = c.steer * 1.3;
    let radius = 0.17;
    let seg_color = [RED, YELLOW, BLUE];
    for k in 0..14 {
        let a = k as f32 * TAU / 14.0 + wheel_angle;
        let off = Vec3::new(0.0, radius * a.sin(), radius * a.cos());
        let sm = wm.mul(&Mat3::rot_x(-(a + FRAC_PI_2)));
        p::draw_box(base + m.mul_vec(centre) + wm.mul_vec(off), Vec3::new(0.04, 0.045, 0.11), &sm, seg_color[k % 3], Mat::Lit);
    }
    p::draw_box(base + m.mul_vec(centre), Vec3::new(0.07, 0.08, 0.08), &wm, RED, Mat::Lit); // clown-nose horn
    // Gloved hands at 9 and 3 o'clock (they rotate with the wheel).
    for side in [0.0f32, PI] {
        let a = side + wheel_angle;
        let off = Vec3::new(-0.03, radius * a.sin(), radius * a.cos());
        let pos = base + m.mul_vec(centre) + wm.mul_vec(off);
        p::draw_box(pos, Vec3::new(0.09, 0.09, 0.09), &wm, WHITE, Mat::Lit);
        p::draw_box(pos + wm.mul_vec(Vec3::new(-0.15, -0.03, 0.0)), Vec3::new(0.2, 0.065, 0.065), &wm, game.outfit().map_or(BLUE, |o| o.0), Mat::Lit);
    }
}

// ================================================================== HUD ===

fn ui_scale() -> f32 {
    (p::screen_size().y / 720.0).max(0.6)
}

fn shadow_text(text: &str, x: f32, y: f32, size: f32, col: Color) {
    p::draw_text(text, x + 2.0, y + 2.0, size, Color::rgba(0.0, 0.0, 0.0, 0.8));
    p::draw_text(text, x, y, size, col);
}
fn shadow_text_c(text: &str, cx: f32, y: f32, size: f32, col: Color) {
    shadow_text(text, cx - p::text_width(text, size) * 0.5, y, size, col);
}
fn panel(x: f32, y: f32, w: f32, h: f32, border: Color) {
    p::draw_rect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, border);
    p::draw_rect(x, y, w, h, Color::rgba(0.05, 0.02, 0.12, 0.82));
}

/// A labelled progress bar (turbo tank, clown power).
fn gauge(x: f32, y: f32, w: f32, h: f32, frac: f32, col: Color, label: &str, s: f32) {
    p::draw_rect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, Color::rgba(0.0, 0.0, 0.0, 0.7));
    p::draw_rect(x, y, w, h, Color::rgba(0.1, 0.05, 0.2, 0.85));
    p::draw_rect(x, y, w * frac.clamp(0.0, 1.0), h, col);
    shadow_text(label, x + 8.0 * s, y + h - 5.0 * s, 18.0 * s, WHITE);
}

fn objective(g: &Game) -> String {
    if let (Zone::Inside(di), Some(_)) = (g.zone, &g.interior) {
        let name = g.world.doors[di].name;
        return match &g.activity {
            Some(a) if !g.cleared[di] => format!("{name}: {}", a.title()),
            _ => format!("{name}: BEATEN! E at the exit door to leave"),
        };
    }
    if g.flying && g.open_sky {
        return "OPEN SKY: endless saucers. Chain kills for a combo. Fly back over the map to land".to_owned();
    }
    if g.flying {
        return format!("FINISH ARCH {:.0} m away. Shoot the saucers! F = land & exit", (world::FINISH_X - g.ufo.pos.x).max(0.0));
    }
    if g.drone.active {
        return "DRONE: scout ahead. Your body is still down there!".to_owned();
    }
    let left = |x: f32| (world::FINISH_X - x).max(0.0);
    match g.drive {
        Some(ci) if g.bag.cash > 0 => format!("GETAWAY! Finish arch {:.0} m. Shift = turbo, F = get out", left(g.cars[ci].pos.x)),
        Some(ci) => format!("Find a glowing door to rob. F = get out. Arch {:.0} m", left(g.cars[ci].pos.x)),
        None if g.bag.cash > 0 => format!("Get the loot to a car and the arch: {:.0} m", left(g.player.pos.x)),
        None => "Grab money sacks and rob glowing doors (E). Cars: E".to_owned(),
    }
}

fn draw_hud(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    let cx = sz.x * 0.5;

    // Damage flash.
    if g.player.damage_flash > 0.0 {
        p::draw_rect(0.0, 0.0, sz.x, sz.y, Color::rgba(1.0, 0.0, 0.1, (g.player.damage_flash * 0.5).min(0.4)));
    }

    // Crosshair (hidden while driving: nothing to aim).
    if g.drive.is_none() || g.flying || g.drone.active {
        let cy = sz.y * 0.5;
        let col = WHITE;
        for (dx, dy, w, h) in [(-14.0, -1.5, 10.0, 3.0), (4.0, -1.5, 10.0, 3.0), (-1.5, -14.0, 3.0, 10.0), (-1.5, 4.0, 3.0, 10.0)] {
            p::draw_rect(cx + dx * s - 1.0, cy + dy * s - 1.0, w * s + 2.0, h * s + 2.0, Color::rgba(0.0, 0.0, 0.0, 0.7));
            p::draw_rect(cx + dx * s, cy + dy * s, w * s, h * s, col);
        }
        p::draw_circle(cx, cy, 2.0 * s, RED);
    }

    // Health: clown noses.
    for i in 0..g.player.max_health {
        let x = (34.0 + i as f32 * 46.0) * s;
        let y = 40.0 * s;
        if i < g.player.health {
            p::draw_circle(x, y, 17.0 * s, Color::rgb(0.2, 0.0, 0.05));
            p::draw_circle(x, y, 15.0 * s, RED);
            p::draw_circle(x - 5.0 * s, y - 5.0 * s, 4.5 * s, Color::rgb(1.0, 0.7, 0.7));
        } else {
            p::draw_ring(x, y, 15.0 * s, 3.0, Color::rgba(0.9, 0.3, 0.3, 0.5));
        }
    }
    // Kill counter.
    p::draw_rect(12.0 * s, 70.0 * s, 330.0 * s, 32.0 * s, Color::rgba(0.04, 0.0, 0.1, 0.7));
    shadow_text(&format!("ZOMBIES DOWN  {}", g.kills), 20.0 * s, 94.0 * s, 26.0 * s, LIME);
    let mut row = 106.0;
    if g.saucers_down > 0 || g.flying {
        p::draw_rect(12.0 * s, row * s, 330.0 * s, 32.0 * s, Color::rgba(0.04, 0.0, 0.1, 0.7));
        shadow_text(&format!("SAUCERS DOWN  {}", g.saucers_down), 20.0 * s, (row + 24.0) * s, 26.0 * s, neon(1));
        row += 36.0;
    }
    p::draw_rect(12.0 * s, row * s, 330.0 * s, 32.0 * s, Color::rgba(0.04, 0.0, 0.1, 0.7));
    let combo = if g.combo > 1 && g.combo_timer > 0.0 { format!("  x{}", g.combo) } else { String::new() };
    shadow_text(&format!("SCORE  {}{}", g.score, combo), 20.0 * s, (row + 24.0) * s, 26.0 * s, YELLOW);
    if g.combo > 1 && g.combo_timer > 0.0 {
        // Time left to chain the next kill.
        p::draw_rect(12.0 * s, (row + 33.0) * s, 330.0 * s * (g.combo_timer / 3.0).clamp(0.0, 1.0), 4.0 * s, neon(0));
    }
    row += 40.0;
    p::draw_rect(12.0 * s, row * s, 330.0 * s, 32.0 * s, Color::rgba(0.04, 0.0, 0.1, 0.7));
    let full = (g.bag.kg / g.bag.cap).clamp(0.0, 1.0);
    p::draw_rect(12.0 * s, (row + 29.0) * s, 330.0 * s * full, 3.0 * s, if full > 0.95 { RED } else { neon(4) });
    shadow_text(&format!("BAG  ${}   {:.0}/{:.0} kg", g.bag.cash, g.bag.kg, g.bag.cap), 20.0 * s, (row + 23.0) * s, 26.0 * s, neon(4).lerp(WHITE, 0.3));
    street::draw_job(g, (row + 38.0) * s);
    draw_wanted(g);
    if g.drone.active {
        draw_drone_hud(g);
    }
    if g.flying {
        draw_flight_hud(g);
    }
    draw_hit_marker(g);
    if g.zone_fade > 0.0 {
        let sz = p::screen_size();
        p::draw_rect(0.0, 0.0, sz.x, sz.y, Color::rgba(0.0, 0.0, 0.0, g.zone_fade.min(1.0)));
    }
    // Co-pilot AI status while the UFO is steering around a saucer.
    if g.flying && g.ufo.avoiding > 0.1 {
        let k = pulse(g.anim_time, 12.0, 0.0);
        shadow_text_c("CO-PILOT AVOIDING COLLISION", cx, sz.y * 0.42, 30.0 * s, Color::rgb(1.0, 0.6, 0.15).lerp(YELLOW, k));
    }

    street::draw_street_hud(g);

    // Timer.
    let secs = g.run_time as u32;
    let timer = format!("{:02}:{:02}", secs / 60, secs % 60);
    shadow_text(&timer, sz.x - p::text_width(&timer, 40.0 * s) - 24.0 * s, 46.0 * s, 40.0 * s, YELLOW);

    // Objective banner.
    let obj = objective(g);
    let tw = p::text_width(&obj, 26.0 * s);
    panel(cx - tw * 0.5 - 16.0 * s, 14.0 * s, tw + 32.0 * s, 40.0 * s, neon(2));
    p::draw_text(&obj, cx - tw * 0.5, 42.0 * s, 26.0 * s, WHITE);

    if let (Some(a), Zone::Inside(di)) = (&g.activity, g.zone) {
        if !g.cleared[di] {
            draw_activity_hud(a, g.anim_time);
        }
    }

    // Turbo + clown-power gauges and the crew count (bottom left).
    let (turbo, turbo_on) = match g.drive {
        _ if g.flying => (g.ufo.turbo, g.ufo.turbo_on),
        Some(ci) => (g.cars[ci].turbo, g.cars[ci].turbo_on),
        None => (g.player.turbo, g.player.turbo_on),
    };
    let ready = g.laser_charge >= 1.0;
    let (bx, bw, bh) = (20.0 * s, 280.0 * s, 24.0 * s);
    let by = sz.y - 150.0 * s;
    let turbo_col = if turbo_on { Color::rgb(1.0, 0.85, 0.2) } else { Color::rgb(1.0, 0.45, 0.1) };
    gauge(bx, by, bw, bh, turbo, turbo_col, "TURBO  [Shift]", s);
    let laser_col = if ready { neon(0).lerp(neon(1), pulse(g.anim_time, 8.0, 0.0)) } else { Color::rgb(0.55, 0.3, 0.9) };
    let laser_label = if ready { "LASERS READY [R-click / G]" } else { "CLOWN POWER" };
    gauge(bx, by + 36.0 * s, bw, bh, g.laser_charge, laser_col, laser_label, s);
    if g.drive.is_none() && !g.flying {
        let d = &g.drone;
        let (label, k) = if d.wrecked { ("DRONE WRECKED", 0.0) } else { ("DRONE  [Q]", d.battery / d.battery_max) };
        gauge(bx, by - 36.0 * s, bw, bh, k, Color::rgb(0.2, 0.65, 0.5), label, s);
    }
    shadow_text(&format!("CREW  {}/{}", g.crew_size(), crate::allies::MAX_CREW), bx, by + 86.0 * s, 26.0 * s, YELLOW);

    // SURROUNDED call-out.
    if g.surrounded && ready {
        let txt = "SURROUNDED!  RIGHT-CLICK / G = CLOWN LASERS";
        let k = pulse(g.anim_time, 10.0, 0.0);
        shadow_text_c(txt, cx, sz.y * 0.42, 38.0 * s, neon(0).lerp(YELLOW, k));
    }
    // Air time while flying.
    if g.flying {
        let gh = g.world.ground_height(g.ufo.pos);
        shadow_text_c(&format!("ALT  {:.0} m", g.ufo.y - gh), cx, sz.y * 0.22, 36.0 * s, neon(4));
    }
    if let Some(ci) = g.drive {
        if g.cars[ci].airborne {
            shadow_text_c(&format!("AIR  {:.1}s", g.cars[ci].air_time), cx, sz.y * 0.22, 40.0 * s, neon(4));
        }
    }
    // Speed streaks at the screen edges while the turbo burns.
    if turbo_on {
        let step = (g.anim_time * 30.0).floor();
        for i in 0..26 {
            let seed = i as f32 * 1.37 + step * 0.73;
            let edge = hash01(seed) * sz.x * 0.2;
            let x = if i % 2 == 0 { edge } else { sz.x - edge };
            let y = hash01(seed * 2.3) * sz.y;
            let len = (50.0 + hash01(seed * 3.1) * 130.0) * s;
            p::draw_rect(x, y, 2.5 * s, len, Color::rgba(0.85, 0.95, 1.0, 0.35));
        }
    }
    // Flash when the lasers fire.
    if g.laser_flash > 0.0 {
        p::draw_rect(0.0, 0.0, sz.x, sz.y, Color::rgba(1.0, 0.4, 0.95, (g.laser_flash * 0.9).min(0.35)));
    }

    // Toast message and interaction prompt.
    if let Some((msg, _)) = &g.toast {
        // On a dark strip: the neon behind it is as bright as the text. Long lines shrink to fit.
        let size = (26.0 * s).min(26.0 * s * sz.x * 0.94 / p::text_width(msg, 26.0 * s).max(1.0));
        let tw = p::text_width(msg, size);
        if tw > 0.0 {
            p::draw_rect(cx - tw * 0.5 - 14.0 * s, sz.y * 0.335 - 26.0 * s, tw + 28.0 * s, 38.0 * s, Color::rgba(0.04, 0.0, 0.1, 0.8));
            p::draw_text(msg, cx - tw * 0.5, sz.y * 0.335, size, YELLOW);
        }
    }
    if g.drive.is_none() && !g.flying {
        if let Some(pr) = &g.prompt {
            let tw = p::text_width(pr, 30.0 * s);
            panel(cx - tw * 0.5 - 14.0 * s, sz.y * 0.68 - 30.0 * s, tw + 28.0 * s, 44.0 * s, YELLOW);
            p::draw_text(pr, cx - tw * 0.5, sz.y * 0.68, 30.0 * s, WHITE);
        }
    }

    // Speed readout.
    let speed = match g.drive {
        _ if g.flying => g.ufo.speed() * 3.6,
        Some(ci) => g.cars[ci].speed.abs() * 3.6,
        None => g.player.speed() * 3.6,
    };
    let label = format!("{:.0} km/h", speed);
    shadow_text(&label, sz.x - p::text_width(&label, 34.0 * s) - 24.0 * s, sz.y - 24.0 * s, 34.0 * s, neon(1));
    if g.flying {
        shadow_text("F: land & exit", sz.x - 230.0 * s, sz.y - 62.0 * s, 24.0 * s, WHITE);
    }
    if g.drive.is_some() {
        shadow_text("F: get out", sz.x - 170.0 * s, sz.y - 62.0 * s, 24.0 * s, WHITE);
    }
}

/// Wanted stars under the clock, with a bar that fills while you hide.
fn draw_wanted(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    let w = &g.wanted;
    if w.stars == 0 {
        return;
    }
    let seen = g.cops.iter().any(|c| c.sees) || g.pursuit.cruisers.iter().any(|c| c.sees) || g.pursuit.chief.as_ref().is_some_and(|c| c.sees);
    let (red, blue) = police_lights(g.anim_time);
    let x0 = sz.x - 126.0 * s;
    p::draw_rect(x0 - 12.0 * s, 60.0 * s, 126.0 * s, 62.0 * s, Color::rgba(0.04, 0.0, 0.1, 0.75));
    for i in 0..config::MAX_STARS {
        let x = x0 + (14.0 + i as f32 * 37.0) * s;
        let col = if i >= w.stars { Color::rgba(0.5, 0.5, 0.6, 0.35) } else { YELLOW };
        p::draw_star(x, 80.0 * s, 16.0 * s, col);
    }
    if seen {
        p::draw_rect(x0 - 12.0 * s, 100.0 * s, 63.0 * s, 22.0 * s, red);
        p::draw_rect(x0 + 51.0 * s, 100.0 * s, 63.0 * s, 22.0 * s, blue);
        shadow_text_c("SEEN!", x0 + 51.0 * s, 117.0 * s, 22.0 * s, WHITE);
    } else {
        p::draw_rect(x0 - 12.0 * s, 100.0 * s, 126.0 * s * (w.unseen / (config::COOL_SECS * g.save.difficulty.cool())).clamp(0.0, 1.0), 22.0 * s, neon(4).scale(0.6));
        shadow_text_c(if g.interior.is_some() { "WANTED" } else { "HIDING" }, x0 + 51.0 * s, 117.0 * s, 22.0 * s, WHITE);
    }
}

/// Battery, signal, controls and radio static.
fn draw_drone_hud(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    let d = &g.drone;
    let signal = d.signal(g.player.pos);
    // Losing the radio: the edges of the picture close in, steadily (no flicker).
    if signal < 0.4 {
        let k = (0.4 - signal) / 0.4;
        let bands = 12;
        let h = sz.y * 0.22 * k / bands as f32;
        for i in 0..bands {
            let a = 0.75 * k * (1.0 - i as f32 / bands as f32);
            let y = i as f32 * h;
            p::draw_rect(0.0, y, sz.x, h, Color::rgba(0.02, 0.0, 0.06, a));
            p::draw_rect(0.0, sz.y - y - h, sz.x, h, Color::rgba(0.02, 0.0, 0.06, a));
        }
        shadow_text_c("WEAK SIGNAL - TURN BACK", sz.x * 0.5, sz.y * 0.2, 30.0 * s, RED);
    }
    let (x, y) = (sz.x - 300.0 * s, sz.y - 190.0 * s);
    gauge(x, y, 280.0 * s, 24.0 * s, d.battery / d.battery_max, if d.battery < 10.0 { RED } else { neon(4).scale(0.7) }, &format!("BATTERY  {:.0} s", d.battery), s);
    gauge(x, y + 34.0 * s, 280.0 * s, 24.0 * s, signal, if signal < 0.3 { RED } else { neon(1).scale(0.7) }, "SIGNAL", s);
    let honk = if d.honk_cd > 0.0 { "E (wait)" } else { "E honk" };
    shadow_text("Click shoot   R-click tag", x, y + 84.0 * s, 22.0 * s, WHITE);
    shadow_text(&format!("{honk}   Space/C fly   Q back"), x, y + 108.0 * s, 22.0 * s, WHITE);
}

/// The activity's scoreboard under the objective, and the big GET READY / FAILED banners.
fn draw_activity_hud(a: &Activity, t: f32) {
    let s = ui_scale();
    let sz = p::screen_size();
    let cx = sz.x * 0.5;
    let col = neon(a.theme.neon());
    let mut lines = vec![a.status()];
    if let Some(d) = a.detail() {
        lines.push(d);
    }
    let w = lines.iter().map(|l| p::text_width(l, 24.0 * s)).fold(0.0f32, f32::max);
    let h = 30.0 * s * lines.len() as f32 + 10.0 * s;
    panel(cx - w * 0.5 - 14.0 * s, 64.0 * s, w + 28.0 * s, h, col);
    for (i, l) in lines.iter().enumerate() {
        shadow_text_c(l, cx, 64.0 * s + (28.0 + 30.0 * i as f32) * s, 24.0 * s, if i == 0 { WHITE } else { YELLOW });
    }
    match a.phase {
        Phase::Ready(left) => {
            shadow_text_c(a.title(), cx, sz.y * 0.4, 64.0 * s, col.lerp(WHITE, pulse(t, 6.0, 0.0) * 0.4));
            shadow_text_c(a.howto(), cx, sz.y * 0.4 + 46.0 * s, 28.0 * s, WHITE);
            shadow_text_c(&format!("GET READY  {}", left.ceil() as u32), cx, sz.y * 0.4 + 100.0 * s, 48.0 * s, YELLOW);
        }
        Phase::Lost(_) => {
            shadow_text_c("FAILED!", cx, sz.y * 0.42, 80.0 * s, RED.lerp(YELLOW, pulse(t, 8.0, 0.0)));
        }
        _ => {}
    }
}

/// Everything extra the UFO shows: shield, weapons, radar, off-screen markers, enemy health.
fn draw_flight_hud(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    let cx = sz.x * 0.5;
    let u = &g.ufo;

    // Shield flash (cyan) when a bolt hits the shield.
    if g.shield_flash > 0.0 && g.ufo_shield > 0.0 {
        p::draw_rect(0.0, 0.0, sz.x, sz.y, Color::rgba(0.2, 0.8, 1.0, (g.shield_flash * 0.5).min(0.2)));
    }
    // Shield bar above the turbo gauge.
    let (bx, bw, bh) = (20.0 * s, 280.0 * s, 24.0 * s);
    let by = sz.y - 150.0 * s - 36.0 * s;
    let low = g.ufo_shield < 0.3;
    let col = if g.ufo_shield <= 0.0 { RED } else if low { Color::rgb(1.0, 0.7, 0.2) } else { Color::rgb(0.25, 0.85, 1.0) };
    gauge(bx, by, bw, bh, g.ufo_shield, col, if g.ufo_shield <= 0.0 { "SHIELD DOWN!" } else { "SHIELD" }, s);

    // Weapon selector (bottom centre).
    let (w, h, gap) = (150.0 * s, 46.0 * s, 10.0 * s);
    let x0 = cx - (3.0 * w + 2.0 * gap) * 0.5;
    for (i, wp) in Weapon::ALL.iter().enumerate() {
        let x = x0 + i as f32 * (w + gap);
        let y = sz.y - 70.0 * s;
        let on = *wp == g.weapon;
        p::draw_rect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, if on { YELLOW } else { Color::rgba(0.3, 0.3, 0.4, 0.6) });
        p::draw_rect(x, y, w, h, Color::rgba(0.05, 0.0, 0.12, 0.85));
        let label = if *wp == Weapon::Missiles { format!("{} {} x{}", i + 1, wp.name(), g.missiles.floor() as u32) } else { format!("{} {}", i + 1, wp.name()) };
        let c = if on { WHITE } else { Color::rgb(0.6, 0.6, 0.7) };
        let tw = p::text_width(&label, 19.0 * s);
        p::draw_text(&label, x + (w - tw) * 0.5, y + 30.0 * s, 19.0 * s, c);
        if *wp == Weapon::Missiles {
            p::draw_rect(x, y + h - 5.0 * s, w * (g.missiles / MAX_MISSILES).clamp(0.0, 1.0), 5.0 * s, neon(2));
        }
    }

    // Radar: heading up, 220 m range.
    let range = 220.0;
    let r = 92.0 * s;
    let (rx, ry) = (sz.x - 128.0 * s, sz.y - 210.0 * s);
    p::draw_circle(rx, ry, r, Color::rgba(0.02, 0.02, 0.1, 0.72));
    p::draw_ring(rx, ry, r, 2.0, Color::rgba(0.4, 0.9, 1.0, 0.7));
    p::draw_ring(rx, ry, r * 0.5, 1.0, Color::rgba(0.4, 0.9, 1.0, 0.3));
    let fwd = Vec2::from_yaw(u.yaw);
    let right = fwd.right_of();
    let blip = |pos: Vec2| -> Option<(f32, f32)> {
        let rel = pos - u.pos;
        let (x, f) = (rel.dot(right), rel.dot(fwd));
        let d = (x * x + f * f).sqrt();
        if d > range {
            return None;
        }
        Some((rx + x / range * r, ry - f / range * r))
    };
    for pk in &g.pickups {
        if let Some((x, y)) = blip(Vec2::new(pk.pos.x, pk.pos.z)) {
            let c = if pk.kind == PickupKind::Repair { Color::rgb(0.3, 1.0, 0.45) } else { YELLOW };
            p::draw_rect(x - 3.0 * s, y - 3.0 * s, 6.0 * s, 6.0 * s, c);
        }
    }
    for b in &g.bolts {
        if let Some((x, y)) = blip(Vec2::new(b.pos.x, b.pos.z)) {
            p::draw_circle(x, y, 1.8 * s, Color::rgb(1.0, 0.5, 0.2));
        }
    }
    for e in g.saucers.iter().filter(|e| e.alive) {
        if let Some((x, y)) = blip(e.pos) {
            let dy = e.y - u.y;
            let size = if e.free { 4.0 } else { 3.0 } * s * if e.kind == Kind::Heavy { 1.5 } else { 1.0 };
            p::draw_circle(x, y, size, e.color);
            if dy > 8.0 {
                p::draw_rect(x - 1.0, y - size - 5.0 * s, 2.0, 5.0 * s, e.color);
            } else if dy < -8.0 {
                p::draw_rect(x - 1.0, y + size, 2.0, 5.0 * s, e.color);
            }
        }
    }
    p::draw_circle(rx, ry, 3.5 * s, WHITE);
    p::draw_rect(rx - 1.0, ry - 12.0 * s, 2.0, 9.0 * s, WHITE);

    // Off-screen raider markers on an ellipse around the crosshair, plus health bars.
    let ellipse = Vec2::new(sz.x * 0.42, sz.y * 0.38);
    let centre = Vec2::new(cx, sz.y * 0.5);
    let (sp, cp) = u.pitch.sin_cos();
    let mut near: Vec<&Ufo> = g.saucers.iter().filter(|e| e.alive && e.free && e.pos.dist(u.pos) < 240.0).collect();
    near.sort_by(|a, b| a.pos.dist(u.pos).partial_cmp(&b.pos.dist(u.pos)).unwrap());
    for e in near.into_iter().take(10) {
        let c = e.centre();
        let on = p::world_to_screen(c).filter(|q| q.x > 0.0 && q.x < sz.x && q.y > 0.0 && q.y < sz.y);
        if let Some(q) = on {
            if e.hp < e.max_hp {
                let d = (c - u.centre()).len();
                if let Some(top) = p::world_to_screen(c + Vec3::new(0.0, 3.4, 0.0)) {
                    if d < 160.0 {
                        let bw = 46.0 * s;
                        p::draw_rect(top.x - bw * 0.5 - 1.0, top.y - 1.0, bw + 2.0, 7.0 * s, Color::rgba(0.0, 0.0, 0.0, 0.7));
                        p::draw_rect(top.x - bw * 0.5, top.y, bw * (e.hp / e.max_hp).clamp(0.0, 1.0), 5.0 * s, RED);
                    }
                }
            }
            let _ = q;
            continue;
        }
        let rel = c - u.centre();
        let (vx, vf) = (rel.x * right.x + rel.z * right.y, rel.x * fwd.x + rel.z * fwd.y);
        let up = rel.y * cp - vf * sp;
        let mut dir = Vec2::new(vx, -up);
        if dir.len() < 1e-3 {
            dir = Vec2::new(0.0, 1.0);
        }
        let dir = dir.norm();
        let pos = centre + Vec2::new(dir.x * ellipse.x, dir.y * ellipse.y);
        let d = rel.len();
        let size = (7.0 + 9.0 * (1.0 - d / 240.0).clamp(0.0, 1.0)) * s;
        let a = if d < 60.0 { 0.55 + 0.45 * pulse(g.anim_time, 10.0, 0.0) } else { 0.8 };
        p::draw_circle(pos.x, pos.y, size + 3.0, Color::rgba(0.0, 0.0, 0.0, 0.6));
        p::draw_circle(pos.x, pos.y, size, Color::rgba(e.color.r, e.color.g, e.color.b, a));
    }
}

/// An X around the crosshair when a shot lands (red when it kills).
fn draw_hit_marker(g: &Game) {
    if g.hit_marker <= 0.0 || (g.drive.is_some() && !g.flying) {
        return;
    }
    let s = ui_scale();
    let sz = p::screen_size();
    let (cx, cy) = (sz.x * 0.5, sz.y * 0.5);
    let k = (g.hit_marker / 0.35).clamp(0.0, 1.0);
    let col = if g.hit_kill { Color::rgba(1.0, 0.2, 0.2, 0.4 + 0.6 * k) } else { Color::rgba(1.0, 1.0, 1.0, 0.4 + 0.6 * k) };
    let reach = (if g.hit_kill { 22.0 } else { 16.0 } + (1.0 - k) * 6.0) * s;
    for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        for step in 0..6 {
            let d = (7.0 * s) + (reach - 7.0 * s) * step as f32 / 5.0;
            p::draw_rect(cx + sx * d * 0.8 - 1.5 * s, cy + sy * d * 0.8 - 1.5 * s, 3.0 * s, 3.0 * s, col);
        }
    }
}

/// Floating text anchored in the world: trunk counters over cars, popups, finish sign.
fn draw_labels(g: &Game) {
    if matches!(g.mode, Mode::Title | Mode::Shop) {
        return;
    }
    let s = ui_scale();
    street::draw_street_labels(g);
    if g.drive.is_none() && !g.flying {
        let u = &g.ufo;
        let dist = (Vec3::from_xz(u.pos, 0.0) - g.camera().pos).len();
        if let Some(sp) = p::world_to_screen(Vec3::from_xz(u.pos, 3.2)) {
            if dist < 90.0 {
                let size = (34.0 * s * (22.0 / dist.max(6.0)).clamp(0.55, 1.3)).max(16.0);
                let w = p::text_width("FLY!", size);
                p::draw_rect(sp.x - w * 0.5 - 8.0, sp.y - size * 0.85, w + 16.0, size * 1.1, Color::rgba(0.0, 0.0, 0.0, 0.55));
                p::draw_text("FLY!", sp.x - w * 0.5, sp.y, size, Color::rgb(0.95, 0.4, 1.0));
            }
        }
    }
    if g.drive.is_none() && !g.flying {
        for c in &g.cars {
            let Some(sp) = p::world_to_screen(Vec3::from_xz(c.pos, 2.8)) else { continue };
            let dist = (Vec3::from_xz(c.pos, 0.0) - g.camera().pos).len();
            if dist > 70.0 {
                continue;
            }
            let (txt, col) = ("DRIVE!".to_owned(), Color::rgb(0.3, 1.0, 0.4));
            let size = (34.0 * s * (22.0 / dist.max(6.0)).clamp(0.55, 1.3)).max(16.0);
            let w = p::text_width(&txt, size);
            p::draw_rect(sp.x - w * 0.5 - 8.0, sp.y - size * 0.85, w + 16.0, size * 1.1, Color::rgba(0.0, 0.0, 0.0, 0.55));
            p::draw_text(&txt, sp.x - w * 0.5, sp.y, size, col);
        }
    }
    for a in g.allies.iter().filter(|a| !a.recruited) {
        let Some(sp) = p::world_to_screen(Vec3::from_xz(a.pos, a.y + 2.9)) else { continue };
        let dist = (Vec3::from_xz(a.pos, 0.0) - g.camera().pos).len();
        if dist > 90.0 {
            continue;
        }
        let size = (30.0 * s * (22.0 / dist.max(6.0)).clamp(0.55, 1.3)).max(14.0);
        let txt = "JOIN US!";
        let w = p::text_width(txt, size);
        p::draw_rect(sp.x - w * 0.5 - 8.0, sp.y - size * 0.85, w + 16.0, size * 1.1, Color::rgba(0.0, 0.0, 0.0, 0.55));
        p::draw_text(txt, sp.x - w * 0.5, sp.y, size, YELLOW);
    }
    let cam_at = g.camera().pos;
    for c in &g.cops {
        // Tagged cops show through walls; the others just show what they're thinking.
        let (txt, col) = match c.state {
            _ if c.tagged > 0.0 => (format!("COP {:.0} m", c.pos.dist(cam_at.xz())), Color::rgb(0.45, 0.75, 1.0)),
            CopState::Chase if g.wanted.stars > 0 => ("!".to_owned(), RED),
            CopState::Investigate | CopState::Search(_) => ("?".to_owned(), YELLOW),
            _ => continue,
        };
        if c.pos.dist(cam_at.xz()) > if c.tagged > 0.0 { 200.0 } else { 60.0 } {
            continue;
        }
        if let Some(sp) = p::world_to_screen(Vec3::from_xz(c.pos, 2.7)) {
            shadow_text_c(&txt, sp.x, sp.y, if txt.len() == 1 { 48.0 } else { 26.0 } * s, col);
        }
    }
    for pu in &g.popups {
        let k = 1.0 - pu.ttl / 0.9;
        if let Some(sp) = p::world_to_screen(pu.pos + Vec3::new(0.0, k * 0.9, 0.0)) {
            let size = 44.0 * s * (1.0 + (1.0 - k) * 0.3);
            let col = [RED, YELLOW, neon(1)][(pu.text.len()) % 3];
            shadow_text_c(pu.text, sp.x, sp.y, size, col);
        }
    }
    if g.interior.is_none() {
        if let Some(sp) = p::world_to_screen(Vec3::new(world::FINISH_X, 21.0, 0.0)) {
            shadow_text_c("FINISH", sp.x, sp.y, 70.0 * s, neon(3));
        }
    }
    // Door signs on the Strip, and the exit sign inside a building.
    let cam = g.camera().pos;
    for (i, d) in g.world.doors.iter().enumerate() {
        if g.interior.is_some() {
            break;
        }
        let at = Vec3::new(d.pos.x, 7.9, d.pos.y);
        let dist = (at - cam).len();
        if dist > 70.0 {
            continue;
        }
        if let Some(sp) = p::world_to_screen(at) {
            let size = (26.0 * s * (30.0 / dist.max(8.0)).clamp(0.5, 1.2)).max(13.0);
            let txt = if g.cleared[i] { format!("{} (CLEARED)", d.name) } else { d.name.to_owned() };
            let w = p::text_width(&txt, size);
            p::draw_rect(sp.x - w * 0.5 - 8.0, sp.y - size * 0.85, w + 16.0, size * 1.1, Color::rgba(0.0, 0.0, 0.0, 0.55));
            p::draw_text(&txt, sp.x - w * 0.5, sp.y, size, if g.cleared[i] { neon(4) } else { neon(d.theme.neon()) });
        }
    }
    if let Some(it) = &g.interior {
        let ex = it.centre + Vec2::new(-it.half.x, 0.0);
        if let Some(sp) = p::world_to_screen(Vec3::new(ex.x + 0.5, 6.2, ex.y)) {
            shadow_text_c("EXIT", sp.x, sp.y, 44.0 * s, neon(4));
        }
    }
    // Coffee station names and the customer's order.
    if let Some(Activity { st: St::Barista { order, .. }, .. }) = &g.activity {
        for (i, name) in act::STATIONS.iter().enumerate() {
            let sp3 = act::station_spot(i);
            if let Some(sp) = p::world_to_screen(Vec3::new(sp3.x + 1.8, 2.9, sp3.y)) {
                shadow_text_c(name, sp.x, sp.y, 24.0 * s, station_color(i).lerp(WHITE, 0.3));
            }
        }
        let cc = interior::CENTRE + interior::COFFEE_COUNTER;
        if let Some(sp) = p::world_to_screen(Vec3::new(cc.x + 1.6, 3.0, cc.y)) {
            shadow_text_c(&format!("\"ONE {}, PLEASE!\"", act::RECIPES[*order].0), sp.x, sp.y, 26.0 * s, YELLOW);
        }
    }
}

// ================================================================ menus ===

fn clown_title(text: &str, cx: f32, y: f32, size: f32, t: f32) {
    let colors = [RED, YELLOW, BLUE];
    // Fixed advance (the font is monospaced) so big letters never collide.
    let widths: Vec<f32> = text.chars().map(|_| size * 0.52).collect();
    let total: f32 = widths.iter().sum();
    let mut x = cx - total * 0.5;
    for (i, ch) in text.chars().enumerate() {
        let bounce = (t * 3.0 + i as f32 * 0.6).sin() * size * 0.06;
        let st = ch.to_string();
        p::draw_text(&st, x + 4.0, y + bounce + 5.0, size, Color::rgba(0.0, 0.0, 0.0, 0.8));
        p::draw_text(&st, x, y + bounce, size, colors[i % 3]);
        x += widths[i];
    }
}

fn dim_screen() {
    let sz = p::screen_size();
    p::draw_rect(0.0, 0.0, sz.x, sz.y, Color::rgba(0.02, 0.0, 0.06, 0.62));
}

fn draw_title(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    let cx = sz.x * 0.5;
    dim_screen();
    clown_title("CLOWNPUNK", cx, sz.y * 0.28, 120.0 * s, g.anim_time);
    shadow_text_c("skate. rob. run.", cx, sz.y * 0.28 + 52.0 * s, 32.0 * s, Color::rgb(1.0, 0.15, 0.7));
    let lines = [
        "Rob the glowing buildings, dodge the cops and drive the loot to the finish arch.",
        "Get caught or eaten and you drop the whole bag!",
        "W / S  push / brake      A / D or mouse  turn      SPACE  ollie",
        "LEFT CLICK  shoot      E  get in a car or go through a door (stand next to it)",
        "Q  drone      1-4  gadgets      F  get out of car      M  sound      V  graphics      ESC  pause",
    ];
    let mut y = sz.y * 0.505;
    for l in lines {
        shadow_text_c(l, cx, y, 24.0 * s, WHITE);
        y += 32.0 * s;
    }
    street::draw_difficulty(g, sz.y * 0.725);
    if !g.present.is_empty() {
        shadow_text_c(&g.present, cx, sz.y * 0.415, 34.0 * s, neon(4).lerp(YELLOW, pulse(g.anim_time, 4.0, 0.0)));
    }
    shadow_text(concat!("v", env!("CARGO_PKG_VERSION")), 20.0 * s, sz.y - 18.0 * s, 24.0 * s, Color::rgb(0.6, 0.6, 0.7));
    if (g.anim_time * 2.0).sin() > -0.3 {
        shadow_text_c("Click or press ENTER to start", cx, sz.y * 0.88, 38.0 * s, YELLOW);
    }
    shadow_text_c(&format!("B: upgrade shop (${})      Q: quit", g.save.money), cx, sz.y * 0.94, 26.0 * s, Color::rgb(0.8, 0.8, 0.9));
    if g.save.high_score > 0 {
        shadow_text_c(&format!("BEST SCORE  {}", g.save.high_score), cx, sz.y * 0.485, 28.0 * s, YELLOW);
    }
}

fn draw_pause(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    dim_screen();
    shadow_text_c("PAUSED", sz.x * 0.5, sz.y * 0.4, 96.0 * s, YELLOW);
    shadow_text_c("ESC / click: resume     R: restart     Q: quit  (drops your loot)", sz.x * 0.5, sz.y * 0.54, 30.0 * s, WHITE);
    shadow_text_c(&format!("V: graphics ({})     M: sound", if g.save.low_graphics == 1 { "LOW" } else { "HIGH" }), sz.x * 0.5, sz.y * 0.6, 26.0 * s, WHITE);
}

fn draw_game_over(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    dim_screen();
    shadow_text_c(if g.busted { "BUSTED!" } else { "GAME OVER" }, sz.x * 0.5, sz.y * 0.4, 100.0 * s, RED);
    shadow_text_c(if g.busted { "The cops got the clown." } else { "The zombies got the clown." }, sz.x * 0.5, sz.y * 0.5, 34.0 * s, WHITE);
    if g.lost > 0 {
        shadow_text_c(&format!("You dropped ${} of loot.", g.lost), sz.x * 0.5, sz.y * 0.555, 34.0 * s, Color::rgb(1.0, 0.6, 0.3));
    }
    draw_summary(g, sz.y * 0.63);
    draw_end_keys(g);
}

fn draw_win(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    dim_screen();
    let secs = g.final_time;
    clown_title("YOU WIN!", sz.x * 0.5, sz.y * 0.36, 110.0 * s, g.anim_time);
    shadow_text_c(&format!("Run time  {:02}:{:05.2}", (secs / 60.0) as u32, secs % 60.0), sz.x * 0.5, sz.y * 0.5, 50.0 * s, neon(1));
    let haul = if g.banked > 0 { format!("${} BANKED!", g.banked) } else { "You got away... with nothing. Rob something next time!".to_owned() };
    shadow_text_c(&haul, sz.x * 0.5, sz.y * 0.58, if g.banked > 0 { 50.0 } else { 28.0 } * s, neon(4));
    let job = if g.job_paid > 0 { format!("Including the job bonus: ${}", g.job_paid) } else { format!("Job not done: {}", g.job.label().0) };
    shadow_text_c(&job, sz.x * 0.5, sz.y * 0.615, 26.0 * s, if g.job_paid > 0 { YELLOW } else { Color::rgb(0.7, 0.65, 0.8) });
    draw_summary(g, sz.y * 0.67);
    draw_end_keys(g);
}

fn draw_end_keys(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    street::draw_difficulty(g, sz.y * 0.8);
    shadow_text_c(&format!("R: new run      B: upgrade shop (${})      Q: quit", g.save.money), sz.x * 0.5, sz.y * 0.95, 34.0 * s, YELLOW);
}

fn draw_shop(g: &Game) {
    let s = ui_scale();
    let sz = p::screen_size();
    let cx = sz.x * 0.5;
    dim_screen();
    let page = g.shop_page;
    clown_title(["UPGRADES", "GADGETS", "STYLE"][page], cx, sz.y * 0.13, 80.0 * s, g.anim_time);
    shadow_text_c(&format!("YOU HAVE ${}", g.save.money), cx, sz.y * 0.2, 38.0 * s, neon(4));
    for (i, name) in ["UPGRADES", "GADGETS", "STYLE"].iter().enumerate() {
        shadow_text_c(name, cx + (i as f32 - 1.0) * 240.0 * s, sz.y * 0.25, 28.0 * s, if i == page { YELLOW } else { Color::rgb(0.5, 0.45, 0.6) });
    }
    let rows = if page == 0 {
        Upgrade::ALL
            .iter()
            .map(|u| {
                let (name, what) = u.label();
                let price = u.price(g.level(*u));
                (name.to_owned(), what.to_owned(), price.map_or("MAX".to_owned(), |p| format!("${p}")), price.is_some_and(|p| p <= g.save.money))
            })
            .collect()
    } else {
        street::shop_rows(g)
    };
    let w = 880.0 * s;
    let step = (sz.y * 0.55 / rows.len() as f32).min(76.0 * s);
    let h = step - 10.0 * s;
    for (i, (name, what, tag, can)) in rows.iter().enumerate() {
        let y = sz.y * 0.28 + i as f32 * step;
        let x = cx - w * 0.5;
        panel(x, y, w, h, if *can { YELLOW } else { Color::rgb(0.3, 0.25, 0.4) });
        let base = y + h * 0.5 + 10.0 * s;
        p::draw_text(&format!("{}  {name}", i + 1), x + 18.0 * s, base, 30.0 * s, if *can { YELLOW } else { WHITE });
        p::draw_text(what, x + 340.0 * s, base, 23.0 * s, Color::rgb(0.8, 0.8, 0.9));
        if page == 0 {
            let u = Upgrade::ALL[i];
            for k in 0..u.max_level() {
                let col = if k < g.level(u) { neon(4) } else { Color::rgb(0.25, 0.2, 0.35) };
                p::draw_rect(x + (640.0 + k as f32 * 30.0) * s, y + h * 0.5 - 11.0 * s, 22.0 * s, 22.0 * s, col);
            }
        }
        if page == 2 {
            let (r, gr, b) = crate::heist::STYLES[i].3[0];
            p::draw_rect(x + 660.0 * s, y + h * 0.5 - 12.0 * s, 24.0 * s, 24.0 * s, Color::rgb(r, gr, b));
        }
        p::draw_text(tag, x + w - p::text_width(tag, 30.0 * s) - 18.0 * s, base, 30.0 * s, if *can { neon(4) } else { Color::rgb(0.6, 0.55, 0.7) });
    }
    shadow_text_c(&g.shop_note, cx, sz.y * 0.88, 28.0 * s, WHITE);
    shadow_text_c(&format!("1-{}: buy      TAB: next page      ENTER: start a run      ESC: title      Q: quit", rows.len()), cx, sz.y * 0.94, 28.0 * s, YELLOW);
}

fn draw_summary(g: &Game, y: f32) {
    let s = ui_scale();
    let cx = p::screen_size().x * 0.5;
    let best = if g.new_best { "NEW HIGH SCORE!".to_owned() } else { format!("Best  {}", g.save.high_score) };
    let col = if g.new_best { neon(0).lerp(YELLOW, pulse(g.anim_time, 6.0, 0.0)) } else { Color::rgb(0.8, 0.8, 0.9) };
    shadow_text_c(&format!("SCORE  {}", g.score), cx, y, 46.0 * s, YELLOW);
    shadow_text_c(&best, cx, y + 38.0 * s, 28.0 * s, col);
    let mins = g.run_time as u32;
    let lines = [
        format!("Time {:02}:{:02}    Zombies {}    Saucers {} (open sky {})", mins / 60, mins % 60, g.kills, g.saucers_down, g.sky_kills),
        format!("Best combo x{} (all time x{})    Runs {}", g.best_combo, g.save.best_combo, g.save.runs),
    ];
    for (i, l) in lines.iter().enumerate() {
        shadow_text_c(l, cx, y + 76.0 * s + i as f32 * 30.0 * s, 24.0 * s, Color::rgb(0.8, 0.8, 0.9));
    }
}

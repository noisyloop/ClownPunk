//! What you see of yourself on the skateboard: board, legs, gloves and the Honker,
//! a chrome revolver with a trumpet for a muzzle.
use super::*;

const CHROME: Color = Color::rgb(0.62, 0.64, 0.72);
const GOLD: Color = Color::rgb(0.95, 0.68, 0.18);
const SHINY: Mat = Mat::Of(Tex::Paint);

/// Something to draw in: a place and which way is forward (x), up (y) and right (z).
struct Frame {
    at: Vec3,
    m: Mat3,
}

impl Frame {
    fn to(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.at + self.m.mul_vec(Vec3::new(x, y, z))
    }
    fn tube(&self, a: [f32; 3], b: [f32; 3], ra: f32, rb: f32, col: Color, mat: Mat) {
        p::draw_tube(self.to(a[0], a[1], a[2]), self.to(b[0], b[1], b[2]), ra, rb, col, mat);
    }
    fn blob(&self, c: [f32; 3], r: [f32; 3], col: Color, mat: Mat) {
        p::draw_blob(self.to(c[0], c[1], c[2]), Vec3::new(r[0], r[1], r[2]), &self.m, col, mat);
    }
    fn block(&self, c: [f32; 3], s: [f32; 3], col: Color, mat: Mat) {
        p::draw_box(self.to(c[0], c[1], c[2]), Vec3::new(s[0], s[1], s[2]), &self.m, col, mat);
    }
}

pub(super) fn draw_viewmodel_foot(game: &Game, cam: &CamView) {
    let pl = &game.player;
    let b = view_basis(cam);
    let place = |r: f32, u: f32, f: f32| cam.pos + b.z * r + b.y * u + b.x * f;
    let bob = (pl.bob * 2.0).sin() * 0.006 * (pl.speed() / 10.0).min(1.0);
    let (sleeve, cuff) = game.outfit().unwrap_or((BLUE, RED));
    let view = Frame { at: cam.pos, m: b };

    // Board: nose-up a little so we see its top. Blue deck, black grip tape,
    // red nose, yellow tail, yellow wheels.
    let board = Frame { at: place(0.0, -0.66 + bob, 1.25), m: b.mul(&Mat3::rot_z(0.10)) };
    board.block([0.0, 0.0, 0.0], [1.0, 0.045, 0.32], BLUE, SHINY);
    board.block([0.0, 0.004, 0.0], [0.74, 0.05, 0.26], Color::rgb(0.12, 0.12, 0.16), Mat::Lit);
    for (x, col) in [(0.5, RED), (-0.5, YELLOW)] {
        board.blob([x, 0.0, 0.0], [0.13, 0.024, 0.16], col, SHINY);
    }
    for x in [0.32, -0.32] {
        board.tube([x, -0.06, -0.2], [x, -0.06, 0.2], 0.012, 0.012, CHROME, SHINY);
        for z in [-0.19, 0.19] {
            board.tube([x, -0.06, z - 0.025], [x, -0.06, z + 0.025], 0.055, 0.055, YELLOW, Mat::Lit);
        }
    }
    // Giant clown shoes planted across the board, in baggy trousers.
    for x in [0.17f32, -0.17] {
        board.blob([x, 0.045, 0.04], [0.085, 0.025, 0.2], WHITE, Mat::Lit); // sole
        board.blob([x, 0.075, -0.04], [0.07, 0.06, 0.11], RED, SHINY);
        board.blob([x, 0.075, 0.13], [0.09, 0.065, 0.1], RED, SHINY); // round toe
        for z in [-0.01f32, 0.035, 0.08] {
            board.block([x, 0.137 - (z - 0.02).abs() * 0.12, z], [0.075, 0.008, 0.014], WHITE, Mat::Lit); // laces
        }
        let ankle = board.to(x, 0.11, -0.08);
        let knee = place(-0.17 - x * 0.35, -0.74, 0.52);
        let shin = ankle + (knee - ankle) * 0.3;
        p::draw_tube(ankle, shin, 0.045, 0.05, YELLOW, Mat::Lit); // sock
        p::draw_tube(shin, knee, 0.085, 0.13, sleeve, Mat::Lit);
    }

    // Left hand, held out for balance, or round your loot.
    let left = Frame { at: place(-0.30, -0.29 + bob, 0.58), m: b.mul(&Mat3::rot_z(0.25)) };
    arm(&view, left.to(-0.05, -0.02, -0.01), place(-0.42, -0.52, 0.12), sleeve, cuff);
    let full = game.bag.cash > 0;
    left.blob([0.0, 0.0, 0.0], [0.055, 0.036, 0.05], WHITE, Mat::Lit);
    for k in 0..4 {
        let z = (k as f32 - 1.5) * 0.026;
        let (len, up) = if full { (0.075, 0.05) } else { (0.115 - z.abs() * 0.5, 0.008) };
        left.tube([0.035, 0.005, z], [len, up, z * 1.5], 0.016, 0.014, WHITE, Mat::Lit);
        left.blob([len, up, z * 1.5], [0.014, 0.014, 0.014], WHITE, Mat::Lit);
    }
    left.tube([0.0, 0.0, 0.04], [0.045, 0.02, 0.085], 0.017, 0.014, WHITE, Mat::Lit);
    left.blob([0.045, 0.02, 0.085], [0.014, 0.014, 0.014], WHITE, Mat::Lit);
    if full {
        // The fuller the bag, the bigger the sack.
        let r = 0.045 + 0.035 * (game.bag.kg / game.bag.cap).clamp(0.0, 1.0);
        draw_sack(left.to(0.03, 0.03 + r * 0.8, 0.0), r, &b);
    }

    // The gun turns by the same wobble that steers the bullets.
    let (wy, wp) = pl.wobble();
    let kick = pl.recoil * pl.recoil;
    let gun = Frame {
        at: place(0.23, -0.21 + bob + kick * 0.03, 0.60 - kick * 0.10),
        m: b.mul(&Mat3::rot_y(-wy + 0.05)).mul(&Mat3::rot_z(wp + kick * 0.42)),
    };
    arm(&view, gun.to(-0.06, -0.09, 0.005), place(0.36, -0.50, 0.12), sleeve, cuff);
    draw_honker(&gun, pl, game.anim_time);
}

/// Sleeve and ruffled cuff, from the wrist back to the elbow.
fn arm(view: &Frame, wrist: Vec3, elbow: Vec3, sleeve: Color, cuff: Color) {
    let back = (elbow - wrist).norm();
    p::draw_tube(wrist - back * 0.03, wrist + back * 0.04, 0.034, 0.034, WHITE, Mat::Lit);
    p::draw_tube(wrist + back * 0.035, wrist + back * 0.055, 0.062, 0.066, cuff, Mat::Lit);
    p::draw_tube(wrist + back * 0.055, wrist + back * 0.07, 0.05, 0.05, WHITE, Mat::Lit);
    p::draw_tube(wrist + back * 0.07, elbow, 0.052, 0.10, sleeve, Mat::Lit);
    // Big polka dots.
    for (k, side) in [(0.13, -0.5), (0.2, 0.35), (0.27, -0.2)] {
        let r = 0.05 + (k - 0.07) * 0.12;
        let out = (view.m.y + view.m.z * side).norm();
        p::draw_blob(wrist + back * k + out * r, Vec3::new(0.014, 0.014, 0.014), &view.m, YELLOW, Mat::Lit);
    }
}

fn draw_honker(g: &Frame, pl: &Player, t: f32) {
    let hot = pl.recoil;
    // Frame, grip and its gold cap.
    g.block([0.035, 0.028, 0.0], [0.13, 0.05, 0.036], CHROME, SHINY);
    g.block([0.03, 0.062, 0.0], [0.15, 0.014, 0.026], GOLD, SHINY);
    let ivory = Color::rgb(0.92, 0.88, 0.80);
    g.tube([0.0, 0.015, 0.0], [-0.045, -0.115, 0.0], 0.024, 0.031, ivory, SHINY);
    g.tube([-0.045, -0.115, 0.0], [-0.05, -0.13, 0.0], 0.034, 0.03, GOLD, SHINY);
    // Trigger and guard.
    let guard = [[0.075, 0.0], [0.08, -0.035], [0.05, -0.055], [0.0, -0.05]];
    for w in guard.windows(2) {
        g.tube([w[0][0], w[0][1], 0.0], [w[1][0], w[1][1], 0.0], 0.005, 0.005, GOLD, SHINY);
    }
    g.tube([0.035, 0.0, 0.0], [0.045, -0.035, 0.0], 0.006, 0.004, CHROME, SHINY);

    // The cylinder: six candies. Every shot turns it one place on.
    let turn = -(1.0 - pl.recoil) * TAU / 6.0;
    g.tube([0.05, 0.03, 0.0], [0.13, 0.03, 0.0], 0.046, 0.046, CHROME.scale(0.75), SHINY);
    g.tube([0.125, 0.03, 0.0], [0.134, 0.03, 0.0], 0.048, 0.048, GOLD, SHINY);
    for k in 0..6 {
        let (s, c) = (turn + k as f32 * TAU / 6.0).sin_cos();
        let candy = [RED, YELLOW, Color::rgb(0.2, 0.9, 1.0)][k % 3];
        let (y, z) = (0.03 + s * 0.04, c * 0.04);
        g.tube([0.058, y, z], [0.12, y, z], 0.014, 0.014, candy, SHINY);
        g.blob([0.058, y, z], [0.010, 0.014, 0.014], candy, SHINY);
    }

    // Barrel, with neon rings that light up one after another behind each shot.
    g.tube([0.13, 0.04, 0.0], [0.36, 0.04, 0.0], 0.022, 0.020, CHROME.lerp(Color::rgb(1.0, 0.45, 0.15), hot * 0.5), SHINY);
    g.tube([0.13, 0.012, 0.0], [0.31, 0.012, 0.0], 0.011, 0.011, GOLD, SHINY);
    for k in 0..4 {
        let x = 0.165 + k as f32 * 0.045;
        let glow = (0.45 + 0.2 * pulse(t, 5.0, -(k as f32))).max(1.3 * hot);
        g.tube([x, 0.04, 0.0], [x + 0.012, 0.04, 0.0], 0.029, 0.029, neon(if k % 2 == 0 { 0 } else { 1 }).scale(glow.min(1.0)), Mat::Glow);
    }
    // The trumpet, dark inside, and a red nose for a sight.
    g.tube([0.35, 0.04, 0.0], [0.385, 0.04, 0.0], 0.022, 0.030, GOLD, SHINY);
    g.tube([0.385, 0.04, 0.0], [0.415, 0.04, 0.0], 0.030, 0.062, GOLD, SHINY);
    g.tube([0.414, 0.04, 0.0], [0.417, 0.04, 0.0], 0.053, 0.053, Color::rgb(0.10, 0.05, 0.03), Mat::Lit);
    g.blob([0.36, 0.078, 0.0], [0.013, 0.013, 0.013], RED, Mat::Glow);
    // The rubber bulb at the back: it squeezes when it honks.
    g.tube([-0.05, 0.045, 0.0], [-0.02, 0.04, 0.0], 0.014, 0.018, GOLD, SHINY);
    g.blob([-0.074, 0.046, 0.0], [0.034 + 0.008 * hot, 0.028 - 0.010 * hot, 0.028 - 0.010 * hot], RED, SHINY);

    // The glove round the grip, one finger on the trigger.
    g.blob([-0.035, -0.055, 0.012], [0.038, 0.05, 0.04], WHITE, Mat::Lit);
    for k in 0..3 {
        let (x, y) = (0.012 - k as f32 * 0.012, -0.045 - k as f32 * 0.027);
        g.tube([x - 0.03, y, 0.034], [x + 0.022, y, 0.022], 0.016, 0.015, WHITE, Mat::Lit);
        g.tube([x + 0.022, y, 0.022], [x + 0.016, y, -0.03], 0.015, 0.014, WHITE, Mat::Lit);
        g.blob([x + 0.022, y, 0.022], [0.015, 0.015, 0.015], WHITE, Mat::Lit);
        g.blob([x + 0.016, y, -0.03], [0.014, 0.014, 0.014], WHITE, Mat::Lit);
    }
    g.tube([-0.02, -0.018, 0.034], [0.045, -0.02, 0.022], 0.015, 0.012, WHITE, Mat::Lit);
    g.blob([0.045, -0.02, 0.022], [0.012, 0.012, 0.012], WHITE, Mat::Lit);
    g.tube([-0.045, -0.02, -0.02], [0.012, 0.0, -0.034], 0.016, 0.013, WHITE, Mat::Lit);
    g.blob([0.012, 0.0, -0.034], [0.013, 0.013, 0.013], WHITE, Mat::Lit);

    if pl.recoil <= 0.0 {
        return;
    }
    // Bang: a star of fire, then confetti and a puff of smoke.
    let age = 1.0 - pl.recoil;
    if pl.muzzle > 0.0 {
        let k = (pl.muzzle / 0.07).min(1.0);
        let at = g.to(0.43, 0.04, 0.0);
        let rim: [Vec3; 17] = std::array::from_fn(|i| {
            let a = i as f32 * TAU / 16.0 + 0.2;
            let r = if i % 2 == 0 { 0.20 } else { 0.07 } * (0.5 + 0.5 * k);
            at + (g.m.y * a.sin() + g.m.z * a.cos()) * r + g.m.x * 0.03
        });
        p::draw_fan(at, &rim, Color::rgba(1.0, 0.95, 0.65, 0.95), Color::rgba(1.0, 0.45, 0.1, 0.15));
        p::draw_ball(at, 0.035 * k, Color::rgb(1.0, 0.95, 0.7));
        p::add_light(at + g.m.x * 0.8, 9.0, Color::rgb(1.0, 0.6, 0.25).scale(1.4 * k));
    }
    let puff = 0.03 + 0.10 * age;
    let at = g.to(0.45 + 0.10 * age, 0.05 + 0.06 * age, 0.0);
    p::draw_disc(at, g.m.y * puff, g.m.z * puff, Color::rgba(0.75, 0.72, 0.8, 0.30 * pl.recoil), Color::rgba(0.75, 0.72, 0.8, 0.0));
    for i in 0..12 {
        let r = |n: f32| hash01(i as f32 * 3.7 + n) - 0.5;
        let c = [0.43 + age * (0.35 + 0.3 * r(1.0)), 0.04 + age * 0.35 * r(2.0) - age * age * 0.10, age * 0.4 * r(3.0)];
        let spin = Frame { at: g.to(c[0], c[1], c[2]), m: g.m.mul(&Mat3::rot_x(age * 14.0 + i as f32)) };
        spin.block([0.0; 3], [0.003, 0.012, 0.008], [RED, YELLOW, LIME, neon(1), neon(0)][i % 5], Mat::Glow);
    }
}

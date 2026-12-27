//! Drawing the people of the Strip: ordinary grown-ups, not clowns.
use super::*;
use crate::people::{Hair, Mood, Person, Wearing};

pub(super) fn draw_person(q: &Person, cam: Vec3, t: f32) {
    let l = &q.look;
    let near = (Vec3::from_xz(q.pos, 1.0) - cam).len() < 45.0;
    let lie = q.lying();
    // Feet stay put; the body tips forward in a dive and backwards when hit.
    let tip = if matches!(q.mood, Mood::Dive(_)) { -lie } else { lie } * FRAC_PI_2;
    let m = Mat3::from_yaw(q.yaw).mul(&Mat3::rot_z(tip));
    let origin = Vec3::from_xz(q.pos, 0.16 * lie + q.lift());
    let (h, w) = (l.tall, l.wide);
    let speed = q.vel.len();
    let up = lie < 0.1;
    let swing = if up { (speed / 3.5).min(1.0) * 0.55 + if speed > 0.3 { 0.15 } else { 0.0 } } else { 0.25 };
    let bob = if up { (q.phase * 2.0).sin().abs() * 0.03 * speed.min(3.0) } else { 0.0 };

    // Measured on somebody 1.75 m tall.
    let part = |c: Vec3, r: Vec3, col: Color| p::draw_blob(origin + m.mul_vec(Vec3::new(c.x, c.y * h + bob, c.z * w)), Vec3::new(r.x * w, r.y * h, r.z * w), &m, col, Mat::Lit);
    // A two-piece limb from `top`: the upper part turned `a`, the lower one `b`. Returns its end.
    let limb = |top: Vec3, len: f32, thick: f32, a: f32, b: f32, c1: Color, c2: Color| {
        let mut at = Vec3::new(top.x, top.y * h + bob, top.z * w);
        for (ang, col, th) in [(a, c1, thick), (b, c2, thick * 0.8)] {
            let r = Mat3::rot_z(ang);
            let half = r.mul_vec(Vec3::new(0.0, -len * h * 0.5, 0.0));
            p::draw_blob(origin + m.mul_vec(at + half), Vec3::new(th, len * h * 0.58, th), &m.mul(&r), col, Mat::Lit);
            at = at + half * 2.0;
        }
        at
    };

    let bare = matches!(l.wearing, Wearing::Shorts | Wearing::Skirt | Wearing::Dress);
    let shoe = if l.woman { l.top.scale(0.6) } else { Color::rgb(0.08, 0.07, 0.08) };
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let a = (q.phase + k as f32 * PI).sin() * swing;
        let bend = (-(q.phase + k as f32 * PI).cos()).max(0.0) * swing * 1.2;
        let thigh = if l.wearing == Wearing::Shorts || !bare { l.bottom } else { l.skin };
        let foot = limb(Vec3::new(0.0, 0.88, s * 0.095), 0.41, 0.085, a, a - bend, thigh, if bare { l.skin } else { l.bottom });
        p::draw_blob(origin + m.mul_vec(foot + Vec3::new(0.06, 0.02, 0.0)), Vec3::new(0.14, 0.055, 0.055), &m, shoe, Mat::Lit);
    }
    // Hips, waist, chest.
    let (hip, chest) = if l.woman { (0.17, 0.155) } else { (0.15, 0.19) };
    part(Vec3::new(0.0, 0.92, 0.0), Vec3::new(0.12, 0.13, hip), l.bottom);
    match l.wearing {
        Wearing::Skirt | Wearing::Dress => {
            part(Vec3::new(0.0, 0.74, 0.0), Vec3::new(0.17, 0.2, 0.2), l.bottom);
        }
        Wearing::Suit => part(Vec3::new(0.0, 0.98, 0.0), Vec3::new(0.135, 0.2, 0.175), l.top),
        _ => {}
    }
    part(Vec3::new(0.0, 1.1, 0.0), Vec3::new(0.11, 0.16, if l.woman { 0.125 } else { 0.155 }), l.top);
    part(Vec3::new(0.0, 1.29, 0.0), Vec3::new(0.125, 0.16, chest), l.top);
    part(Vec3::new(0.0, 1.38, 0.0), Vec3::new(0.095, 0.07, chest + 0.03), l.top);
    if l.woman && near {
        part(Vec3::new(0.075, 1.29, 0.0), Vec3::new(0.08, 0.075, 0.13), l.top);
    }
    if l.wearing == Wearing::Suit && near {
        part(Vec3::new(0.095, 1.3, 0.0), Vec3::new(0.035, 0.13, 0.05), WHITE.scale(0.85));
        part(Vec3::new(0.125, 1.27, 0.0), Vec3::new(0.015, 0.11, 0.018), RED.scale(0.7));
    }
    // Arms: swinging, held out in a dive, thrown up when running, or on a phone.
    let sleeve = if matches!(l.wearing, Wearing::Suit | Wearing::Trousers) { l.top } else { l.skin };
    let on_phone = matches!(q.mood, Mood::Idle(_)) && l.tall * 100.0 % 3.0 < 1.0;
    for (k, s) in [-1.0f32, 1.0].into_iter().enumerate() {
        let a = -(q.phase + k as f32 * PI).sin() * swing;
        let (a1, a2) = match q.mood {
            Mood::Dive(_) => (2.8, 2.9),
            Mood::Down(_) => (0.9, 1.6),
            Mood::Flee(_) => (2.3 + a * 0.4, 2.8 + a * 0.6),
            _ if on_phone && k == 1 => (0.35, 2.0),
            _ => (a, a + 0.25),
        };
        let hand = limb(Vec3::new(0.0, 1.39, s * (chest + 0.045)), 0.27, 0.05, a1, a2, l.top, sleeve);
        p::draw_blob(origin + m.mul_vec(hand), Vec3::new(0.045, 0.055, 0.035), &m, l.skin, Mat::Lit);
        if on_phone && k == 1 {
            p::draw_box(origin + m.mul_vec(hand + Vec3::new(0.03, 0.07, 0.0)), Vec3::new(0.02, 0.15, 0.08), &m, Color::rgb(0.55, 0.75, 0.95), Mat::Glow);
        }
        if l.bag && k == 0 && up {
            p::draw_box(origin + m.mul_vec(hand - Vec3::new(0.0, 0.2, 0.0)), Vec3::new(0.28, 0.2, 0.1), &m, l.top.lerp(Color::rgb(0.3, 0.16, 0.08), 0.7), Mat::Lit);
        }
    }
    // Neck and head.
    part(Vec3::new(0.0, 1.47, 0.0), Vec3::new(0.05, 0.07, 0.05), l.skin.scale(0.92));
    part(Vec3::new(0.01, 1.62, 0.0), Vec3::new(0.1, 0.125, 0.085), l.skin);
    match l.hair {
        Hair::Bald => {}
        Hair::Cap => {
            part(Vec3::new(-0.005, 1.68, 0.0), Vec3::new(0.108, 0.075, 0.095), l.hair_col);
            part(Vec3::new(0.12, 1.665, 0.0), Vec3::new(0.08, 0.012, 0.07), l.hair_col);
        }
        Hair::Afro => part(Vec3::new(-0.025, 1.695, 0.0), Vec3::new(0.15, 0.13, 0.15), l.hair_col),
        _ => {
            part(Vec3::new(-0.02, 1.68, 0.0), Vec3::new(0.107, 0.085, 0.096), l.hair_col);
            part(Vec3::new(-0.05, 1.63, 0.0), Vec3::new(0.075, 0.1, 0.095), l.hair_col);
        }
    }
    match l.hair {
        Hair::Long => {
            part(Vec3::new(-0.075, 1.52, 0.0), Vec3::new(0.05, 0.19, 0.1), l.hair_col);
        }
        Hair::Bun => part(Vec3::new(-0.09, 1.76, 0.0), Vec3::new(0.06, 0.055, 0.06), l.hair_col),
        _ => {}
    }
    if near {
        for s in [-1.0f32, 1.0] {
            if l.shades {
                part(Vec3::new(0.095, 1.635, s * 0.037), Vec3::new(0.022, 0.024, 0.033), Color::rgb(0.03, 0.03, 0.04));
            } else {
                part(Vec3::new(0.092, 1.635, s * 0.035), Vec3::new(0.014, 0.013, 0.02), WHITE);
                part(Vec3::new(0.104, 1.635, s * 0.034), Vec3::new(0.006, 0.01, 0.01), Color::rgb(0.08, 0.05, 0.04));
                part(Vec3::new(0.094, 1.663, s * 0.036), Vec3::new(0.012, 0.005, 0.024), l.hair_col.scale(0.8));
            }
        }
        part(Vec3::new(0.112, 1.605, 0.0), Vec3::new(0.02, 0.026, 0.015), l.skin.scale(0.95));
        let mouth = if l.woman { Color::rgb(0.7, 0.15, 0.2) } else { l.skin.scale(0.6) };
        // Screaming, when there's a reason to.
        let open = if matches!(q.mood, Mood::Flee(_) | Mood::Dive(_)) { 0.024 } else { 0.007 };
        part(Vec3::new(0.098, 1.563, 0.0), Vec3::new(0.012, open, 0.03), mouth);
    }
    // Seeing stars.
    if matches!(q.mood, Mood::Down(_)) {
        let head = origin + m.mul_vec(Vec3::new(0.0, 1.65 * h, 0.0)) + Y * 0.4;
        for k in 0..3 {
            let a = t * 5.0 + k as f32 * TAU / 3.0;
            p::draw_ball(head + Vec3::new(a.cos() * 0.35, 0.0, a.sin() * 0.35), 0.06, YELLOW);
        }
    }
}

//! The big sights of the Strip, and where they stand: the wheel you can ride and
//! the Sphere you can hack. (What happens there is in `state/sights.rs`; the
//! Sphere's inside is a building like the others, see `interior.rs`.)
use crate::collision::Obb;
use crate::config::*;
use crate::math::{DetMath, Vec2, Vec3};
use crate::world::SIDE_WALL_Z;
use std::f32::consts::{FRAC_PI_4, TAU};

/// The gaps left between the buildings: (side of the road, from x, to x). Both are
/// next to a dead-straight stretch, so everything here is square to the road.
pub const WHEEL_GAP: (f32, f32, f32) = (1.0, 341.0, 417.0);
pub const ORB_GAP: (f32, f32, f32) = (-1.0, 642.0, 712.0);

// ------------------------------------------------------------- wheel ---

pub const WHEEL_X: f32 = 379.0;
pub const WHEEL_Z: f32 = SIDE_WALL_Z + 5.5;
pub const WHEEL_R: f32 = 34.0;
pub const HUB_Y: f32 = 38.0;
pub const GONDOLAS: usize = 16;
/// Where you stand to get on (and where you get off).
pub const WHEEL_SPOT: Vec2 = Vec2::new(WHEEL_X, 16.6);
pub const BALLOON_R: f32 = 1.0;

/// Middle of gondola `i`'s floor when the wheel has turned `turn`.
pub fn gondola(turn: f32, i: usize) -> Vec3 {
    let a = turn + i as f32 * TAU / GONDOLAS as f32;
    // Hangs 2.4 m below the rim. Angle 0 is the bottom.
    Vec3::new(WHEEL_X + a.dsin() * WHEEL_R, HUB_Y - a.dcos() * WHEEL_R - 2.4, WHEEL_Z)
}

pub struct Ride {
    pub gondola: usize,
    /// How far round you are, in radians.
    pub gone: f32,
    /// The gold balloons still up.
    pub balloons: Vec<Vec3>,
    pub popped: u32,
}

#[derive(Default)]
pub struct Wheel {
    pub turn: f32,
    pub ride: Option<Ride>,
    /// The balloons are only there once a run.
    pub played: bool,
}

impl Wheel {
    /// Get on whichever gondola is lowest.
    pub fn board(&mut self) {
        let low = (0..GONDOLAS).min_by(|a, b| gondola(self.turn, *a).y.total_cmp(&gondola(self.turn, *b).y)).unwrap_or(0);
        let balloons = if self.played { Vec::new() } else { balloons() };
        self.played = true;
        self.ride = Some(Ride { gondola: low, gone: 0.0, balloons, popped: 0 });
    }

    /// Returns true when your ride is over.
    pub fn update(&mut self, dt: f32) -> bool {
        let step = TAU / WHEEL_SECS * dt;
        self.turn = (self.turn + step) % TAU;
        self.ride.as_mut().is_some_and(|r| {
            r.gone += step;
            r.gone >= TAU
        })
    }

    pub fn seat(&self) -> Option<Vec3> {
        self.ride.as_ref().map(|r| gondola(self.turn, r.gondola))
    }
}

/// Gold balloons hanging over the road, all along your way round.
fn balloons() -> Vec<Vec3> {
    (0..WHEEL_BALLOONS)
        .map(|k| {
            let a = 0.55 + (TAU - 1.1) * k as f32 / (WHEEL_BALLOONS - 1) as f32;
            let r = WHEEL_R + [2.0, -6.0, 6.0][k % 3];
            Vec3::new(WHEEL_X + a.dsin() * r, (HUB_Y - a.dcos() * r).max(8.0), WHEEL_Z - 12.0 - 4.0 * (k % 4) as f32)
        })
        .collect()
}

// ------------------------------------------------------------ sphere ---

pub const ORB_R: f32 = 31.0;
pub const ORB: Vec3 = Vec3::new(677.0, 26.0, -(SIDE_WALL_Z + 5.0 + ORB_R));

pub fn orb_door() -> Vec2 {
    Vec2::new(ORB.x, -(SIDE_WALL_Z - 0.2))
}

/// So the drone and the UFO can't fly into it.
pub fn orb_solids() -> [Obb; 2] {
    [0.0, FRAC_PI_4].map(|a| Obb::new(ORB.xz(), Vec2::new(ORB_R * 0.8, ORB_R * 0.8), a, ORB.y + ORB_R * 0.8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ride_goes_once_round_and_passes_every_balloon() {
        let mut w = Wheel::default();
        for _ in 0..100 {
            w.update(1.0);
        }
        w.board();
        assert!(w.seat().unwrap().y < 5.0, "you get on at the bottom");
        let left = w.ride.as_ref().unwrap().balloons.clone();
        let mut near = vec![f32::MAX; left.len()];
        let (mut top, mut secs) = (0.0f32, 0.0);
        loop {
            let done = w.update(0.1);
            secs += 0.1;
            let s = w.seat().unwrap();
            assert!(s.y > 0.9, "gondolas clear the ground");
            top = top.max(s.y);
            near.iter_mut().zip(&left).for_each(|(n, b)| *n = n.min((*b - s).len()));
            if done {
                break;
            }
        }
        assert!((secs - WHEEL_SECS).abs() < 1.0 && top > 65.0, "{secs} s, {top} m");
        assert!(near.iter().all(|n| *n < 35.0), "{near:?}");
        w.ride = None;
        w.board();
        assert!(w.ride.unwrap().balloons.is_empty(), "balloons only once a run");
    }
}

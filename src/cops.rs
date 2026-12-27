//! Cops: patrol, investigate noises, chase what they see, search where they
//! last saw it, then walk back to their beat. The toy pistol only stuns them.
//!
//! This file is one cop's brain; `state/crime.rs` spawns them and handles contact.
use crate::collision::{resolve_circle, steer_clear, Obb};
use crate::config::*;
use crate::math::{DetMath, angle_diff, Vec2, Vec3};
use crate::platform::rand_range;

pub const RADIUS: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CopState {
    Patrol,
    Investigate,
    Chase,
    /// Seconds of searching left.
    Search(f32),
    Return,
    /// Seconds until back on their feet.
    Stunned(f32),
}

pub struct Cop {
    pub pos: Vec2,
    pub vel: Vec2,
    pub yaw: f32,
    pub state: CopState,
    /// Two ends of the beat; `beat.0` is also where Return goes.
    pub beat: (Vec2, Vec2),
    outbound: bool,
    /// Where they are heading while investigating, chasing or searching.
    pub goal: Vec2,
    /// Sent after you by the wanted level (leaves again when it's over).
    pub extra: bool,
    /// Can see you right now.
    pub sees: bool,
    /// Seconds the drone's tag still shows them through walls.
    pub tagged: f32,
    /// Short pause after grabbing you.
    pub recoil: f32,
    /// How far they see (set by the difficulty), and seconds of pie left in their eyes.
    pub view: f32,
    pub blind: f32,
    /// Seconds spent walking to the current goal (gives up on unreachable ones).
    travel: f32,
    /// Which way round obstacles they are currently going.
    side: f32,
    pub phase: f32,
}

impl Cop {
    pub fn new(pos: Vec2, beat_end: Vec2) -> Cop {
        Cop {
            pos,
            vel: Vec2::ZERO,
            yaw: 0.0,
            state: CopState::Patrol,
            beat: (pos, beat_end),
            outbound: true,
            goal: pos,
            extra: false,
            sees: false,
            tagged: 0.0,
            recoil: 0.0,
            view: VIEW_RANGE,
            blind: 0.0,
            travel: 0.0,
            side: 1.0,
            phase: rand_range(0.0, 6.0),
        }
    }

    pub fn up(&self) -> bool {
        !matches!(self.state, CopState::Stunned(_))
    }
    pub fn tilt(&self) -> f32 {
        match self.state {
            // Falls fast, gets up over the last half second.
            CopState::Stunned(t) => (t * 2.0).min(1.0),
            _ => 0.0,
        }
    }
    pub fn stun(&mut self, secs: f32, push: Vec2) {
        self.state = CopState::Stunned(secs);
        self.sees = false;
        self.vel = push;
    }

    /// Can this cop see a point `y` metres up at `target`? Range, cone, then walls.
    pub fn can_see(&self, target: Vec2, y: f32, obstacles: &[Obb]) -> bool {
        if !self.up() || self.blind > 0.0 {
            return false;
        }
        let from = Vec3::from_xz(self.pos, 1.7);
        let d = Vec3::from_xz(target, y) - from;
        let dist = d.len();
        if dist > self.view {
            return false;
        }
        let flat = target - self.pos;
        if dist > VIEW_NEAR && angle_diff(flat.y.datan2(flat.x), self.yaw).abs() > VIEW_HALF {
            return false;
        }
        let dir = d.norm();
        !obstacles.iter().any(|o| o.ray(from, dir, dist).is_some())
    }

    /// Pie in the face: stagger about until it's wiped off.
    pub fn splat(&mut self) {
        self.blind = PIE_SECS;
        self.sees = false;
        self.state = CopState::Search(PIE_SECS);
        self.goal = self.pos;
    }

    /// Saw you: run at that spot.
    pub fn spot(&mut self, at: Vec2) {
        if self.up() {
            self.state = CopState::Chase;
            self.goal = at;
            self.travel = 0.0;
        }
    }
    /// Heard or was told about something. Never distracts a cop who can see you.
    pub fn investigate(&mut self, at: Vec2) {
        if self.up() && !self.sees && self.blind <= 0.0 {
            self.state = CopState::Investigate;
            self.goal = at;
            self.travel = 0.0;
        }
    }
    /// The heat is off.
    pub fn stand_down(&mut self) {
        if matches!(self.state, CopState::Chase | CopState::Search(_)) {
            self.state = CopState::Return;
        }
    }

    pub fn update(&mut self, dt: f32, run: f32, obstacles: &[Obb]) {
        self.tagged = (self.tagged - dt).max(0.0);
        self.recoil = (self.recoil - dt).max(0.0);
        self.blind = (self.blind - dt).max(0.0);
        self.travel += dt;
        let arrived = |a: Vec2, b: Vec2| a.dist(b) < 1.5;
        let (goal, speed) = match self.state {
            CopState::Stunned(t) => {
                self.vel = self.vel * (1.0 - (5.0 * dt).min(1.0));
                self.pos += self.vel * dt;
                resolve_circle(&mut self.pos, RADIUS, obstacles);
                self.state = if t > dt { CopState::Stunned(t - dt) } else { CopState::Search(SEARCH_SECS) };
                self.goal = self.pos;
                return;
            }
            CopState::Patrol => {
                let end = if self.outbound { self.beat.1 } else { self.beat.0 };
                if arrived(self.pos, end) || self.travel > 25.0 {
                    self.outbound = !self.outbound;
                    self.travel = 0.0;
                }
                (end, COP_WALK)
            }
            CopState::Investigate | CopState::Chase => {
                if !self.sees && (arrived(self.pos, self.goal) || self.travel > 20.0) {
                    self.state = CopState::Search(SEARCH_SECS);
                    self.travel = 0.0;
                }
                (self.goal, if self.state == CopState::Investigate { run * 0.8 } else { run })
            }
            CopState::Search(t) => {
                self.state = if t > dt { CopState::Search(t - dt) } else { CopState::Return };
                if arrived(self.pos, self.goal) || self.travel > 3.0 {
                    self.goal = self.pos + Vec2::from_yaw(rand_range(0.0, std::f32::consts::TAU)) * rand_range(4.0, 9.0);
                    self.travel = 0.0;
                }
                (self.goal, COP_WALK * 1.5)
            }
            CopState::Return => {
                if arrived(self.pos, self.beat.0) {
                    self.state = CopState::Patrol;
                    self.travel = 0.0;
                }
                (self.beat.0, COP_WALK * 1.4)
            }
        };
        let to = goal - self.pos;
        let want = if self.recoil > 0.0 || to.len() < 0.3 {
            Vec2::ZERO
        } else {
            steer_clear(self.pos, to, RADIUS, obstacles, &mut self.side) * speed
        };
        self.vel += (want - self.vel) * (6.0 * dt).min(1.0);
        self.pos += self.vel * dt;
        resolve_circle(&mut self.pos, RADIUS, obstacles);
        // Look where they run, or straight at you while they see you.
        let face = if self.sees { to } else { self.vel };
        if face.len_sq() > 0.1 {
            let turn = angle_diff(face.y.datan2(face.x), self.yaw);
            self.yaw += turn.clamp(-6.0 * dt, 6.0 * dt);
        }
        self.phase += dt * (1.0 + self.vel.len() * 1.8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn sight_needs_range_cone_and_a_clear_line() {
        let mut c = Cop::new(Vec2::ZERO, Vec2::new(10.0, 0.0));
        assert!(c.can_see(Vec2::new(20.0, 0.0), 1.2, &[]));
        assert!(!c.can_see(Vec2::new(VIEW_RANGE + 1.0, 0.0), 1.2, &[]));
        assert!(!c.can_see(Vec2::new(-10.0, 0.0), 1.2, &[]), "behind");
        assert!(c.can_see(Vec2::new(-2.0, 0.0), 1.2, &[]), "right behind them");
        let wall = [Obb::aabb(10.0, 0.0, 0.5, 5.0, 4.0)];
        assert!(!c.can_see(Vec2::new(20.0, 0.0), 1.2, &wall));
        let low = [Obb::aabb(10.0, 0.0, 0.5, 5.0, 0.9)];
        assert!(c.can_see(Vec2::new(20.0, 0.0), 1.2, &low), "over a barrier");
        c.stun(1.0, Vec2::ZERO);
        assert!(!c.can_see(Vec2::new(5.0, 0.0), 1.2, &[]));
    }

    #[test]
    fn a_noise_goes_investigate_search_return_patrol() {
        let mut c = Cop::new(Vec2::ZERO, Vec2::new(0.0, 5.0));
        c.investigate(Vec2::new(12.0, 0.0));
        let mut seen = vec![];
        for _ in 0..(90 * 60) {
            c.update(DT, 6.0, &[]);
            let s = std::mem::discriminant(&c.state);
            if seen.last() != Some(&s) {
                seen.push(s);
            }
        }
        let want = [CopState::Investigate, CopState::Search(0.0), CopState::Return, CopState::Patrol].map(|s| std::mem::discriminant(&s));
        assert_eq!(seen, want);
    }

    #[test]
    fn walks_around_a_van_in_the_way() {
        for dz in [-0.6f32, 0.0, 0.7] {
            for yaw in [0.0f32, 1.4] {
                let van = [Obb::new(Vec2::new(8.0, dz), Vec2::new(2.6, 1.15), yaw, 2.4)];
                let mut c = Cop::new(Vec2::ZERO, Vec2::ZERO);
                c.spot(Vec2::new(16.0, 0.0));
                let mut close = f32::MAX;
                for _ in 0..(8 * 60) {
                    c.update(DT, 6.0, &van);
                    close = close.min(c.pos.dist(Vec2::new(16.0, 0.0)));
                }
                assert!(close < 1.6, "stuck: van offset {dz}, yaw {yaw}, got within {close}");
            }
        }
    }
}

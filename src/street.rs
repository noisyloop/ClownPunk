//! Things to do and things to throw out on the Strip: cash machines, the armored
//! truck, the pie stand, stunt rings, drone races, gadgets and slot machines.
//!
//! This file holds the pieces and how they move by themselves; `state/street.rs`
//! places them and connects them to you, the cops and the bag.
use crate::collision::Obb;
use crate::config::*;
use crate::math::{DetMath, angle_diff, approach, Vec2, Vec3};
use crate::platform::{rand_chance, rand_range};
use crate::world;

/// A cash machine on the sidewalk, facing the road.
pub struct Atm {
    pub pos: Vec2,
    pub yaw: f32,
    pub hp: f32,
}
impl Atm {
    pub fn obb(&self) -> Obb {
        Obb::new(self.pos, Vec2::new(0.5, 0.75), self.yaw, 2.1)
    }
}

/// Cash in the air. Turns into a money sack where it lands.
pub struct Spill {
    pub pos: Vec3,
    pub vel: Vec3,
}

// ------------------------------------------------------------- truck ---

/// The armored truck, driving up and down the Strip.
pub struct Truck {
    pub x: f32,
    /// Distance right of the centre line, and the lane it is heading for.
    pub off: f32,
    lane: f32,
    /// +1 toward the finish, -1 back.
    pub dir: f32,
    pub yaw: f32,
    pub hp: u32,
    pub hit_cd: f32,
    pub rolled: f32,
}

const TRUCK_LANES: [f32; 5] = [3.5, -3.5, 9.3, -9.3, 0.0];

impl Truck {
    pub fn new(x: f32) -> Truck {
        Truck { x, off: 3.5, lane: 3.5, dir: 1.0, yaw: world::road_yaw(x), hp: TRUCK_HP, hit_cd: 0.0, rolled: 0.0 }
    }
    pub fn pos(&self) -> Vec2 {
        world::road_point(self.x, self.off)
    }
    pub fn obb(&self) -> Obb {
        Obb::new(self.pos(), Vec2::new(3.0, 1.25), self.yaw, 2.8)
    }
    /// Room to drive in this lane for the next stretch?
    fn clear(&self, lane: f32, boxes: &[Obb]) -> bool {
        (-1..=9).all(|k| {
            let x = self.x + self.dir * k as f32 * 3.0;
            let p = world::road_point(x, lane);
            let on_ramp = world::in_clear_zone(x) && lane.abs() < 8.5;
            !on_ramp && boxes.iter().all(|o| o.push_out(p, 1.7).is_none())
        })
    }
    pub fn update(&mut self, dt: f32, boxes: &[Obb]) {
        self.hit_cd = (self.hit_cd - dt).max(0.0);
        if (self.dir > 0.0 && self.x > world::FINISH_X - 70.0) || (self.dir < 0.0 && self.x < world::STRIP_START + 60.0) {
            self.dir = -self.dir;
        }
        if !self.clear(self.lane, boxes) {
            if let Some(l) = TRUCK_LANES.into_iter().find(|l| self.clear(*l, boxes)) {
                self.lane = l;
            }
        }
        let before = self.pos();
        self.off = approach(self.off, self.lane, 5.0 * dt);
        self.x += self.dir * TRUCK_SPEED * dt;
        self.rolled += TRUCK_SPEED * dt;
        let d = self.pos() - before;
        self.yaw += angle_diff(d.y.datan2(d.x), self.yaw).clamp(-2.5 * dt, 2.5 * dt);
    }
}

// --------------------------------------------------------- pie stand ---

pub struct Stand {
    pub pos: Vec2,
    /// Unit vector pointing at the road.
    pub front: Vec2,
    pub open: bool,
}
impl Stand {
    pub fn obb(&self) -> Obb {
        Obb::new(self.pos, Vec2::new(0.8, 2.4), self.front.y.datan2(self.front.x), 1.1)
    }
}

/// A painted face sliding along above the stand.
pub struct Face {
    pub along: f32,
    pub y: f32,
    pub vel: f32,
    /// Seconds since a pie hit it.
    pub hit: Option<f32>,
}

/// A go at the pie stand.
pub struct PieGame {
    pub stand: usize,
    pub left: f32,
    pub hits: u32,
    pub faces: Vec<Face>,
    spawn: f32,
}
pub const FACE_R: f32 = 0.9;

impl PieGame {
    pub fn new(stand: usize) -> PieGame {
        PieGame { stand, left: PIE_GAME_SECS, hits: 0, faces: Vec::new(), spawn: 0.0 }
    }
    pub fn update(&mut self, dt: f32) {
        self.left -= dt;
        self.spawn -= dt;
        if self.spawn <= 0.0 && self.faces.len() < 5 {
            self.spawn = rand_range(0.6, 1.1);
            let dir = if rand_chance(0.5) { 1.0 } else { -1.0 };
            let y = [2.4, 3.9, 5.4][(rand_range(0.0, 3.0) as usize).min(2)];
            self.faces.push(Face { along: -dir * 7.0, y, vel: dir * rand_range(2.0, 4.0), hit: None });
        }
        for f in &mut self.faces {
            match &mut f.hit {
                Some(t) => *t += dt,
                None => f.along += f.vel * dt,
            }
        }
        self.faces.retain(|f| f.along.abs() <= 7.2 && f.hit.is_none_or(|t| t < 0.5));
    }
}
pub fn face_pos(s: &Stand, f: &Face) -> Vec3 {
    Vec3::from_xz(s.pos - s.front * 1.2 + s.front.right_of() * f.along, f.y)
}

/// A flying pie.
pub struct Pie {
    pub pos: Vec3,
    pub vel: Vec3,
}
pub const PIE_GRAVITY: f32 = 9.0;

// ------------------------------------------------- rings and races ---

/// A stunt ring hanging past a ramp.
pub struct Ring {
    pub pos: Vec3,
    pub taken: bool,
    /// This ramp's jump money was paid.
    pub jumped: bool,
}
pub const RING_R: f32 = 3.2;

/// Gates for the drone. Flying through the first one starts the clock.
pub struct Race {
    pub gates: Vec<Vec3>,
    pub next: usize,
    pub left: f32,
    pub won: bool,
}
pub const GATE_R: f32 = 2.6;

impl Race {
    pub fn new(x: f32) -> Race {
        let gates = (0..8)
            .map(|k| {
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                Vec3::from_xz(world::road_point(x + 10.0 * k as f32, side * rand_range(2.0, 7.0)), rand_range(5.0, 12.0))
            })
            .collect();
        Race { gates, next: 0, left: RACE_SECS, won: false }
    }
    pub fn running(&self) -> bool {
        self.next > 0 && !self.won
    }
    pub fn reset(&mut self) {
        self.next = 0;
        self.left = RACE_SECS;
    }
}

// ----------------------------------------------------------- gadgets ---

/// Something you dropped that lasts a while (smoke, a decoy).
pub struct Lasting {
    pub pos: Vec2,
    pub ttl: f32,
}

pub fn in_smoke(clouds: &[Lasting], p: Vec2) -> bool {
    clouds.iter().any(|c| c.pos.dist(p) < SMOKE_RADIUS)
}

/// Is the line from `a` to `b` blocked by smoke?
pub fn smoke_between(clouds: &[Lasting], a: Vec2, b: Vec2) -> bool {
    let d = b - a;
    clouds.iter().any(|c| {
        let t = if d.len_sq() > 0.0 { ((c.pos - a).dot(d) / d.len_sq()).clamp(0.0, 1.0) } else { 0.0 };
        (a + d * t).dist(c.pos) < SMOKE_RADIUS
    })
}

/// A slot machine spinning.
pub struct Spin {
    /// Seconds since you pulled.
    pub t: f32,
    pub reels: [usize; 3],
    pub win: u32,
    pub paid: bool,
}
pub const SPIN_SECS: f32 = 1.5;

/// Everything on the street, in one place.
#[derive(Default)]
pub struct Street {
    pub atms: Vec<Atm>,
    pub spills: Vec<Spill>,
    pub truck: Option<Truck>,
    pub stands: Vec<Stand>,
    pub game: Option<PieGame>,
    pub pies: Vec<Pie>,
    pub rings: Vec<Ring>,
    pub races: Vec<Race>,
    pub bananas: Vec<Vec2>,
    pub smoke: Vec<Lasting>,
    pub decoys: Vec<Lasting>,
    pub spin: Option<Spin>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    #[test]
    fn the_truck_keeps_to_the_road_and_dodges_things_both_ways() {
        for _ in 0..4 {
            let w = World::generate();
            let mut t = Truck::new(500.0);
            let (mut turns, mut bumps, mut last) = (0, 0, t.dir);
            let n = 400 * 30;
            for _ in 0..n {
                let near: Vec<Obb> = w.statics.iter().filter(|o| (o.center.x - t.x).abs() < 45.0).copied().collect();
                t.update(1.0 / 30.0, &near);
                turns += (t.dir != last) as u32;
                last = t.dir;
                assert!(t.off.abs() < 10.0);
                bumps += near.iter().any(|o| o.height < 10.0 && o.push_out(t.pos(), 1.0).is_some()) as u32;
            }
            assert!(turns >= 2, "went both ways");
            assert!(bumps < n / 50, "drove through things for {bumps} of {n} ticks");
        }
    }

    #[test]
    fn smoke_blocks_the_line_through_it_only() {
        let c = [Lasting { pos: Vec2::new(10.0, 0.0), ttl: 1.0 }];
        assert!(smoke_between(&c, Vec2::ZERO, Vec2::new(20.0, 0.0)));
        assert!(!smoke_between(&c, Vec2::ZERO, Vec2::new(0.0, 20.0)));
        assert!(in_smoke(&c, Vec2::new(12.0, 1.0)) && !in_smoke(&c, Vec2::ZERO));
    }
}

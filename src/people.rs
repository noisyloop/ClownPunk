//! The people of the Strip: grown men and women out for the night.
//!
//! They stroll along the sidewalks, stop to look at things and sometimes cross
//! the road. They run from gunshots and zombies and dive out of the way of cars.
//! You can hurt them, but not for good: they get back up and run off, and only a
//! few ever call the cops (`PEOPLE_TELL`).
use crate::collision::{ray_sphere, resolve_circle, steer_clear, Obb};
use crate::config::*;
use crate::math::{DetMath, angle_diff, Color, Vec2, Vec3};
use crate::platform::{rand_chance, rand_range};
use crate::world;

pub const RADIUS: f32 = 0.4;
const DIVE_SECS: f32 = 0.5;
const DIVE_SPEED: f32 = 6.5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mood {
    Stroll,
    /// Standing about for this many more seconds.
    Idle(f32),
    /// Running away for this many more seconds.
    Flee(f32),
    /// Seconds since jumping aside.
    Dive(f32),
    /// Seconds until getting back up.
    Down(f32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hair {
    Bald,
    Short,
    Long,
    Bun,
    Afro,
    Cap,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wearing {
    Trousers,
    Shorts,
    Skirt,
    Dress,
    Suit,
}

/// What someone looks like, picked once.
#[derive(Clone, Copy)]
pub struct Look {
    pub woman: bool,
    /// Times average height, and times average width.
    pub tall: f32,
    pub wide: f32,
    pub skin: Color,
    pub hair: Hair,
    pub hair_col: Color,
    pub wearing: Wearing,
    pub top: Color,
    pub bottom: Color,
    pub shades: bool,
    pub bag: bool,
}

fn pick<T: Copy>(from: &[T]) -> T {
    from[(rand_range(0.0, from.len() as f32) as usize).min(from.len() - 1)]
}

impl Look {
    pub fn random() -> Look {
        let c = Color::rgb;
        let woman = rand_chance(0.5);
        let skin = pick(&[c(0.95, 0.76, 0.62), c(0.88, 0.66, 0.5), c(0.75, 0.53, 0.37), c(0.56, 0.37, 0.25), c(0.4, 0.26, 0.18), c(0.9, 0.7, 0.55)]);
        let hair = if woman { pick(&[Hair::Long, Hair::Long, Hair::Bun, Hair::Short, Hair::Afro]) } else { pick(&[Hair::Short, Hair::Short, Hair::Short, Hair::Bald, Hair::Cap, Hair::Afro]) };
        let wearing = if woman { pick(&[Wearing::Dress, Wearing::Dress, Wearing::Skirt, Wearing::Trousers, Wearing::Shorts]) } else { pick(&[Wearing::Trousers, Wearing::Trousers, Wearing::Shorts, Wearing::Suit]) };
        let party = [c(0.75, 0.12, 0.2), c(0.12, 0.35, 0.65), c(0.92, 0.9, 0.86), c(0.1, 0.1, 0.13), c(0.85, 0.6, 0.15), c(0.15, 0.5, 0.4), c(0.6, 0.25, 0.6), c(0.9, 0.45, 0.4)];
        let plain = [c(0.13, 0.17, 0.3), c(0.2, 0.25, 0.4), c(0.1, 0.1, 0.12), c(0.55, 0.48, 0.36), c(0.35, 0.35, 0.38)];
        let top = if wearing == Wearing::Suit { pick(&[c(0.09, 0.1, 0.15), c(0.25, 0.25, 0.29), c(0.8, 0.77, 0.7), c(0.3, 0.08, 0.15)]) } else { pick(&party) };
        Look {
            woman,
            tall: if woman { rand_range(0.92, 1.02) } else { rand_range(0.98, 1.09) },
            wide: rand_range(0.9, 1.18),
            skin,
            hair,
            hair_col: if hair == Hair::Cap { pick(&party) } else { pick(&[c(0.07, 0.05, 0.05), c(0.2, 0.12, 0.07), c(0.35, 0.2, 0.1), c(0.75, 0.58, 0.3), c(0.5, 0.18, 0.08), c(0.6, 0.6, 0.62)]) },
            wearing,
            top,
            bottom: if matches!(wearing, Wearing::Suit | Wearing::Dress) { top } else { pick(&plain) },
            shades: rand_chance(0.15),
            bag: woman && rand_chance(0.5),
        }
    }
}

pub struct Person {
    pub pos: Vec2,
    pub vel: Vec2,
    pub yaw: f32,
    pub mood: Mood,
    pub look: Look,
    /// Walk-cycle phase, for the picture.
    pub phase: f32,
    /// Which way along the Strip, and how far from its centre line.
    dir: f32,
    pub lane: f32,
    pace: f32,
    /// How many seconds before a car hits them they jump.
    nerve: f32,
    /// What they are running from.
    from: Vec2,
    /// Which way round obstacles (see `steer_clear`).
    side: f32,
    /// Inside a building: stands about, and runs for this door.
    pub exit: Option<Vec2>,
}

impl Person {
    pub fn new(pos: Vec2) -> Person {
        Person {
            pos,
            vel: Vec2::ZERO,
            yaw: rand_range(0.0, std::f32::consts::TAU),
            mood: Mood::Stroll,
            look: Look::random(),
            phase: rand_range(0.0, std::f32::consts::TAU),
            dir: if rand_chance(0.5) { 1.0 } else { -1.0 },
            lane: 16.0,
            pace: rand_range(1.1, 1.7),
            // One in five never sees it coming.
            nerve: if rand_chance(0.2) { -9.0 } else { rand_range(0.0, 0.8) },
            from: pos,
            side: if rand_chance(0.5) { 1.0 } else { -1.0 },
            exit: None,
        }
    }

    /// Strolling at `x`, `lane` metres right of the centre line.
    pub fn strolling(x: f32, lane: f32) -> Person {
        let mut p = Person::new(world::road_point(x, lane));
        p.lane = lane;
        p.yaw = world::road_yaw(x) + if p.dir > 0.0 { 0.0 } else { std::f32::consts::PI };
        p
    }

    /// Standing at `pos`, looking at `at`.
    pub fn watching(pos: Vec2, at: Vec2, secs: f32) -> Person {
        let mut p = Person::new(pos);
        p.lane = if pos.y > 0.0 { 16.0 } else { -16.0 };
        p.yaw = (at.y - pos.y).datan2(at.x - pos.x);
        p.mood = Mood::Idle(secs);
        p
    }

    /// On their feet: can be hit, and can dive.
    pub fn up(&self) -> bool {
        !matches!(self.mood, Mood::Down(_) | Mood::Dive(_))
    }

    pub fn scare(&mut self, from: Vec2, secs: f32) {
        if self.up() {
            self.from = from;
            self.mood = Mood::Flee(secs * rand_range(0.8, 1.3));
        }
    }

    /// Knocked over.
    pub fn hurt(&mut self, push: Vec2) {
        self.from = self.pos - push;
        self.vel = if push.len() > 9.0 { push.norm() * 9.0 } else { push };
        self.mood = Mood::Down(PEOPLE_DOWN_SECS);
        if push.len_sq() > 1e-4 {
            self.yaw = (-push.y).datan2(-push.x);
        }
    }

    /// Something at `at` is coming at `vel`: jump out of its way if it's time to.
    /// Returns true if they did.
    pub fn mind(&mut self, at: Vec2, vel: Vec2) -> bool {
        let speed = vel.len();
        if !self.up() || speed < 4.0 {
            return false;
        }
        let fwd = vel.norm();
        let d = self.pos - at;
        let (ahead, across) = (d.dot(fwd), d.dot(fwd.right_of()));
        if ahead < 0.0 || ahead > 3.0 + speed * self.nerve || across.abs() > 2.6 {
            return false;
        }
        let way = fwd.right_of() * if across >= 0.0 { 1.0 } else { -1.0 };
        self.vel = way * DIVE_SPEED;
        self.yaw = way.y.datan2(way.x);
        self.from = at;
        self.mood = Mood::Dive(0.0);
        true
    }

    /// `boxes` need only hold what's near.
    pub fn update(&mut self, dt: f32, boxes: &[Obb]) {
        let mut want = Vec2::ZERO;
        match &mut self.mood {
            Mood::Stroll => {
                if self.exit.is_some() || rand_chance(0.05 * dt) {
                    self.mood = Mood::Idle(rand_range(3.0, 9.0));
                } else {
                    if self.pos.x > world::FINISH_X - 12.0 {
                        self.dir = -1.0;
                    } else if self.pos.x < world::STRIP_START + 14.0 {
                        self.dir = 1.0;
                    }
                    // Now and then somebody crosses, but never where cars land.
                    if rand_chance(0.012 * dt) && !world::in_clear_zone(self.pos.x) && !world::in_clear_zone(self.pos.x + self.dir * 30.0) {
                        self.lane = -self.lane;
                    }
                    let goal = world::road_point(self.pos.x + self.dir * 5.0, self.lane);
                    want = steer_clear(self.pos, goal - self.pos, RADIUS, boxes, &mut self.side) * self.pace;
                }
            }
            Mood::Idle(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.mood = if self.exit.is_some() { Mood::Idle(9.0) } else { Mood::Stroll };
                }
            }
            Mood::Flee(left) => {
                *left -= dt;
                if *left <= 0.0 {
                    self.mood = Mood::Stroll;
                }
                let to = match self.exit {
                    Some(e) => e - self.pos,
                    None => {
                        // Along the sidewalk, away from the trouble.
                        let s = if self.pos.x >= self.from.x { 1.0 } else { -1.0 };
                        self.dir = s;
                        let x = self.pos.x + s * 6.0;
                        let side = if self.pos.y >= world::road_z(self.pos.x) { 1.0 } else { -1.0 };
                        self.lane = side * self.lane.abs();
                        world::road_point(x, self.lane) - self.pos
                    }
                };
                want = steer_clear(self.pos, to, RADIUS, boxes, &mut self.side) * 4.8;
            }
            Mood::Dive(t) => {
                *t += dt;
                if *t > DIVE_SECS {
                    self.vel = self.vel * (1.0 - 6.0 * dt);
                }
                if *t > DIVE_SECS + 0.9 {
                    self.mood = Mood::Flee(3.0);
                }
            }
            Mood::Down(left) => {
                *left -= dt;
                self.vel = self.vel * (1.0 - 4.0 * dt);
                if *left <= 0.0 {
                    self.mood = Mood::Flee(5.0);
                }
            }
        }
        if self.up() {
            self.vel += (want - self.vel) * (8.0 * dt).min(1.0);
            if want.len_sq() > 0.1 {
                self.yaw += angle_diff(want.y.datan2(want.x), self.yaw).clamp(-7.0 * dt, 7.0 * dt);
            }
        }
        self.pos += self.vel * dt;
        resolve_circle(&mut self.pos, RADIUS, boxes);
        self.phase += dt * (0.8 + self.vel.len() * 3.0);
    }

    /// 0 = upright, 1 = flat out.
    pub fn lying(&self) -> f32 {
        match self.mood {
            Mood::Dive(t) => (t / 0.2).min(1.0) * ((DIVE_SECS + 0.9 - t) / 0.35).clamp(0.0, 1.0),
            Mood::Down(left) => ((PEOPLE_DOWN_SECS - left) / 0.25).min(1.0) * (left / 0.6).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// How high off the ground a dive has them.
    pub fn lift(&self) -> f32 {
        match self.mood {
            Mood::Dive(t) if t < DIVE_SECS => (t / DIVE_SECS * std::f32::consts::PI).dsin() * 0.7,
            _ => 0.0,
        }
    }

    pub fn ray(&self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        if !self.up() {
            return None;
        }
        [0.4, 0.9, 1.4, 1.65].iter().filter_map(|y| ray_sphere(origin, dir, Vec3::from_xz(self.pos, *y), 0.3)).filter(|t| *t < max_t).min_by(f32::total_cmp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn strollers_keep_to_the_sidewalk_and_make_progress() {
        for _ in 0..20 {
            let mut p = Person::strolling(500.0, 16.0);
            let x0 = p.pos.x;
            for _ in 0..600 {
                p.mood = Mood::Stroll;
                p.lane = 16.0;
                p.update(DT, &[]);
                assert!((world::off_road(p.pos) - 16.0).abs() < 1.6, "{}", world::off_road(p.pos));
            }
            assert!((p.pos.x - x0).abs() > 6.0);
        }
    }

    #[test]
    fn they_dive_clear_of_a_car_but_not_of_one_going_past() {
        let mut p = Person::new(Vec2::new(10.0, 0.3));
        p.nerve = 0.9;
        assert!(!p.mind(Vec2::new(0.0, 8.0), Vec2::new(20.0, 0.0)), "one lane over");
        assert!(!p.mind(Vec2::new(20.0, 0.0), Vec2::new(20.0, 0.0)), "already past");
        assert!(p.mind(Vec2::ZERO, Vec2::new(15.0, 0.0)));
        for _ in 0..30 {
            p.update(DT, &[]);
        }
        assert!(p.pos.y > 2.5, "out of the way: {:?}", p.pos);
        assert!(p.lying() > 0.9);
        for _ in 0..120 {
            p.update(DT, &[]);
        }
        assert!(matches!(p.mood, Mood::Flee(_) | Mood::Stroll));
    }

    #[test]
    fn a_hurt_person_gets_up_and_runs_away() {
        let mut p = Person::new(Vec2::new(600.0, 16.0));
        p.hurt(Vec2::new(30.0, 0.0));
        assert!(p.vel.len() < 9.1 && !p.up());
        assert!(p.ray(Vec3::new(590.0, 0.9, 16.0), Vec3::new(1.0, 0.0, 0.0), 50.0).is_none(), "no kicking them when they're down");
        for _ in 0..((PEOPLE_DOWN_SECS + 2.0) / DT) as usize {
            p.update(DT, &[]);
        }
        assert!(matches!(p.mood, Mood::Flee(_)));
        assert!(p.pos.x > 604.0, "away from what hit them: {}", p.pos.x);
    }

    #[test]
    fn there_are_men_and_women_and_everyone_is_grown_up() {
        let looks: Vec<Look> = (0..300).map(|_| Look::random()).collect();
        let women = looks.iter().filter(|l| l.woman).count();
        assert!((90..210).contains(&women), "{women}");
        assert!(looks.iter().all(|l| l.tall * 1.75 > 1.6));
    }
}

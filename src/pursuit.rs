//! Police cars that chase you down the Strip, and the chief in a helicopter.
//! These are the drivers' brains; `state/pursuit.rs` sends them out and handles
//! the crunching.
use crate::car::Car;
use crate::collision::Obb;
use crate::config::*;
use crate::math::{angle_diff, Color, Vec2, Vec3};
use crate::platform::Input;
use crate::world::{self, World};

pub struct Cruiser {
    pub car: Car,
    /// Seconds left spinning out.
    pub stun: f32,
    /// Officers still inside.
    pub crew: u32,
    pub door_cd: f32,
    pub ram_cd: f32,
    pub sees: bool,
    slow_t: f32,
    back_t: f32,
}

impl Cruiser {
    pub fn new(pos: Vec2, yaw: f32, speed: f32) -> Cruiser {
        let mut car = Car::new(pos, yaw, Color::rgb(0.12, 0.2, 0.6));
        car.speed = speed;
        Cruiser { car, stun: 0.0, crew: 2, door_cd: 1.0, ram_cd: 1.5, sees: false, slow_t: 0.0, back_t: 0.0 }
    }

    pub fn spin_out(&mut self, secs: f32) {
        self.stun = secs;
    }

    /// Drive one tick toward `at`. `avoid` is what to steer round, `solid` what it
    /// can hit (that includes your car). Returns how hard it hit something.
    pub fn drive(&mut self, dt: f32, at: Vec2, stop: bool, avoid: &[Obb], solid: &[Obb], world: &World) -> f32 {
        self.ram_cd = (self.ram_cd - dt).max(0.0);
        self.door_cd = (self.door_cd - dt).max(0.0);
        if self.stun > 0.0 {
            self.stun -= dt;
            self.car.yaw += 9.0 * dt * (self.stun * 0.5).min(1.0);
            self.car.speed *= 1.0 - 2.0 * dt;
            return self.car.update_driven(&Input::default(), dt, solid, world).impact;
        }
        let pos = self.car.pos;
        let dist = at.dist(pos);
        // Far off: follow the road. Close: straight at you.
        let ahead = if (at.x - pos.x) >= 0.0 { 1.0 } else { -1.0 };
        let aim = if dist > 26.0 { world::road_point(pos.x + ahead * 16.0, 0.0) } else { at };
        let to = aim - pos;
        let want = to.y.atan2(to.x);
        let look = (self.car.speed.abs() * 0.9).clamp(7.0, 20.0).min(dist);
        let near: Vec<&Obb> = avoid.iter().filter(|o| (o.center - pos).len() < o.half.len() + look + 2.0).collect();
        let clear = |yaw: f32| {
            let d = Vec2::from_yaw(yaw);
            (1..).map(|k| k as f32 * 1.5).take_while(|r| *r <= look).all(|r| near.iter().all(|o| o.push_out(pos + d * r, 1.5).is_none()))
        };
        let yaw = [0.0f32, 0.2, -0.2, 0.4, -0.4, 0.65, -0.65, 0.95, -0.95].into_iter().map(|o| want + o).find(|y| clear(*y)).unwrap_or(want);
        let d = angle_diff(yaw, self.car.yaw);

        // Wedged against something: back out for a moment.
        self.slow_t = if !stop && self.car.speed.abs() < 1.5 { self.slow_t + dt } else { 0.0 };
        if self.slow_t > 1.0 {
            self.slow_t = 0.0;
            self.back_t = 1.1;
        }
        self.back_t = (self.back_t - dt).max(0.0);
        let backing = self.back_t > 0.0;
        self.car.turbo = 1.0;
        let input = Input {
            forward: !stop && !backing && (d.abs() < 1.2 || self.car.speed < 6.0),
            back: backing || (stop && self.car.speed > 0.5) || (d.abs() > 1.2 && self.car.speed > 8.0),
            // Reversing swings the nose the other way.
            right: if backing { d < -0.04 } else { d > 0.04 },
            left: if backing { d > 0.04 } else { d < -0.04 },
            turbo: !stop && !backing && dist > 6.0 && d.abs() < 0.3 && self.car.speed < CRUISER_SPEED,
            ..Default::default()
        };
        self.car.update_driven(&input, dt, solid, world).impact
    }
}

/// Faster than your car (18), slower than your turbo (31).
const CRUISER_SPEED: f32 = 23.0;

/// The chief of police, with a searchlight and a crate of donut bombs.
pub struct Chief {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub light: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    /// Where a bomb will land, and in how many seconds.
    pub bomb: Option<(Vec2, f32)>,
    bomb_cd: f32,
    pub sees: bool,
    /// Shot down and on the way to the ground.
    pub falling: bool,
    pub flash: f32,
}
pub const CHIEF_R: f32 = 2.4;
pub const LIGHT_R: f32 = 3.4;
pub const BOMB_R: f32 = 3.4;
const BOMB_FUSE: f32 = 1.3;

impl Chief {
    pub fn new(at: Vec2, hp: f32) -> Chief {
        Chief {
            pos: Vec3::from_xz(world::road_point((at.x - 55.0).max(world::LOT_MIN_X), 0.0), 38.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            light: at - Vec2::new(25.0, 0.0),
            hp,
            max_hp: hp,
            bomb: None,
            bomb_cd: 4.0,
            sees: false,
            falling: false,
            flash: 0.0,
        }
    }
    pub fn centre(&self) -> Vec3 {
        self.pos
    }

    /// Fly one tick. `leave`: the hunt is over. Returns where a bomb went off.
    pub fn fly(&mut self, dt: f32, at: Vec2, leave: bool, driving: bool) -> Option<Vec2> {
        self.flash = (self.flash - dt).max(0.0);
        if self.falling {
            self.vel.y -= 9.0 * dt;
            self.yaw += 7.0 * dt;
            self.pos = self.pos + self.vel * dt;
            return None;
        }
        // Hang back a little, over the road.
        let x = at.x - 9.0;
        let z = (at.y - world::road_z(at.x)).clamp(-9.0, 9.0);
        let spot = Vec3::from_xz(world::road_point(x, z), if leave { 90.0 } else { 15.0 });
        let want = (spot - self.pos) * 1.1;
        let want = if want.len() > 26.0 { want.norm() * 26.0 } else { want };
        self.vel = self.vel + (want - self.vel) * (2.0 * dt).min(1.0);
        self.pos = self.pos + self.vel * dt;
        let to = at - self.pos.xz();
        self.yaw += angle_diff(to.y.atan2(to.x), self.yaw).clamp(-1.8 * dt, 1.8 * dt);

        // The light sweeps after you; a skater on turbo can outrun it.
        let gap = at - self.light;
        self.light += gap.norm() * gap.len().min(if driving { 22.0 } else { 8.0 } * dt);
        self.sees = !leave && self.light.dist(at) < LIGHT_R;

        self.bomb_cd -= dt;
        if self.bomb.is_none() && self.bomb_cd <= 0.0 && self.sees {
            self.bomb = Some((at, BOMB_FUSE));
            self.bomb_cd = 4.5;
        }
        if let Some((spot, t)) = &mut self.bomb {
            *t -= dt;
            if *t <= 0.0 {
                let spot = *spot;
                self.bomb = None;
                return Some(spot);
            }
        }
        None
    }
}

/// Everyone after you on wheels or rotors.
#[derive(Default)]
pub struct Pursuit {
    pub cruisers: Vec<Cruiser>,
    pub chief: Option<Chief>,
    /// Beaten: gone for this run.
    pub chief_down: bool,
    /// Seconds spent at three stars.
    pub chief_t: f32,
    /// Hard rams your car took.
    pub dents: u32,
    pub send_cd: f32,
    pub chop_t: f32,
}

/// How many police cars should be after you.
pub fn cruisers_wanted(stars: u8, extra: usize) -> usize {
    match CRUISERS[stars as usize] {
        0 => 0,
        n => n + extra,
    }
}

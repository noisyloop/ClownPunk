//! Your honking drone: first-person, self-levelling, with momentum, a battery
//! and a radio range. Your body stays where you left it.
use crate::collision::{resolve_circle, Obb};
use crate::config::*;
use crate::math::{approach, Vec2, Vec3};
use crate::platform::Input;

const RADIUS: f32 = 0.4;
const MAX_Y: f32 = 34.0;
const ACCEL: f32 = 2.6;

pub struct Drone {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub bank: f32,
    /// Seconds of flight left, and the most it holds.
    pub battery: f32,
    pub battery_max: f32,
    pub active: bool,
    /// Crashed: gone for this run.
    pub wrecked: bool,
    /// Where the gift it is carrying used to hang.
    pub carrying: Option<Vec3>,
    pub honk_cd: f32,
    pub shoot_cd: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DroneEvent {
    Crashed,
    BatteryDead,
    SignalLost,
}

impl Drone {
    pub fn new(battery_level: u32) -> Drone {
        let b = DRONE_BATTERY + DRONE_BATTERY_PER_LEVEL * battery_level as f32;
        Drone { pos: Vec3::ZERO, vel: Vec3::ZERO, yaw: 0.0, pitch: 0.0, bank: 0.0, battery: b, battery_max: b, active: false, wrecked: false, carrying: None, honk_cd: 0.0, shoot_cd: 0.0 }
    }

    pub fn launch(&mut self, from: Vec3, yaw: f32) {
        self.active = true;
        self.pos = from + Vec3::new(0.0, 0.9, 0.0);
        self.vel = Vec3::new(0.0, 3.0, 0.0);
        self.yaw = yaw;
        self.pitch = 0.0;
    }

    /// Radio signal at this distance from you: 1 next to you, 0 at the limit.
    pub fn signal(&self, body: Vec2) -> f32 {
        (1.0 - (self.pos - Vec3::from_xz(body, 1.0)).len() / DRONE_RANGE).clamp(0.0, 1.0)
    }

    /// Docked: trickle-charge.
    pub fn charge(&mut self, dt: f32) {
        self.honk_cd = (self.honk_cd - dt).max(0.0);
        self.battery = (self.battery + DRONE_CHARGE * dt).min(self.battery_max);
    }

    pub fn fly(&mut self, input: &Input, dt: f32, obstacles: &[Obb], ground: f32, body: Vec2) -> Option<DroneEvent> {
        self.honk_cd = (self.honk_cd - dt).max(0.0);
        self.shoot_cd = (self.shoot_cd - dt).max(0.0);
        self.battery = (self.battery - dt).max(0.0);
        self.yaw += input.look_dx * 0.0025;
        self.pitch = (self.pitch - input.look_dy * 0.0025).clamp(-1.3, 1.0);

        // Let go of everything and it levels out and coasts to a hover.
        let fwd = Vec2::from_yaw(self.yaw);
        let ahead = (input.forward as i32 - input.back as i32) as f32;
        let side = (input.right as i32 - input.left as i32) as f32;
        let rise = (input.up as i32 - input.down as i32) as f32;
        let mut flat = fwd * ahead + fwd.right_of() * side;
        if flat.len_sq() > 1.0 {
            flat = flat.norm();
        }
        let want = Vec3::new(flat.x * DRONE_SPEED, rise * DRONE_CLIMB, flat.y * DRONE_SPEED);
        self.vel = self.vel + (want - self.vel) * (ACCEL * dt).min(1.0);
        self.bank = approach(self.bank, side * 0.25, 1.5 * dt);
        self.pos = self.pos + self.vel * dt;

        // Walls that reach up to us; anything lower is flown over.
        let mut impact = 0.0f32;
        let hit: Vec<Obb> = obstacles.iter().filter(|o| o.height > self.pos.y - 0.15).copied().collect();
        let mut p = self.pos.xz();
        let n = resolve_circle(&mut p, RADIUS, &hit).norm();
        if n.len_sq() > 0.0 {
            let vn = self.vel.xz().dot(n);
            if vn < 0.0 {
                impact = -vn;
                self.vel.x -= n.x * vn * 1.3;
                self.vel.z -= n.y * vn * 1.3;
            }
            self.pos.x = p.x;
            self.pos.z = p.y;
        }
        let floor = ground + 0.4;
        if self.pos.y < floor {
            self.pos.y = floor;
            self.vel.y = self.vel.y.max(0.0);
        }
        if self.pos.y > MAX_Y {
            self.pos.y = MAX_Y;
            self.vel.y = self.vel.y.min(0.0);
        }

        if impact > DRONE_CRASH {
            Some(DroneEvent::Crashed)
        } else if self.battery <= 0.0 {
            Some(DroneEvent::BatteryDead)
        } else if self.signal(body) <= 0.0 {
            Some(DroneEvent::SignalLost)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    fn fly_until(d: &mut Drone, input: Input, secs: f32, walls: &[Obb]) -> Option<DroneEvent> {
        (0..(secs / DT) as usize).find_map(|_| d.fly(&input, DT, walls, 0.0, Vec2::ZERO))
    }

    #[test]
    fn battery_runs_out_hovering_and_upgrades_last_longer() {
        let mut d = Drone::new(0);
        d.launch(Vec3::ZERO, 0.0);
        assert_eq!(fly_until(&mut d, Input::default(), DRONE_BATTERY - 1.0, &[]), None);
        assert_eq!(fly_until(&mut d, Input::default(), 2.0, &[]), Some(DroneEvent::BatteryDead));
        d.charge(10.0);
        assert!((d.battery - 10.0 * DRONE_CHARGE).abs() < 1e-3);
        assert!(Drone::new(2).battery_max > d.battery_max);
    }

    #[test]
    fn flying_too_far_loses_the_signal() {
        let mut d = Drone::new(0);
        d.launch(Vec3::ZERO, 0.0);
        assert!(d.signal(Vec2::ZERO) > 0.9);
        assert_eq!(fly_until(&mut d, Input { forward: true, ..Default::default() }, 20.0, &[]), Some(DroneEvent::SignalLost));
        assert!(d.pos.x > DRONE_RANGE * 0.9);
    }

    #[test]
    fn full_speed_into_a_wall_wrecks_it_but_a_bump_or_flying_over_does_not() {
        let input = Input { forward: true, ..Default::default() };
        let mut d = Drone::new(0);
        d.launch(Vec3::ZERO, 0.0);
        assert_eq!(fly_until(&mut d, input, 6.0, &[Obb::aabb(40.0, 0.0, 1.0, 9.0, 20.0)]), Some(DroneEvent::Crashed));
        let mut d = Drone::new(0);
        d.launch(Vec3::ZERO, 0.0);
        assert_eq!(fly_until(&mut d, input, 3.0, &[Obb::aabb(2.0, 0.0, 1.0, 9.0, 20.0)]), None, "slow bump");
        let mut d = Drone::new(0);
        d.launch(Vec3::new(0.0, 4.0, 0.0), 0.0);
        assert_eq!(fly_until(&mut d, input, 4.0, &[Obb::aabb(30.0, 0.0, 1.0, 9.0, 2.0)]), None, "over a van");
        assert!(d.pos.x > 32.0);
    }
}

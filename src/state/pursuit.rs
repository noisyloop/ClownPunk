//! Sending out the police cars and the chief, and what happens when they reach
//! you. (How they drive and fly is in `pursuit.rs`.)
use super::*;
use crate::config::*;
use crate::pursuit::{self, Chief, Cruiser};
use crate::street;

impl Game {
    pub(super) fn update_pursuit(&mut self, dt: f32) {
        if self.zone != Zone::Strip {
            return;
        }
        let (at, head) = self.suspect();
        self.send_cruisers(at, dt);
        self.drive_cruisers(at, head, dt);
        self.update_chief(at, dt);
    }

    fn send_cruisers(&mut self, at: Vec2, dt: f32) {
        let stars = self.wanted.stars;
        self.pursuit.cruisers.retain(|c| {
            let d = c.car.pos.dist(at);
            d < 140.0 && (stars >= 2 || d < 60.0)
        });
        self.pursuit.send_cd -= dt;
        let want = self.save.difficulty.crowd(pursuit::cruisers_wanted(stars));
        if self.drive.is_none() || self.pursuit.cruisers.len() >= want || self.pursuit.send_cd > 0.0 || self.wanted.unseen > COOL_SECS * 0.6 {
            return;
        }
        self.pursuit.send_cd = 0.5;
        // From behind, out of the mirror's sight; from ahead near the start of the Strip.
        let behind = at.x - 60.0 > world::STRIP_START + 5.0;
        let x = if behind { at.x - 60.0 } else { at.x + 80.0 };
        let (yaw, speed) = if behind { (world::road_yaw(x), 18.0) } else { (world::road_yaw(x) + std::f32::consts::PI, 8.0) };
        let boxes = self.obstacles(None);
        let free = [4.0f32, -4.0, 9.0, -9.0].into_iter().map(|o| world::road_point(x, o)).find(|p| boxes.iter().all(|b| b.push_out(*p, 3.2).is_none()) && self.world.ground_height(*p) < 0.1);
        if let Some(p) = free {
            self.pursuit.cruisers.push(Cruiser::new(p, yaw, speed));
            self.pursuit.send_cd = 6.0;
            self.play(Sfx::Siren, 0.7);
            self.say("Police car on your tail! Turbo, bananas (1), or smash into them hard.", 3.5);
        }
    }

    fn drive_cruisers(&mut self, at: Vec2, head: f32, dt: f32) {
        if self.pursuit.cruisers.is_empty() {
            return;
        }
        let stars = self.wanted.stars;
        // Without the police cars themselves: each adds the others below.
        let mut others = self.world.statics.clone();
        others.extend(self.cars.iter().enumerate().filter(|(i, _)| Some(*i) != self.drive).map(|(_, c)| c.obb()));
        others.extend(self.roadblock.iter().flat_map(|r| r.cars.iter().map(Car::obb)));
        others.extend(self.street.truck.as_ref().map(street::Truck::obb));
        let mine = self.drive.map(|ci| self.cars[ci].obb());
        let my_vel = self.drive.map_or(Vec2::ZERO, |ci| self.cars[ci].forward() * self.cars[ci].speed);
        let my_y = self.drive.map_or(0.0, |ci| self.cars[ci].y);
        let slow = my_vel.len() < DRAG_SPEED;
        let boxes: Vec<Obb> = self.pursuit.cruisers.iter().map(|c| c.car.obb()).collect();
        let riding = self.wheel.ride.is_some();
        let mut out = Vec::new();
        let mut rams = 0;
        let mut takedown = None;
        for (i, c) in self.pursuit.cruisers.iter_mut().enumerate() {
            let dist = c.car.pos.dist(at);
            let mut avoid: Vec<Obb> = others.iter().filter(|o| (o.center - c.car.pos).len() < o.half.len() + 30.0).copied().collect();
            avoid.extend(boxes.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, b)| *b));
            let mut solid = avoid.clone();
            solid.extend(mine);
            c.sees = stars > 0 && !riding && c.stun <= 0.0 && dist < 45.0 && !street::smoke_between(&self.street.smoke, c.car.pos, at) && {
                let from = Vec3::from_xz(c.car.pos, 1.6);
                let d = Vec3::from_xz(at, head) - from;
                avoid.iter().all(|o| o.ray(from, d.norm(), d.len()).is_none())
            };
            // Pull up beside a clown on foot (or a parked getaway car) and get out.
            let stop = stars == 0 || (slow && dist < 16.0);
            let goal = if c.sees || dist > 45.0 { at } else { self.last_seen };
            let vel = c.car.forward() * c.car.speed;
            c.drive(dt, goal, stop, &avoid, &solid, &self.world);
            if stop && stars > 0 && c.crew > 0 && c.door_cd <= 0.0 && c.car.speed.abs() < 2.0 && c.stun <= 0.0 {
                c.crew -= 1;
                c.door_cd = 1.2;
                out.push(c.car.door_point());
            }
            let Some(m) = &mine else { continue };
            let touch = (my_y - c.car.y).abs() < 1.2 && c.car.circles().iter().any(|p| m.push_out(*p, Car::circle_radius() + 0.35).is_some());
            if !touch || c.stun > 0.0 {
                continue;
            }
            let closing = (vel - my_vel).dot((at - c.car.pos).norm());
            if self.crash > 12.0 {
                c.spin_out(5.0);
                takedown = Some(c.car.pos);
            } else if closing > 3.5 && c.ram_cd <= 0.0 {
                c.ram_cd = 2.5;
                rams += 1;
            }
        }
        if self.pursuit.cruisers.iter().any(|c| c.sees) {
            self.wanted.unseen = 0.0;
            self.last_seen = at;
        }
        for p in out {
            let mut pos = p;
            crate::collision::resolve_circle(&mut pos, 0.7, &self.obstacles(None));
            let mut c = Cop::new(pos, pos);
            c.extra = true;
            c.investigate(at);
            self.cops.push(c);
        }
        if let Some(p) = takedown {
            self.score += 50;
            self.shake = 0.9;
            self.sfx_at(Sfx::Boom, Vec3::from_xz(p, 1.0), 0.7);
            self.popups.push(Popup { pos: Vec3::from_xz(p, 3.0), text: "TAKEDOWN!", ttl: 0.9 });
        }
        for _ in 0..rams {
            self.dent();
        }
    }

    /// Your car took a hard knock.
    fn dent(&mut self) {
        let Some(ci) = self.drive else { return };
        self.cars[ci].speed *= 0.7;
        self.shake = 0.8;
        self.play(Sfx::Hit, 0.9);
        self.pursuit.dents += 1;
        let at = Vec3::from_xz(self.cars[ci].pos + self.cars[ci].forward() * 5.0, 2.4);
        let heart = self.pursuit.dents.is_multiple_of(DENTS_PER_HEART) && self.player.hurt(Vec2::ZERO);
        self.player.hop_vel = 0.0;
        self.popups.push(Popup { pos: at, text: if heart { "OUCH!" } else { "CRUNCH!" }, ttl: 0.9 });
        if heart {
            self.play(Sfx::Hurt, 0.9);
            self.busted = self.player.health <= 0;
        }
    }

    // ------------------------------------------------------------ chief ---

    fn update_chief(&mut self, at: Vec2, dt: f32) {
        // He gives up on somebody riding the big wheel.
        let stars = if self.wheel.ride.is_some() { 0 } else { self.wanted.stars };
        if self.pursuit.chief.is_none() {
            self.pursuit.chief_t = if stars >= 3 { self.pursuit.chief_t + dt } else { 0.0 };
            if self.pursuit.chief_down || self.pursuit.chief_t < CHIEF_DELAY {
                return;
            }
            self.pursuit.chief = Some(Chief::new(at, CHIEF_HP * self.save.difficulty.chief_hp()));
            self.play(Sfx::Siren, 0.9);
            self.say("THE CHIEF IS HERE! Shoot his helicopter down. The drone (Q) gets you close.", 5.0);
        }
        let driving = self.drive.is_some();
        let smoky = street::in_smoke(&self.street.smoke, at);
        let Some(c) = &mut self.pursuit.chief else { return };
        let bang = c.fly(dt, at, stars == 0, driving);
        c.sees &= !smoky;
        let (pos, sees, falling) = (c.pos, c.sees, c.falling);
        self.pursuit.chop_t -= dt;
        if self.pursuit.chop_t <= 0.0 {
            self.pursuit.chop_t = 0.4;
            self.sfx_at(Sfx::Chopper, pos, 0.4);
        }
        if sees {
            self.wanted.unseen = 0.0;
            self.last_seen = at;
        }
        if falling && pos.y < 1.0 {
            self.pursuit.chief = None;
            self.pursuit.chief_down = true;
            self.booms.push(Boom { pos, ttl: BOOM_TTL, size: 2.6 });
            self.sfx_at(Sfx::Boom, pos, 1.0);
            self.shake = 0.8;
            self.spill(Vec3::from_xz(pos.xz(), 1.5), Vec2::from_yaw(rand_range(0.0, 6.0)), CHIEF_SACKS);
            self.wanted.stars = self.wanted.stars.saturating_sub(1);
            self.say("THE CHIEF IS DOWN! He was carrying the evidence money. Grab it!", 4.0);
        } else if stars == 0 && pos.y > 60.0 {
            self.pursuit.chief = None;
        }
        if let Some(p) = bang {
            self.booms.push(Boom { pos: Vec3::from_xz(p, 0.6), ttl: BOOM_TTL, size: 1.3 });
            self.sfx_at(Sfx::Boom, Vec3::from_xz(p, 0.6), 0.8);
            if at.dist(p) < pursuit::BOMB_R && !self.flying && self.wheel.ride.is_none() {
                if driving {
                    self.dent();
                } else if self.player.hurt((at - p).norm()) {
                    self.shake = 0.7;
                    self.play(Sfx::Hurt, 0.9);
                    self.busted = self.player.health <= 0;
                }
            }
        }
    }

    pub(super) fn hit_chief(&mut self, dmg: f32) {
        let Some(c) = self.pursuit.chief.as_mut().filter(|c| !c.falling) else { return };
        c.hp -= dmg;
        c.flash = 0.12;
        self.hit_marker = 0.2;
        self.hit_kill = c.hp <= 0.0;
        if c.hp <= 0.0 {
            c.falling = true;
            c.sees = false;
            c.bomb = None;
            self.score += 1000;
            self.hitstop = 0.09;
            self.play(Sfx::Combo, 0.8);
        }
        self.play(Sfx::Hit, 0.6);
    }
}

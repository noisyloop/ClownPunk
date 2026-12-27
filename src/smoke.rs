//! Optional headless smoke test, only active when the env var
//! `CLOWN_AUTOSHOT=<path prefix>` is set. It presses "start", stages a few
//! scenes (title, skating the Strip, driving through zombies, a curve, a ramp
//! jump with the crew on board, and the clown lasers), saves PNG screenshots
//! and quits. Handy for CI and for the README pictures:
//!
//!   CLOWN_AUTOSHOT=/tmp/shot xvfb-run -a ./target/release/clownpunk
use crate::math::Vec2;
use crate::people::Person;
use crate::platform::{self, Input};
use crate::state::{Game, Mode};
use crate::world;
use crate::zombies::Zombie;

const ROOMS: u32 = crate::interior::Theme::ALL.len() as u32;

pub struct Smoke {
    prefix: String,
    frame: u32,
    pending: Option<String>,
    /// Frame at which the current scene was staged (0 = not yet).
    drive_at: u32,
    kills_at_drive: u32,
    drive_shot: bool,
    jump_at: u32,
    jump_shot: bool,
    ramp_shot: bool,
    curve_at: u32,
    laser_at: u32,
}

impl Smoke {
    pub fn from_env() -> Option<Smoke> {
        platform::env("CLOWN_AUTOSHOT").map(|prefix| Smoke {
            prefix,
            frame: 0,
            pending: None,
            drive_at: 0,
            kills_at_drive: 0,
            drive_shot: false,
            jump_at: 0,
            jump_shot: false,
            ramp_shot: false,
            curve_at: 0,
            laser_at: 0,
        })
    }

    /// Is this frame about to be saved?
    pub fn wants_picture(&self) -> bool {
        self.pending.is_some()
    }

    fn shot(&mut self, name: &str) {
        self.pending = Some(format!("{}_{}.png", self.prefix, name));
    }

    /// Called at the start of every frame. Returns true when it's time to exit.
    pub fn step(&mut self, input: &mut Input, game: &mut Game) -> bool {
        self.frame += 1;
        let x0 = world::STRIP_START + 120.0;
        match self.frame {
            20 => self.shot("title"),
            // The very start of a run: money sacks in the lot.
            32 => self.shot("start"),
            25 => input.confirm = true,
            // Skating the Strip with zombies ahead; fire one shot.
            40 => {
                game.player.pos = world::road_point(x0, 0.0);
                game.player.yaw = world::road_yaw(x0);
                game.player.pitch = 0.0;
                game.zombies.clear();
                for (dx, dz) in [(7.0, 0.0), (13.0, -3.0), (17.0, 4.0), (24.0, 1.0), (30.0, -4.0)] {
                    game.zombies.push(Zombie::new(world::road_point(x0 + dx, dz), 60.0));
                }
            }
            48 => input.shoot = true,
            52 => self.shot("skate"),
            // Driving scene: floor it through a line of zombies on a bend.
            70 => {
                let x1 = 560.0;
                game.zombies.clear();
                for (dx, dz) in [(16.0, 0.0), (24.0, -3.0), (32.0, 3.0), (40.0, 0.0), (48.0, -2.0)] {
                    game.zombies.push(Zombie::new(world::road_point(x1 + dx, dz), 0.0));
                }
                if let Some(car) = game.cars.first_mut() {
                    car.pos = world::road_point(x1, 0.0);
                    car.yaw = world::road_yaw(x1);
                    car.speed = 13.0;
                }
                game.player.pos = world::road_point(x1, 0.0);
                game.drive = Some(0);
                game.bag.add(900, 14.0);
                self.drive_at = self.frame;
                self.kills_at_drive = game.kills;
            }
            _ => {}
        }
        if self.drive_at > 0 && !self.drive_shot && game.mode == Mode::Playing {
            input.forward = true;
            // Capture just after the first zombie gets flattened (a SPLAT! is up).
            if game.kills > self.kills_at_drive || self.frame > self.drive_at + 300 {
                self.drive_shot = true;
                self.shot("drive");
                self.curve_at = self.frame + 3;
            }
        }
        // Scene: turbo through a bend.
        if self.curve_at > 0 && self.frame == self.curve_at {
            let x = 200.0;
            game.zombies.clear();
            game.allies.iter_mut().take(6).for_each(|a| a.recruited = true);
            // Tidy the staged stretch of road so nothing is in the way.
            game.world.statics.retain(|o| !(o.height < 10.0 && o.center.x > 190.0 && o.center.x < 340.0));
            game.world.props.retain(|p| !(p.pos.x > 190.0 && p.pos.x < 340.0 && !matches!(p.kind, world::PropKind::Streetlight | world::PropKind::Palm)));
            let car = &mut game.cars[0];
            car.pos = world::road_point(x, -2.0);
            car.yaw = world::road_yaw(x);
            car.speed = 24.0;
        }
        if self.curve_at > 0 && self.frame > self.curve_at && self.frame <= self.curve_at + 40 {
            input.forward = true;
            input.turbo = true;
            // Hold the line with a crude autopilot.
            let car = &game.cars[0];
            let ahead = world::road_point(car.pos.x + 14.0, 0.0);
            let d = crate::math::angle_diff((ahead.y - car.pos.y).atan2(ahead.x - car.pos.x), car.yaw);
            input.right = d > 0.04;
            input.left = d < -0.04;
            if self.frame == self.curve_at + 40 {
                self.shot("curve");
                self.jump_at = self.frame + 3;
            }
        }
        // Scene: hit a ramp with the whole crew aboard; shoot at the top of the arc.
        if self.jump_at > 0 && self.frame == self.jump_at {
            let r = game.world.ramps[1];
            let car = &mut game.cars[0];
            car.pos = Vec2::new(r.x0 - 24.0, 0.0);
            car.yaw = 0.0;
            car.speed = 22.0;
            car.y = 0.0;
        }
        if self.jump_at > 0 && !self.jump_shot && self.frame > self.jump_at {
            input.forward = true;
            input.turbo = true;
            let car = &game.cars[0];
            if !self.ramp_shot && car.pos.x > game.world.ramps[1].x0 - 13.0 {
                self.ramp_shot = true;
                self.shot("ramp");
            }
            if car.airborne && car.vy < 0.5 {
                self.jump_shot = true;
                self.shot("jump");
                self.laser_at = self.frame + 40;
            }
            if self.frame > self.jump_at + 300 {
                self.jump_shot = true;
                self.laser_at = self.frame + 2;
            }
        }
        // Scene: surrounded on foot, then clown lasers.
        if self.laser_at > 0 {
            if self.frame == self.laser_at {
                game.drive = None;
                game.cars[0].speed = 0.0;
                game.cars[0].y = 0.0;
                game.cars[0].airborne = false;
                let c = Vec2::new(900.0, 0.0);
                game.player.pos = world::road_point(c.x, 0.0);
                game.player.yaw = 0.3;
                game.player.pitch = 0.0;
                game.player.health = 3;
                game.zombies.clear();
                for k in 0..10 {
                    let a = k as f32 * std::f32::consts::TAU / 10.0;
                    let mut z = Zombie::new(game.player.pos + Vec2::from_yaw(a) * (6.0 + (k % 3) as f32 * 2.0), 500.0);
                    z.speed = 0.0;
                    game.zombies.push(z);
                }
                game.laser_charge = 1.0;
            }
            if self.frame == self.laser_at + 6 {
                self.shot("surrounded");
            }
            if self.frame == self.laser_at + 8 {
                input.laser = true;
            }
            if self.frame == self.laser_at + 12 {
                self.shot("laser");
            }
        }
        // Scenes: the parked UFO in the lot, then flying it and shooting a saucer.
        if self.laser_at > 0 {
            // The rooms, six frames each, sit in the middle of the numbering.
            let raw = self.frame.saturating_sub(self.laser_at);
            if let Some(k) = raw.checked_sub(46).filter(|k| *k < 6 * ROOMS) {
                let theme = crate::interior::Theme::ALL[(k / 6) as usize];
                if k % 6 == 0 {
                    let Some(di) = game.world.doors.iter().position(|d| d.theme == theme) else { return false };
                    game.leave_building();
                    game.enter_building(di);
                    stage_room(game, theme);
                } else if k % 6 == 1 {
                    self.shot(&format!("in_{theme:?}").to_lowercase());
                }
                return false;
            }
            let f = if raw < 46 { raw } else { raw - 6 * ROOMS + 72 };
            match f {
                16 => {
                    game.zombies.clear();
                    game.world.statics.retain(|o| o.center.x > 100.0);
                    game.cars.iter_mut().for_each(|c| c.pos = Vec2::new(500.0, 40.0));
                    let up = game.ufo.pos;
                    game.player.pos = up + Vec2::new(-9.0, 4.0);
                    game.player.yaw = (-4.0f32).atan2(9.0);
                    game.player.pitch = 0.1;
                    game.player.vel = Vec2::ZERO;
                    game.drive = None;
                    game.say("", 0.1);
                }
                22 => self.shot("ufo_parked"),
                24 => {
                    (game.bag.cash, game.bag.kg) = (0, 0.0); // the UFO won't lift much
                    game.player.pos = game.ufo.pos + Vec2::new(-3.5, 0.0);
                    input.interact = true;
                }
                26 => {
                    game.ufo.pos = Vec2::new(-30.0, 0.0);
                    game.ufo.y = 8.0;
                    game.ufo.yaw = 0.0;
                    game.ufo.pitch = 0.05;
                    game.saucers.clear();
                    for (x, z, y, k) in [(14.0f32, 0.0f32, 8.0f32, 0usize), (30.0, -9.0, 12.0, 1), (24.0, 11.0, 7.0, 2)] {
                        let mut u = crate::ufo::Ufo::wild(0.0, crate::world::neon(k + 4));
                        u.pos = Vec2::new(-30.0 + x, z);
                        u.y = y;
                        game.saucers.push(u);
                    }
                }
                28 => input.shoot = true,
                31 => self.shot("ufo_fly"),
                // Open sky: raiders of every kind, bolts, a missile and pickups.
                34 => {
                    use crate::ufo::{Kind, Ufo};
                    game.ufo.pos = Vec2::new(0.0, world::OPEN_SKY_MARGIN + 150.0);
                    game.ufo.y = 36.0;
                    game.ufo.yaw = 0.0;
                    game.ufo.pitch = 0.0;
                    game.ufo.vel = crate::math::Vec3::ZERO;
                    game.saucers.clear();
                    let c = crate::math::Color::rgb;
                    for (kind, dx, dz, y, col, hurt) in [
                        (Kind::Drone, 60.0f32, -8.0f32, 38.0f32, c(0.3, 1.0, 0.45), false),
                        (Kind::Hunter, 34.0, 12.0, 33.0, c(1.0, 0.3, 0.1), true),
                        (Kind::Heavy, 90.0, 6.0, 44.0, c(0.7, 0.2, 1.0), true),
                        (Kind::Drone, -70.0, 20.0, 40.0, c(0.2, 0.9, 1.0), false),
                        (Kind::Hunter, 20.0, -140.0, 70.0, c(1.0, 0.3, 0.1), false),
                    ] {
                        let mut u = Ufo::raider(kind, game.ufo.pos + Vec2::new(dx, dz), y, col);
                        u.fire_cd = 999.0;
                        if hurt {
                            u.hp = u.max_hp * 0.5;
                        }
                        game.saucers.push(u);
                    }
                    game.score = 1850;
                    game.combo = 3;
                    game.combo_timer = 2.4;
                    game.ufo_shield = 0.6;
                    game.missiles = 5.0;
                    game.weapon = crate::state::Weapon::Missiles;
                    let uc = game.ufo.centre();
                    game.bolts.push(crate::state::Bolt { pos: uc + crate::math::Vec3::new(14.0, 1.0, 3.0), vel: crate::math::Vec3::new(-34.0, 0.0, -2.0), ttl: 4.0, dmg: 0.2 });
                    game.pickups.push(crate::state::Pickup { pos: uc + crate::math::Vec3::new(26.0, -3.0, -6.0), kind: crate::state::PickupKind::Repair, ttl: 20.0 });
                    game.pickups.push(crate::state::Pickup { pos: uc + crate::math::Vec3::new(22.0, 2.0, 8.0), kind: crate::state::PickupKind::Ammo, ttl: 20.0 });
                }
                36 => {
                    game.hit_marker = 0.3;
                    game.hit_kill = true;
                }
                38 => self.shot("sky"),
                // Buildings: a door on the Strip, then inside each kind.
                40 => {
                    game.flying = false;
                    game.saucers.clear();
                    game.bolts.clear();
                    game.pickups.clear();
                    game.drive = None;
                    let d = &game.world.doors[0];
                    game.player.pos = d.pos + d.front * 9.0;
                    game.player.yaw = (-d.front.y).atan2(-d.front.x);
                    game.player.pitch = 0.12;
                    game.player.vel = Vec2::ZERO;
                    game.player.health = 3;
                    game.allies.iter_mut().for_each(|a| a.recruited = false); // keep the view clear
                    game.say("", 0.1);
                }
                44 => self.shot("door"),
                // The heist: cops, a roadblock, the drone, then every menu.
                120 => {
                    game.leave_building();
                    let x = 430.0;
                    game.player.pos = world::road_point(x, 0.0);
                    game.player.yaw = world::road_yaw(x);
                    game.player.pitch = 0.0;
                    game.zombies.clear();
                    game.cops.clear();
                    game.world.statics.retain(|o| !(o.height < 10.0 && o.center.x > x - 20.0 && o.center.x < x + 60.0));
                    game.world.props.retain(|p| !(p.pos.x > x - 20.0 && p.pos.x < x + 60.0 && !matches!(p.kind, world::PropKind::Streetlight | world::PropKind::Palm)));
                    game.zone_fade = 0.0;
                    game.bag.add(1240, 15.0);
                    game.sacks.push(world::road_point(x + 7.0, 2.0));
                    game.wanted.stars = 2;
                    for (dx, dz, yaw) in [(9.0, -2.5, 3.1), (15.0, 3.5, 3.0), (24.0, -6.0, 0.6)] {
                        let at = world::road_point(x + dx, dz);
                        let mut c = crate::cops::Cop::new(at, at);
                        c.yaw = yaw;
                        game.cops.push(c);
                    }
                    game.cops[2].investigate(world::road_point(x + 40.0, 0.0));
                }
                124 => self.shot("cops"),
                126 => game.wanted.stars = 3,
                128 => {
                    if let Some(rx) = game.roadblock.as_ref().map(|r| r.x) {
                        game.cops.clear();
                        game.player.pos = world::road_point(rx - 18.0, 0.0);
                        game.player.yaw = world::road_yaw(rx - 10.0);
                    }
                }
                130 => self.shot("roadblock"),
                132 => {
                    game.roadblock = None;
                    game.wanted.stars = 0;
                    game.cops.clear();
                    let x = 430.0;
                    game.player.pos = world::road_point(x, 0.0);
                    game.player.yaw = world::road_yaw(x);
                    let at = world::road_point(x + 26.0, 3.0);
                    game.cops.push(crate::cops::Cop::new(at, at + Vec2::new(8.0, 0.0)));
                    game.cops[0].tagged = 20.0;
                    game.parcels = vec![crate::math::Vec3::from_xz(world::road_point(x + 13.0, -4.0), 6.0)];
                    input.drone = true;
                }
                134 => {
                    game.drone.pos = crate::math::Vec3::from_xz(world::road_point(426.0, 0.0), 7.0) - crate::math::Vec3::new(4.0, 0.0, 0.0);
                    game.drone.pitch = -0.28;
                }
                135 => {
                    game.toast = None;
                    input.shoot = true;
                }
                136 => self.shot("drone"),
                138 => {
                    input.drone = true;
                    if let Some(di) = game.world.doors.iter().position(|d| d.theme == crate::interior::Theme::Casino) {
                        game.cleared[di] = false;
                        game.enter_building(di);
                        game.zombies.clear();
                        game.player.pos = crate::interior::CENTRE + Vec2::new(24.0, 0.0);
                    }
                }
                139 => {
                    game.zone_fade = 0.0;
                    self.shot("vault");
                }
                141 => {
                    game.player.pos = crate::interior::CENTRE + crate::interior::CASINO_VAULT - Vec2::new(1.0, 0.0);
                    for _ in 0..(7 * 60) {
                        game.update(&Input::default(), 1.0 / 60.0);
                        game.player.health = 3;
                    }
                    game.player.pos = crate::interior::CENTRE + Vec2::new(27.0, 0.0);
                    game.player.yaw = std::f32::consts::PI;
                }
                143 => self.shot("alarm"),
                // Street life: an ATM bursting, the truck, pies, a ring, a race, gadgets.
                150 => {
                    game.leave_building();
                    game.cops.clear();
                    game.zombies.clear();
                    game.wanted.stars = 0;
                    game.save.gadgets = [3, 1, 1, 3];
                    let a = &game.street.atms[1];
                    let front = Vec2::from_yaw(a.yaw);
                    game.player.pos = a.pos + front * 6.0 + front.right_of() * 1.5;
                    let d = a.pos - game.player.pos;
                    game.player.yaw = d.y.atan2(d.x);
                    game.player.pitch = 0.0;
                    game.zone_fade = 0.0;
                    game.hit_atm(1, 99.0);
                }
                f @ 151..=156 if f < 156 => (0..3).for_each(|_| game.update(&Input::default(), 1.0 / 60.0)),
                156 => self.shot("atm"),
                158 => {
                    game.cops.clear();
                    game.wanted.stars = 0;
                    let s = &game.street.stands[0];
                    game.player.pos = s.pos + s.front * 4.0;
                    game.toast = None;
                    input.interact = true;
                }
                160 => {
                    (0..200).for_each(|_| game.update(&Input::default(), 1.0 / 60.0));
                    input.shoot = true;
                }
                162 => self.shot("pies"),
                164 => {
                    game.street.game = None;
                    let x = 440.0;
                    clear_road(game, x);
                    let mut t = crate::street::Truck::new(x + 13.0);
                    t.hp = 3;
                    game.street.truck = Some(t);
                    game.cars[0].pos = world::road_point(x, 2.0);
                    game.cars[0].yaw = world::road_yaw(x);
                    game.cars[0].speed = 12.0;
                    game.drive = Some(0);
                    game.spill_for_show();
                }
                167 => self.shot("truck"),
                169 => {
                    game.street.truck = None;
                    game.drive = None;
                    game.wanted.stars = 3;
                    let x = 440.0;
                    game.player.pos = world::road_point(x, 0.0);
                    game.player.yaw = world::road_yaw(x);
                    game.player.pitch = 0.32;
                    let mut c = crate::pursuit::Chief::new(game.player.pos, 12.0);
                    c.pos = crate::math::Vec3::from_xz(world::road_point(x + 17.0, 1.0), 13.0);
                    c.yaw = 3.0;
                    c.hp = 8.0;
                    c.light = world::road_point(x + 6.0, 1.0);
                    c.bomb = Some((world::road_point(x + 8.0, -2.0), 1.0));
                    game.pursuit.chief = Some(c);
                }
                170 => self.shot("chief"),
                172 => {
                    game.pursuit.chief = None;
                    game.pursuit.chief_down = true;
                    game.pursuit.cruisers.clear();
                    game.cops.clear();
                    let x = 440.0;
                    for (dx, dz, yaw) in [(9.0, -3.0, 3.1), (16.0, 4.0, 3.3)] {
                        let mut c = crate::pursuit::Cruiser::new(world::road_point(x + dx, dz), yaw, 0.0);
                        c.crew = 0;
                        game.pursuit.cruisers.push(c);
                    }
                    game.street.smoke.push(crate::street::Lasting { pos: world::road_point(x + 24.0, 0.0), ttl: 8.0 });
                    game.street.decoys.push(crate::street::Lasting { pos: world::road_point(x + 7.0, 2.0), ttl: 8.0 });
                    game.street.bananas.push(world::road_point(x + 5.0, 0.0));
                    let mut c = crate::cops::Cop::new(world::road_point(x + 6.0, -3.0), world::road_point(x + 6.0, -3.0));
                    c.splat();
                    c.yaw = 3.1;
                    game.cops.push(c);
                    game.player.pitch = -0.05;
                    game.toast = None;
                }
                174 => self.shot("gadgets_used"),
                176 => {
                    game.pursuit.cruisers.clear();
                    game.cops.clear();
                    game.street.smoke.clear();
                    game.street.decoys.clear();
                    game.wanted.stars = 0;
                    game.player.pos = world::road_point(432.0, 0.0);
                    input.drone = true;
                }
                178 => {
                    let gate = game.street.races[1].gates[0];
                    game.drone.pos = gate;
                    game.drone.vel = crate::math::Vec3::ZERO;
                    let to = game.street.races[1].gates[1] - gate;
                    game.drone.yaw = to.z.atan2(to.x);
                    game.drone.pitch = 0.0;
                }
                180 => self.shot("race"),
                182 => {
                    input.drone = true;
                    if let Some(di) = game.world.doors.iter().position(|d| d.theme == crate::interior::Theme::Casino) {
                        game.enter_building(di);
                    }
                    game.zombies.clear();
                    game.player.pos = crate::interior::CENTRE + Vec2::new(-22.0 + 3.2, 21.5 - 1.6);
                    game.player.yaw = 1.57;
                    game.street.spin = Some(crate::street::Spin { t: 1.45, reels: [3, 3, 3], win: 40, paid: false });
                }
                186 => {
                    game.zone_fade = 0.0;
                    game.toast = None;
                    self.shot("slots");
                }
                188 => {
                    game.leave_building();
                    game.street.rings[1].taken = false;
                    let r = game.world.ramps[1];
                    clear_road(game, r.x0);
                    game.cars[0].pos = Vec2::new(r.x0 - 14.0, 0.0);
                    game.cars[0].yaw = 0.0;
                    game.cars[0].speed = 25.0;
                    game.drive = Some(0);
                    game.zone_fade = 0.0;
                }
                190 => self.shot("ring"),
                205 => {
                    game.busted = true;
                    game.player.health = 0;
                }
                207 => self.shot("busted"),
                209 => {
                    game.save.money = 1900;
                    game.save.upgrades = [2, 1, 0, 3, 0, 1, 0];
                    input.shop = true;
                }
                211 => self.shot("shop"),
                213 | 217 => input.page = 1,
                215 => self.shot("gadgets"),
                219 => self.shot("style"),
                // The sights and the people, on a fresh street.
                221 => {
                    *game = Game::fresh();
                    game.mode = Mode::Playing;
                    game.zombies.clear();
                    game.saucers.clear();
                    game.allies.clear();
                    let x = 470.0;
                    look(game, world::road_point(x, 9.0), world::road_yaw(x) + 0.12, 0.02);
                    for (k, (dx, lane)) in [(5.0, 13.6), (7.5, 15.6), (6.5, 11.8), (11.0, 14.2), (14.0, 16.4), (9.0, 9.5)].into_iter().enumerate() {
                        let mut q = Person::strolling(x + dx, lane);
                        q.yaw += [2.7, 3.4, 2.2, 0.4, 2.9, 3.8][k];
                        game.people.push(q);
                    }
                }
                223 => self.shot("people"),
                225 => {
                    let n = game.people.len();
                    for (k, q) in game.people[n - 6..].iter_mut().enumerate() {
                        match k % 3 {
                            0 => q.mood = crate::people::Mood::Dive(0.25),
                            1 => q.scare(game.player.pos, 4.0),
                            _ => q.hurt(Vec2::new(4.0, 1.0)),
                        }
                    }
                }
                232 => self.shot("people_run"),
                234 => look(game, Vec2::new(334.0, -9.0), 0.62, 0.5),
                236 => self.shot("wheel"),
                238 => {
                    game.player.pos = crate::sights::WHEEL_SPOT;
                    input.interact = true;
                }
                240 => {
                    (0..60 * 19).for_each(|_| game.update(&Input::default(), 1.0 / 60.0));
                    game.player.yaw = -0.9;
                    game.player.pitch = -0.12;
                    game.toast = None;
                }
                242 => self.shot("ride"),
                244 => {
                    input.exit_car = true;
                }
                246 => {
                    game.anim_time = 2.5; // the eye
                    look(game, Vec2::new(714.0, 10.0), -2.08, 0.42);
                }
                248 => self.shot("orb"),
                250 => {
                    if let Some(i) = game.world.doors.iter().position(|d| d.theme == crate::interior::Theme::Sphere) {
                        game.cleared[i] = true;
                    }
                    look(game, Vec2::new(677.0, 10.0), -1.57, 0.5);
                }
                252 => self.shot("orb_clown"),
                254 => look(game, world::road_point(590.0, -9.0), world::road_yaw(590.0) + 0.5, 0.22),
                256 => self.shot("facades"),
                _ => {}
            }
        }
        self.frame > 1200 || (self.laser_at > 0 && self.frame > self.laser_at + 290 && self.pending.is_none())
    }

    /// Called after drawing, before the buffer swap.
    pub fn capture(&mut self) {
        if let Some(path) = self.pending.take() {
            platform::save_screenshot(&path);
        }
    }
}

/// Stand here, looking there, with nothing in the way of the picture.
fn look(game: &mut Game, pos: Vec2, yaw: f32, pitch: f32) {
    game.player.pos = pos;
    (game.player.yaw, game.player.pitch) = (yaw, pitch);
    game.player.vel = Vec2::ZERO;
    game.toast = None;
    game.zone_fade = 0.0;
}

/// Take away what would block a staged scene on the road at `x`.
fn clear_road(game: &mut Game, x: f32) {
    let near = |p: Vec2| p.x > x - 25.0 && p.x < x + 60.0;
    game.world.statics.retain(|o| o.height > 10.0 || !near(o.center));
    game.world.props.retain(|p| !near(p.pos) || matches!(p.kind, world::PropKind::Streetlight | world::PropKind::Palm));
}

/// Fast-forward a building's activity a few seconds and put the camera somewhere telling.
fn stage_room(game: &mut Game, theme: crate::interior::Theme) {
    use crate::interior::{Theme, CENTRE, FOUL_X};
    let tick = |game: &mut Game, n: usize, input: Input| {
        for _ in 0..n {
            game.update(&input, 1.0 / 60.0);
            game.player.health = 3;
        }
    };
    let (spot, pitch) = match theme {
        Theme::Bowling => (Vec2::new(FOUL_X - 2.0, 0.0), -0.05),
        Theme::Club => (Vec2::new(-24.0, 0.0), -0.25),
        Theme::Coffee => (Vec2::new(-14.0, 0.0), 0.0),
        Theme::Chapel => (Vec2::new(-18.0, 0.0), 0.15),
        Theme::Donut | Theme::Balloon => (Vec2::new(-14.0, 0.0), 0.3),
        Theme::Arcade => (Vec2::new(2.0, 0.0), 0.08),
        Theme::Bank => (Vec2::new(-28.0, 0.0), -0.05),
        _ => (Vec2::new(-theme.half().x + 4.0, 0.0), -0.05),
    };
    let place = |game: &mut Game| {
        game.player.pos = CENTRE + spot;
        game.player.vel = Vec2::ZERO;
        game.player.yaw = 0.0;
        game.player.pitch = pitch;
    };
    place(game);
    tick(game, 60 * 4, Input::default());
    place(game);
    match theme {
        Theme::Bowling => {
            tick(game, 1, Input { shoot: true, ..Default::default() });
            tick(game, 112, Input::default());
        }
        _ => tick(game, 60, Input::default()),
    }
    place(game);
    game.toast = None;
    game.zone_fade = 0.0;
}

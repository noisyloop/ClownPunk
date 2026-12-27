//! The heist half of the game: loot, the wanted level, cops, roadblocks, the
//! drone and the upgrade shop. (The rules themselves are in `heist.rs`,
//! `cops.rs` and `drone.rs`; this file connects them to the world.)
use super::*;
use crate::config::*;
use crate::cops::{self, Cop, CopState};
use crate::drone::DroneEvent;
use crate::heist::{self, Gadget, Upgrade, STYLES};

/// Police cars parked across the road, with a gap to squeeze through.
pub struct Roadblock {
    pub x: f32,
    pub cars: Vec<Car>,
}

impl Game {
    // ------------------------------------------------------------ setup ---

    /// A cop on the beat every ~180 m of sidewalk, and gift parcels hung over
    /// the road where only the drone can reach.
    pub(super) fn spawn_heist(&mut self) {
        let mut side = 1.0;
        let mut x = world::STRIP_START + 110.0;
        while x < world::FINISH_X - 60.0 {
            let mut a = world::road_point(x, side * 15.0);
            crate::collision::resolve_circle(&mut a, cops::RADIUS + 0.2, &self.world.statics);
            self.cops.push(Cop::new(a, world::road_point(x + 22.0, side * 15.0)));
            self.parcels.push(Vec3::from_xz(world::road_point(x + 60.0, -side * 8.0), 9.0));
            side = -side;
            x += 180.0;
        }
        // Loose cash: a few sacks in the lot, then one every so often on the road.
        let mut spots: Vec<Vec2> = (0..4).map(|k| Vec2::new(-30.0 + 12.0 * k as f32, rand_range(-9.0, 9.0))).collect();
        let mut x = world::STRIP_START + 25.0;
        while x < world::FINISH_X - 20.0 {
            spots.push(world::road_point(x, rand_range(-10.0, 10.0)));
            x += rand_range(60.0, 90.0);
        }
        let solid: Vec<Obb> = self.obstacles(None);
        for mut s in spots {
            for _ in 0..4 {
                crate::collision::resolve_circle(&mut s, 1.0, &solid);
            }
            if solid.iter().all(|o| o.push_out(s, 0.6).is_none()) && self.world.ground_height(s) < 0.1 {
                self.sacks.push(s);
            }
        }
    }

    pub fn level(&self, u: Upgrade) -> u32 {
        self.save.upgrades[u as usize]
    }

    /// Put the bought upgrades into effect for this run.
    pub(super) fn apply_upgrades(&mut self) {
        self.bag = Bag::new(self.level(Upgrade::Bag));
        self.drone = Drone::new(self.level(Upgrade::Battery));
        self.player.max_health = player::MAX_HEALTH + self.level(Upgrade::Heart) as i32;
        self.player.health = self.player.max_health;
        let tank = 1.0 + TURBO_PER_LEVEL * self.level(Upgrade::Turbo) as f32;
        self.player.tank = tank;
        self.cars.iter_mut().for_each(|c| c.tank = tank);
    }

    pub(super) fn update_pace(&mut self) {
        self.player.pace = (1.0 + BOARD_PER_LEVEL * self.level(Upgrade::Board) as f32) * self.bag.slowdown();
    }

    // ------------------------------------------------------------- shop ---

    pub(super) fn update_shop(&mut self, input: &Input) {
        if input.page != 0 {
            self.shop_page = (self.shop_page as i32 + input.page as i32).rem_euclid(3) as usize;
            self.shop_note.clear();
            self.play(Sfx::Switch, 0.5);
        }
        let key = (input.weapon as usize).checked_sub(1);
        if self.shop_page > 0 {
            if let Some(i) = key {
                self.shop_goods(i);
            }
        } else if let Some(&u) = key.and_then(|i| Upgrade::ALL.get(i)) {
            let old = self.level(u);
            if heist::buy(&mut self.save, u) {
                self.save_dirty = true;
                self.shop_note = format!("Bought {} (level {})!", u.label().0, old + 1);
                self.play(Sfx::Cash, 0.9);
            } else {
                self.shop_note = if u.price(old).is_none() { "That one is maxed out." } else { "Not enough money. Go rob something!" }.to_owned();
                self.play(Sfx::Buzz, 0.5);
            }
        }
        if input.confirm {
            self.start_run();
        } else if input.pause {
            self.mode = Mode::Title;
        } else if input.quit {
            self.quit = true;
        }
    }

    /// Buy item `i` on the gadget or the style page.
    fn shop_goods(&mut self, i: usize) {
        let (ok, note) = if self.shop_page == 1 {
            let Some(&g) = Gadget::ALL.get(i) else { return };
            let full = self.save.gadgets[i] >= GADGET_MAX;
            let ok = heist::buy_gadget(&mut self.save, g);
            (ok, if ok { format!("One {} for your pocket.", g.label().0) } else if full { "Your pockets are full of those.".to_owned() } else { "Not enough money. Go rob something!".to_owned() })
        } else {
            let Some(st) = STYLES.get(i) else { return };
            let ok = heist::use_style(&mut self.save, i);
            let on = self.save.worn[st.2 as usize] == i as u32 + 1;
            (ok, if !ok { "Not enough money. Go rob something!".to_owned() } else if on { format!("{}: looking good!", st.0) } else { "Back to plain.".to_owned() })
        };
        if ok {
            self.save_dirty = true;
        }
        self.shop_note = note;
        self.play(if ok { Sfx::Cash } else { Sfx::Buzz }, 0.7);
        if ok && self.shop_page == 2 && (3..5).contains(&i) {
            let horn = self.horn();
            self.play(horn, 0.9);
        }
    }

    // ------------------------------------------------------------- loot ---

    fn stash(&mut self, cash: u32, kg: f32) -> u32 {
        let got = self.bag.add(cash, kg);
        if got > 0 {
            self.play(Sfx::Cash, 0.9);
        }
        got
    }

    /// Skate or drive over a money sack to take it.
    pub(super) fn collect_sacks(&mut self) {
        if self.flying || self.drone.active || self.bag.kg + SACK_KG > self.bag.cap {
            return;
        }
        let (at, reach, high) = match self.drive {
            Some(ci) => (self.cars[ci].pos, 3.0, self.cars[ci].y > 1.0),
            None => (self.player.pos, 1.8, false),
        };
        if high {
            return;
        }
        if let Some(i) = self.sacks.iter().position(|s| s.dist(at) < reach) {
            let s = self.sacks.swap_remove(i);
            self.stash(SACK_CASH, SACK_KG);
            self.popups.push(Popup { pos: Vec3::from_xz(s, 1.6), text: "KA-CHING!", ttl: 0.9 });
        }
    }

    /// Building `di` was robbed. Returns the line to show.
    pub(super) fn rob(&mut self, di: usize) -> String {
        let theme = self.world.doors[di].theme;
        if theme == interior::Theme::Sphere {
            self.orb_hacked();
        }
        let (cash, kg) = heist::loot(theme);
        // Smash and grab: only what you had time to take.
        let share = self.activity.as_ref().map_or(1.0, |a| a.haul());
        let (cash, kg) = ((cash as f32 * share) as u32, kg * share);
        self.tally.quiet_bank |= theme == interior::Theme::Bank && self.wanted.stars == 0;
        self.tally.golden_clown |= theme == interior::Theme::Museum;
        let cash = (cash as f32 * rand_range(0.085, 0.115)).round() as u32 * 10;
        let got = self.stash(cash, kg);
        // The casino's alarm already raised the stars.
        if !matches!(theme, interior::Theme::Casino | interior::Theme::Sphere) {
            self.raise_wanted(1);
        }
        if theme == interior::Theme::Sphere {
            format!("+${got}. Your face is on it now, and every cop is staring at that instead of you!")
        } else if got < cash {
            format!("BAG FULL: only ${got} of ${cash} fits. Get to the finish arch!")
        } else {
            format!("+${got} in the bag. Rob another, or run for the arch?")
        }
    }

    /// The run is over: bank the bag if you crossed the finish, else lose it.
    pub(super) fn settle_bag(&mut self) {
        if self.mode == Mode::Won {
            self.job_paid = if self.job.done(&self.tally, self.bag.cash) { self.job.label().1 } else { 0 };
            self.banked = (self.bag.cash as f32 * self.save.difficulty.pay()).round() as u32 + self.job_paid;
            self.save.money = self.save.money.saturating_add(self.banked).min(MAX_MONEY);
        } else {
            self.lost = self.bag.cash;
        }
        self.bag.cash = 0;
        self.bag.kg = 0.0;
    }

    // ----------------------------------------------------------- wanted ---

    pub(super) fn raise_wanted(&mut self, by: u8) {
        let before = self.wanted.stars;
        self.wanted.raise(by);
        self.last_seen = self.player.pos;
        if self.wanted.stars > before {
            self.play(Sfx::Siren, 0.8);
        }
    }

    /// Everyone on duty within `radius` goes to look.
    pub(super) fn noise(&mut self, at: Vec2, radius: f32) {
        for c in self.cops.iter_mut().filter(|c| c.pos.dist(at) < radius) {
            c.investigate(at);
        }
    }

    pub(super) fn casino_alarm(&mut self) {
        self.raise_wanted(2);
        let inside = self.cops.iter().filter(|c| c.pos.x > interior::INSIDE_X).count();
        for k in inside..3 {
            // Out of the staff doors, between you and the exit.
            let mut at = interior::CENTRE + Vec2::new(-6.0 - 4.0 * k as f32, if k % 2 == 0 { -8.0 } else { 8.0 });
            crate::collision::resolve_circle(&mut at, 0.8, &self.world.statics[self.base_statics..]);
            let mut c = Cop::new(at, at);
            c.extra = true;
            c.investigate(self.player.pos);
            self.cops.push(c);
        }
    }

    /// Stepping out of a building: any hunt picks up again right here.
    pub(super) fn back_on_the_street(&mut self) {
        self.cops.retain(|c| c.pos.x < interior::INSIDE_X);
        self.wanted.unseen = 0.0;
        self.last_seen = self.player.pos;
        self.cop_cd = 2.0;
    }

    pub(super) fn stun_cop(&mut self, i: usize, push: Vec2, secs: f32, text: &'static str) {
        let pos = self.cops[i].pos;
        self.cops[i].stun(secs, push);
        self.popups.push(Popup { pos: Vec3::from_xz(pos, 2.3), text, ttl: 0.9 });
        self.play(Sfx::Squeak, 0.8);
        if self.wanted.stars == 0 {
            self.raise_wanted(1);
            self.say("You bonked a cop! Now they're after you.", 3.0);
        }
    }

    // ------------------------------------------------------------- cops ---

    /// Where the player is and how high their head is.
    pub(super) fn suspect(&self) -> (Vec2, f32) {
        if self.flying {
            return (self.ufo.pos, self.ufo.y);
        }
        match self.drive {
            Some(ci) => (self.cars[ci].pos, self.cars[ci].y + 1.3),
            None => (self.player.pos, 1.3 + self.player.hop + self.player.ground_y),
        }
    }

    pub(super) fn update_cops(&mut self, dt: f32) {
        self.car_hits_cops();
        let indoors = self.zone != Zone::Strip;
        let (at, head) = self.suspect();
        let boxes = self.obstacles(self.drive);
        let stars = self.wanted.stars;
        let level = self.save.difficulty;
        let run = COP_SPEED[(stars.max(1) - 1) as usize] * level.cop_speed();
        let drone = self.drone.active.then_some(self.drone.pos);
        let riding = self.wheel.ride.is_some();

        // Look, then walk.
        let mut seer = None;
        for c in &mut self.cops {
            let near_drone = drone.is_some_and(|d| c.pos.dist(d.xz()) < 70.0);
            if c.pos.dist(at) > 150.0 && !near_drone {
                c.sees = false;
                continue;
            }
            c.view = VIEW_RANGE * level.view();
            // A closer clown is a better clown.
            let decoy = self.street.decoys.iter().filter(|_| stars > 0).map(|d| d.pos).find(|d| c.pos.dist(*d) < DECOY_RANGE.min(c.pos.dist(at) + 12.0));
            c.sees = stars > 0 && !riding && decoy.is_none() && c.can_see(at, head, &boxes) && !crate::street::smoke_between(&self.street.smoke, c.pos, at);
            if let Some(d) = decoy {
                c.investigate(d);
            } else if c.sees {
                c.spot(at);
                seer = Some(c.pos);
            } else if let Some(d) = drone.filter(|d| c.can_see(d.xz(), d.y, &boxes)) {
                c.investigate(d.xz());
            }
            c.update(dt, run, &boxes);
        }
        // Radio: a cop who sees you calls in everyone close by.
        if let Some(from) = seer {
            self.last_seen = at;
            for c in self.cops.iter_mut().filter(|c| !c.sees && c.pos.dist(from) < 50.0) {
                c.investigate(at);
            }
        }
        // Keep them from stacking up.
        for i in 0..self.cops.len() {
            for j in (i + 1)..self.cops.len() {
                let d = self.cops[j].pos - self.cops[i].pos;
                let dist = d.len();
                if dist < 1.1 && dist > 1e-4 {
                    let push = d * ((1.1 - dist) * 0.5 / dist);
                    self.cops[i].pos -= push;
                    self.cops[j].pos += push;
                }
            }
        }

        if indoors {
            if seer.is_some() {
                self.wanted.unseen = 0.0;
            }
        } else {
            if self.wanted.tick(seer.is_some(), dt / level.cool()) {
                self.play(Sfx::Ding, 0.5);
                if self.wanted.stars == 0 {
                    self.say("You lost them!", 2.5);
                    self.cops.iter_mut().for_each(Cop::stand_down);
                }
            }
            self.send_cops(at, dt);
            self.update_roadblock(at);
        }
        self.cop_contact(at, dt);
    }

    /// Top the hunt up to `COP_COUNT`, just out of view and mostly up the road.
    /// Nobody new turns up once you've been out of sight a while.
    fn send_cops(&mut self, at: Vec2, dt: f32) {
        let stars = self.wanted.stars;
        self.cops.retain(|c| !c.extra || c.pos.dist(at) < if stars == 0 { 60.0 } else { 150.0 });
        self.cop_cd -= dt;
        let hunting = self.cops.iter().filter(|c| c.extra).count();
        let want = self.save.difficulty.crowd(COP_COUNT[stars as usize]);
        if hunting >= want || self.cop_cd > 0.0 || self.wanted.unseen > COOL_SECS * 0.4 {
            return;
        }
        self.cop_cd = COP_SPAWN_EVERY;
        let ahead = if rand_chance(0.7) { 1.0 } else { -1.0 };
        let x = (at.x + ahead * rand_range(42.0, 60.0)).clamp(world::LOT_MIN_X + 4.0, world::FINISH_X + 30.0);
        let mut pos = world::road_point(x, rand_range(-14.0, 14.0));
        crate::collision::resolve_circle(&mut pos, 0.8, &self.obstacles(None));
        if pos.dist(at) < 25.0 {
            return; // squeezed against the end of the map: don't pop up in your face
        }
        let mut c = Cop::new(pos, pos);
        c.extra = true;
        c.investigate(self.last_seen);
        self.cops.push(c);
    }

    fn update_roadblock(&mut self, at: Vec2) {
        let stars = self.wanted.stars;
        if self.roadblock.as_ref().is_some_and(|r| at.x > r.x + 50.0 || at.x < r.x - 200.0 || (stars < 3 && (at.x - r.x).abs() > 70.0)) {
            self.roadblock = None;
        }
        if stars < 3 || self.roadblock.is_some() || self.flying {
            return;
        }
        // The first stretch ahead with room between the other obstacles.
        let spot = (0..32).map(|k| at.x + 90.0 + k as f32 * 2.5).find(|&x| {
            let c = world::road_point(x, 0.0);
            x > world::STRIP_START + 20.0
                && x < world::FINISH_X - 30.0
                && !world::in_clear_zone(x - 6.0)
                && !world::in_clear_zone(x + 6.0)
                && self.world.statics.iter().all(|o| o.height > 10.0 || (o.center.x - x).abs() > 8.0 || (o.center.y - world::road_z(o.center.x)).abs() > 15.5)
                && self.cars.iter().all(|o| o.pos.dist(c) > 18.0)
                && self.ufo.pos.dist(c) > 20.0
        });
        let Some(x) = spot else { return };
        let gap = [-4.8f32, 0.0, 4.8][(rand_range(0.0, 3.0) as usize).min(2)];
        let yaw = world::road_yaw(x) + std::f32::consts::FRAC_PI_2;
        let cars = [-12.0f32, -7.2, -2.4, 2.4, 7.2, 12.0]
            .iter()
            .filter(|o| (**o - gap).abs() > 3.0)
            .map(|o| Car::new(world::road_point(x, *o), yaw, Color::rgb(0.12, 0.2, 0.6)))
            .collect();
        self.roadblock = Some(Roadblock { x, cars });
        self.say("ROADBLOCK AHEAD! Aim for the gap!", 3.0);
    }

    /// Cops tackle you on foot and drag you out of a stopped car.
    fn cop_contact(&mut self, at: Vec2, dt: f32) {
        if self.wanted.stars == 0 || self.flying || self.wheel.ride.is_some() {
            self.drag_t = 0.0;
            return;
        }
        let reach = if self.drive.is_some() { 3.0 } else { player::RADIUS + cops::RADIUS + 0.25 };
        let grab = self.cops.iter().position(|c| c.state == CopState::Chase && c.blind <= 0.0 && c.recoil <= 0.0 && c.pos.dist(at) < reach);
        if let Some(ci) = self.drive {
            let stuck = grab.is_some() && self.cars[ci].speed.abs() < DRAG_SPEED && !self.cars[ci].airborne;
            self.drag_t = if stuck { self.drag_t + dt } else { 0.0 };
            if self.drag_t < DRAG_SECS {
                return;
            }
            self.drag_t = 0.0;
            self.exit_car(ci);
            self.say("They dragged you out of the car!", 3.0);
        }
        let Some(i) = grab else { return };
        let away = (self.player.pos - self.cops[i].pos).norm();
        if self.player.hurt(away) {
            self.cops[i].recoil = 1.2;
            self.shake = 0.5;
            self.play(Sfx::Hurt, 0.9);
            self.popups.push(Popup { pos: Vec3::from_xz(self.cops[i].pos, 2.3), text: "GOTCHA!", ttl: 0.9 });
            self.busted = self.player.health <= 0;
        }
    }

    fn car_hits_cops(&mut self) {
        let Some(ci) = self.drive else { return };
        if self.cars[ci].speed.abs() < ROADKILL_SPEED || self.cars[ci].y > 1.0 {
            return;
        }
        let circles = self.cars[ci].circles();
        for i in 0..self.cops.len() {
            let p = self.cops[i].pos;
            if !self.cops[i].up() || circles.iter().all(|c| c.dist(p) > Car::circle_radius() + cops::RADIUS) {
                continue;
            }
            let push = self.cars[ci].forward() * self.cars[ci].speed * 0.5 + (p - self.cars[ci].pos).norm() * 4.0;
            self.stun_cop(i, push, RUN_OVER_SECS, "OFFICER DOWN!");
            self.raise_wanted(1);
            self.cars[ci].speed *= 0.8;
            self.shake = self.shake.max(0.5);
        }
    }

    // ------------------------------------------------------------ drone ---

    pub(super) fn launch_drone(&mut self) {
        if self.drone.wrecked {
            self.say("The drone is wrecked. You get a new one next run.", 2.0);
        } else if self.zone != Zone::Strip {
            self.say("No drone signal in here.", 2.0);
        } else if self.drone.battery < 5.0 {
            self.say("Drone battery is flat. Give it a moment to charge.", 2.0);
        } else {
            self.drone.launch(self.player.eye(), self.player.yaw);
            self.play(Sfx::Board, 0.6);
            self.say("DRONE: click shoots, right-click tags a cop, E honks, Q comes back.", 5.0);
        }
    }

    fn dock_drone(&mut self) {
        self.drone.active = false;
        // Whatever it was carrying floats back to where it hung.
        if let Some(home) = self.drone.carrying.take() {
            self.parcels.push(home);
        }
        self.prompt = None;
    }

    pub(super) fn wreck_drone(&mut self) {
        let at = self.drone.pos;
        self.dock_drone();
        self.drone.wrecked = true;
        self.booms.push(Boom { pos: at, ttl: BOOM_TTL, size: 0.6 });
        self.sfx_at(Sfx::Boom, at, 0.7);
        self.say("DRONE WRECKED! It's gone for this run.", 3.0);
    }

    pub(super) fn update_drone(&mut self, input: &Input, dt: f32) {
        let boxes = self.obstacles(None);
        let ground = self.world.ground_height(self.drone.pos.xz());
        let body = self.player.pos;
        match self.drone.fly(input, dt, &boxes, ground, body) {
            Some(DroneEvent::Crashed) => return self.wreck_drone(),
            Some(e) => {
                self.dock_drone();
                self.say(if e == DroneEvent::BatteryDead { "Drone battery empty. It limped home." } else { "SIGNAL LOST. The drone flew home by itself." }, 3.0);
                return;
            }
            None => {}
        }
        let at = self.drone.pos;
        // Low enough to swat.
        if at.y < 2.4 && self.cops.iter().any(|c| c.up() && c.pos.dist(at.xz()) < 1.5) {
            return self.wreck_drone();
        }
        if input.interact && self.drone.honk_cd <= 0.0 {
            self.drone.honk_cd = HONK_COOLDOWN;
            let horn = self.horn();
            self.play(horn, 0.9);
            self.popups.push(Popup { pos: at + Player::look_dir(self.drone.yaw, 0.0) * 5.0, text: "HONK HONK!", ttl: 0.9 });
            self.noise(at.xz(), HONK_NOISE);
        }
        if input.laser {
            self.tag_cop(&boxes);
        }
        if (input.shoot || input.fire_held) && self.drone.shoot_cd <= 0.0 {
            self.drone.shoot_cd = (0..self.level(Upgrade::Gun)).fold(DRONE_GUN_COOLDOWN, |cd, _| cd * (1.0 - DRONE_GUN_PER_LEVEL));
            self.drone.battery = (self.drone.battery - DRONE_GUN_COST).max(0.0);
            let dir = Player::look_dir(self.drone.yaw, self.drone.pitch);
            self.play(Sfx::Cannon, 0.4);
            self.shoot(at, dir, at + dir * 1.2 - Vec3::new(0.0, 0.35, 0.0), &boxes, true, 1.0, DRONE_GUN_RANGE);
            self.noise(at.xz(), PISTOL_NOISE);
            self.panic(at.xz(), PEOPLE_SCARE);
        }
        self.magnet();
        if self.drone.carrying.is_none() {
            if let Some(i) = self.parcels.iter().position(|p| (*p - at).len() < 2.2) {
                self.drone.carrying = Some(self.parcels.swap_remove(i));
                self.play(Sfx::Pickup, 0.7);
                self.say("Got a gift! Fly it back to your body.", 3.0);
            }
        } else if (at - Vec3::from_xz(body, 1.5)).len() < 4.0 {
            self.drone.carrying = None;
            let got = self.stash(PARCEL_CASH, PARCEL_KG);
            self.say(&if got > 0 { format!("Special delivery: +${got}") } else { "Your bag is full!".to_owned() }, 2.5);
        }
        if input.drone {
            self.dock_drone();
        }
    }

    fn tag_cop(&mut self, boxes: &[Obb]) {
        let from = self.drone.pos;
        let dir = Player::look_dir(self.drone.yaw, self.drone.pitch);
        let mut best: Option<(usize, f32)> = None;
        for (i, c) in self.cops.iter().enumerate() {
            let d = Vec3::from_xz(c.pos, 1.2) - from;
            let dist = d.len();
            let aim = d.dot(dir) / dist.max(1e-3);
            if dist > TAG_RANGE || aim < 0.97 || best.is_some_and(|b| aim < b.1) {
                continue;
            }
            if boxes.iter().all(|o| o.ray(from, d.norm(), dist).is_none()) {
                best = Some((i, aim));
            }
        }
        match best {
            Some((i, _)) => {
                self.cops[i].tagged = TAG_SECS;
                self.play(Sfx::Ding, 0.6);
                self.popups.push(Popup { pos: Vec3::from_xz(self.cops[i].pos, 2.6), text: "TAGGED!", ttl: 0.9 });
            }
            None => self.play(Sfx::Switch, 0.4),
        }
    }

    /// Something hit your body while you were flying: straight back to it.
    pub(super) fn yank_from_drone(&mut self) {
        self.dock_drone();
        self.say("You're under attack!", 2.0);
    }
}

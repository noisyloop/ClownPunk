//! Street life: cash machines, the armored truck, the pie stand, stunts, drone
//! races, gadgets, slot machines, presents, jobs and difficulty.
//! (The pieces themselves are in `street.rs`.)
use super::*;
use crate::config::*;
use crate::heist::{self, Difficulty, Gadget, Job, STYLES};
use crate::street::{self, Atm, Lasting, Pie, PieGame, Race, Ring, Spill, Spin, Stand, Truck};

impl Game {
    // ------------------------------------------------------------ setup ---

    /// A free bit of sidewalk near `x`: clear of doors, ramps, lamps and palms.
    fn kerb(&self, x: f32, side: f32) -> Option<(Vec2, Vec2)> {
        (0..40).map(|k| x + k as f32 * 2.0).find_map(|x| {
            let p = world::road_point(x, side * 16.4);
            let front = Vec2::from_yaw(world::road_yaw(x)).right_of() * -side;
            let ok = !world::in_clear_zone(x - 5.0)
                && !world::in_clear_zone(x + 5.0)
                && self.world.doors.iter().all(|d| d.pos.dist(p) > 11.0)
                && self.world.props.iter().all(|o| o.pos.dist(p) > 3.2)
                && self.street.stands.iter().all(|o| o.pos.dist(p) > 12.0)
                && self.allies.iter().all(|a| a.pos.dist(p) > 3.0)
                // Room to stand, all the way to where you throw pies from.
                && [2.0, 3.5, 5.0].iter().all(|r| self.world.statics.iter().all(|o| o.push_out(p + front * *r, 0.7).is_none()));
            ok.then_some((p, front))
        })
    }

    pub(super) fn spawn_street(&mut self) {
        for (i, x) in [240.0f32, 690.0, 1130.0].into_iter().enumerate() {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let x = x + rand_range(-20.0, 20.0);
            if let Some((pos, front)) = self.kerb(x, side).or_else(|| self.kerb(x, -side)).or_else(|| self.kerb(x + 80.0, side)) {
                let s = Stand { pos, front, open: true };
                self.world.statics.push(s.obb());
                self.street.stands.push(s);
            }
        }
        let mut side = 1.0;
        let mut x = world::STRIP_START + 65.0;
        while x < world::FINISH_X - 120.0 {
            if let Some((pos, front)) = self.kerb(x, side) {
                let a = Atm { pos, yaw: front.y.datan2(front.x), hp: ATM_HP };
                self.world.statics.push(a.obb());
                self.street.atms.push(a);
            }
            side = -side;
            x += rand_range(150.0, 200.0);
        }
        self.street.truck = Some(Truck::new(rand_range(250.0, 900.0)));
        // Where a fast car is, half a second after leaving the ramp.
        self.street.rings = self.world.ramps.iter().map(|r| Ring { pos: Vec3::new(r.x0 + r.len + 12.0, r.h + 1.4, 0.0), taken: false, jumped: false }).collect();
        self.street.races = [-22.0, 440.0, 1035.0].into_iter().map(Race::new).collect();
    }

    /// The starter pack or the daily gift, when the game opens.
    pub fn hand_out_presents(&mut self) {
        let day = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as u32);
        let first = self.save.starter == 0;
        let cash = heist::presents(&mut self.save, day);
        if cash > 0 {
            self.save_dirty = true;
            self.present = if first { format!("STARTER PACK: ${cash} and a pocketful of gadgets!") } else { format!("DAILY GIFT: ${cash}. Welcome back!") };
        }
    }

    /// 1 / 2 / 3 on the title and end screens.
    pub(super) fn pick_difficulty(&mut self, input: &Input) {
        if let Some(d) = (input.weapon as usize).checked_sub(1).and_then(|i| Difficulty::ALL.get(i)) {
            self.save.difficulty = *d;
            self.save_dirty = true;
            self.play(Sfx::Switch, 0.5);
        }
    }

    pub(super) fn random_job() -> Job {
        Job::ALL[(rand_range(0.0, Job::ALL.len() as f32) as usize).min(Job::ALL.len() - 1)]
    }

    // ---------------------------------------------------------- helpers ---

    /// Throw `n` sacks of money into the air from `at`, roughly toward `to`.
    pub(super) fn spill(&mut self, at: Vec3, to: Vec2, n: usize) {
        for _ in 0..n {
            let v = Vec2::from_yaw(to.y.datan2(to.x) + rand_range(-0.9, 0.9)) * rand_range(2.0, 5.5);
            self.street.spills.push(Spill { pos: at, vel: Vec3::from_xz(v, rand_range(4.0, 7.5)) });
        }
        self.play(Sfx::Cash, 0.9);
    }

    /// Sacks tumbling out of the truck, for the screenshot run.
    pub fn spill_for_show(&mut self) {
        if let Some(t) = &self.street.truck {
            let back = -Vec2::from_yaw(t.yaw);
            self.spill(Vec3::from_xz(t.pos() + back * 3.6, 2.0), back, TRUCK_SACKS);
        }
    }

    fn touching(&self, ci: usize, o: &Obb) -> bool {
        self.cars[ci].circles().iter().any(|c| o.push_out(*c, Car::circle_radius() + 0.35).is_some())
    }

    /// Damage a cash machine. It bursts at zero.
    pub fn hit_atm(&mut self, i: usize, dmg: f32) {
        if self.street.atms[i].hp <= 0.0 {
            return;
        }
        self.street.atms[i].hp -= dmg;
        let (pos, yaw) = (self.street.atms[i].pos, self.street.atms[i].yaw);
        if self.street.atms[i].hp > 0.0 {
            self.play(Sfx::Hit, 0.6);
            self.popups.push(Popup { pos: Vec3::from_xz(pos, 2.6), text: "CLANK!", ttl: 0.6 });
            return;
        }
        self.tally.atms += 1;
        self.panic(pos, PEOPLE_SCARE);
        self.score += 50;
        self.booms.push(Boom { pos: Vec3::from_xz(pos, 1.5), ttl: BOOM_TTL, size: 0.6 });
        self.sfx_at(Sfx::Boom, Vec3::from_xz(pos, 1.5), 0.6);
        let front = Vec2::from_yaw(yaw);
        self.spill(Vec3::from_xz(pos + front * 0.9, 1.6), front, ATM_SACKS);
        self.raise_wanted(1);
        self.say("JACKPOT! Grab the cash before the cops get here!", 3.0);
    }

    pub(super) fn pay_street(&mut self, cash: u32, at: Vec3, text: &'static str) {
        self.bag.cash += cash; // loose change weighs nothing
        self.play(Sfx::Cash, 0.8);
        self.popups.push(Popup { pos: at, text, ttl: 0.9 });
    }

    // ---------------------------------------------------------- per tick ---

    pub(super) fn update_street(&mut self, input: &Input, dt: f32) {
        if !self.flying && !self.drone.active {
            if let Some(&g) = (input.weapon as usize).checked_sub(1).and_then(|i| Gadget::ALL.get(i)) {
                self.use_gadget(g);
            }
        }
        self.update_spills(dt);
        self.update_pies(dt);
        self.update_gadgets(dt);
        if let Some(s) = &mut self.street.spin {
            s.t += dt;
            if s.t >= street::SPIN_SECS && !s.paid {
                s.paid = true;
                let win = s.win;
                if win > 0 {
                    self.bag.cash += win;
                    self.play(Sfx::Cash, 0.9);
                    self.play(Sfx::Combo, if win >= SLOT_BET * 8 { 0.9 } else { 0.4 });
                } else {
                    self.play(Sfx::Buzz, 0.3);
                }
            } else if s.t > street::SPIN_SECS + 2.5 {
                self.street.spin = None;
            }
        }
        if self.zone != Zone::Strip {
            return;
        }
        self.update_truck(dt);
        self.ram_things();
        self.update_stunts();
        self.update_race(dt);
        self.update_pie_game(dt);
    }

    fn update_spills(&mut self, dt: f32) {
        let boxes = &self.world.statics;
        let mut landed = Vec::new();
        self.street.spills.retain_mut(|s| {
            s.vel.y -= 14.0 * dt;
            s.pos = s.pos + s.vel * dt;
            if s.pos.y > 0.3 {
                return true;
            }
            let mut p = s.pos.xz();
            for _ in 0..3 {
                crate::collision::resolve_circle(&mut p, 0.9, boxes);
            }
            landed.push(p);
            false
        });
        self.sacks.extend(landed);
    }

    fn update_truck(&mut self, dt: f32) {
        let Some(t) = &self.street.truck else { return };
        let (x, at) = (t.x, t.pos());
        let me = t.obb();
        let boxes: Vec<Obb> = self.obstacles(self.drive).into_iter().filter(|o| (o.center.x - x).abs() < 45.0 && o.center.dist(me.center) > 0.1).collect();
        let Some(t) = &mut self.street.truck else { return };
        t.update(dt, &boxes);
        let Some(ci) = self.drive else { return };
        let ready = self.street.truck.as_ref().is_some_and(|t| t.hit_cd <= 0.0);
        if !ready || self.crash < RAM_SPEED || !self.touching(ci, &me) {
            return;
        }
        let Some(t) = &mut self.street.truck else { return };
        t.hp -= 1;
        t.hit_cd = 1.0;
        let left = t.hp;
        let back = -Vec2::from_yaw(t.yaw);
        self.shake = 0.8;
        self.sfx_at(Sfx::Boom, Vec3::from_xz(at, 1.5), 0.6);
        self.popups.push(Popup { pos: Vec3::from_xz(at, 3.6), text: "CRUNCH!", ttl: 0.9 });
        let from = Vec3::from_xz(at + back * 3.6, 2.0);
        if left == TRUCK_HP - 1 {
            self.raise_wanted(1);
        }
        if left > 0 {
            self.spill(from, back, TRUCK_SACKS);
            self.say(&format!("Sacks are falling out! {left} more hits to wreck it."), 2.5);
        } else {
            self.street.truck = None;
            self.tally.trucks += 1;
            self.score += 300;
            self.booms.push(Boom { pos: Vec3::from_xz(at, 1.5), ttl: BOOM_TTL, size: 2.2 });
            self.spill(from, back, TRUCK_JACKPOT);
            self.say("TRUCK WRECKED! Money everywhere!", 3.0);
        }
    }

    /// Cars also open cash machines, the hard way.
    fn ram_things(&mut self) {
        let Some(ci) = self.drive else { return };
        if self.crash < RAM_SPEED {
            return;
        }
        if let Some(i) = (0..self.street.atms.len()).find(|i| self.street.atms[*i].hp > 0.0 && self.touching(ci, &self.street.atms[*i].obb())) {
            self.hit_atm(i, ATM_HP);
        }
    }

    fn update_stunts(&mut self) {
        let Some(ci) = self.drive else { return };
        let car = &self.cars[ci];
        if !car.airborne {
            return;
        }
        let at = Vec3::from_xz(car.pos, car.y + 0.7);
        let Some(i) = self.street.rings.iter().position(|r| {
            let d = at - r.pos;
            !r.taken && d.x.abs() < 1.2 && (d.y * d.y + d.z * d.z).sqrt() < street::RING_R
        }) else {
            return;
        };
        self.street.rings[i].taken = true;
        self.tally.rings += 1;
        self.score += 100;
        self.play(Sfx::Combo, 0.6);
        self.pay_street(RING_CASH, at + Vec3::new(8.0, 1.0, 0.0), "RING! +$100");
    }

    /// Landed after `air` seconds: the first big jump off each ramp pays.
    pub(super) fn pay_jump(&mut self, air: f32) {
        let pos = self.player.pos;
        if air < 1.0 {
            return;
        }
        if let Some(r) = self.street.rings.iter_mut().find(|r| !r.jumped && pos.x > r.pos.x - 14.0 && pos.x < r.pos.x + 80.0) {
            r.jumped = true;
            self.pay_street(JUMP_CASH, Vec3::from_xz(pos, 4.2), "STUNT PAY! +$50");
        }
    }

    fn update_race(&mut self, dt: f32) {
        let at = self.drone.pos;
        let flying = self.drone.active;
        let mut won = None;
        let mut note = None;
        for r in self.street.races.iter_mut().filter(|r| !r.won) {
            if r.running() {
                r.left -= dt;
                if !flying || r.left <= 0.0 {
                    r.reset();
                    note = Some("Race lost. Fly through the first gate to try again.");
                    continue;
                }
            }
            if flying && (r.gates[r.next] - at).len() < street::GATE_R {
                r.next += 1;
                self.sfx.push((Sfx::Ding, 0.8));
                if r.next == 1 {
                    note = Some("DRONE RACE! Follow the bright gates!");
                } else if r.next == r.gates.len() {
                    r.won = true;
                    won = Some(r.left);
                }
            }
        }
        if let Some(n) = note {
            self.say(n, 2.5);
        }
        if let Some(left) = won {
            self.tally.races += 1;
            self.score += 200;
            self.play(Sfx::Combo, 0.8);
            self.pay_street(RACE_CASH, at + Player::look_dir(self.drone.yaw, 0.1) * 6.0, "YOU WIN!");
            self.say(&format!("RACE WON with {left:.1} s to spare: +${RACE_CASH}"), 3.5);
        }
    }

    // ------------------------------------------------------ pies and stand ---

    /// Throw a pie along the look direction.
    pub(super) fn throw_pie(&mut self) {
        self.player.shoot_cd = 0.4;
        let dir = Player::look_dir(self.player.yaw, self.player.pitch);
        self.street.pies.push(Pie { pos: self.player.eye() + dir * 0.7, vel: dir * PIE_SPEED + Vec3::new(0.0, 1.5, 0.0) });
        self.play(Sfx::Board, 0.4);
    }

    fn update_pies(&mut self, dt: f32) {
        let boxes = self.obstacles(None);
        let mut i = 0;
        while i < self.street.pies.len() {
            let p = &mut self.street.pies[i];
            p.vel.y -= street::PIE_GRAVITY * dt;
            let step = p.vel * dt;
            let (from, len) = (p.pos, step.len());
            p.pos = p.pos + step;
            let at = p.pos;
            // The faces first: they hang right in front of the wall.
            let mut face = None;
            if let Some(g) = &mut self.street.game {
                let s = &self.street.stands[g.stand];
                if let Some(f) = g.faces.iter_mut().find(|f| f.hit.is_none() && (street::face_pos(s, f) - at).len() < street::FACE_R + 0.25) {
                    f.hit = Some(0.0);
                    g.hits += 1;
                    face = Some(street::face_pos(s, f));
                }
            }
            let near = |q: Vec2| (0.0..2.2).contains(&at.y) && q.dist(at.xz()) < 0.85;
            let cop = self.cops.iter().position(|c| c.up() && near(c.pos));
            let zombie = self.zombies.iter().position(|z| z.state == ZState::Walking && near(z.pos));
            let person = self.people.iter().position(|p| p.up() && near(p.pos));
            let wall = at.y <= 0.05 || boxes.iter().any(|o| o.ray(from, step.norm(), len).is_some());
            if let Some(f) = face {
                self.pay_street(PIE_CASH, f + Vec3::new(0.0, 1.0, 0.0), "SPLAT! +$20");
            } else if let Some(c) = cop {
                self.cops[c].splat();
                self.popups.push(Popup { pos: Vec3::from_xz(self.cops[c].pos, 2.4), text: "PIE IN THE FACE!", ttl: 0.9 });
                if self.wanted.stars == 0 {
                    self.raise_wanted(1);
                }
            } else if let Some(z) = zombie {
                let push = self.street.pies[i].vel.xz().norm() * 5.0;
                self.zombies[z].kill(push);
                self.zombie_down();
            } else if let Some(i) = person {
                self.hurt_person(i, Vec2::ZERO, "SPLAT!");
            }
            if face.is_some() || person.is_some() || cop.is_some() || zombie.is_some() || wall {
                self.sfx_at(Sfx::Splat, at, 0.7);
                self.street.pies.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn update_pie_game(&mut self, dt: f32) {
        let Some(g) = &mut self.street.game else { return };
        g.update(dt);
        let away = self.street.stands[g.stand].pos.dist(self.player.pos) > 18.0;
        if g.left > 0.0 && !away && self.drive.is_none() {
            return;
        }
        let hits = g.hits;
        self.street.game = None;
        let pies = &mut self.save.gadgets[Gadget::Pie as usize];
        *pies = (*pies + 3).min(GADGET_MAX);
        self.play(Sfx::Pickup, 0.8);
        self.say(&format!("{hits} hits: ${}. Have 3 pies to go (key 4): they blind cops!", hits * PIE_CASH), 4.0);
    }

    /// E on the sidewalk: the pie stand. True if there's one here to talk to.
    pub(super) fn stand_prompt(&mut self, input: &Input) -> bool {
        let pp = self.player.pos;
        let Some(i) = self.street.stands.iter().position(|s| s.open && s.pos.dist(pp) < 5.0) else { return false };
        self.prompt = Some(format!("E: Throw pies! ${PIE_CASH} a hit, {PIE_GAME_SECS:.0} seconds"));
        if input.interact {
            self.street.stands[i].open = false;
            self.street.game = Some(PieGame::new(i));
            let s = &self.street.stands[i];
            // Step back, facing the faces, but stay clear of the truck's lane.
            self.player.pos = s.pos + s.front * 5.0;
            self.player.yaw = (-s.front.y).datan2(-s.front.x);
            self.player.pitch = 0.2;
            self.player.vel = Vec2::ZERO;
            self.say("PIE TIME! Click to throw. Lead the faces a little!", 3.0);
        }
        true
    }

    // ------------------------------------------------------------ slots ---

    /// E at a slot machine in the casino.
    pub(super) fn slot_prompt(&mut self, input: &Input) -> bool {
        let Some(it) = self.interior.as_ref().filter(|i| i.theme == interior::Theme::Casino) else { return false };
        let pp = self.player.pos;
        let near = it.furniture.iter().any(|f| f.kind == interior::FurnKind::Slot && (f.pos + Vec2::from_yaw(f.yaw) * 1.5).dist(pp) < 1.4);
        if !near {
            return false;
        }
        if self.street.spin.as_ref().is_some_and(|s| !s.paid) {
            self.prompt = Some("Come on, clowns...".to_owned());
        } else if self.bag.cash < SLOT_BET {
            self.prompt = Some(format!("You need ${SLOT_BET} of loot to play"));
        } else {
            self.prompt = Some(format!("E: Bet ${SLOT_BET} (three clowns pay ${})", SLOT_BET * 20));
            if input.interact {
                self.bag.cash -= SLOT_BET;
                let (reels, mult) = heist::slot_pull(rand_range(0.0, 1.0), rand_range(0.0, 100.0) as usize);
                self.street.spin = Some(Spin { t: 0.0, reels, win: SLOT_BET * mult, paid: false });
                self.play(Sfx::Switch, 0.7);
            }
        }
        true
    }

    // ---------------------------------------------------------- gadgets ---

    fn use_gadget(&mut self, g: Gadget) {
        let i = g as usize;
        if self.save.gadgets[i] == 0 {
            self.play(Sfx::Switch, 0.4);
            return self.say(&format!("No {} left. Buy more in the shop.", g.label().0), 1.5);
        }
        if g == Gadget::Pie && (self.drive.is_some() || self.player.shoot_cd > 0.0) {
            return;
        }
        self.save.gadgets[i] -= 1;
        // Out of the back of the car, or at your feet.
        let at = self.drive.map_or(self.player.pos, |ci| self.cars[ci].pos - self.cars[ci].forward() * 3.4);
        match g {
            Gadget::Banana => {
                self.street.bananas.push(at);
                self.play(Sfx::Splat, 0.5);
            }
            Gadget::Smoke => {
                self.street.smoke.push(Lasting { pos: at, ttl: SMOKE_SECS });
                self.play(Sfx::ShieldDown, 0.6);
                self.say("Smoke! They can't see through it.", 2.0);
            }
            Gadget::Decoy => {
                self.street.decoys.push(Lasting { pos: at, ttl: DECOY_SECS });
                self.play(Sfx::Honk, 0.7);
                self.say("Go get him, boys! (Run.)", 2.0);
            }
            Gadget::Pie => self.throw_pie(),
        }
    }

    fn update_gadgets(&mut self, dt: f32) {
        for l in self.street.smoke.iter_mut().chain(&mut self.street.decoys) {
            l.ttl -= dt;
        }
        self.street.smoke.retain(|l| l.ttl > 0.0);
        self.street.decoys.retain(|l| l.ttl > 0.0);
        let mut b = 0;
        while b < self.street.bananas.len() {
            let at = self.street.bananas[b];
            if let Some(c) = self.cops.iter().position(|c| c.up() && c.pos.dist(at) < 1.0) {
                let push = self.cops[c].vel * 1.3;
                self.cops[c].stun(SLIP_SECS, push);
                self.popups.push(Popup { pos: Vec3::from_xz(at, 2.3), text: "WHOOPS!", ttl: 0.9 });
            } else if let Some(c) = self.pursuit.cruisers.iter_mut().find(|c| c.car.speed.abs() > 4.0 && c.car.circles().iter().any(|p| p.dist(at) < 1.6)) {
                c.spin_out(3.5);
                self.popups.push(Popup { pos: Vec3::from_xz(at, 3.0), text: "SPIN OUT!", ttl: 0.9 });
            } else {
                b += 1;
                continue;
            }
            self.sfx_at(Sfx::Squeak, Vec3::from_xz(at, 0.0), 0.9);
            self.street.bananas.swap_remove(b);
        }
    }

    /// Money sacks fly to a drone with a magnet.
    pub(super) fn magnet(&mut self) {
        let reach = MAGNET_REACH[self.level(crate::heist::Upgrade::Magnet) as usize];
        let at = self.drone.pos;
        while let Some(i) = self.sacks.iter().position(|s| (Vec3::from_xz(*s, 0.5) - at).len() < reach) {
            if self.bag.kg + SACK_KG > self.bag.cap {
                return;
            }
            let s = self.sacks.swap_remove(i);
            self.bag.add(SACK_CASH, SACK_KG);
            self.play(Sfx::Cash, 0.8);
            self.popups.push(Popup { pos: Vec3::from_xz(s, 1.6), text: "YOINK!", ttl: 0.9 });
        }
    }

    // ------------------------------------------------------------ style ---

    /// The style worn in this slot.
    pub fn wearing(&self, w: heist::Wear) -> Option<usize> {
        (self.save.worn[w as usize] as usize).checked_sub(1).filter(|i| *i < STYLES.len())
    }
    /// (suit, trim)
    pub fn outfit(&self) -> Option<(Color, Color)> {
        self.wearing(heist::Wear::Outfit).map(|i| {
            let [a, b] = STYLES[i].3;
            (Color::rgb(a.0, a.1, a.2), Color::rgb(b.0, b.1, b.2))
        })
    }
    pub(super) fn paint_car(&mut self, ci: usize) {
        if let Some(i) = self.wearing(heist::Wear::Paint) {
            let (r, g, b) = STYLES[i].3[0];
            self.cars[ci].color = Color::rgb(r, g, b);
        }
    }
    pub(super) fn horn(&self) -> Sfx {
        match self.wearing(heist::Wear::Horn) {
            Some(3) => Sfx::HornTruck,
            Some(4) => Sfx::HornCircus,
            _ => Sfx::Honk,
        }
    }
}

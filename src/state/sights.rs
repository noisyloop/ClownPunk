//! The people on the street and in the buildings, a turn on the big wheel, and
//! what hacking the Sphere does. (The pieces are in `people.rs` and `sights.rs`.)
use super::*;
use crate::config::*;
use crate::interior::Theme;
use crate::people::{self, Mood, Person};
use crate::sights::{self, BALLOON_R, ORB, WHEEL_SPOT, WHEEL_X};

impl Game {
    // ------------------------------------------------------------ people ---

    pub(super) fn spawn_people(&mut self) {
        let span = world::FINISH_X - world::STRIP_START - 40.0;
        for k in 0..PEOPLE {
            let x = world::STRIP_START + 20.0 + span * (k as f32 + rand_range(0.0, 0.9)) / PEOPLE as f32;
            let side = if rand_chance(0.5) { 1.0 } else { -1.0 };
            self.people.push(Person::strolling(x, side * rand_range(14.8, 17.6)));
        }
        // Crowds at the sights.
        for k in 0..7 {
            let a = k as f32 / 6.0 - 0.5;
            let secs = rand_range(20.0, 90.0);
            self.people.push(Person::watching(Vec2::new(ORB.x + 5.0 + a * 40.0 + a.signum() * 6.0, -rand_range(14.6, 17.0)), ORB.xz(), secs));
            self.people.push(Person::watching(Vec2::new(WHEEL_X + a * 40.0 + a.signum() * 7.0, rand_range(14.6, 17.0)), Vec2::new(WHEEL_X, sights::WHEEL_Z), secs));
        }
        for p in &mut self.people {
            for _ in 0..3 {
                crate::collision::resolve_circle(&mut p.pos, people::RADIUS + 0.1, &self.world.statics);
            }
        }
    }

    /// Guests in a building, along the walls and out of the way of the game.
    pub(super) fn invite_guests(&mut self, it: &Interior) {
        let n = match it.theme {
            Theme::Bank | Theme::Haunted => 0,
            Theme::Sphere => 8,
            Theme::Casino | Theme::Club => 9,
            Theme::Chapel | Theme::Museum => 5,
            _ => 4,
        };
        let solids = &self.world.statics[self.base_statics..];
        for _ in 0..n {
            for _ in 0..30 {
                let side = if rand_chance(0.5) { 1.0 } else { -1.0 };
                // The arcade's guests stay on your side of the counter.
                let far = if it.theme == Theme::Arcade { 0.0 } else { it.half.x - 6.0 };
                let l = Vec2::new(rand_range(-it.half.x + 6.0, far), side * (it.half.y - rand_range(2.6, 6.0)));
                let pos = it.centre + l;
                if solids.iter().all(|o| o.push_out(pos, 0.6).is_none()) && self.people.iter().all(|p| p.pos.dist(pos) > 1.2) {
                    // Looking at whatever is nearest, or into the room.
                    let at = it.furniture.iter().map(|f| f.pos).filter(|f| f.dist(pos) < 3.0).min_by(|a, b| a.dist(pos).total_cmp(&b.dist(pos))).unwrap_or(it.centre);
                    let mut p = Person::watching(pos, at, 99.0);
                    p.exit = Some(it.exit_spot());
                    self.people.push(p);
                    break;
                }
            }
        }
    }

    /// A shot or a crash: everyone near runs.
    pub(super) fn panic(&mut self, at: Vec2, radius: f32) {
        for p in self.people.iter_mut().filter(|p| p.pos.dist(at) < radius) {
            p.scare(at, 4.0);
        }
    }

    pub(super) fn hurt_person(&mut self, i: usize, push: Vec2, text: &'static str) {
        let pos = self.people[i].pos;
        self.people[i].hurt(push);
        self.popups.push(Popup { pos: Vec3::from_xz(pos, 2.2), text, ttl: 0.9 });
        self.sfx_at(Sfx::Hurt, Vec3::from_xz(pos, 1.0), 0.5);
        self.panic(pos, 14.0);
        // Most people just want to get away from the clown.
        if self.wanted.stars == 0 && rand_chance(PEOPLE_TELL) {
            self.raise_wanted(1);
            self.say("Somebody called the cops on you!", 3.0);
        }
    }

    pub(super) fn update_people(&mut self, dt: f32) {
        // What's coming at them: (where, how fast, how high).
        let mut coming: Vec<(Vec2, Vec2)> = Vec::new();
        for c in self.cars.iter().chain(self.pursuit.cruisers.iter().map(|c| &c.car)).filter(|c| c.y < 1.0) {
            coming.push((c.pos, c.forward() * c.speed));
        }
        if let Some(t) = &self.street.truck {
            coming.push((t.pos(), Vec2::from_yaw(t.yaw) * TRUCK_SPEED));
        }
        let at = self.camera().pos.xz();
        let boxes: Vec<Obb> = self.obstacles(self.drive).into_iter().filter(|o| (o.center.x - at.x).abs() < 135.0).collect();
        let mut jumped = None;
        for p in self.people.iter_mut().filter(|p| (p.pos.x - at.x).abs() < 120.0) {
            if coming.iter().any(|(c, v)| p.mind(*c, *v)) {
                jumped = Some(p.pos);
            }
            if let Some(z) = self.zombies.iter().find(|z| z.state == ZState::Walking && z.pos.dist(p.pos) < 7.0) {
                if !matches!(p.mood, Mood::Flee(_)) {
                    p.scare(z.pos, 2.5);
                }
            }
            p.update(dt, &boxes);
        }
        if let Some(pos) = jumped {
            self.sfx_at(Sfx::Squeak, Vec3::from_xz(pos, 1.0), 0.4);
        }
        // Out of the door.
        self.people.retain(|p| p.exit.is_none_or(|e| !matches!(p.mood, Mood::Flee(_)) || p.pos.dist(e) > 2.0));
        self.cars_hit_people();
    }

    fn cars_hit_people(&mut self) {
        for ci in 0..self.cars.len() {
            let c = &self.cars[ci];
            if c.speed.abs() < ROADKILL_SPEED || c.y > 1.0 {
                continue;
            }
            let (circles, fwd, speed, at) = (c.circles(), c.forward(), c.speed, c.pos);
            for i in 0..self.people.len() {
                let p = &self.people[i];
                if matches!(p.mood, Mood::Down(_)) || circles.iter().all(|c| c.dist(p.pos) > Car::circle_radius() + people::RADIUS) {
                    continue;
                }
                let push = fwd * speed * 0.5 + (p.pos - at).norm() * 4.0;
                self.hurt_person(i, push, "OOF!");
                self.cars[ci].speed *= 0.85;
                self.shake = self.shake.max(0.35);
            }
        }
    }

    // ------------------------------------------------------------- wheel ---

    /// E at the big wheel.
    pub(super) fn wheel_prompt(&mut self, input: &Input) -> bool {
        if self.player.pos.dist(WHEEL_SPOT) > 5.0 {
            return false;
        }
        if self.wanted.stars >= MAX_STARS || self.pursuit.chief.is_some() {
            self.prompt = Some("The wheel is closed while the whole force is after you".to_owned());
            return true;
        }
        self.prompt = Some("E: Ride the big wheel".to_owned());
        if input.interact {
            let first = !self.wheel.played;
            self.wheel.board();
            self.sit();
            self.player.yaw = -std::f32::consts::FRAC_PI_2;
            self.player.pitch = 0.1;
            self.zone_fade = 1.0;
            self.play(Sfx::Board, 0.7);
            self.say(if first { "Pop the gold balloons on your way round! No cop can see you up here. F gets off early." } else { "No cop can see you up here. F gets off early." }, 6.0);
        }
        true
    }

    fn sit(&mut self) {
        if let Some(s) = self.wheel.seat() {
            self.player.pos = s.xz();
            self.player.ground_y = s.y;
            self.player.vel = Vec2::ZERO;
            (self.player.hop, self.player.hop_vel) = (0.0, 0.0);
        }
    }

    /// The wheel turns whether you're on it or not.
    pub(super) fn turn_wheel(&mut self, dt: f32) {
        if self.wheel.update(dt) {
            self.get_off();
        }
    }

    pub(super) fn update_ride(&mut self, input: &Input, dt: f32) {
        self.prompt = Some("F: get off the wheel".to_owned());
        self.player.look(input);
        self.player.update_skate(&Input::default(), dt, &[]);
        self.sit();
        if input.shoot && self.player.shoot_cd <= 0.0 {
            // You shoot from above the invisible walls beside the road.
            let boxes: Vec<Obb> = self.obstacles(None).into_iter().filter(|o| o.height < 30.0).collect();
            self.fire(&boxes);
        }
        if input.exit_car {
            self.get_off();
        }
    }

    fn get_off(&mut self) {
        let Some(r) = self.wheel.ride.take() else { return };
        self.player.pos = WHEEL_SPOT;
        self.player.ground_y = 0.0;
        self.player.vel = Vec2::ZERO;
        self.player.yaw = -std::f32::consts::FRAC_PI_2;
        self.player.pitch = 0.0;
        self.zone_fade = 1.0;
        self.back_on_the_street();
        let what = if r.popped > 0 { format!("{} balloons: ${}.", r.popped, r.popped * BALLOON_CASH) } else { "What a view!".to_owned() };
        self.say(&format!("{what} Back on the ground."), 3.0);
    }

    /// Does a shot pop a balloon? Returns how far away it was.
    pub(super) fn balloon_ray(&mut self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        let r = self.wheel.ride.as_mut()?;
        let hit = |b: &Vec3| crate::collision::ray_sphere(origin, dir, *b, BALLOON_R).filter(|t| *t < max_t);
        let (i, t) = (0..r.balloons.len()).filter_map(|i| hit(&r.balloons[i]).map(|t| (i, t))).min_by(|a, b| a.1.total_cmp(&b.1))?;
        let at = r.balloons.swap_remove(i);
        r.popped += 1;
        let all = r.balloons.is_empty();
        self.tally.balloons += 1;
        self.score += 50;
        self.play(Sfx::Pop, 0.9);
        self.pay_street(BALLOON_CASH, at, "POP! +$30");
        if all {
            self.pay_street(WHEEL_PRIZE, at + Vec3::new(0.0, 3.0, 0.0), "JACKPOT!");
            self.say(&format!("EVERY balloon! +${WHEEL_PRIZE}"), 4.0);
            self.play(Sfx::Combo, 0.9);
        }
        Some(t)
    }

    // ------------------------------------------------------------ sphere ---

    /// The Sphere now shows a giant laughing clown, and nobody looks at you.
    pub(super) fn orb_hacked(&mut self) {
        self.wanted = Wanted::default();
        self.cops.iter_mut().for_each(Cop::stand_down);
    }

    pub fn orb_is_yours(&self) -> bool {
        self.world.doors.iter().zip(&self.cleared).any(|(d, c)| *c && d.theme == Theme::Sphere)
    }
}

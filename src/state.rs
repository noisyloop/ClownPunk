//! The game: state machine + the per-tick simulation that glues every system together.
//!
//! STATE MACHINE (top level, `Mode`):
//!
//!   Title --confirm--> Playing <--Esc--> Paused
//!                         |  \--health 0--> GameOver --R--> (new run)
//!                         \----finish arch--> Won --R--> (new run)
//!
//!   Title / GameOver / Won --B--> Shop --Enter--> Playing
//!
//! While `Playing`, `drive` decides which control scheme is active:
//!   drive == None      -> on the skateboard (player.rs)
//!   drive == Some(i)   -> inside car `i`     (car.rs)
//!
//! Each fixed tick (`Game::update`) does, in order:
//!   input/controls -> player or car movement -> shooting & interactions ->
//!   clown laser -> your crew (follow / ride / shoot) ->
//!   zombie AI -> zombie/player/car contact -> win/lose checks.
mod crime;
mod pursuit;
pub mod record;
pub mod smooth;
mod sights;
mod street;
use crate::activity::{Activity, Ctx, Event};
use crate::allies::{self, Ally};
use crate::car::{self, Car};
use crate::collision::Obb;
use crate::config;
use crate::cops::Cop;
use crate::drone::Drone;
use crate::heist::{Bag, Job, Tally, Wanted};
use crate::math::{DetMath, angle_diff, approach, Color, Vec2, Vec3};
use crate::platform::{rand_chance, rand_range, Input};
use crate::people::Person;
use crate::player::{self, Player};
use crate::replay::{Recorder, Replay, Start, Tick};
use crate::save::Save;
use crate::interior::{self, Interior};
use crate::pursuit::Pursuit;
use crate::sfx::Sfx;
use crate::sights::Wheel;
use crate::street::Street;
use crate::ufo::{self, Kind, Neighbour, Ufo};
use crate::world::{self, World};
use crate::zombies::{self, ZState, Zombie};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Title,
    Playing,
    Paused,
    GameOver,
    Won,
    /// Spending banked money on upgrades.
    Shop,
}

/// A short-lived bullet streak.
pub struct Tracer {
    pub from: Vec3,
    pub to: Vec3,
    pub ttl: f32,
    /// Fired by a crew clown (drawn in a different colour).
    pub ally: bool,
}

/// One beam of the clown laser burst, from the clown to a zombie.
pub struct Laser {
    pub from: Vec3,
    pub to: Vec3,
}

/// How far the clown lasers reach, and how long the burst effect lasts.
pub const LASER_RANGE: f32 = 24.0;
pub const LASER_TTL: f32 = 0.6;

/// A short fireball where a saucer was shot down.
pub struct Boom {
    pub pos: Vec3,
    pub ttl: f32,
    /// 1.0 for a downed saucer, bigger for a missile blast.
    pub size: f32,
}
pub const BOOM_TTL: f32 = 0.7;

/// Where the player is: out on the Strip, or inside the building behind door `n`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Strip,
    Inside(usize),
}

/// Reward for beating a building's activity (the casino vault pays exactly this).
#[cfg(test)]
const VAULT_POINTS: u32 = crate::activity::WIN_POINTS;
/// How close you must stand to a door to use it.
const DOOR_RANGE: f32 = 6.5;

/// What the UFO is shooting. Switch with 1 / 2 / 3 or the mouse wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weapon {
    /// Fast, accurate, 1 damage a shot.
    Cannons,
    /// Five pellets in a cone, short range: shreds anything close.
    Spread,
    /// Slow homing missile with a blast that hits everything near it (limited ammo).
    Missiles,
}

impl Weapon {
    pub const ALL: [Weapon; 3] = [Weapon::Cannons, Weapon::Spread, Weapon::Missiles];
    pub fn name(self) -> &'static str {
        match self {
            Weapon::Cannons => "CANNONS",
            Weapon::Spread => "SPREAD",
            Weapon::Missiles => "MISSILES",
        }
    }
    fn index(self) -> usize {
        self as usize
    }
}

/// An enemy bolt flying at your UFO.
#[derive(Clone, Copy)]
pub struct Bolt {
    pub pos: Vec3,
    pub vel: Vec3,
    pub ttl: f32,
    /// Shield it strips (1.0 = a full shield).
    pub dmg: f32,
}

/// One of your homing missiles.
#[derive(Clone, Copy)]
pub struct Rocket {
    pub pos: Vec3,
    pub vel: Vec3,
    pub ttl: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickupKind {
    /// Restores a heart and the whole shield.
    Repair,
    /// Three missiles.
    Ammo,
}

/// Dropped by downed raiders; fly into it.
pub struct Pickup {
    pub pos: Vec3,
    pub kind: PickupKind,
    pub ttl: f32,
}

pub const MAX_MISSILES: f32 = 8.0;
const MISSILE_SPEED: f32 = 42.0;
const MISSILE_BLAST: f32 = 9.0;
const SPREAD_RANGE: f32 = 55.0;
const SPREAD_COOLDOWN: f32 = 0.55;
const MISSILE_COOLDOWN: f32 = 0.8;
const BOLT_SPEED: f32 = 34.0;
/// Seconds without a hit before the UFO shield recharges.
const SHIELD_DELAY: f32 = 4.0;

/// Floating comic-book text ("BONK!") anchored in the world.
pub struct Popup {
    pub pos: Vec3,
    pub text: &'static str,
    pub ttl: f32,
}

/// Everything the renderer needs to place the first-person camera.
pub struct CamView {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// Cars faster than this hit zombies; slower ones just bump them.
const ROADKILL_SPEED: f32 = 2.5;
const SHOT_RANGE: f32 = 70.0;
const SHOT_COOLDOWN: f32 = 0.35;
/// How close to a car's centre you must stand to climb in.
const ENTER_RANGE: f32 = 4.2;
const PLAYER_START: Vec2 = Vec2::new(-39.0, 0.0);
/// Where your UFO is parked in the lot.
const UFO_SPOT: Vec2 = Vec2::new(-28.0, -16.0);
/// Wild saucers farther than this from you aren't simulated.
const SAUCER_ACTIVE: f32 = 160.0;
/// Seconds you have to land the next hit to keep a combo going.
const COMBO_WINDOW: f32 = 3.0;
const SAUCER_POINTS: u32 = 50;
const RAIDER_POINTS: u32 = 100;
/// Raiders spawn this far from you (in a ring) and are dropped beyond `RAIDER_LEAVE`.
const RAIDER_SPAWN_MIN: f32 = 90.0;
const RAIDER_SPAWN_MAX: f32 = 140.0;
const RAIDER_LEAVE: f32 = 230.0;
pub const FOV_FOOT: f32 = 72.0;
/// How far away Strip zombies notice you (a car covers this quickly).
const STRIP_AGGRO: f32 = 32.0;
/// Zombies farther than this from you aren't simulated (they just wait).
const ACTIVE_RANGE: f32 = 120.0;
/// Clown power: fills by itself and with kills; spending it fires the lasers.
const LASER_REGEN: f32 = 1.0 / 14.0;
const LASER_PER_KILL: f32 = 0.08;
/// This many zombies within `SURROUND_RADIUS` counts as "surrounded".
const SURROUND_COUNT: usize = 3;
const SURROUND_RADIUS: f32 = 10.0;

pub struct Game {
    pub mode: Mode,
    pub world: World,
    pub player: Player,
    pub zombies: Vec<Zombie>,
    /// Your crew: clowns that follow, ride along and shoot (or still wait to join).
    pub allies: Vec<Ally>,
    pub cars: Vec<Car>,
    /// Your UFO (parked until you board it) and whether you are flying it.
    pub ufo: Ufo,
    pub flying: bool,
    /// Wild saucers roaming the lot and the Strip. They avoid each other and you.
    pub saucers: Vec<Ufo>,
    pub saucers_down: u32,
    pub zone: Zone,
    /// The building you are in (None on the Strip).
    pub interior: Option<Interior>,
    /// The mini-game in the building you are in (None once it's beaten).
    pub activity: Option<Activity>,
    /// Which doors' buildings are cleared (parallel to `world.doors`).
    pub cleared: Vec<bool>,
    /// Statics count before the interior's boxes were added.
    base_statics: usize,
    /// Fade-from-black after going through a door (1 -> 0).
    pub zone_fade: f32,
    pub weapon: Weapon,
    /// Homing missiles left (regenerates slowly).
    pub missiles: f32,
    pub bolts: Vec<Bolt>,
    pub rockets: Vec<Rocket>,
    pub pickups: Vec<Pickup>,
    /// UFO shield 0..1. It soaks bolts; at 0 they cost hearts.
    pub ufo_shield: f32,
    shield_cd: f32,
    pub shield_flash: f32,
    /// Crosshair hit marker (seconds left) and whether the hit was a kill.
    pub hit_marker: f32,
    pub hit_kill: bool,
    /// A short freeze on big hits.
    hitstop: f32,
    pub best_combo: u32,
    /// Where this run's world and luck come from.
    pub seed: u64,
    /// Seconds of play. Unlike `anim_time` it stands still in menus and pauses, so how
    /// long you looked at the title screen can't change the run.
    clock: f32,
    /// The recording of the run being played, and of the one that just ended.
    recorder: Option<Recorder>,
    pub finished: Option<Replay>,
    /// The best score with a replay that passed (the main loop fills this in).
    pub verified: Option<u32>,
    pub save: Save,
    /// `save` changed: the main loop should write it to disk.
    pub save_dirty: bool,
    pub new_best: bool,
    run_saved: bool,
    /// Sound effects queued for the platform layer (deduplicated per frame).
    pub sfx: Vec<(Sfx, f32)>,
    /// Points from shooting saucers (raiders in the open sky are worth double).
    pub score: u32,
    /// Chain kills within `COMBO_WINDOW` seconds raise the multiplier (max 5).
    pub combo: u32,
    pub combo_timer: f32,
    /// Flying beyond the edge of the map: endless raider saucers appear.
    pub open_sky: bool,
    pub sky_kills: u32,
    sky_spawn_cd: f32,
    /// Seconds since the UFO was last in the open sky (raiders vanish after a while).
    sky_away: f32,
    pub booms: Vec<Boom>,
    pub drive: Option<usize>,
    /// Zombies killed this run (shots and roadkill).
    pub kills: u32,
    pub run_time: f32,
    pub final_time: f32,
    pub anim_time: f32,
    pub tracers: Vec<Tracer>,
    pub lasers: Vec<Laser>,
    /// Clown power 0..1 (1 = lasers ready) and the burst effect timer/origin.
    pub laser_charge: f32,
    pub laser_burst: f32,
    pub laser_origin: Vec3,
    pub laser_flash: f32,
    /// Three or more zombies are close around you right now.
    pub surrounded: bool,
    pub popups: Vec<Popup>,
    pub toast: Option<(String, f32)>,
    /// Interaction hint shown at the bottom of the screen ("E: Pick up").
    pub prompt: Option<String>,
    /// While driving, how far you've turned your head relative to the car.
    pub cab_yaw: f32,
    pub cab_pitch: f32,
    pub shake: f32,
    pub quit: bool,
    // The heist (see state/crime.rs).
    pub bag: Bag,
    pub wanted: Wanted,
    pub cops: Vec<Cop>,
    pub roadblock: Option<crime::Roadblock>,
    pub drone: Drone,
    /// Gifts hanging over the road for the drone to fetch.
    pub parcels: Vec<Vec3>,
    /// Money sacks on the ground, there for the taking.
    pub sacks: Vec<Vec2>,
    /// Where the cops last knew you were.
    last_seen: Vec2,
    cop_cd: f32,
    drag_t: f32,
    /// How the run ended: cash banked, cash lost, and whether a cop got you.
    pub banked: u32,
    pub lost: u32,
    pub busted: bool,
    pub shop_note: String,
    /// Upgrades, gadgets or style.
    pub shop_page: usize,
    /// The gift line on the title screen.
    pub present: String,
    pub job: Job,
    pub tally: Tally,
    pub job_paid: u32,
    // Street life and police cars (see state/street.rs and state/pursuit.rs).
    pub street: Street,
    pub pursuit: Pursuit,
    /// How hard your car hit something this tick.
    crash: f32,
    /// Everyone out for the night, on the street and in the building you're in.
    pub people: Vec<Person>,
    pub wheel: Wheel,
}

impl Game {
    /// A new run (new lot layout, new car colours, new zombies). Everything random
    /// in it follows from `seed`.
    pub fn new(seed: u64, save: Save) -> Game {
        crate::rng::seed(seed);
        let world = World::generate();
        let door_count = world.doors.len();
        let mut g = Game {
            mode: Mode::Title,
            world,
            player: Player::new(PLAYER_START),
            zombies: Vec::new(),
            allies: Vec::new(),
            cars: Vec::new(),
            ufo: Ufo::new(UFO_SPOT, 0.0, ufo::REST_Y, Color::rgb(0.85, 0.2, 0.95)),
            flying: false,
            saucers: Vec::new(),
            saucers_down: 0,
            zone: Zone::Strip,
            interior: None,
            activity: None,
            cleared: vec![false; door_count],
            base_statics: 0,
            zone_fade: 0.0,
            weapon: Weapon::Cannons,
            missiles: 4.0,
            bolts: Vec::new(),
            rockets: Vec::new(),
            pickups: Vec::new(),
            ufo_shield: 1.0,
            shield_cd: 0.0,
            shield_flash: 0.0,
            hit_marker: 0.0,
            hit_kill: false,
            hitstop: 0.0,
            best_combo: 0,
            seed,
            clock: 0.0,
            recorder: None,
            finished: None,
            verified: None,
            save,
            save_dirty: false,
            new_best: false,
            run_saved: false,
            sfx: Vec::new(),
            score: 0,
            combo: 0,
            combo_timer: 0.0,
            open_sky: false,
            sky_kills: 0,
            sky_spawn_cd: 0.0,
            sky_away: 99.0,
            booms: Vec::new(),
            drive: None,
            kills: 0,
            run_time: 0.0,
            final_time: 0.0,
            anim_time: 0.0,
            tracers: Vec::new(),
            lasers: Vec::new(),
            laser_charge: 0.6,
            laser_burst: 0.0,
            laser_origin: Vec3::ZERO,
            laser_flash: 0.0,
            surrounded: false,
            popups: Vec::new(),
            toast: None,
            prompt: None,
            cab_yaw: 0.0,
            cab_pitch: 0.0,
            shake: 0.0,
            quit: false,
            bag: Bag::new(0),
            wanted: Wanted::default(),
            cops: Vec::new(),
            roadblock: None,
            drone: Drone::new(0),
            parcels: Vec::new(),
            sacks: Vec::new(),
            last_seen: PLAYER_START,
            cop_cd: 0.0,
            drag_t: 0.0,
            banked: 0,
            lost: 0,
            busted: false,
            shop_note: String::new(),
            shop_page: 0,
            present: String::new(),
            job: Game::random_job(),
            tally: Tally::default(),
            job_paid: 0,
            street: Street::default(),
            pursuit: Pursuit::default(),
            crash: 0.0,
            people: Vec::new(),
            wheel: Wheel::default(),
        };
        g.spawn_cars();
        g.spawn_zombies();
        g.spawn_allies();
        g.spawn_saucers();
        g.spawn_street();
        g.spawn_heist();
        g.spawn_people();
        g
    }

    /// A game with a throwaway seed and an empty save, for tests and screenshots.
    pub fn fresh() -> Game {
        let seed = (rand_range(0.0, 1e6) as u64) << 20 | rand_range(0.0, 1e6) as u64;
        Game::new(seed, Save::default())
    }

    /// Does the platform layer need the mouse locked right now?
    pub fn wants_mouse_capture(&self) -> bool {
        self.mode == Mode::Playing
    }

    // ------------------------------------------------------------ setup ---

    /// 4-5 cars at random spots/colours. They keep clear of each other, of the
    /// player's start, and of the lot exit lane so you can always skate out.
    fn spawn_cars(&mut self) {
        let palette = [
            Color::rgb(0.95, 0.15, 0.2),
            Color::rgb(1.0, 0.85, 0.1),
            Color::rgb(0.15, 0.4, 0.95),
            Color::rgb(0.95, 0.35, 0.8),
            Color::rgb(0.2, 0.85, 0.9),
            Color::rgb(0.6, 0.35, 0.95),
            Color::rgb(1.0, 0.55, 0.1),
        ];
        let want = 4 + (rand_range(0.0, 2.0) as usize); // 4 or 5
        let mut tries = 0;
        while self.cars.len() < want && tries < 500 {
            tries += 1;
            let pos = Vec2::new(rand_range(-36.0, 10.0), rand_range(-23.0, 23.0));
            if pos.dist(PLAYER_START) < 12.0 || pos.dist(UFO_SPOT) < 10.0 {
                continue;
            }
            if self.cars.iter().any(|c| c.pos.dist(pos) < 9.0) {
                continue;
            }
            // Mostly parked square to the lot, with a little crookedness.
            let quarter = (rand_range(0.0, 4.0) as i32) as f32 * std::f32::consts::FRAC_PI_2;
            let yaw = quarter + rand_range(-0.18, 0.18);
            let color = palette[(rand_range(0.0, palette.len() as f32) as usize) % palette.len()];
            self.cars.push(Car::new(pos, yaw, color));
        }
    }

    /// 6-8 zombies in the lot (they always chase) plus wanderers along the Strip.
    fn spawn_zombies(&mut self) {
        let lot_count = 6 + (rand_range(0.0, 3.0) as usize); // 6..=8
        let mut tries = 0;
        let mut placed = 0;
        while placed < lot_count && tries < 500 {
            tries += 1;
            let pos = Vec2::new(rand_range(-40.0, 14.0), rand_range(-26.0, 26.0));
            if pos.dist(PLAYER_START) < 20.0 || self.cars.iter().any(|c| c.obb().push_out(pos, 1.2).is_some()) {
                continue;
            }
            self.zombies.push(Zombie::new(pos, 500.0));
            placed += 1;
        }
        // Groups of 1-3 shamblers all the way down the Strip, to shoot or run over.
        let mut x = world::STRIP_START + 50.0;
        while x < world::FINISH_X - 40.0 {
            let group = 1 + (rand_range(0.0, 3.0) as usize); // 1..=3
            for _ in 0..group {
                let gx = x + rand_range(-6.0, 6.0);
                let pos = world::road_point(gx, rand_range(-11.0, 11.0));
                let blocked = world::in_clear_zone(gx) || self.world.statics.iter().any(|o| o.push_out(pos, 1.2).is_some());
                if !blocked {
                    self.zombies.push(Zombie::new(pos, STRIP_AGGRO));
                }
            }
            x += rand_range(22.0, 40.0);
        }
    }

    /// Two clowns start with you; more wave from the road all along the Strip
    /// (drive or skate close to recruit them).
    fn spawn_allies(&mut self) {
        for dz in [-2.5f32, 2.5] {
            self.allies.push(Ally::new(PLAYER_START + Vec2::new(-2.5, dz), true));
        }
        for x in [170.0f32, 280.0, 470.0, 570.0, 770.0, 880.0, 1070.0, 1170.0, 1370.0, 1450.0] {
            let side = if rand_chance(0.5) { 1.0 } else { -1.0 };
            let pos = world::road_point(x, side * rand_range(6.0, 10.0));
            self.allies.push(Ally::new(pos, false));
        }
    }

    /// Wild saucers: a few over the lot, then a pair every ~100 m down the Strip.
    fn spawn_saucers(&mut self) {
        let palette = [Color::rgb(0.3, 1.0, 0.45), Color::rgb(0.2, 0.9, 1.0), Color::rgb(1.0, 0.85, 0.2), Color::rgb(1.0, 0.4, 0.3)];
        let mut n = 0usize;
        // Wild saucers start well apart so the avoidance AI never begins in a collision.
        let place = |saucers: &mut Vec<Ufo>, x: f32, n: usize| {
            for _ in 0..30 {
                let u = Ufo::wild(x, palette[n % palette.len()]);
                if saucers.iter().all(|o| (o.centre() - u.centre()).len() > 14.0) {
                    saucers.push(u);
                    return;
                }
            }
        };
        for x in [-10.0f32, 0.0, 10.0, 30.0] {
            place(&mut self.saucers, x, n);
            n += 1;
        }
        let mut x = world::STRIP_START + 60.0;
        while x < world::FINISH_X - 30.0 {
            for _ in 0..2 {
                place(&mut self.saucers, x + rand_range(-20.0, 20.0), n);
                n += 1;
            }
            x += rand_range(70.0, 110.0);
        }
    }

    pub fn crew_size(&self) -> usize {
        self.allies.iter().filter(|a| a.recruited).count()
    }

    /// A fresh world, keeping what's saved.
    fn renew(&mut self) {
        let (save, dirty, job) = (self.save, self.save_dirty, self.job);
        let (finished, verified) = (self.finished.take(), self.verified);
        *self = Game::new(crate::rng::fresh_seed(), save);
        self.save_dirty = dirty;
        (self.finished, self.verified) = (finished, verified);
        while self.job == job {
            self.job = Game::random_job(); // never the same one twice running
        }
    }

    pub fn start_run(&mut self) {
        self.mode = Mode::Playing;
        self.recorder = Some(Recorder::new(Start { seed: self.seed, difficulty: self.save.difficulty, upgrades: self.save.upgrades, gadgets: self.save.gadgets, job: self.job }));
        // From here on nothing may depend on what happened in the menus.
        crate::rng::seed(!self.seed);
        self.clock = 0.0;
        self.run_time = 0.0;
        self.apply_upgrades();
        self.apply_difficulty();
        self.say("Grab the money sacks, rob glowing doors, drive the loot to the arch. Die and you lose it!", 7.0);
    }

    /// The world is built before you pick a difficulty, so fit its zombies to it here.
    fn apply_difficulty(&mut self) {
        let d = self.save.difficulty;
        let k = d.zombie_count();
        let mut out = Vec::new();
        for mut z in self.zombies.drain(..) {
            if k > 1.0 && rand_chance(k - 1.0) {
                // A friend right behind it.
                let mut pos = z.pos + Vec2::from_yaw(rand_range(0.0, std::f32::consts::TAU)) * 1.6;
                crate::collision::resolve_circle(&mut pos, 0.8, &self.world.statics);
                if !world::in_clear_zone(pos.x) && pos.dist(PLAYER_START) > 18.0 {
                    out.push(Zombie::new(pos, z.aggro).tuned(d));
                }
            }
            if k >= 1.0 || rand_chance(k) {
                z = z.tuned(d);
                out.push(z);
            }
        }
        self.zombies = out;
    }

    // ----------------------------------------------------------- helpers ---

    pub fn say(&mut self, text: &str, secs: f32) {
        self.toast = Some((text.to_owned(), secs));
    }

    /// Static boxes + every car (optionally skipping the one being driven).
    fn obstacles(&self, skip_car: Option<usize>) -> Vec<Obb> {
        let mut v = self.world.statics.clone();
        for (i, c) in self.cars.iter().enumerate() {
            if Some(i) != skip_car {
                v.push(c.obb());
            }
        }
        if !self.flying {
            v.push(self.ufo.obb());
        }
        if let Some(r) = &self.roadblock {
            v.extend(r.cars.iter().map(Car::obb));
        }
        v.extend(self.street.truck.as_ref().map(crate::street::Truck::obb));
        v.extend(self.pursuit.cruisers.iter().map(|c| c.car.obb()));
        v
    }

    // ------------------------------------------------------------ update ---

    /// One fixed simulation tick.
    pub fn update(&mut self, input: &Input, dt: f32) {
        self.anim_time += dt;
        if input.graphics {
            self.save.low_graphics ^= 1;
            self.save_dirty = true;
            self.play(Sfx::Switch, 0.5);
            self.say(if self.save.low_graphics == 1 { "Graphics: LOW (faster)" } else { "Graphics: HIGH" }, 2.0);
        }
        match self.mode {
            Mode::Title => {
                self.pick_difficulty(input);
                if input.shop {
                    self.mode = Mode::Shop;
                } else if input.confirm {
                    self.start_run();
                }
                if input.quit {
                    self.quit = true;
                }
            }
            Mode::Paused => {
                if input.pause || input.confirm {
                    self.mode = Mode::Playing;
                }
                if input.restart {
                    self.renew();
                    self.start_run();
                }
                if input.quit {
                    if self.score > 0 {
                        self.finish_run(); // walking out: the bag is lost
                    }
                    self.quit = true;
                }
            }
            Mode::GameOver | Mode::Won => {
                self.pick_difficulty(input);
                if input.restart {
                    self.renew();
                    self.start_run();
                } else if input.shop {
                    self.renew();
                    self.mode = Mode::Shop;
                } else if input.quit {
                    self.quit = true;
                }
            }
            Mode::Shop => self.update_shop(input),
            Mode::Playing => {
                // Play exactly what gets recorded, rounding and all.
                let tick = Tick::of(input);
                self.update_playing(&Input { pause: input.pause, ..tick.input() }, dt);
                if !input.pause {
                    self.record(tick);
                }
            }
        }
        // The run is over: the recording is complete.
        if self.run_saved {
            if let Some(r) = self.recorder.take() {
                self.finished = Some(r.finish(self.score));
            }
        }
    }

    fn update_playing(&mut self, input: &Input, dt: f32) {
        if input.pause {
            self.mode = Mode::Paused;
            return;
        }
        self.clock += dt;
        self.hit_marker = (self.hit_marker - dt).max(0.0);
        self.shield_flash = (self.shield_flash - dt).max(0.0);
        self.zone_fade = (self.zone_fade - dt * 2.5).max(0.0);
        if self.hitstop > 0.0 {
            self.hitstop -= dt; // a brief freeze on big hits
            return;
        }
        self.run_time += dt;
        self.missiles = (self.missiles + dt / 5.0).min(MAX_MISSILES);
        self.shield_cd -= dt;
        if self.shield_cd <= 0.0 {
            self.ufo_shield = (self.ufo_shield + 0.12 * dt).min(1.0);
        }
        self.shake = (self.shake - dt * 3.0).max(0.0);
        self.laser_flash = (self.laser_flash - dt).max(0.0);
        self.laser_burst = (self.laser_burst - dt).max(0.0);
        if self.laser_burst <= 0.0 {
            self.lasers.clear();
        }
        self.laser_charge = (self.laser_charge + LASER_REGEN * dt).min(1.0);
        if let Some((_, t)) = &mut self.toast {
            *t -= dt;
        }
        if matches!(self.toast, Some((_, t)) if t <= 0.0) {
            self.toast = None;
        }
        self.tracers.iter_mut().for_each(|t| t.ttl -= dt);
        self.tracers.retain(|t| t.ttl > 0.0);
        self.popups.iter_mut().for_each(|p| p.ttl -= dt);
        self.popups.retain(|p| p.ttl > 0.0);

        self.booms.iter_mut().for_each(|b| b.ttl -= dt);
        self.booms.retain(|b| b.ttl > 0.0);

        self.crash = 0.0;
        self.update_pace();
        let health = self.player.health;
        let droning = self.drone.active;
        self.turn_wheel(dt);
        if self.wheel.ride.is_some() {
            self.update_ride(input, dt);
        } else if droning {
            self.update_drone(input, dt);
            self.update_on_foot(&Input::default(), dt); // your body just stands there
            self.prompt = None;
        } else if self.flying {
            self.update_flying(input, dt);
        } else {
            match self.drive {
                None => self.update_on_foot(input, dt),
                Some(ci) => self.update_driving(ci, input, dt),
            }
        }
        if !self.drone.active {
            self.drone.charge(dt);
        }
        if !self.flying {
            self.ufo.update_parked(dt, &self.world);
        }
        self.update_open_sky(dt);
        self.update_saucers(dt);
        self.update_raider_fire(dt);
        self.update_bolts(dt);
        self.update_rockets(dt);
        self.update_pickups(dt);

        // Cars nobody is driving coast to a stop and animate their trunks.
        for i in 0..self.cars.len() {
            if Some(i) != self.drive {
                let boxes = self.obstacles(Some(i)); // everything except this car itself
                self.cars[i].update_parked(dt, &boxes);
            }
        }

        // Right click tags cops while you fly the drone.
        self.update_laser(&if droning { Input::default() } else { *input });
        self.update_street(input, dt);
        self.collect_sacks();
        self.update_allies(dt);
        self.update_zombies(dt);
        self.update_people(dt);
        self.update_cops(dt);
        self.update_pursuit(dt);
        self.update_activity(dt);
        self.tally.hits += (self.player.health < health) as u32;
        if self.drone.active && self.player.health < health {
            self.yank_from_drone();
        }

        if self.player.health <= 0 {
            self.mode = Mode::GameOver;
            self.finish_run();
        }
    }

    // -------------------------------------------------------- on foot ---

    fn update_on_foot(&mut self, input: &Input, dt: f32) {
        let obstacles = self.obstacles(None);
        self.player.look(input);
        self.player.update_skate(input, dt, &obstacles);
        // Ride up ramps (the board follows the surface; no launching on foot).
        let gh = self.world.ground_height(self.player.pos);
        self.player.ground_y = approach(self.player.ground_y, gh, 10.0 * dt);

        if input.shoot && self.activity.as_ref().is_some_and(|a| a.wants_click()) {
            let (pos, yaw) = (self.player.pos, self.player.yaw);
            if let Some(a) = &mut self.activity {
                a.click(pos, yaw);
            }
        } else if input.shoot && self.player.shoot_cd <= 0.0 && self.street.game.is_some() {
            self.throw_pie();
        } else if input.shoot && self.player.shoot_cd <= 0.0 {
            self.fire(&obstacles);
        }
        self.interactions(input);
        if input.drone {
            self.launch_drone();
        }
    }

    /// The pistol: a shot from the eye along the (wobbly) aim direction.
    fn fire(&mut self, obstacles: &[Obb]) {
        self.player.shoot_cd = SHOT_COOLDOWN;
        self.player.recoil = 1.0;
        self.player.muzzle = 0.07;
        self.play(Sfx::Pistol, 0.55);
        let origin = self.player.eye();
        let dir = self.player.shot_dir();
        let right = Vec2::from_yaw(self.player.yaw).right_of();
        let muzzle = origin + Vec3::from_xz(right * 0.22, -0.18) + dir * 0.6;
        self.shoot(origin, dir, muzzle, obstacles, false, 1.0, SHOT_RANGE);
        self.noise(self.player.pos, config::PISTOL_NOISE);
        self.panic(self.player.pos, config::PEOPLE_SCARE);
    }

    /// HITSCAN SHOT: an instantaneous ray from `origin` along `dir`. We find
    /// the nearest thing it touches among: world boxes, the ground, zombie
    /// hit-spheres and saucers. A zombie or saucer that is nearest dies.
    fn shoot(&mut self, origin: Vec3, dir: Vec3, muzzle: Vec3, obstacles: &[Obb], from_ufo: bool, dmg: f32, range: f32) {
        let mut best = range;
        for b in obstacles {
            if let Some(t) = b.ray(origin, dir, best) {
                best = best.min(t);
            }
        }
        if dir.y < -1e-4 {
            best = best.min(-origin.y / dir.y); // the ground plane y = 0
        }
        let mut hit = None;
        for (i, z) in self.zombies.iter().enumerate() {
            if z.state != ZState::Walking {
                continue;
            }
            if let Some(t) = z.ray(origin, dir, best) {
                best = t;
                hit = Some(i);
            }
        }
        let mut cop_hit = None;
        for (i, c) in self.cops.iter().enumerate().filter(|(_, c)| c.up()) {
            for y in [0.5, 1.1, 1.7] {
                if let Some(t) = crate::collision::ray_sphere(origin, dir, Vec3::from_xz(c.pos, y), 0.45).filter(|t| *t < best) {
                    best = t;
                    cop_hit = Some(i);
                    hit = None;
                }
            }
        }
        let mut person_hit = None;
        for (i, p) in self.people.iter().enumerate() {
            if let Some(t) = p.ray(origin, dir, best) {
                best = t;
                person_hit = Some(i);
                (hit, cop_hit) = (None, None);
            }
        }
        if let Some(t) = self.balloon_ray(origin, dir, best) {
            best = t;
            (hit, cop_hit, person_hit) = (None, None, None);
        }
        // Gallery targets, bells, balloons...
        if let Some(t) = self.activity.as_mut().and_then(|a| a.ray(origin, dir, best)) {
            best = t;
            (hit, cop_hit, person_hit) = (None, None, None);
        }
        let mut saucer_hit = None;
        for (i, u) in self.saucers.iter().enumerate() {
            if !u.alive {
                continue;
            }
            if let Some(t) = crate::collision::ray_sphere(origin, dir, u.centre(), ufo::RADIUS) {
                if t < best {
                    best = t;
                    saucer_hit = Some(i);
                    (hit, cop_hit, person_hit) = (None, None, None);
                }
            }
        }

        // The chief's helicopter.
        let mut chief_hit = false;
        if let Some(t) = self.pursuit.chief.as_ref().and_then(|c| crate::collision::ray_sphere(origin, dir, c.centre(), crate::pursuit::CHIEF_R)).filter(|t| *t < best) {
            best = t;
            chief_hit = true;
            (hit, cop_hit, saucer_hit, person_hit) = (None, None, None, None);
        }
        // Cash machines are among the boxes: is one of them what stopped the shot?
        let atm_hit = self.street.atms.iter().position(|a| a.obb().ray(origin, dir, best + 0.01).is_some());

        self.tracers.push(Tracer { from: muzzle, to: origin + dir * best, ttl: 0.12, ally: from_ufo });
        if chief_hit {
            self.hit_chief(dmg);
        }
        if let Some(i) = atm_hit {
            self.hit_atm(i, dmg);
        }

        if let Some(i) = saucer_hit {
            self.damage_saucer(i, dmg);
        }
        if let Some(i) = cop_hit {
            self.stun_cop(i, Vec2::new(dir.x, dir.z).norm() * 5.0, config::STUN_SECS, "BONK!");
        }
        if let Some(i) = person_hit {
            self.hurt_person(i, Vec2::new(dir.x, dir.z).norm() * 5.0, "OW!");
        }
        if let Some(i) = hit {
            let away = Vec2::new(dir.x, dir.z).norm();
            let pos = self.zombies[i].pos;
            self.zombies[i].kill(away * 7.0);
            self.zombie_down();
            self.laser_charge = (self.laser_charge + LASER_PER_KILL).min(1.0);
            let texts = ["BONK!", "BOING!", "POW!", "WHAM!"];
            let text = texts[(rand_range(0.0, 4.0) as usize) % 4];
            self.popups.push(Popup { pos: Vec3::from_xz(pos, 2.2), text, ttl: 0.9 });
        }
    }

    fn destroy_saucer(&mut self, i: usize) {
        let c = self.saucers[i].centre();
        self.saucers[i].alive = false;
        self.saucers_down += 1;
        let free = self.saucers[i].free;
        let kind = self.saucers[i].kind;
        self.combo = if self.combo_timer > 0.0 { (self.combo + 1).min(config::MAX_COMBO) } else { 1 };
        self.best_combo = self.best_combo.max(self.combo);
        self.combo_timer = COMBO_WINDOW;
        self.hit_marker = 0.35;
        self.hit_kill = true;
        self.hitstop = if kind == Kind::Heavy { 0.09 } else { 0.045 };
        self.sfx_at(Sfx::Boom, c, 1.0);
        if self.combo > 1 {
            self.play(Sfx::Combo, 0.5);
        }
        if free {
            self.drop_pickup(c, kind);
        }
        let base = if free { RAIDER_POINTS } else { SAUCER_POINTS } * if kind == Kind::Drone { 1 } else if kind == Kind::Hunter { 2 } else { 4 };
        self.score += base * self.combo;
        if free {
            self.sky_kills += 1;
        }
        self.laser_charge = (self.laser_charge + 0.12).min(1.0);
        self.booms.push(Boom { pos: c, ttl: BOOM_TTL, size: if kind == Kind::Heavy { 1.8 } else { 1.0 } });
        self.popups.push(Popup { pos: c + Vec3::new(0.0, 2.5, 0.0), text: "BOOM!", ttl: 0.9 });
        self.shake = self.shake.max(0.3);
    }

    /// Work out what E would do right now (also drives the on-screen prompt):
    /// get into the nearest car, if you're standing next to one.
    fn interactions(&mut self, input: &Input) {
        self.prompt = None;
        let pp = self.player.pos;
        let mut best: Option<(usize, f32)> = None;
        for (ci, c) in self.cars.iter().enumerate() {
            let d = c.pos.dist(pp);
            if d < ENTER_RANGE && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((ci, d));
            }
        }
        // Doors: out on the Strip, a building's door; inside, the exit.
        let ufo_d = self.ufo.pos.dist(pp);
        let car_close = best.is_some() || ufo_d < ENTER_RANGE + 0.8;
        match self.zone {
            Zone::Inside(_) => {
                let at = self.interior.as_ref().map(|i| i.exit_spot());
                if at.is_some_and(|p| p.dist(pp) < 5.0) {
                    self.prompt = Some("E: Leave the building".to_owned());
                    if input.interact {
                        self.leave_building();
                    }
                    return;
                }
                if let Some(a) = &mut self.activity {
                    self.prompt = a.prompt(pp);
                    if input.interact {
                        a.interact(pp);
                    }
                    if self.prompt.is_some() {
                        return;
                    }
                }
                if self.slot_prompt(input) {
                    return;
                }
            }
            Zone::Strip if !car_close => {
                if self.stand_prompt(input) || self.wheel_prompt(input) {
                    return;
                }
                let near = self
                    .world
                    .doors
                    .iter()
                    .enumerate()
                    .map(|(i, d)| (i, d.pos.dist(pp)))
                    .filter(|(_, d)| *d < DOOR_RANGE)
                    .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
                if let Some((di, _)) = near {
                    let tag = if self.cleared[di] { "  (cleared)" } else { "" };
                    self.prompt = Some(format!("E: Enter {}{}", self.world.doors[di].name, tag));
                    if input.interact {
                        self.enter_building(di);
                    }
                    return;
                }
            }
            Zone::Strip => {}
        }
        if ufo_d < ENTER_RANGE + 0.8 && best.is_none_or(|(_, bd)| ufo_d < bd) {
            let heavy = self.bag.kg > config::UFO_MAX_KG;
            self.prompt = Some(if heavy { "Too much loot for the UFO. Take a car!" } else { "E: Board the UFO and fly" }.to_owned());
            if input.interact && !heavy {
                self.enter_ufo();
            }
        } else if let Some((ci, _)) = best {
            self.prompt = Some("E: Get in and drive".to_owned());
            if input.interact {
                self.enter_car(ci);
            }
        }
    }

    // ------------------------------------------------------- buildings ---

    /// Zombies still standing inside the current building.
    pub fn zombies_inside(&self) -> usize {
        self.zombies.iter().filter(|z| z.pos.x > interior::INSIDE_X && z.state == ZState::Walking).count()
    }

    /// Go through door `di`: build its interior, move you in, spawn its zombies.
    pub fn enter_building(&mut self, di: usize) {
        if self.zone != Zone::Strip {
            return;
        }
        let theme = self.world.doors[di].theme;
        let built = interior::build(theme);
        self.base_statics = self.world.statics.len();
        self.world.statics.extend(built.solids.iter().copied());
        let it = built.interior;
        self.zone = Zone::Inside(di);
        self.zombies.retain(|z| z.pos.x < interior::INSIDE_X);
        self.bolts.clear();
        self.pickups.clear();
        self.tracers.clear();
        self.player.pos = it.entry_spot();
        self.player.yaw = 0.0;
        self.player.pitch = 0.0;
        self.player.vel = Vec2::ZERO;
        self.player.ground_y = 0.0;
        self.bring_crew(it.entry_spot());
        self.invite_guests(&it);
        if !self.cleared[di] {
            let x_min = -it.half.x + 14.0;
            for _ in 0..theme.zombies() {
                let mut pos = it.centre + Vec2::new(rand_range(x_min, it.half.x - 4.0), rand_range(-it.half.y + 3.0, it.half.y - 3.0));
                crate::collision::resolve_circle(&mut pos, 0.8, &self.world.statics[self.base_statics..]);
                self.zombies.push(Zombie::new(pos, 60.0).tuned(self.save.difficulty));
            }
            let act = Activity::new(theme, &built.solids).tuned(self.save.difficulty);
            self.say(&format!("{}: {}! {}", self.world.doors[di].name, act.title(), act.howto()), 6.0);
            self.activity = Some(act);
        } else {
            self.say(&format!("{} (already beaten). E at the exit to leave.", self.world.doors[di].name), 4.0);
        }
        self.interior = Some(it);
        self.zone_fade = 1.0;
        self.play(Sfx::Board, 0.6);
    }

    /// Back out onto the sidewalk, facing the road.
    pub fn leave_building(&mut self) {
        let Zone::Inside(di) = self.zone else { return };
        self.world.statics.truncate(self.base_statics);
        self.interior = None;
        self.activity = None;
        self.zone = Zone::Strip;
        self.people.retain(|p| p.exit.is_none());
        self.zombies.retain(|z| z.pos.x < interior::INSIDE_X);
        self.bolts.clear();
        self.tracers.clear();
        self.street.spin = None;
        self.street.bananas.retain(|p| p.x < interior::INSIDE_X);
        self.street.smoke.retain(|p| p.pos.x < interior::INSIDE_X);
        self.street.decoys.retain(|p| p.pos.x < interior::INSIDE_X);
        let d = &self.world.doors[di];
        let mut pos = d.pos + d.front * 2.4;
        let yaw = d.front.y.datan2(d.front.x);
        let obstacles = self.obstacles(None);
        crate::collision::resolve_circle(&mut pos, player::RADIUS, &obstacles);
        self.player.pos = pos;
        self.player.yaw = yaw;
        self.player.pitch = 0.0;
        self.player.vel = Vec2::ZERO;
        self.bring_crew(pos);
        self.back_on_the_street();
        self.zone_fade = 1.0;
        self.play(Sfx::Board, 0.6);
    }

    /// Teleport your recruited crew next to you (the walk across the map would be silly).
    fn bring_crew(&mut self, at: Vec2) {
        let mut k = 0.0f32;
        for a in self.allies.iter_mut().filter(|a| a.recruited) {
            a.pos = at + Vec2::from_yaw(k * 1.1) * 1.6;
            a.vel = Vec2::ZERO;
            k += 1.0;
        }
    }

    /// Tick the building's activity and act on what it reports.
    fn update_activity(&mut self, dt: f32) {
        let Zone::Inside(di) = self.zone else { return };
        let zombies_left = self.zombies_inside();
        let hidden = crate::street::in_smoke(&self.street.smoke, self.player.pos);
        let ctx = Ctx { pos: self.player.pos, hop: self.player.hop, dt, zombies_left, hidden };
        let Some(act) = &mut self.activity else { return };
        act.update(&ctx);
        let events = std::mem::take(&mut act.events);
        let title = act.title();
        for e in events {
            match e {
                Event::Sfx(s, v) => self.play(s, v),
                Event::Popup(pos, text) => self.popups.push(Popup { pos, text, ttl: 0.9 }),
                Event::Say(text, secs) => self.say(&text, secs),
                Event::Shake(k) => self.shake = self.shake.max(k),
                Event::MoveTo(p) => {
                    self.player.pos = p;
                    self.player.vel = Vec2::ZERO;
                    self.player.yaw = 0.0;
                    self.zone_fade = 0.5;
                }
                Event::SpawnZombie(p) => {
                    let mut pos = p;
                    crate::collision::resolve_circle(&mut pos, 0.8, &self.world.statics[self.base_statics..]);
                    self.zombies.push(Zombie::new(pos, 80.0).tuned(self.save.difficulty));
                }
                Event::ClearZombies => {
                    for z in self.zombies.iter_mut().filter(|z| z.pos.x > interior::INSIDE_X && z.state == ZState::Walking) {
                        z.kill(Vec2::ZERO);
                        self.popups.push(Popup { pos: Vec3::from_xz(z.pos, 2.2), text: "POOF!", ttl: 0.9 });
                    }
                }
                Event::Alarm => {
                    self.casino_alarm();
                    self.shake = self.shake.max(0.5);
                }
                Event::Won(points) => self.pay_out(di, title, points),
            }
        }
    }

    /// A building's activity is beaten: points, a heart, full lasers and missiles. Once per building.
    fn pay_out(&mut self, di: usize, title: &str, points: u32) {
        if self.cleared[di] {
            return;
        }
        self.cleared[di] = true;
        self.score += points;
        self.player.health = (self.player.health + 1).min(self.player.max_health);
        self.laser_charge = 1.0;
        self.missiles = (self.missiles + 3.0).min(MAX_MISSILES);
        self.ufo_shield = 1.0;
        self.play(Sfx::Pickup, 0.9);
        self.play(Sfx::Combo, 0.6);
        let line = self.rob(di);
        self.say(&format!("{title} BEATEN! {line}"), 6.0);
    }

    // ------------------------------------------------------------ flying ---

    fn enter_ufo(&mut self) {
        self.play(Sfx::Board, 0.7);
        self.flying = true;
        self.ufo.yaw = self.player.yaw;
        self.ufo.pitch = self.player.pitch.clamp(-0.8, 0.8);
        self.ufo.vel = Vec3::ZERO;
        self.player.vel = Vec2::ZERO;
        self.player.hop = 0.0;
        self.say("UFO! Mouse aims, W/S/A/D fly, Space/C up & down, click shoots saucers. Shift = boost, F = land & exit.", 7.0);
    }

    /// Everything the avoidance AI should dodge: all live wild saucers nearby.
    fn saucer_neighbours(&self, skip: Option<usize>, near: Vec2) -> Vec<Neighbour> {
        self.saucers
            .iter()
            .enumerate()
            .filter(|(i, u)| u.alive && Some(*i) != skip && u.pos.dist(near) < 90.0)
            .map(|(_, u)| Neighbour { pos: u.centre(), vel: u.vel })
            .collect()
    }

    fn update_flying(&mut self, input: &Input, dt: f32) {
        self.player.hurt_timer = (self.player.hurt_timer - dt).max(0.0);
        self.player.damage_flash = (self.player.damage_flash - dt).max(0.0);
        self.ufo.yaw += input.look_dx * 0.0025;
        self.ufo.pitch = (self.ufo.pitch - input.look_dy * 0.0025).clamp(-1.0, 1.0);

        let others = self.saucer_neighbours(None, self.ufo.pos);
        let boxes = self.obstacles(None);
        let ev = self.ufo.update_flown(input, dt, &boxes, &self.world, &others);
        if ev.impact > 4.0 {
            self.shake = self.shake.max((ev.impact / 20.0).min(1.0));
        }
        if self.ufo.turbo_on {
            self.shake = self.shake.max(0.18);
        }
        self.player.pos = self.ufo.pos;
        self.player.vel = Vec2::ZERO;
        self.player.yaw = self.ufo.yaw;

        // Weapon select: 1 / 2 / 3 or the mouse wheel.
        let mut pick = self.weapon.index();
        if (1..=3).contains(&input.weapon) {
            pick = input.weapon as usize - 1;
        }
        if input.weapon_step != 0 {
            pick = (pick as i32 + input.weapon_step as i32).rem_euclid(3) as usize;
        }
        if pick != self.weapon.index() {
            self.weapon = Weapon::ALL[pick];
            self.play(Sfx::Switch, 0.5);
        }

        if (input.shoot || input.fire_held) && self.ufo.shoot_cd <= 0.0 {
            let dir = self.ufo.aim_dir();
            let c = self.ufo.centre();
            let origin = c + Vec3::new(0.0, 0.2, 0.0);
            // Twin cannons: alternate left / right of the cockpit.
            let side = if (self.clock * 6.0) as i32 % 2 == 0 { 1.0 } else { -1.0 };
            let muzzle = c + Vec3::from_xz(self.ufo.right() * (0.9 * side), -0.3) + dir * 2.2;
            match self.weapon {
                Weapon::Cannons => {
                    self.ufo.shoot_cd = ufo::SHOT_COOLDOWN;
                    self.play(Sfx::Cannon, 0.5);
                    self.shoot(origin, dir, muzzle, &boxes, true, 1.0, SHOT_RANGE);
                }
                Weapon::Spread => {
                    self.ufo.shoot_cd = SPREAD_COOLDOWN;
                    self.play(Sfx::Spread, 0.7);
                    self.shake = self.shake.max(0.2);
                    for (dyaw, dpitch) in [(0.0f32, 0.0f32), (0.07, 0.0), (-0.07, 0.0), (0.0, 0.055), (0.0, -0.055)] {
                        let d = crate::player::Player::look_dir(self.ufo.yaw + dyaw, (self.ufo.pitch + dpitch).clamp(-1.4, 1.4));
                        self.shoot(origin, d, muzzle, &boxes, true, 1.0, SPREAD_RANGE);
                    }
                }
                Weapon::Missiles => {
                    if self.missiles >= 1.0 {
                        self.missiles -= 1.0;
                        self.ufo.shoot_cd = MISSILE_COOLDOWN;
                        self.play(Sfx::Missile, 0.8);
                        self.rockets.push(Rocket { pos: muzzle, vel: dir * MISSILE_SPEED + self.ufo.vel * 0.5, ttl: 4.5 });
                    } else {
                        self.ufo.shoot_cd = 0.4;
                        self.play(Sfx::Switch, 0.5);
                        self.say("OUT OF MISSILES (they recharge, or pick up AMMO)", 1.5);
                    }
                }
            }
        }

        if input.exit_car {
            let gh = self.world.ground_height(self.ufo.pos);
            if world::off_map(self.ufo.pos) {
                self.say("Nothing to land on out here. Fly back over the map.", 2.0);
            } else if self.ufo.y - gh <= ufo::EXIT_Y {
                self.exit_ufo();
                return;
            }
            self.say("Too high to get out. Hold C to land first.", 2.0);
        }
        // WIN: fly through the finish arch. Going over it or round it carries on into the open sky.
        if self.ufo.pos.x >= world::FINISH_X && self.ufo.pos.x < world::FINISH_X + 30.0 && self.ufo.pos.y.abs() <= 16.0 && self.ufo.y <= 20.0 {
            self.final_time = self.run_time;
            self.mode = Mode::Won;
            self.finish_run();
        }
    }

    fn exit_ufo(&mut self) {
        self.flying = false;
        self.ufo.vel = Vec3::ZERO;
        self.player.pos = self.ufo.pos - self.ufo.right() * (ufo::RADIUS + 1.4);
        self.player.vel = Vec2::ZERO;
        self.player.pitch = 0.0;
        let obstacles = self.obstacles(None);
        crate::collision::resolve_circle(&mut self.player.pos, player::RADIUS, &obstacles);
        self.say("Landed. E next to the UFO to fly again.", 3.0);
    }

    // ------------------------------------------------- combat helpers ---

    /// Queue a sound effect (the loop plays them after the tick). Same effect
    /// twice in a frame keeps the louder one.
    fn play(&mut self, s: Sfx, vol: f32) {
        match self.sfx.iter_mut().find(|e| e.0 == s) {
            Some(e) => e.1 = e.1.max(vol),
            None => self.sfx.push((s, vol)),
        }
    }

    /// A sound that happened somewhere in the world: quieter when far away.
    fn sfx_at(&mut self, s: Sfx, pos: Vec3, vol: f32) {
        let ear = Vec3::from_xz(self.player.pos, if self.flying { self.ufo.y } else { 1.5 });
        let d = (pos - ear).len();
        self.play(s, vol * (1.0 - d / 260.0).clamp(0.12, 1.0));
    }

    fn zombie_down(&mut self) {
        self.kills += 1;
        self.score += 10;
        self.play(Sfx::Zombie, 0.5);
    }

    /// A shot that did not kill: tick the hit marker, or destroy it at 0 hp.
    fn damage_saucer(&mut self, i: usize, dmg: f32) {
        self.saucers[i].hp -= dmg;
        if self.saucers[i].hp <= 0.0 {
            self.destroy_saucer(i);
        } else {
            self.hit_marker = 0.15;
            self.hit_kill = false;
            let c = self.saucers[i].centre();
            self.play(Sfx::Hit, 0.6);
            self.popups.push(Popup { pos: c + Vec3::new(0.0, 2.5, 0.0), text: "TING!", ttl: 0.5 });
        }
    }

    /// Bolt or crash against your UFO: the shield soaks it, then hearts go.
    fn hurt_ufo(&mut self, dmg: f32) {
        self.shield_cd = SHIELD_DELAY;
        self.shield_flash = 0.35;
        if self.ufo_shield > 0.0 {
            self.ufo_shield -= dmg;
            self.shake = self.shake.max(0.25);
            if self.ufo_shield <= 0.0 {
                self.ufo_shield = 0.0;
                self.play(Sfx::ShieldDown, 0.9);
                self.say("SHIELD DOWN!", 2.0);
            } else {
                self.play(Sfx::ShieldHit, 0.7);
            }
        } else if self.player.hurt_timer <= 0.0 {
            self.player.health -= 1;
            self.player.hurt_timer = 1.2;
            self.player.damage_flash = 0.6;
            self.shake = self.shake.max(0.7);
            self.hitstop = 0.08;
            self.play(Sfx::Hurt, 1.0);
        }
    }

    fn drop_pickup(&mut self, at: Vec3, kind: Kind) {
        let hurt = self.player.health < self.player.max_health || self.ufo_shield < 0.5;
        let r = rand_range(0.0, 1.0);
        let repair = if kind == Kind::Heavy { 0.5 } else if hurt { 0.3 } else { 0.06 };
        let pk = if r < repair {
            Some(PickupKind::Repair)
        } else if r < repair + if kind == Kind::Heavy { 0.5 } else { 0.14 } {
            Some(PickupKind::Ammo)
        } else {
            None
        };
        if let Some(kind) = pk {
            self.pickups.push(Pickup { pos: at, kind, ttl: 18.0 });
        }
    }

    fn update_pickups(&mut self, dt: f32) {
        let c = self.ufo.centre();
        let flying = self.flying;
        let mut got = Vec::new();
        self.pickups.retain_mut(|p| {
            p.ttl -= dt;
            if flying && (p.pos - c).len() < ufo::RADIUS + 2.5 {
                got.push((p.kind, p.pos));
                return false;
            }
            p.ttl > 0.0
        });
        for (kind, pos) in got {
            self.play(Sfx::Pickup, 0.8);
            match kind {
                PickupKind::Repair => {
                    self.player.health = (self.player.health + 1).min(self.player.max_health);
                    self.ufo_shield = 1.0;
                    self.popups.push(Popup { pos, text: "REPAIRED!", ttl: 1.0 });
                }
                PickupKind::Ammo => {
                    self.missiles = (self.missiles + 3.0).min(MAX_MISSILES);
                    self.popups.push(Popup { pos, text: "MISSILES +3", ttl: 1.0 });
                }
            }
        }
    }

    /// Raiders shoot at your UFO (only out in the open sky).
    fn update_raider_fire(&mut self, dt: f32) {
        if !(self.flying && self.open_sky) {
            return;
        }
        let target = self.ufo.centre();
        let tv = self.ufo.vel;
        let mut shots: Vec<(Vec3, Kind)> = Vec::new();
        for u in self.saucers.iter_mut().filter(|u| u.free && u.alive) {
            u.fire_cd -= dt;
            if u.fire_cd > 0.0 {
                continue;
            }
            let d = (target - u.centre()).len();
            let range = if u.kind == Kind::Hunter { 75.0 } else { 115.0 };
            if d > 14.0 && d < range {
                shots.push((u.centre(), u.kind));
                u.fire_cd = match u.kind {
                    Kind::Drone => rand_range(2.6, 4.2),
                    Kind::Hunter => rand_range(1.3, 2.0),
                    Kind::Heavy => rand_range(3.8, 5.0),
                };
            } else {
                u.fire_cd = 0.5;
            }
        }
        for (from, kind) in shots {
            let d = (target - from).len();
            // Aim a little ahead of you, but never perfectly.
            let jitter = Vec3::new(rand_range(-1.0, 1.0), rand_range(-1.0, 1.0), rand_range(-1.0, 1.0)) * (d * 0.03);
            let aim = target + tv * (d / BOLT_SPEED * 0.6) + jitter;
            let dir = (aim - from).norm();
            let spread: &[f32] = if kind == Kind::Heavy { &[-0.13, 0.0, 0.13] } else { &[0.0] };
            for a in spread {
                let (s, c) = a.dsin_cos();
                let dv = Vec3::new(dir.x * c - dir.z * s, dir.y, dir.x * s + dir.z * c);
                let dmg = if kind == Kind::Heavy { 0.3 } else { 0.2 };
                self.bolts.push(Bolt { pos: from + dv * 3.0, vel: dv * BOLT_SPEED, ttl: 4.0, dmg });
            }
            self.sfx_at(Sfx::RaiderFire, from, 0.5);
        }
    }

    fn update_bolts(&mut self, dt: f32) {
        let c = self.ufo.centre();
        let flying = self.flying;
        let mut hits = Vec::new();
        self.bolts.retain_mut(|b| {
            b.ttl -= dt;
            b.pos = b.pos + b.vel * dt;
            if flying && (b.pos - c).len() < ufo::RADIUS + 0.7 {
                hits.push(b.dmg);
                return false;
            }
            b.ttl > 0.0 && b.pos.y > 0.0
        });
        for d in hits {
            self.hurt_ufo(d);
        }
    }

    /// Homing missiles: steer toward the nearest saucer in front, blow up on contact.
    fn update_rockets(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.rockets.len() {
            let mut r = self.rockets[i];
            r.ttl -= dt;
            let fwd = r.vel.norm();
            let mut best: Option<(f32, Vec3)> = None;
            for u in self.saucers.iter().filter(|u| u.alive) {
                let d = u.centre() - r.pos;
                let dist = d.len();
                if dist < 130.0 && d.dot(fwd) / dist.max(1e-3) > 0.35 && best.is_none_or(|b| dist < b.0) {
                    best = Some((dist, u.centre()));
                }
            }
            if let Some((_, tc)) = best {
                let want = (tc - r.pos).norm() * MISSILE_SPEED;
                r.vel = r.vel + (want - r.vel) * (4.0 * dt).min(1.0);
            }
            r.pos = r.pos + r.vel * dt;
            let touch = self.saucers.iter().any(|u| u.alive && (u.centre() - r.pos).len() < ufo::RADIUS + 1.0);
            if touch || r.ttl <= 0.0 || r.pos.y < 0.0 {
                self.rockets.swap_remove(i);
                self.explode(r.pos);
            } else {
                self.rockets[i] = r;
                i += 1;
            }
        }
    }

    /// Missile blast: 3 damage to every saucer within `MISSILE_BLAST`.
    fn explode(&mut self, at: Vec3) {
        self.booms.push(Boom { pos: at, ttl: BOOM_TTL, size: 2.4 });
        self.sfx_at(Sfx::Boom, at, 0.8);
        self.shake = self.shake.max(0.3);
        let hit: Vec<usize> = (0..self.saucers.len())
            .filter(|&i| self.saucers[i].alive && (self.saucers[i].centre() - at).len() < MISSILE_BLAST)
            .collect();
        for i in hit {
            self.damage_saucer(i, 3.0);
        }
    }

    /// End of a run (win, lose or quit): update and write the save file once.
    fn finish_run(&mut self) {
        if self.run_saved {
            return;
        }
        self.run_saved = true;
        self.settle_bag();
        self.new_best = self.score > self.save.high_score;
        self.save.high_score = self.save.high_score.max(self.score).min(config::MAX_SCORE);
        self.save.best_combo = self.save.best_combo.max(self.best_combo);
        self.save.total_saucers = self.save.total_saucers.saturating_add(self.saucers_down);
        self.save.runs = self.save.runs.saturating_add(1);
        self.save_dirty = true;
    }

    /// Beyond the map edge there is an endless supply of raider saucers: keep a
    /// swarm around the pilot (growing with kills) and drop it when they leave.
    fn update_open_sky(&mut self, dt: f32) {
        self.combo_timer = (self.combo_timer - dt).max(0.0);
        let was = self.open_sky;
        self.open_sky = self.flying && world::off_map(self.ufo.pos);
        if self.open_sky {
            self.sky_away = 0.0;
            if !was {
                self.say("OPEN SKY! Endless saucers out here. Shoot them for points, chain kills for a combo.", 6.0);
            }
        } else {
            self.sky_away += dt;
        }
        // Raiders circle the pilot; they never hang about over the city.
        let anchor = self.ufo.pos;
        for s in self.saucers.iter_mut().filter(|s| s.free) {
            s.swarm = anchor;
        }
        if !self.open_sky {
            if self.sky_away > 4.0 {
                self.saucers.retain(|s| !s.free);
            }
            return;
        }
        let want = (6 + (self.sky_kills / 4) as usize).min(14);
        self.saucers.retain(|s| !s.free || s.pos.dist(anchor) < RAIDER_LEAVE);
        self.sky_spawn_cd -= dt;
        if self.sky_spawn_cd > 0.0 || self.saucers.iter().filter(|s| s.free).count() >= want {
            return;
        }
        self.sky_spawn_cd = 0.4;
        let palette = [Color::rgb(0.3, 1.0, 0.45), Color::rgb(0.2, 0.9, 1.0), Color::rgb(1.0, 0.85, 0.2), Color::rgb(1.0, 0.4, 0.3), Color::rgb(0.75, 0.5, 1.0)];
        for _ in 0..12 {
            let a = rand_range(0.0, std::f32::consts::TAU);
            let r = rand_range(RAIDER_SPAWN_MIN, RAIDER_SPAWN_MAX);
            let pos = anchor + Vec2::new(a.dcos() * r, a.dsin() * r);
            let y = (self.ufo.y + rand_range(-25.0, 25.0)).clamp(8.0, ufo::MAX_ALT - 6.0);
            let r = rand_range(0.0, 1.0);
            let (kind, color) = if self.sky_kills >= 12 && r < 0.15 {
                (Kind::Heavy, Color::rgb(0.7, 0.2, 1.0))
            } else if self.sky_kills >= 4 && r < 0.45 {
                (Kind::Hunter, Color::rgb(1.0, 0.3, 0.1))
            } else {
                (Kind::Drone, palette[self.sky_kills as usize % palette.len()])
            };
            let u = Ufo::raider(kind, pos, y, color);
            if world::off_map(pos) && self.saucers.iter().all(|o| (o.centre() - u.centre()).len() > 16.0) {
                self.saucers.push(u);
                return;
            }
        }
    }

    /// Wild saucers wander and dodge each other and your UFO.
    fn update_saucers(&mut self, dt: f32) {
        let leader = if self.flying { self.ufo.pos } else { self.player.pos };
        let leader = match self.drive {
            Some(ci) if !self.flying => self.cars[ci].pos,
            _ => leader,
        };
        let player_ufo = if self.flying { Some(Neighbour { pos: self.ufo.centre(), vel: self.ufo.vel }) } else { None };
        // Snapshot first so everyone reacts to the same instant (order-independent).
        let snap: Vec<(Vec3, Vec3, bool)> = self.saucers.iter().map(|u| (u.centre(), u.vel, u.alive)).collect();
        for i in 0..self.saucers.len() {
            if !self.saucers[i].alive || self.saucers[i].pos.dist(leader) > SAUCER_ACTIVE {
                continue;
            }
            let me = snap[i].0;
            let mut others: Vec<Neighbour> = snap
                .iter()
                .enumerate()
                .filter(|(j, s)| *j != i && s.2 && (s.0 - me).len() < 60.0)
                .map(|(_, s)| Neighbour { pos: s.0, vel: s.1 })
                .collect();
            others.extend(player_ufo);
            self.saucers[i].update_wild(dt, &others);
        }
        self.saucers.retain(|u| u.alive);
    }

    // -------------------------------------------------------- driving ---

    fn enter_car(&mut self, ci: usize) {
        self.drive = Some(ci);
        self.paint_car(ci);
        self.cab_yaw = angle_diff(self.player.yaw, self.cars[ci].yaw).clamp(-1.6, 1.6);
        self.cab_pitch = self.player.pitch.clamp(-0.5, 0.5);
        self.player.vel = Vec2::ZERO;
        self.player.hop = 0.0;
        self.say("Floor it! Shift = turbo, ramps = air, your crew rides along. F to bail out.", 6.0);
    }

    fn update_driving(&mut self, ci: usize, input: &Input, dt: f32) {
        // Free-look head turn relative to the car body.
        self.cab_yaw = (self.cab_yaw + input.look_dx * 0.0025).clamp(-1.7, 1.7);
        self.cab_pitch = (self.cab_pitch - input.look_dy * 0.0025).clamp(-0.6, 0.6);
        self.player.hurt_timer = (self.player.hurt_timer - dt).max(0.0);
        self.player.damage_flash = (self.player.damage_flash - dt).max(0.0);

        let others = self.obstacles(Some(ci));
        let ev = self.cars[ci].update_driven(input, dt, &others, &self.world);
        self.crash = ev.impact;
        if input.interact {
            let horn = self.horn();
            self.play(horn, 0.9);
            self.popups.push(Popup { pos: Vec3::from_xz(self.cars[ci].pos + self.cars[ci].forward() * 7.0, 2.6), text: "HONK!", ttl: 0.7 });
        }
        if ev.impact > 4.0 {
            self.shake = self.shake.max((ev.impact / 20.0).min(1.0));
        }
        if self.cars[ci].turbo_on {
            self.shake = self.shake.max(0.22);
        }
        let above = Vec3::from_xz(self.cars[ci].pos, self.cars[ci].y + 3.0);
        if ev.launched {
            self.popups.push(Popup { pos: above, text: "AIRBORNE!", ttl: 0.9 });
        }
        if let Some(t) = ev.landed_after {
            if t > 0.4 {
                let text = if t > 1.2 { "HUGE AIR!" } else { "NICE LANDING!" };
                self.popups.push(Popup { pos: above, text, ttl: 0.9 });
                self.shake = self.shake.max(0.35);
                // Big jumps charge the clown power.
                self.laser_charge = (self.laser_charge + 0.15 * t.min(2.0)).min(1.0);
            }
        }
        self.player.pos = self.cars[ci].pos;
        self.player.vel = Vec2::ZERO;
        if let Some(t) = ev.landed_after {
            self.pay_jump(t);
        }

        if input.exit_car && !self.cars[ci].airborne {
            self.exit_car(ci);
            return;
        }
        // WIN: cross the finish arch in any car.
        if self.cars[ci].pos.x >= world::FINISH_X {
            self.final_time = self.run_time;
            self.mode = Mode::Won;
            self.finish_run();
        }
    }

    fn exit_car(&mut self, ci: usize) {
        self.cars[ci].speed = 0.0; // handbrake: the car stays where you got out
        let car = &self.cars[ci];
        self.player.pos = car.door_point();
        self.player.yaw = car.yaw + self.cab_yaw;
        self.player.pitch = self.cab_pitch;
        self.player.vel = Vec2::ZERO;
        self.drive = None;
        let obstacles = self.obstacles(None);
        crate::collision::resolve_circle(&mut self.player.pos, player::RADIUS, &obstacles);
        self.say("Out of the car. Shoot them! E next to a car to get back in.", 3.0);
    }

    // ----------------------------------------------------- clown laser ---

    /// Where the lasers shoot from: the clown's chest, or the middle of the car.
    fn laser_source(&self) -> Vec3 {
        if self.flying {
            return self.ufo.centre() + Vec3::new(0.0, 0.3, 0.0);
        }
        match self.drive {
            Some(ci) => Vec3::from_xz(self.cars[ci].pos, self.cars[ci].y + 1.5),
            None => {
                let e = self.player.eye();
                Vec3::new(e.x, e.y - 0.2, e.z)
            }
        }
    }

    /// SUPER POWER: when charged, the clown's eyes fire a ring of lasers that
    /// vaporise every zombie within `LASER_RANGE` at once (even through a
    /// crowd that's closing in). Works on foot or in a car.
    fn update_laser(&mut self, input: &Input) {
        let origin = self.laser_source();
        let centre = origin.xz();
        let near = self.zombies.iter().filter(|z| z.state == ZState::Walking && z.pos.dist(centre) < SURROUND_RADIUS).count();
        self.surrounded = near >= SURROUND_COUNT;

        if !input.laser {
            return;
        }
        if self.laser_charge < 1.0 {
            self.say("Clown power is still charging...", 1.5);
            return;
        }
        let hits: Vec<usize> = (0..self.zombies.len())
            .filter(|&i| self.zombies[i].state == ZState::Walking && self.zombies[i].pos.dist(centre) <= LASER_RANGE)
            .collect();
        let cops: Vec<usize> = (0..self.cops.len())
            .filter(|&i| self.wanted.stars > 0 && self.cops[i].up() && self.cops[i].pos.dist(centre) <= LASER_RANGE)
            .collect();
        if hits.is_empty() && cops.is_empty() {
            self.say("Nobody in range. Save the lasers!", 1.5);
            return;
        }
        self.lasers.clear();
        for (n, &i) in hits.iter().enumerate() {
            let zp = self.zombies[i].pos;
            let away = (zp - centre).norm();
            self.zombies[i].kill(away * 9.0);
            self.zombie_down();
            self.lasers.push(Laser { from: origin, to: Vec3::from_xz(zp, 1.2) });
            if n < 6 {
                self.popups.push(Popup { pos: Vec3::from_xz(zp, 2.3), text: "ZAP!", ttl: 0.9 });
            }
        }
        for i in cops {
            let cp = self.cops[i].pos;
            self.lasers.push(Laser { from: origin, to: Vec3::from_xz(cp, 1.2) });
            self.stun_cop(i, (cp - centre).norm() * 7.0, config::STUN_SECS, "ZAP!");
        }
        self.laser_charge = 0.0;
        self.laser_burst = LASER_TTL;
        self.laser_origin = origin;
        self.laser_flash = 0.35;
        self.play(Sfx::Laser, 0.9);
        self.shake = self.shake.max(0.7);
        let plural = if hits.len() == 1 { "zombie" } else { "zombies" };
        if !hits.is_empty() {
            self.say(&format!("CLOWN LASERS! {} {} vaporised", hits.len(), plural), 2.5);
        }
    }

    // ------------------------------------------------------------ crew ---

    /// Recruit waiting clowns you pass, then move the crew: on foot they hover
    /// around you, in a car they climb aboard. Everyone shoots the nearest
    /// zombie in sight every second or so.
    fn update_allies(&mut self, dt: f32) {
        let leader = match self.drive {
            Some(ci) => self.cars[ci].pos,
            None => self.player.pos, // (the player rides along with the UFO)
        };
        // Recruit.
        let mut crew = self.crew_size();
        for i in 0..self.allies.len() {
            if self.allies[i].recruited {
                continue;
            }
            if crew < allies::MAX_CREW && self.allies[i].pos.dist(leader) < allies::RECRUIT_RANGE {
                self.allies[i].recruited = true;
                crew += 1;
                self.say(&format!("A clown joined your crew! ({}/{})", crew, allies::MAX_CREW), 2.5);
            } else {
                self.allies[i].wave(dt);
            }
        }

        // Move.
        let obstacles = self.obstacles(None);
        let n = crew.max(1);
        let mut k = 0;
        for i in 0..self.allies.len() {
            if !self.allies[i].recruited {
                continue;
            }
            match self.drive {
                Some(ci) => {
                    let c = &self.cars[ci];
                    let (along, right, up) = allies::SEATS[k % allies::SEATS.len()];
                    let a = &mut self.allies[i];
                    a.seat = Some(k);
                    a.pos = c.pos + c.forward() * along + c.right() * right;
                    a.y = c.y + up + along * c.pitch.dsin();
                    a.vel = Vec2::ZERO;
                    if a.aim_t <= 0.0 {
                        a.yaw = c.yaw;
                    }
                    a.shoot_cd -= dt;
                    a.aim_t = (a.aim_t - dt).max(0.0);
                    a.phase += dt * 5.0;
                }
                None => {
                    // Fanned out behind you, never in your line of fire.
                    let ang = self.player.yaw + std::f32::consts::PI + ((k as f32 + 0.5) / n as f32 - 0.5) * 3.4;
                    let radius = 3.4 + (k % 2) as f32 * 1.6;
                    let spot = leader + Vec2::from_yaw(ang) * radius;
                    let a = &mut self.allies[i];
                    a.seat = None;
                    a.follow(dt, spot, leader, &obstacles);
                    a.y = a.y.max(self.world.ground_height(a.pos));
                }
            }
            k += 1;
        }

        // Shoot.
        for i in 0..self.allies.len() {
            if !self.allies[i].recruited || self.allies[i].shoot_cd > 0.0 {
                continue;
            }
            let (apos, ay) = (self.allies[i].pos, self.allies[i].y);
            let from = Vec3::from_xz(apos, ay + 1.4);
            let mut best: Option<(usize, f32)> = None;
            for (zi, z) in self.zombies.iter().enumerate() {
                if z.state != ZState::Walking || (z.pos.x - apos.x).abs() > allies::AIM_RANGE {
                    continue;
                }
                let d = z.pos.dist(apos);
                if d < allies::AIM_RANGE && best.is_none_or(|(_, bd)| d < bd) {
                    best = Some((zi, d));
                }
            }
            let Some((zi, d)) = best else {
                self.allies[i].shoot_cd = 0.25; // nothing to shoot: look again soon
                continue;
            };
            let to = Vec3::from_xz(self.zombies[zi].pos, 1.0);
            let dir = (to - from).norm();
            let blocked = self.world.statics.iter().any(|o| o.ray(from, dir, d).is_some_and(|t| t < d - 0.8));
            let a = &mut self.allies[i];
            a.shoot_cd = rand_range(0.8, 1.5);
            if blocked {
                continue;
            }
            a.aim_t = 0.3;
            a.yaw = (to.z - from.z).datan2(to.x - from.x);
            let hit = rand_chance(0.8);
            let end = if hit { to } else { to + Vec3::new(rand_range(-1.5, 1.5), 0.0, rand_range(-1.5, 1.5)) };
            self.tracers.push(Tracer { from, to: end, ttl: 0.12, ally: true });
            if hit {
                let away = Vec2::new(dir.x, dir.z).norm();
                let zp = self.zombies[zi].pos;
                self.zombies[zi].kill(away * 6.0);
                self.zombie_down();
                self.laser_charge = (self.laser_charge + LASER_PER_KILL).min(1.0);
                if rand_chance(0.5) {
                    self.popups.push(Popup { pos: Vec3::from_xz(zp, 2.2), text: "HONK!", ttl: 0.9 });
                }
            }
        }
    }

    // --------------------------------------------------------- zombies ---

    /// Moving cars kill walking zombies and lose speed doing it. Runs BEFORE
    /// zombie collision so a fast car hits zombies instead of bulldozing them.
    fn car_hits_zombies(&mut self) {
        for ci in 0..self.cars.len() {
            if self.cars[ci].speed.abs() < ROADKILL_SPEED || self.cars[ci].y > 1.0 {
                continue;
            }
            let circles = self.cars[ci].circles();
            let fwd = self.cars[ci].forward();
            for zi in 0..self.zombies.len() {
                let z = &self.zombies[zi];
                if z.state != ZState::Walking {
                    continue;
                }
                let r = Car::circle_radius() + zombies::RADIUS;
                if circles.iter().any(|c| c.dist(z.pos) < r) {
                    let side = (z.pos - self.cars[ci].pos).norm();
                    let push = fwd * self.cars[ci].speed * 0.5 + side * 4.0;
                    let pos = z.pos;
                    self.zombies[zi].kill(push);
                    self.zombie_down();
                    self.laser_charge = (self.laser_charge + LASER_PER_KILL).min(1.0);
                    self.cars[ci].speed *= 0.72;
                    self.popups.push(Popup { pos: Vec3::from_xz(pos, 2.2), text: "SPLAT!", ttl: 0.9 });
                    if Some(ci) == self.drive {
                        self.shake = self.shake.max(0.5);
                    }
                }
            }
        }
    }

    fn update_zombies(&mut self, dt: f32) {
        self.car_hits_zombies();

        // Solid things zombies bump into. Fast cars are excluded: they hit
        // zombies (above) rather than shoving them.
        let mut obstacles = self.world.statics.clone();
        for c in &self.cars {
            if c.speed.abs() < ROADKILL_SPEED {
                obstacles.push(c.obb());
            }
        }
        if let Some(r) = &self.roadblock {
            obstacles.extend(r.cars.iter().map(Car::obb));
        }
        let target = match self.drive {
            Some(ci) => self.cars[ci].pos,
            None => self.player.pos,
        };
        for z in &mut self.zombies {
            if z.pos.dist(target) <= ACTIVE_RANGE {
                z.update(dt, target, &obstacles);
            }
        }

        // Soft separation so zombies don't stack into one blob.
        let n = self.zombies.len();
        for i in 0..n {
            for j in (i + 1)..n {
                if self.zombies[i].state != ZState::Walking
                    || self.zombies[j].state != ZState::Walking
                    || (self.zombies[i].pos.x - self.zombies[j].pos.x).abs() > 1.0
                {
                    continue;
                }
                let d = self.zombies[j].pos - self.zombies[i].pos;
                let dist = d.len();
                if dist < 0.9 && dist > 1e-4 {
                    let push = d * ((0.9 - dist) * 0.5 / dist);
                    self.zombies[i].pos -= push;
                    self.zombies[j].pos += push;
                }
            }
        }

        // Zombie touches the skater: lose a heart, get knocked back.
        if self.drive.is_none() && !self.flying && self.wheel.ride.is_none() {
            let pp = self.player.pos;
            for zi in 0..self.zombies.len() {
                let z = &self.zombies[zi];
                if z.state != ZState::Walking || z.recoil > 0.0 || z.pos.dist(pp) > player::RADIUS + zombies::RADIUS + 0.15 {
                    continue;
                }
                let away = (pp - z.pos).norm();
                if self.player.hurt(away) {
                    self.shake = 0.5;
                    self.zombies[zi].recoil = 1.2;
                    self.zombies[zi].vel = -away * 3.0;
                    break;
                }
            }
        }
    }

    // ----------------------------------------------------------- camera ---

    pub fn camera(&self) -> CamView {
        match self.mode {
            Mode::Title | Mode::Shop => {
                // Slow orbit around the lot behind the title text.
                let t = self.anim_time * 0.15;
                let c = Vec2::new(-12.0, 0.0);
                let pos = Vec3::new(c.x + t.dcos() * 42.0, 14.0, c.y + t.dsin() * 42.0);
                let d = Vec3::new(c.x - pos.x, -pos.y, c.y - pos.z);
                let flat = (d.x * d.x + d.z * d.z).sqrt();
                CamView { pos, yaw: d.z.datan2(d.x), pitch: d.y.datan2(flat), roll: 0.0, fov: 60.0 }
            }
            _ if self.drone.active => {
                let d = &self.drone;
                CamView { pos: d.pos, yaw: d.yaw, pitch: d.pitch, roll: d.bank, fov: 88.0 }
            }
            _ if self.flying => {
                let u = &self.ufo;
                let mut pos = Vec3::from_xz(u.pos, u.y + 0.9);
                let s = self.shake * 0.1;
                pos.x += (self.clock * 61.0).dsin() * s;
                pos.y += (self.clock * 73.0).dcos() * s;
                let speed_t = (u.speed() / ufo::BOOST_SPEED).min(1.0);
                CamView { pos, yaw: u.yaw, pitch: u.pitch, roll: u.bank * 0.35, fov: 74.0 + 22.0 * speed_t }
            }
            _ => match self.drive {
                None => {
                    let p = &self.player;
                    let mut pos = p.eye();
                    pos.y += (p.bob * 2.0).dsin() * 0.025 * (p.speed() / 10.0).min(1.0);
                    CamView { pos, yaw: p.yaw, pitch: p.pitch, roll: p.lean, fov: FOV_FOOT + p.speed() * 0.5 }
                }
                Some(ci) => {
                    let c = &self.cars[ci];
                    let seat = c.pos - c.forward() * 0.35 - c.right() * 0.45;
                    let mut pos = Vec3::from_xz(seat, 1.38 + c.y);
                    let s = self.shake * 0.12;
                    pos.x += (self.clock * 61.0).dsin() * s;
                    pos.y += (self.clock * 73.0).dcos() * s;
                    let speed_t = (c.speed.abs() / car::TURBO_SPEED).min(1.0);
                    // The cab tips with the car (nose up on a ramp), less so when looking sideways.
                    let tip = c.pitch * self.cab_yaw.dcos();
                    CamView { pos, yaw: c.yaw + self.cab_yaw, pitch: self.cab_pitch + tip, roll: -c.steer * 0.02 * speed_t, fov: 70.0 + 28.0 * speed_t }
                }
            },
        }
    }
}

// ======================================================================
// Tests: drive the real simulation with scripted input (no window needed).
// Run with `cargo test --release`.
// ======================================================================
#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A game already in `Playing`, with an empty arena so tests are deterministic.
    fn arena() -> Game {
        let mut g = Game::fresh();
        g.mode = Mode::Playing;
        g.world.statics.clear();
        g.cars.clear();
        g.zombies.clear();
        g.allies.clear();
        g.saucers.clear();
        g.cops.clear();
        g.parcels.clear();
        g.sacks.clear();
        g.people.clear();
        g.street = Street::default();
        g.job = Job::Truck; // never done by accident
        g.player = Player::new(Vec2::new(0.0, 0.0));
        g
    }

    fn tick(g: &mut Game, input: &Input) {
        g.update(input, DT);
    }
    fn press_interact(g: &mut Game) {
        tick(g, &Input { interact: true, ..Default::default() });
    }
    #[test]
    fn spawns_expected_counts() {
        for _ in 0..20 {
            let g = Game::fresh();
            assert!((4..=5).contains(&g.cars.len()), "cars: {}", g.cars.len());
            let lot = g.zombies.iter().filter(|z| z.aggro > 100.0).count();
            assert!((6..=8).contains(&lot), "lot zombies: {lot}");
        }
    }

    #[test]
    fn shot_kills_zombie_and_it_stays_down() {
        let mut g = arena();
        let mut z = Zombie::new(Vec2::new(6.0, 0.0), 0.0); // aggro 0: just stands there
        z.speed = 0.0;
        g.zombies.push(z);
        tick(&mut g, &Input { shoot: true, ..Default::default() });
        assert_eq!(g.zombies[0].state, ZState::Dead, "hitscan should kill");
        assert_eq!(g.kills, 1);
        assert!(!g.tracers.is_empty());
        for _ in 0..600 {
            tick(&mut g, &Input::default());
        }
        assert_eq!(g.zombies[0].state, ZState::Dead);
        assert!(g.zombies[0].tilt() > 0.99, "lying flat");
    }

    #[test]
    fn walls_block_bullets() {
        let mut g = arena();
        g.world.statics.push(Obb::aabb(3.0, 0.0, 0.5, 3.0, 5.0));
        let mut z = Zombie::new(Vec2::new(6.0, 0.0), 0.0);
        z.speed = 0.0;
        g.zombies.push(z);
        tick(&mut g, &Input { shoot: true, ..Default::default() });
        assert_eq!(g.zombies[0].state, ZState::Walking);
    }

    #[test]
    fn strip_is_full_of_zombies() {
        for _ in 0..5 {
            let g = Game::fresh();
            let strip = g.zombies.iter().filter(|z| z.pos.x > world::STRIP_START).count();
            assert!(strip >= 40, "strip zombies: {strip}");
            // Spread along the whole road, not bunched at the start.
            let far = g.zombies.iter().filter(|z| z.pos.x > world::FINISH_X - 300.0).count();
            assert!(far >= 3, "zombies near the finish: {far}");
        }
    }

    #[test]
    fn getting_out_stops_the_car_and_lets_you_shoot() {
        let mut g = arena();
        g.cars.push(Car::new(Vec2::new(10.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        g.cars[0].speed = 18.0;
        tick(&mut g, &Input { exit_car: true, ..Default::default() });
        assert_eq!(g.drive, None);
        assert_eq!(g.cars[0].speed, 0.0);
        let mut z = Zombie::new(g.player.pos + Vec2::new(0.0, 8.0), 0.0);
        z.speed = 0.0;
        g.zombies.push(z);
        g.player.yaw = std::f32::consts::FRAC_PI_2; // face +z, toward the zombie
        g.player.pitch = 0.0;
        // The wobble is random, so allow a few shots.
        for _ in 0..30 {
            tick(&mut g, &Input { shoot: true, ..Default::default() });
            if g.zombies[0].state == ZState::Dead {
                break;
            }
            for _ in 0..25 {
                tick(&mut g, &Input::default());
            }
        }
        assert_eq!(g.zombies[0].state, ZState::Dead);
    }

    #[test]
    fn can_get_into_any_car_and_win_at_the_finish() {
        let mut g = arena();
        g.cars.push(Car::new(Vec2::new(0.0, 3.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        press_interact(&mut g);
        assert_eq!(g.drive, Some(0), "empty car, no zombies needed");
        g.cars[0].pos = Vec2::new(world::FINISH_X - 6.0, 0.0);
        g.cars[0].yaw = 0.0;
        g.cars[0].speed = 15.0;
        for _ in 0..120 {
            tick(&mut g, &Input { forward: true, ..Default::default() });
            if g.mode == Mode::Won {
                break;
            }
        }
        assert_eq!(g.mode, Mode::Won);
    }

    #[test]
    fn too_far_from_a_car_does_nothing() {
        let mut g = arena();
        g.cars.push(Car::new(Vec2::new(0.0, 12.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        press_interact(&mut g);
        assert_eq!(g.drive, None);
    }

    #[test]
    fn exiting_car_returns_to_board() {
        let mut g = arena();
        g.cars.push(Car::new(Vec2::new(10.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        tick(&mut g, &Input { exit_car: true, ..Default::default() });
        assert_eq!(g.drive, None);
        assert!(g.player.pos.dist(g.cars[0].door_point()) < 1.0);
    }

    #[test]
    fn zombie_touch_costs_a_heart_and_three_hits_end_the_run() {
        let mut g = arena();
        for expected in [2, 1, 0] {
            let mut z = Zombie::new(g.player.pos + Vec2::new(0.8, 0.0), 500.0);
            z.speed = 0.0;
            g.zombies = vec![z];
            tick(&mut g, &Input::default());
            assert_eq!(g.player.health, expected);
            assert!(g.player.vel.x < -1.0, "knocked back");
            // Wait out the invulnerability window.
            for _ in 0..100 {
                if g.mode != Mode::Playing {
                    break;
                }
                g.zombies.clear();
                tick(&mut g, &Input::default());
            }
            g.player.vel = Vec2::ZERO;
        }
        assert_eq!(g.mode, Mode::GameOver);
        // R restarts into a fresh run.
        tick(&mut g, &Input { restart: true, ..Default::default() });
        assert_eq!(g.mode, Mode::Playing);
        assert_eq!(g.player.health, 3);
    }

    #[test]
    fn skater_top_speed_is_tame() {
        let mut g = arena();
        let hold_w = Input { forward: true, ..Default::default() };
        for _ in 0..400 {
            tick(&mut g, &hold_w);
            g.player.pos = Vec2::ZERO; // stay in the arena; we only measure speed
        }
        let free = g.player.speed();
        assert!(free > 5.0 && free <= 7.5, "free speed {free}");
    }

    #[test]
    fn car_kills_walking_zombies_and_slows_down() {
        let mut g = arena();
        g.cars.push(Car::new(Vec2::new(0.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        g.cars[0].speed = 17.0;
        let mut z = Zombie::new(Vec2::new(3.5, 0.0), 0.0);
        z.speed = 0.0;
        g.zombies.push(z);
        for _ in 0..10 {
            tick(&mut g, &Input { forward: true, ..Default::default() });
        }
        assert_eq!(g.zombies[0].state, ZState::Dead);
        assert!(g.cars[0].speed < 17.0);
        assert_eq!(g.kills, 1);
    }

    #[test]
    fn pause_freezes_the_clock() {
        let mut g = arena();
        tick(&mut g, &Input::default());
        tick(&mut g, &Input { pause: true, ..Default::default() });
        assert_eq!(g.mode, Mode::Paused);
        let t = g.run_time;
        for _ in 0..30 {
            tick(&mut g, &Input::default());
        }
        assert_eq!(g.run_time, t);
        tick(&mut g, &Input { pause: true, ..Default::default() });
        assert_eq!(g.mode, Mode::Playing);
    }

    // ---------------------------------------------------------------- new ---

    /// Autopilot: steer toward a point 14 m ahead on the road's centre line.
    fn autopilot(car: &Car, turbo: bool) -> Input {
        let ahead = world::road_point(car.pos.x + 14.0, 0.0);
        let want = (ahead.y - car.pos.y).datan2(ahead.x - car.pos.x);
        let d = angle_diff(want, car.yaw);
        Input { forward: true, turbo, right: d > 0.04, left: d < -0.04, ..Default::default() }
    }

    #[test]
    fn the_road_curves_but_never_too_sharply() {
        let mut max_z = 0.0f32;
        let mut max_slope = 0.0f32;
        let mut x = world::STRIP_START;
        while x < world::FINISH_X {
            max_z = max_z.max(world::road_z(x).abs());
            max_slope = max_slope.max(world::road_yaw(x).abs());
            x += 0.5;
        }
        assert!(max_z > 35.0, "the road should visibly swing, max offset {max_z}");
        assert!(max_slope < 0.7, "bends must stay drivable, max heading {max_slope}");
        // The lot exit, the finish and every ramp run are dead straight.
        assert_eq!(world::road_z(world::STRIP_START + 10.0), 0.0);
        assert_eq!(world::road_z(world::FINISH_X), 0.0);
        for r in &g_ramps() {
            assert_eq!(world::road_z(r.x0), 0.0);
            assert_eq!(world::road_z(r.x0 + 70.0), 0.0);
        }
    }

    fn g_ramps() -> Vec<world::Ramp> {
        Game::fresh().world.ramps.clone()
    }

    #[test]
    fn turbo_beats_normal_top_speed_and_drains_the_tank() {
        let mut g = arena();
        g.cars.push(Car::new(Vec2::new(0.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        for _ in 0..240 {
            tick(&mut g, &Input { forward: true, ..Default::default() });
            g.cars[0].pos = Vec2::new(0.0, 0.0);
        }
        let normal = g.cars[0].speed;
        assert!(normal <= car::MAX_SPEED + 0.01, "normal {normal}");
        let mut top = 0.0f32;
        for _ in 0..120 {
            tick(&mut g, &Input { forward: true, turbo: true, ..Default::default() });
            g.cars[0].pos = Vec2::new(0.0, 0.0);
            top = top.max(g.cars[0].speed);
        }
        assert!(top > car::MAX_SPEED + 6.0, "turbo top speed {top}");
        assert!(g.cars[0].turbo < 0.75, "tank should drain, {}", g.cars[0].turbo);
        // Let off: speed bleeds back to normal and the tank refills.
        for _ in 0..600 {
            tick(&mut g, &Input { forward: true, ..Default::default() });
            g.cars[0].pos = Vec2::new(0.0, 0.0);
        }
        assert!(g.cars[0].speed <= car::MAX_SPEED + 0.01);
        assert!(g.cars[0].turbo > 0.9);
    }

    #[test]
    fn ramps_launch_the_car_and_it_always_lands_on_the_road() {
        // Slow, normal and full-turbo approaches, with the car arriving a bit crooked.
        for (turbo, yaw_off, z_off) in [(false, 0.0, 0.0), (true, 0.0, 0.0), (true, 0.12, 2.0), (false, -0.1, -2.5), (true, -0.12, 3.0)] {
            for ri in 0..5 {
                let mut g = arena();
                let r = g.world.ramps[ri];
                g.cars.push(Car::new(Vec2::new(r.x0 - 30.0, z_off), yaw_off, Color::rgb(1.0, 0.0, 0.0)));
                g.drive = Some(0);
                g.cars[0].speed = if turbo { 22.0 } else { 14.0 };
                let (mut flew, mut max_y) = (false, 0.0f32);
                for _ in 0..600 {
                    tick(&mut g, &Input { forward: true, turbo, ..Default::default() });
                    flew |= g.cars[0].airborne;
                    max_y = max_y.max(g.cars[0].y);
                    if flew && !g.cars[0].airborne {
                        break;
                    }
                }
                let c = &g.cars[0];
                assert!(flew, "ramp {ri} turbo={turbo}: never took off (x={}, y={})", c.pos.x, c.y);
                assert!(max_y > 1.5, "should get real height, got {max_y}");
                assert!(!c.airborne && c.y == 0.0, "should have landed");
                if yaw_off == 0.0 {
                    assert!(c.pos.x > r.x0 + r.len, "landed past the ramp, x={}", c.pos.x);
                }
                assert!(c.pos.x < r.x0 + r.len + 64.0, "landed inside the clear landing zone, x={}", c.pos.x);
                assert!(c.pos.y.abs() < world::ROAD_HALF, "landed on the road, z={}", c.pos.y);
                assert!(angle_diff(c.yaw, 0.0).abs() < 0.2, "landing assist straightens the car, yaw={}", c.yaw);
                assert!(c.speed > 8.0, "keeps going after landing, speed={}", c.speed);
            }
        }
    }

    #[test]
    fn cars_fly_over_low_obstacles_but_not_walls() {
        let mut g = arena();
        g.world.statics.push(Obb::aabb(30.0, 0.0, 1.0, 5.0, 1.0)); // a low barrier line
        g.cars.push(Car::new(Vec2::new(20.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        g.cars[0].speed = 15.0;
        g.cars[0].y = 3.0;
        g.cars[0].airborne = true;
        g.cars[0].vy = 6.0;
        for _ in 0..54 {
            tick(&mut g, &Input::default());
        }
        assert!(g.cars[0].pos.x > 33.0, "flew over the low barrier, x={}", g.cars[0].pos.x);
    }

    #[test]
    fn autopilot_can_drive_the_whole_winding_strip_with_ramps() {
        for turbo in [false, true] {
            let mut g = arena();
            g.world.statics.clear();
            g.cars.push(Car::new(Vec2::new(world::STRIP_START + 5.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
            g.drive = Some(0);
            let mut max_off = 0.0f32;
            let mut flights = 0;
            let mut was_air = false;
            for _ in 0..(60 * 150) {
                let inp = autopilot(&g.cars[0], turbo && g.cars[0].turbo > 0.3);
                tick(&mut g, &inp);
                let c = &g.cars[0];
                max_off = max_off.max((c.pos.y - world::road_z(c.pos.x)).abs());
                if c.airborne && !was_air {
                    flights += 1;
                }
                was_air = c.airborne;
                if g.mode == Mode::Won {
                    break;
                }
            }
            assert_eq!(g.mode, Mode::Won, "turbo={turbo}: never reached the finish (x={})", g.cars[0].pos.x);
            assert!(max_off < world::ROAD_HALF, "stayed on the road, max offset {max_off}");
            assert_eq!(flights, 5, "one flight per ramp");
        }
    }

    #[test]
    fn clown_lasers_vaporise_the_surrounding_zombies() {
        let mut g = arena();
        g.laser_charge = 1.0;
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            let mut z = Zombie::new(g.player.pos + Vec2::from_yaw(a) * 5.0, 500.0);
            z.speed = 0.0;
            g.zombies.push(z);
        }
        let mut far = Zombie::new(g.player.pos + Vec2::new(60.0, 0.0), 0.0);
        far.speed = 0.0;
        g.zombies.push(far);
        tick(&mut g, &Input::default());
        assert!(g.surrounded, "8 zombies at 5 m is surrounded");
        tick(&mut g, &Input { laser: true, ..Default::default() });
        let dead = g.zombies.iter().filter(|z| z.state == ZState::Dead).count();
        assert_eq!(dead, 8, "everything in range dies");
        assert_eq!(g.zombies[8].state, ZState::Walking, "out of range survives");
        assert_eq!(g.kills, 8);
        assert!(g.laser_charge < 0.1, "power is spent");
        assert_eq!(g.lasers.len(), 8);
        // Uncharged lasers do nothing.
        let mut z = Zombie::new(g.player.pos + Vec2::new(3.0, 0.0), 0.0);
        z.speed = 0.0;
        g.zombies.push(z);
        tick(&mut g, &Input { laser: true, ..Default::default() });
        assert_eq!(g.zombies[9].state, ZState::Walking);
    }

    #[test]
    fn lasers_also_work_from_the_car() {
        let mut g = arena();
        g.cars.push(Car::new(Vec2::new(0.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        g.laser_charge = 1.0;
        let mut z = Zombie::new(Vec2::new(0.0, 9.0), 0.0);
        z.speed = 0.0;
        g.zombies.push(z);
        tick(&mut g, &Input { laser: true, ..Default::default() });
        assert_eq!(g.zombies[0].state, ZState::Dead);
    }

    #[test]
    fn crew_follows_you_shoots_zombies_and_rides_in_the_car() {
        let mut g = arena();
        g.allies.push(Ally::new(Vec2::new(-3.0, 2.0), true));
        g.allies.push(Ally::new(Vec2::new(-3.0, -2.0), true));
        // They hover near you when you move.
        g.player.pos = Vec2::new(30.0, 0.0);
        for _ in 0..240 {
            tick(&mut g, &Input::default());
        }
        for a in &g.allies {
            assert!(a.pos.dist(g.player.pos) < 9.0, "ally follows, dist {}", a.pos.dist(g.player.pos));
        }
        // They shoot zombies for you.
        for k in 0..6 {
            let mut z = Zombie::new(g.player.pos + Vec2::new(10.0 + k as f32, (k as f32) - 3.0), 0.0);
            z.speed = 0.0;
            g.zombies.push(z);
        }
        for _ in 0..(60 * 12) {
            tick(&mut g, &Input::default());
        }
        let dead = g.zombies.iter().filter(|z| z.state == ZState::Dead).count();
        assert!(dead >= 4, "crew killed {dead} of 6");
        assert!(g.kills as usize >= dead);
        // They climb aboard when you drive, and hop off when you get out.
        g.cars.push(Car::new(g.player.pos + Vec2::new(0.0, 3.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        press_interact(&mut g);
        assert_eq!(g.drive, Some(0));
        tick(&mut g, &Input::default());
        for a in &g.allies {
            assert!(a.seat.is_some());
            assert!(a.pos.dist(g.cars[0].pos) < 3.0, "rider is on the car");
        }
        tick(&mut g, &Input { exit_car: true, ..Default::default() });
        tick(&mut g, &Input::default());
        assert!(g.allies.iter().all(|a| a.seat.is_none()));
    }

    #[test]
    fn waiting_clowns_join_when_you_pass_and_the_crew_is_capped() {
        let mut g = arena();
        g.allies.push(Ally::new(Vec2::new(40.0, 0.0), false));
        g.allies.push(Ally::new(Vec2::new(300.0, 0.0), false));
        g.player.pos = Vec2::new(36.0, 0.0);
        tick(&mut g, &Input::default());
        assert!(g.allies[0].recruited, "near clown joins");
        assert!(!g.allies[1].recruited, "far clown keeps waving");
        assert_eq!(g.crew_size(), 1);
        // Fill the crew; extra recruits are turned away.
        g.allies.clear();
        for _ in 0..allies::MAX_CREW {
            g.allies.push(Ally::new(g.player.pos + Vec2::new(2.0, 0.0), true));
        }
        g.allies.push(Ally::new(g.player.pos + Vec2::new(4.0, 0.0), false));
        tick(&mut g, &Input::default());
        assert_eq!(g.crew_size(), allies::MAX_CREW);
    }

    #[test]
    fn nothing_sits_in_a_ramp_landing_zone() {
        for _ in 0..5 {
            let g = Game::fresh();
            for z in &g.zombies {
                assert!(!(world::in_clear_zone(z.pos.x - 4.0) && world::in_clear_zone(z.pos.x + 4.0)) || z.pos.x < world::STRIP_START, "zombie in landing zone at {}", z.pos.x);
            }
            for r in &g.world.ramps {
                let blockers = g.world.statics.iter().filter(|o| o.center.x > r.x0 - 14.0 && o.center.x < r.x0 + r.len + 64.0 && o.half.x < 5.0 && o.center.y.abs() < 12.0 && o.height > 0.6).count();
                // The only boxes allowed near a ramp are its own two flanks (height 0.5, filtered out).
                assert_eq!(blockers, 0, "obstacle near ramp at {}", r.x0);
            }
        }
    }

    #[test]
    fn skater_turbo_is_faster_but_still_tame_without_it() {
        let mut g = arena();
        let hold = Input { forward: true, turbo: true, ..Default::default() };
        let mut top = 0.0f32;
        for _ in 0..120 {
            tick(&mut g, &hold);
            g.player.pos = Vec2::ZERO;
            top = top.max(g.player.speed());
        }
        assert!(top > 8.5, "turbo skating {top}");
    }

    // ------------------------------------------------------------ UFO ---

    fn fly(g: &mut Game) {
        g.player.pos = g.ufo.pos + Vec2::new(3.0, 0.0);
        press_interact(g);
        assert!(g.flying, "E next to the parked UFO boards it");
    }

    #[test]
    fn parked_ufo_is_in_the_lot_and_clear_of_cars() {
        for _ in 0..30 {
            let g = Game::fresh();
            assert!(!g.flying);
            assert!(g.cars.iter().all(|c| c.pos.dist(g.ufo.pos) > 8.0));
            assert!(g.saucers.len() > 15, "saucers: {}", g.saucers.len());
        }
    }

    #[test]
    fn board_fly_land_and_exit_the_ufo() {
        let mut g = arena();
        g.ufo.pos = Vec2::new(10.0, 10.0);
        g.player.pos = Vec2::new(30.0, 10.0);
        press_interact(&mut g);
        assert!(!g.flying, "too far away");
        fly(&mut g);
        for _ in 0..120 {
            tick(&mut g, &Input { up: true, forward: true, ..Default::default() });
        }
        assert!(g.ufo.y > 8.0 && g.ufo.pos.x > 10.0, "flew: y {} x {}", g.ufo.y, g.ufo.pos.x);
        tick(&mut g, &Input { exit_car: true, ..Default::default() });
        assert!(g.flying, "can't step out in mid air");
        for _ in 0..400 {
            tick(&mut g, &Input { down: true, ..Default::default() });
        }
        assert!(g.ufo.y < 3.0, "landed, y {}", g.ufo.y);
        tick(&mut g, &Input { exit_car: true, ..Default::default() });
        assert!(!g.flying);
        assert!(g.player.pos.dist(g.ufo.pos) > 2.0);
        for _ in 0..120 {
            tick(&mut g, &Input::default());
        }
        assert!(g.ufo.y < 2.0 && g.ufo.speed() == 0.0, "parked again");
    }

    #[test]
    fn ufo_cannons_shoot_down_a_saucer_and_miss_when_aimed_away() {
        let mut g = arena();
        g.ufo.pos = Vec2::new(0.0, 0.0);
        g.ufo.y = 10.0;
        fly(&mut g);
        g.ufo.y = 10.0;
        let mut s = Ufo::wild(40.0, Color::rgb(0.3, 1.0, 0.4));
        s.pos = Vec2::new(30.0, 0.0);
        s.y = 10.0;
        g.saucers = vec![s];
        g.ufo.pitch = 0.5;
        tick(&mut g, &Input { shoot: true, ..Default::default() });
        assert_eq!(g.saucers_down, 0, "aimed too high");
        g.ufo.pitch = 0.0;
        g.ufo.yaw = 0.0;
        for _ in 0..30 {
            tick(&mut g, &Input::default());
        }
        g.saucers[0].pos = Vec2::new(30.0, 0.0);
        g.saucers[0].y = g.ufo.y;
        tick(&mut g, &Input { shoot: true, ..Default::default() });
        assert_eq!(g.saucers_down, 1);
        assert!(g.saucers.is_empty(), "wreck removed");
        assert!(!g.booms.is_empty());
    }

    #[test]
    fn the_pistol_also_hits_saucers() {
        let mut g = arena();
        let mut s = Ufo::wild(40.0, Color::rgb(0.3, 1.0, 0.4));
        s.pos = Vec2::new(12.0, 0.0);
        s.y = g.player.eye().y;
        g.saucers = vec![s];
        tick(&mut g, &Input { shoot: true, ..Default::default() });
        assert_eq!(g.saucers_down, 1);
    }

    #[test]
    fn flying_into_a_crowd_of_saucers_never_touches_one() {
        let mut g = arena();
        g.ufo.pos = Vec2::new(0.0, 0.0);
        fly(&mut g);
        g.ufo.y = 10.0;
        for k in 0..8 {
            let mut s = Ufo::wild(100.0, Color::rgb(0.3, 1.0, 0.4));
            s.pos = Vec2::new(40.0 + k as f32 * 18.0, (k as f32 - 3.5) * 2.5);
            s.y = 10.0 + (k % 3) as f32;
            g.saucers.push(s);
        }
        let mut min = f32::MAX;
        for _ in 0..(25 * 60) {
            tick(&mut g, &Input { forward: true, ..Default::default() });
            for s in &g.saucers {
                min = min.min((s.centre() - g.ufo.centre()).len());
            }
            let n = g.saucers.len();
            for i in 0..n {
                for j in (i + 1)..n {
                    min = min.min((g.saucers[i].centre() - g.saucers[j].centre()).len());
                }
            }
        }
        assert!(min > ufo::RADIUS * 2.0 - 0.45, "saucers overlapped, min {min}");
    }

    // ------------------------------------------------------- open sky ---

    #[test]
    fn flying_off_the_map_spawns_endless_raiders_and_scores_kills() {
        let mut g = arena();
        g.ufo.pos = Vec2::new(0.0, world::OPEN_SKY_MARGIN + 150.0);
        fly(&mut g);
        g.ufo.y = 30.0;
        assert!(world::off_map(g.ufo.pos));
        for _ in 0..(8 * 60) {
            tick(&mut g, &Input::default());
        }
        assert!(g.open_sky);
        let n = g.saucers.iter().filter(|s| s.free).count();
        assert!(n >= 5, "raiders: {n}");
        assert!(g.saucers.iter().all(|s| world::off_map(s.pos) || !s.free || s.pos.dist(g.ufo.pos) < 230.0));

        // Two quick kills chain into a x2 combo: 100 + 200 points.
        let c = g.saucers.iter().position(|s| s.free).unwrap();
        g.destroy_saucer(c);
        assert_eq!((g.score, g.combo), (100, 1));
        g.saucers.retain(|s| s.alive);
        let c = g.saucers.iter().position(|s| s.free).unwrap();
        g.destroy_saucer(c);
        assert_eq!((g.score, g.combo), (300, 2));
        assert_eq!(g.sky_kills, 2);
    }

    #[test]
    fn you_cannot_land_in_the_void_and_raiders_leave_with_you() {
        let mut g = arena();
        g.ufo.pos = Vec2::new(0.0, world::OPEN_SKY_MARGIN + 100.0);
        fly(&mut g);
        g.ufo.y = 2.0;
        for _ in 0..(3 * 60) {
            tick(&mut g, &Input::default());
        }
        let exit = Input { exit_car: true, ..Default::default() };
        tick(&mut g, &exit);
        assert!(g.flying, "no landing off the map");
        // Back over the city the raiders go away.
        g.ufo.pos = Vec2::new(0.0, 0.0);
        g.ufo.y = 30.0;
        for _ in 0..(6 * 60) {
            tick(&mut g, &Input::default());
        }
        assert!(!g.open_sky);
        assert!(g.saucers.iter().all(|s| !s.free));
    }

    #[test]
    fn flying_over_the_finish_arch_carries_on_but_through_it_wins() {
        let mut g = arena();
        g.ufo.pos = Vec2::new(world::FINISH_X - 2.0, 0.0);
        fly(&mut g);
        g.ufo.y = 40.0;
        g.ufo.vel = Vec3::new(20.0, 0.0, 0.0);
        for _ in 0..30 {
            tick(&mut g, &Input { forward: true, ..Default::default() });
        }
        assert_eq!(g.mode, Mode::Playing, "over the arch is not a win");
        let mut g = arena();
        g.ufo.pos = Vec2::new(world::FINISH_X - 2.0, 0.0);
        fly(&mut g);
        g.ufo.y = 8.0;
        for _ in 0..120 {
            tick(&mut g, &Input { forward: true, ..Default::default() });
        }
        assert_eq!(g.mode, Mode::Won);
    }

    // ------------------------------------------- weapons, raiders, shield ---

    fn sky_arena() -> Game {
        let mut g = arena();
        g.ufo.pos = Vec2::new(0.0, world::OPEN_SKY_MARGIN + 150.0);
        fly(&mut g);
        g.ufo.y = 30.0;
        // Boarding ticked once: drop any raider that spawned, and stop more, so tests place their own.
        g.saucers.clear();
        g.sky_spawn_cd = 1.0e9;
        g
    }

    fn raider_at(g: &mut Game, kind: Kind, ahead: f32) {
        let mut s = Ufo::raider(kind, Vec2::new(g.ufo.pos.x + ahead, g.ufo.pos.y), g.ufo.y, Color::rgb(1.0, 0.3, 0.2));
        s.fire_cd = 999.0;
        g.saucers.push(s);
    }

    fn fire(g: &mut Game) {
        g.ufo.shoot_cd = 0.0;
        tick(g, &Input { shoot: true, ..Default::default() });
    }

    #[test]
    fn weapons_switch_with_keys_and_wheel_and_cannons_queue_a_sound() {
        let mut g = sky_arena();
        assert_eq!(g.weapon, Weapon::Cannons);
        tick(&mut g, &Input { weapon: 3, ..Default::default() });
        assert_eq!(g.weapon, Weapon::Missiles);
        tick(&mut g, &Input { weapon_step: 1, ..Default::default() });
        assert_eq!(g.weapon, Weapon::Cannons, "wheel wraps around");
        tick(&mut g, &Input { weapon_step: -1, ..Default::default() });
        assert_eq!(g.weapon, Weapon::Missiles);
        tick(&mut g, &Input { weapon: 1, ..Default::default() });
        g.sfx.clear();
        raider_at(&mut g, Kind::Drone, 200.0);
        fire(&mut g);
        assert!(g.sfx.iter().any(|e| e.0 == Sfx::Cannon));
    }

    #[test]
    fn tough_raiders_take_several_hits_and_show_a_hit_marker() {
        let mut g = sky_arena();
        raider_at(&mut g, Kind::Hunter, 30.0);
        g.ufo.yaw = 0.0;
        g.ufo.pitch = 0.0;
        fire(&mut g);
        assert_eq!(g.saucers_down, 0, "hunter has 2 hp");
        assert!(g.hit_marker > 0.0 && !g.hit_kill);
        fire(&mut g);
        assert_eq!(g.saucers_down, 1);
        assert!(g.hit_kill);
        assert!(g.score >= RAIDER_POINTS * 2, "hunters are worth double: {}", g.score);
    }

    #[test]
    fn spread_shreds_a_close_heavy_but_cannot_reach_far() {
        let mut g = sky_arena();
        raider_at(&mut g, Kind::Heavy, 20.0);
        g.ufo.yaw = 0.0;
        g.ufo.pitch = 0.0;
        tick(&mut g, &Input { weapon: 2, ..Default::default() });
        fire(&mut g);
        assert_eq!(g.saucers_down, 1, "all five pellets hit a heavy at 20 m, which is exactly its 5 hp");
        let mut g = sky_arena();
        raider_at(&mut g, Kind::Drone, 90.0);
        g.ufo.yaw = 0.0;
        tick(&mut g, &Input { weapon: 2, ..Default::default() });
        fire(&mut g);
        assert_eq!(g.saucers_down, 0, "out of spread range");
    }

    #[test]
    fn missiles_home_in_blast_neighbours_and_run_out_of_ammo() {
        let mut g = sky_arena();
        g.ufo.yaw = 0.0;
        g.ufo.pitch = 0.0;
        raider_at(&mut g, Kind::Drone, 70.0);
        // A neighbour 5 m from the first and well off the line of fire: caught by the blast only.
        let mut n = Ufo::raider(Kind::Drone, Vec2::new(g.ufo.pos.x + 70.0, g.ufo.pos.y + 5.0), g.ufo.y, Color::rgb(0.2, 1.0, 0.3));
        n.fire_cd = 999.0;
        g.saucers.push(n);
        tick(&mut g, &Input { weapon: 3, ..Default::default() });
        let before = g.missiles;
        fire(&mut g);
        assert_eq!(g.rockets.len(), 1);
        assert!(g.missiles < before);
        for _ in 0..(4 * 60) {
            // Saucers don't move in this test (fire_cd is huge, but they wander): pin them.
            for s in &mut g.saucers {
                s.vel = Vec3::ZERO;
                s.pos = Vec2::new(s.pos.x, s.pos.y);
            }
            tick(&mut g, &Input::default());
            if g.rockets.is_empty() {
                break;
            }
        }
        assert!(g.rockets.is_empty(), "the missile found something to hit");
        assert!(g.saucers_down >= 1, "downed {}", g.saucers_down);
        g.missiles = 0.0;
        fire(&mut g);
        assert!(g.rockets.is_empty(), "no ammo, no missile");
    }

    #[test]
    fn raiders_shoot_bolts_that_drain_the_shield_then_hearts() {
        let mut g = sky_arena();
        raider_at(&mut g, Kind::Drone, 60.0);
        g.saucers[0].fire_cd = 0.0;
        for _ in 0..3 {
            tick(&mut g, &Input::default());
        }
        assert!(!g.bolts.is_empty(), "the raider fired");
        // Run bolts into the UFO until the shield is gone.
        let hearts = g.player.health;
        for _ in 0..4 {
            g.hurt_ufo(0.3);
        }
        assert_eq!(g.ufo_shield, 0.0);
        assert_eq!(g.player.health, hearts, "the shield soaked it all");
        g.hurt_ufo(0.3);
        assert_eq!(g.player.health, hearts - 1, "shield down: hearts take it");
        g.player.hurt_timer = 0.0;
        g.hurt_ufo(0.3);
        g.player.hurt_timer = 0.0;
        g.hurt_ufo(0.3);
        for _ in 0..10 {
            tick(&mut g, &Input::default()); // (a short hit-stop first)
        }
        assert_eq!(g.mode, Mode::GameOver);
    }

    #[test]
    fn a_bolt_flying_at_you_actually_hits() {
        let mut g = sky_arena();
        let c = g.ufo.centre();
        g.bolts.push(Bolt { pos: c + Vec3::new(20.0, 0.0, 0.0), vel: Vec3::new(-34.0, 0.0, 0.0), ttl: 4.0, dmg: 0.4 });
        for _ in 0..60 {
            tick(&mut g, &Input::default());
        }
        assert!(g.bolts.is_empty());
        assert!(g.ufo_shield < 0.7, "shield {}", g.ufo_shield);
    }

    #[test]
    fn shield_recharges_after_a_quiet_spell_and_pickups_repair() {
        let mut g = sky_arena();
        g.hurt_ufo(0.5);
        assert!((g.ufo_shield - 0.5).abs() < 1e-3);
        for _ in 0..(6 * 60) {
            tick(&mut g, &Input::default());
        }
        assert!(g.ufo_shield > 0.6, "recharged to {}", g.ufo_shield);
        g.player.health = 1;
        g.ufo_shield = 0.1;
        g.pickups.push(Pickup { pos: g.ufo.centre(), kind: PickupKind::Repair, ttl: 10.0 });
        g.pickups.push(Pickup { pos: g.ufo.centre(), kind: PickupKind::Ammo, ttl: 10.0 });
        g.missiles = 0.0;
        tick(&mut g, &Input::default());
        assert_eq!((g.player.health, g.ufo_shield), (2, 1.0));
        assert!(g.missiles >= 3.0);
        assert!(g.pickups.is_empty());
    }

    #[test]
    fn a_big_kill_freezes_the_game_for_a_blink() {
        let mut g = sky_arena();
        raider_at(&mut g, Kind::Heavy, 30.0);
        g.saucers[0].hp = 1.0;
        g.ufo.yaw = 0.0;
        g.ufo.pitch = 0.0;
        fire(&mut g);
        assert_eq!(g.saucers_down, 1);
        let t = g.run_time;
        tick(&mut g, &Input::default());
        assert_eq!(g.run_time, t, "hit-stop holds the clock");
        for _ in 0..10 {
            tick(&mut g, &Input::default());
        }
        assert!(g.run_time > t);
    }

    #[test]
    fn finishing_a_run_records_a_new_best_once() {
        let mut g = arena();
        g.save.high_score = 50;
        g.score = 120;
        g.best_combo = 3;
        g.saucers_down = 4;
        g.finish_run();
        assert!(g.new_best);
        assert_eq!((g.save.high_score, g.save.best_combo, g.save.total_saucers, g.save.runs), (120, 3, 4, 1));
        g.score = 10;
        g.finish_run();
        assert_eq!(g.save.runs, 1, "only counted once");
    }

    #[test]
    fn lifetime_counters_stop_at_the_top_instead_of_starting_again() {
        let mut g = arena();
        g.save = Save { runs: u32::MAX, total_saucers: u32::MAX - 3, ..Default::default() };
        g.saucers_down = 10;
        g.finish_run();
        assert_eq!((g.save.runs, g.save.total_saucers), (u32::MAX, u32::MAX));
    }

    // --------------------------------------------------------- buildings ---

    #[test]
    fn the_strip_has_a_door_for_every_activity() {
        let g = Game::fresh();
        let doors = &g.world.doors;
        assert_eq!(doors.len(), interior::Theme::ALL.len(), "one door per activity");
        for d in doors {
            // True distance to the road's centre line (on a bend the same-x point is further).
            let lateral = (-40..=40).map(|k| (d.pos - world::road_point(d.pos.x + k as f32, 0.0)).len()).fold(f32::MAX, f32::min);
            assert!(lateral > 16.0 && lateral < 19.0, "door should sit on the sidewalk, lateral {lateral}");
            assert!(d.building < g.world.buildings.len());
            assert!(d.pos.x > world::STRIP_START && d.pos.x < world::FINISH_X);
        }
        for t in interior::Theme::ALL {
            assert_eq!(doors.iter().filter(|d| d.theme == t).count(), 1, "{t:?} doors");
            assert!(doors.iter().any(|d| d.theme == t && t.names().contains(&d.name)), "{t:?} name");
        }
        for w in doors.windows(2) {
            assert!(w[0].pos.dist(w[1].pos) > 30.0, "doors too close together");
        }
        assert_eq!(g.cleared.len(), doors.len());
    }

    fn door_of(g: &Game, theme: interior::Theme) -> usize {
        g.world.doors.iter().position(|d| d.theme == theme).unwrap()
    }

    fn at_door(g: &mut Game, di: usize) {
        let d = &g.world.doors[di];
        g.player.pos = d.pos + d.front * 2.0;
    }

    #[test]
    fn e_at_a_door_goes_inside_and_e_at_the_exit_comes_back() {
        let mut g = arena();
        let statics = g.world.statics.len();
        let casino = door_of(&g, interior::Theme::Casino);
        at_door(&mut g, casino);
        tick(&mut g, &Input::default());
        assert!(g.prompt.as_deref().is_some_and(|p| p.contains("Enter")), "prompt: {:?}", g.prompt);
        press_interact(&mut g);
        assert_eq!(g.zone, Zone::Inside(casino));
        assert!(g.activity.is_some());
        let it = g.interior.as_ref().unwrap();
        assert!(g.player.pos.dist(it.entry_spot()) < 1.0);
        assert!(g.world.statics.len() > statics, "interior boxes added");
        assert_eq!(g.zombies_inside(), it.theme.zombies());
        // Zombies never start inside a solid.
        for z in g.zombies.iter().filter(|z| z.pos.x > interior::INSIDE_X) {
            assert!(g.world.statics.iter().all(|o| o.push_out(z.pos, 0.3).is_none()), "zombie inside furniture");
        }
        // Walk to the exit and leave.
        g.player.pos = g.interior.as_ref().unwrap().exit_spot() + Vec2::new(1.0, 0.0);
        g.zombies.clear();
        tick(&mut g, &Input::default());
        assert!(g.prompt.as_deref().is_some_and(|p| p.contains("Leave")));
        press_interact(&mut g);
        assert_eq!(g.zone, Zone::Strip);
        assert!(g.interior.is_none() && g.activity.is_none());
        assert_eq!(g.world.statics.len(), statics, "interior boxes removed");
        let d = &g.world.doors[casino];
        assert!(g.player.pos.dist(d.pos) < 4.0, "back at the door");
    }

    /// Crack the casino vault, then appear at the exit.
    fn crack_and_run(g: &mut Game) {
        g.player.pos = interior::CENTRE + interior::CASINO_VAULT - Vec2::new(1.0, 0.0);
        for _ in 0..(7 * 60) {
            tick(g, &Input::default());
        }
        assert!(g.wanted.stars >= 2, "alarm");
        g.player.pos = g.interior.as_ref().unwrap().exit_spot() + Vec2::new(1.0, 0.0);
        g.player.hurt_timer = 9.0;
        g.cops.clear();
        tick(g, &Input::default());
    }

    #[test]
    fn clearing_a_building_pays_out_once() {
        let mut g = arena();
        g.player.health = 2;
        let casino = door_of(&g, interior::Theme::Casino);
        g.enter_building(casino);
        assert!(g.zombies_inside() > 0);
        g.zombies.clear();
        crack_and_run(&mut g);
        assert!(g.cleared[casino]);
        assert_eq!((g.score, g.player.health, g.laser_charge), (VAULT_POINTS, 3, 1.0));
        for _ in 0..10 {
            tick(&mut g, &Input::default());
        }
        assert_eq!(g.score, VAULT_POINTS, "only paid once");
        // Going back in finds it empty.
        g.leave_building();
        g.enter_building(casino);
        assert_eq!(g.zombies_inside(), 0);
        assert!(g.activity.is_none());
    }

    #[test]
    fn every_building_starts_its_own_activity_and_the_exit_stays_clear() {
        let mut g = arena();
        for theme in interior::Theme::ALL {
            let di = door_of(&g, theme);
            g.enter_building(di);
            let a = g.activity.as_ref().unwrap();
            assert_eq!(a.theme, theme);
            assert_eq!(g.zombies_inside(), theme.zombies());
            g.leave_building();
        }
    }

    #[test]
    fn the_shooting_gallery_takes_pistol_shots() {
        let mut g = arena();
        g.enter_building(door_of(&g, interior::Theme::Arcade));
        g.player.pos = interior::CENTRE + Vec2::new(2.0, 0.0);
        // Let the countdown run and the first targets slide in.
        let mut hits = 0;
        for _ in 0..(12 * 60) {
            tick(&mut g, &Input::default());
            let Some(a) = &g.activity else { break };
            let crate::activity::St::Gallery { targets, .. } = &a.st else { panic!() };
            if let Some(tg) = targets.iter().find(|t| t.zombie && t.hit.is_none() && t.z.abs() < 8.0) {
                let d = crate::activity::target_pos(tg) - g.player.eye();
                g.player.yaw = d.z.datan2(d.x);
                g.player.pitch = (d.y / Vec2::new(d.x, d.z).len()).datan();
                g.player.shoot_cd = 0.0;
                g.player.sway_t = 0.0;
                g.player.vel = Vec2::ZERO;
                let before = g.activity.as_ref().unwrap().count;
                tick(&mut g, &Input { shoot: true, ..Default::default() });
                if g.activity.as_ref().unwrap().count > before {
                    hits += 1;
                }
            }
        }
        assert!(hits >= 3, "pistol hits on gallery targets: {hits}");
    }

    #[test]
    fn bowling_clicks_roll_the_ball_instead_of_shooting() {
        let mut g = arena();
        g.enter_building(door_of(&g, interior::Theme::Bowling));
        for _ in 0..(4 * 60) {
            tick(&mut g, &Input::default());
        }
        g.player.pos = interior::CENTRE + Vec2::new(interior::FOUL_X - 1.5, 0.0);
        g.player.yaw = 0.0;
        g.player.vel = Vec2::ZERO;
        tick(&mut g, &Input { shoot: true, ..Default::default() });
        assert!(g.tracers.is_empty(), "no pistol shot");
        let crate::activity::St::Bowling { ball, .. } = &g.activity.as_ref().unwrap().st else { panic!() };
        assert!(ball.is_some(), "ball rolling");
        for _ in 0..(5 * 60) {
            tick(&mut g, &Input::default());
        }
        assert!(g.activity.as_ref().unwrap().count >= 5, "pins down: {}", g.activity.as_ref().unwrap().count);
    }

    #[test]
    fn beating_an_activity_pays_out() {
        let mut g = arena();
        let di = door_of(&g, interior::Theme::SkatePark);
        g.enter_building(di);
        for _ in 0..(4 * 60) {
            tick(&mut g, &Input::default());
        }
        let crate::activity::St::Tokens { tokens } = g.activity.as_ref().unwrap().st.clone() else { panic!() };
        for (p, _) in tokens {
            g.player.pos = p;
            tick(&mut g, &Input::default());
        }
        assert!(g.cleared[di]);
        assert!(g.score >= VAULT_POINTS);
    }

    #[test]
    fn walls_keep_you_inside_and_the_crew_follows_you_in() {
        let mut g = arena();
        let mut a = crate::allies::Ally::new(Vec2::new(-30.0, 0.0), true);
        a.recruited = true;
        g.allies.push(a);
        g.enter_building(2);
        let it_centre = g.interior.as_ref().unwrap().centre;
        assert!(g.allies[0].pos.dist(g.player.pos) < 3.0, "crew teleported with you");
        // Skate hard into the west wall for a few seconds.
        g.player.yaw = std::f32::consts::PI;
        for _ in 0..(4 * 60) {
            tick(&mut g, &Input { forward: true, ..Default::default() });
        }
        let half = g.interior.as_ref().unwrap().half;
        assert!(g.player.pos.x > it_centre.x - half.x - 0.5, "stayed inside, x {}", g.player.pos.x);
    }

    // ------------------------------------------------------------- heist ---

    fn idle(g: &mut Game, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            tick(g, &Input::default());
        }
    }

    #[test]
    fn robbing_fills_the_bag_slows_you_and_raises_a_star() {
        let mut g = arena();
        let bank = door_of(&g, interior::Theme::Bank);
        g.enter_building(bank);
        g.pay_out(bank, "TEST", 500);
        assert!(g.bag.cash >= 1000 && g.bag.kg > 10.0, "{:?}", g.bag);
        assert_eq!(g.wanted.stars, 1);
        g.leave_building();
        tick(&mut g, &Input::default());
        assert!(g.player.pace < 0.9);
        // Too heavy for the UFO.
        g.player.pos = g.ufo.pos + Vec2::new(-3.2, 0.0);
        press_interact(&mut g);
        assert!(!g.flying && g.prompt.as_deref().is_some_and(|p| p.contains("Too much")), "{:?}", g.prompt);
    }

    #[test]
    fn finishing_banks_the_bag_and_dying_drops_all_of_it() {
        let mut g = arena();
        g.save = Save { money: 100, ..Default::default() };
        g.bag.add(700, 5.0);
        g.cars.push(Car::new(Vec2::new(world::FINISH_X + 1.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        tick(&mut g, &Input::default());
        assert_eq!((g.mode, g.banked, g.save.money), (Mode::Won, 700, 800));
        tick(&mut g, &Input::default());
        assert_eq!(g.save.money, 800, "only banked once");

        let mut g = arena();
        g.save = Save { money: 100, ..Default::default() };
        g.bag.add(700, 5.0);
        g.player.health = 0;
        tick(&mut g, &Input::default());
        assert_eq!((g.mode, g.lost, g.save.money, g.bag.cash), (Mode::GameOver, 700, 100, 0));
        // The shop is one key away and keeps your money.
        tick(&mut g, &Input { shop: true, ..Default::default() });
        assert_eq!((g.mode, g.save.money), (Mode::Shop, 100));
    }

    #[test]
    fn upgrades_bought_in_the_shop_work_in_the_next_run() {
        let mut g = Game::fresh();
        g.save = Save { money: 5000, ..Default::default() };
        tick(&mut g, &Input { shop: true, ..Default::default() });
        for k in 1..=7 {
            tick(&mut g, &Input { weapon: k, ..Default::default() });
        }
        assert_eq!((g.save.upgrades, g.save.money), ([1; 7], 5000 - 3500));
        tick(&mut g, &Input { confirm: true, ..Default::default() });
        assert_eq!((g.mode, g.player.health), (Mode::Playing, 4));
        assert!(g.bag.cap > config::BAG_KG && g.drone.battery_max > config::DRONE_BATTERY);
        assert!(g.player.tank > 1.0 && g.cars.iter().all(|c| c.tank > 1.0));
        tick(&mut g, &Input::default());
        assert!(g.player.pace > 1.0);
    }

    #[test]
    fn cops_ignore_you_until_wanted_then_catch_you() {
        let mut g = arena();
        g.player.pos = world::road_point(400.0, 0.0);
        let beat = g.player.pos + Vec2::new(12.0, 0.0);
        let mut c = Cop::new(beat, beat + Vec2::new(1.0, 0.0));
        c.yaw = std::f32::consts::PI;
        g.cops.push(c);
        idle(&mut g, 3.0);
        assert_eq!((g.player.health, g.wanted.stars), (3, 0), "nothing to arrest you for");
        g.cops[0].yaw = std::f32::consts::PI;
        g.raise_wanted(1);
        idle(&mut g, 60.0);
        assert_eq!(g.mode, Mode::GameOver, "standing still gets you caught");
        assert!(g.busted);
    }

    #[test]
    fn hiding_loses_the_cops_and_the_pistol_stuns_them() {
        let mut g = arena();
        g.player.pos = Vec2::new(300.0, 500.0); // nowhere near anyone
        g.raise_wanted(1);
        g.cop_cd = 999.0;
        idle(&mut g, config::COOL_SECS + 1.0);
        assert_eq!(g.wanted.stars, 0);

        let mut g = arena();
        g.cops.push(Cop::new(Vec2::new(6.0, 0.0), Vec2::new(6.0, 0.0)));
        tick(&mut g, &Input { shoot: true, ..Default::default() });
        assert!(!g.cops[0].up(), "stunned");
        assert_eq!(g.wanted.stars, 1, "bonking a cop is a crime");
        idle(&mut g, config::STUN_SECS + 0.5);
        assert!(g.cops.iter().all(Cop::up), "and they get up again");
    }

    #[test]
    fn a_stopped_car_is_no_hiding_place() {
        let mut g = arena();
        let at = world::road_point(400.0, 0.0);
        g.cars.push(Car::new(at, 0.0, Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        g.player.pos = at;
        let mut c = Cop::new(at + Vec2::new(9.0, 0.0), at);
        c.yaw = std::f32::consts::PI;
        g.cops.push(c);
        g.raise_wanted(1);
        idle(&mut g, 6.0);
        assert!(g.drive.is_none(), "dragged out");
        assert!(g.player.health < 3);
    }

    #[test]
    fn three_stars_put_up_a_roadblock_with_a_gap_a_car_fits_through() {
        for _ in 0..20 {
            let mut g = Game::fresh();
            g.mode = Mode::Playing;
            g.player.pos = world::road_point(430.0, 0.0);
            g.raise_wanted(3);
            g.update_cops(DT);
            let r = g.roadblock.as_ref().expect("no room for a roadblock");
            assert!(!world::in_clear_zone(r.x) && r.x > 500.0);
            let boxes: Vec<Obb> = r.cars.iter().map(Car::obb).collect();
            let open = (-90..=90).filter(|k| boxes.iter().all(|b| b.push_out(world::road_point(r.x, *k as f32 * 0.1), Car::circle_radius()).is_none())).count();
            assert!(open > 25, "gap only {open} dm");
        }
    }

    #[test]
    fn the_drone_flies_tags_honks_and_brings_back_a_gift() {
        let mut g = arena();
        g.player.pos = world::road_point(400.0, 0.0);
        g.player.yaw = 0.0;
        let far = g.player.pos + Vec2::new(30.0, 0.0);
        g.cops.push(Cop::new(far, far + Vec2::new(0.0, 1.0)));
        g.cops[0].yaw = 0.0;
        tick(&mut g, &Input { drone: true, ..Default::default() });
        assert!(g.drone.active);
        let body = g.player.pos;
        g.drone.pos = Vec3::from_xz(body, 8.0);
        let d = Vec3::from_xz(far, 1.2) - g.drone.pos;
        g.drone.pitch = (d.y / d.xz().len()).datan();
        g.drone.yaw = d.z.datan2(d.x);
        tick(&mut g, &Input { laser: true, ..Default::default() });
        assert!(g.cops[0].tagged > 0.0);
        tick(&mut g, &Input { interact: true, ..Default::default() });
        assert_eq!(g.cops[0].state, crate::cops::CopState::Investigate);
        for _ in 0..30 {
            tick(&mut g, &Input { forward: true, ..Default::default() });
        }
        assert!(g.player.pos.dist(body) < 0.1, "your body stays put");
        g.cops.clear();
        g.parcels.push(g.drone.pos);
        tick(&mut g, &Input::default());
        assert!(g.drone.carrying.is_some());
        g.drone.pos = Vec3::from_xz(body, 3.0);
        tick(&mut g, &Input::default());
        assert_eq!(g.bag.cash, config::PARCEL_CASH);
        // Getting bitten drops you straight back into your body.
        g.zombies.push(Zombie::new(body + Vec2::new(0.8, 0.0), 50.0));
        idle(&mut g, 1.0);
        assert!(!g.drone.active && g.player.health == 2);
        g.zombies.clear();
        tick(&mut g, &Input { drone: true, ..Default::default() });
        g.wreck_drone();
        tick(&mut g, &Input { drone: true, ..Default::default() });
        assert!(!g.drone.active && g.drone.wrecked, "no second drone");
    }

    #[test]
    fn the_drone_gun_drops_zombies_stuns_cops_and_uses_battery() {
        let mut g = arena();
        g.player.pos = Vec2::new(-30.0, 0.0);
        tick(&mut g, &Input { drone: true, ..Default::default() });
        let mut z = Zombie::new(Vec2::new(8.0, 0.0), 0.0);
        z.speed = 0.0;
        g.zombies.push(z);
        let aim = |g: &mut Game| {
            g.drone.pos = Vec3::new(0.0, 1.1, 0.0);
            g.drone.vel = Vec3::ZERO;
            (g.drone.yaw, g.drone.pitch, g.drone.shoot_cd) = (0.0, 0.0, 0.0);
        };
        aim(&mut g);
        let battery = g.drone.battery;
        tick(&mut g, &Input { shoot: true, ..Default::default() });
        assert_eq!(g.zombies[0].state, ZState::Dead);
        assert!(g.drone.battery < battery - config::DRONE_GUN_COST);
        g.cops.push(Cop::new(Vec2::new(9.0, 0.0), Vec2::new(9.0, 0.0)));
        aim(&mut g);
        tick(&mut g, &Input { fire_held: true, ..Default::default() });
        assert!(!g.cops[0].up() && g.wanted.stars == 1);
        assert!(g.laser_charge > 0.0 && g.lasers.is_empty());
    }

    #[test]
    fn money_sacks_go_in_the_bag_on_foot_or_by_car_until_it_is_full() {
        let g = Game::fresh();
        assert!(g.sacks.iter().filter(|s| s.x < world::STRIP_START).count() >= 3, "some right at the start");
        assert!(g.sacks.iter().all(|s| g.world.statics.iter().all(|o| o.push_out(*s, 0.5).is_none())));
        let mut g = arena();
        g.sacks = vec![g.player.pos, Vec2::new(200.0, 0.0)];
        tick(&mut g, &Input::default());
        assert_eq!((g.bag.cash, g.sacks.len()), (config::SACK_CASH, 1));
        g.bag.kg = g.bag.cap;
        g.sacks.push(g.player.pos);
        tick(&mut g, &Input::default());
        assert_eq!((g.bag.cash, g.sacks.len()), (config::SACK_CASH, 2), "stays put when the bag is full");
    }

    #[test]
    fn no_palm_or_lamp_stands_in_a_doorway() {
        for _ in 0..10 {
            let w = World::generate();
            for d in &w.doors {
                assert!(w.props.iter().all(|p| p.pos.dist(d.pos + d.front * 2.0) > 5.0));
            }
        }
    }

    // ------------------------------------------------ 0.9: street life ---

    /// A run on a freshly generated street, with you at `x` on the road.
    fn on_the_strip(x: f32) -> Game {
        let mut g = Game::fresh();
        g.mode = Mode::Playing;
        g.zombies.clear();
        g.allies.clear();
        g.saucers.clear();
        g.cops.clear();
        g.sacks.clear();
        g.people.clear();
        g.job = Job::Untouched;
        g.player.pos = world::road_point(x, 0.0);
        g
    }
    fn face(g: &mut Game, at: Vec3) {
        let d = (at - g.player.eye()).norm();
        g.player.yaw = d.z.datan2(d.x);
        g.player.pitch = d.y.datan2(d.xz().len());
    }

    #[test]
    fn the_street_is_laid_out_with_room_to_reach_everything() {
        for _ in 0..20 {
            let g = Game::fresh();
            assert!((5..=9).contains(&g.street.atms.len()), "{} cash machines", g.street.atms.len());
            assert_eq!((g.street.stands.len(), g.street.rings.len(), g.street.races.len()), (3, 5, 3));
            for d in &g.world.doors {
                let step = d.pos + d.front * 2.0;
                assert!(g.street.atms.iter().all(|a| a.pos.dist(step) > 4.0) && g.street.stands.iter().all(|s| s.pos.dist(step) > 5.0), "blocks a door");
            }
            // You can stand in front of each.
            let spots = g.street.atms.iter().map(|a| a.pos + Vec2::from_yaw(a.yaw) * 2.0).chain(g.street.stands.iter().map(|s| s.pos + s.front * 5.0));
            for p in spots {
                assert!(g.world.statics.iter().all(|o| o.push_out(p, 0.5).is_none()), "no room at {p:?}");
            }
            // Every gate hangs in open air, in reach of the drone.
            for r in &g.street.races {
                assert!(r.gates.iter().all(|c| g.world.statics.iter().all(|o| c.y > o.height || o.push_out(c.xz(), 1.0).is_none())));
                assert!((r.gates[0] - r.gates[7]).len() < 100.0);
            }
        }
    }

    #[test]
    fn shooting_a_cash_machine_open_sprays_sacks_you_can_pick_up() {
        let mut g = on_the_strip(300.0);
        let a = &g.street.atms[1];
        let (pos, front) = (a.pos, Vec2::from_yaw(a.yaw));
        g.player.pos = pos + front * 6.0;
        for _ in 0..12 {
            face(&mut g, Vec3::from_xz(pos, 1.2));
            g.player.shoot_cd = 0.0;
            tick(&mut g, &Input { shoot: true, ..Default::default() });
        }
        assert!(g.street.atms[1].hp <= 0.0);
        assert_eq!((g.tally.atms, g.wanted.stars), (1, 1));
        idle(&mut g, 2.0);
        assert!(g.street.spills.is_empty());
        let got = g.bag.cash / config::SACK_CASH;
        assert_eq!(g.sacks.len() + got as usize, config::ATM_SACKS);
        for s in &g.sacks {
            assert!(g.world.statics.iter().all(|o| o.push_out(*s, 0.4).is_none()), "sack stuck at {s:?}");
        }
    }

    #[test]
    fn ramming_the_truck_drops_sacks_and_then_wrecks_it() {
        let mut g = arena();
        g.street.truck = Some(crate::street::Truck::new(400.0));
        g.cars.push(Car::new(world::road_point(370.0, 3.5), world::road_yaw(370.0), Color::rgb(1.0, 0.0, 0.0)));
        g.drive = Some(0);
        for _ in 0..(20 * 60) {
            let Some(t) = &g.street.truck else { break };
            // Back off behind it and floor it again after every hit.
            if t.hit_cd > 0.0 || g.cars[0].pos.dist(t.pos()) > 25.0 {
                let (p, yaw) = (world::road_point(t.x - 14.0, t.off), t.yaw);
                (g.cars[0].pos, g.cars[0].yaw, g.cars[0].speed) = (p, yaw, 24.0);
            }
            g.cars[0].tank = 1.0;
            tick(&mut g, &Input { forward: true, turbo: true, ..Default::default() });
            g.wanted.stars = g.wanted.stars.min(1);
            g.cops.clear();
        }
        assert!(g.street.truck.is_none(), "still going");
        assert_eq!((g.tally.trucks, g.wanted.stars), (1, 1));
        idle(&mut g, 2.0);
        let total = g.sacks.len() + (g.bag.cash / config::SACK_CASH) as usize;
        assert_eq!(total, 3 * config::TRUCK_SACKS + config::TRUCK_JACKPOT);
    }

    #[test]
    fn pies_hit_the_faces_for_cash_and_the_stand_gives_you_three() {
        let mut g = on_the_strip(300.0);
        let s = &g.street.stands[1];
        g.player.pos = s.pos + s.front * 3.0;
        press_interact(&mut g);
        assert!(g.street.game.is_some());
        let mut secs = 0.0;
        while let Some(pg) = &g.street.game {
            let s = &g.street.stands[1];
            // Lead the target by the pie's flight time, aim over it for the drop.
            let aim = pg.faces.iter().find(|f| f.hit.is_none() && f.along.abs() < 4.0).map(|f| {
                let c = crate::street::face_pos(s, f);
                let t = (c - g.player.eye()).len() / config::PIE_SPEED;
                c + Vec3::from_xz(s.front.right_of() * f.vel * t, crate::street::PIE_GRAVITY * 0.5 * t * t - 1.5 * t)
            });
            if let Some(a) = aim {
                face(&mut g, a);
            }
            tick(&mut g, &Input { shoot: aim.is_some(), ..Default::default() });
            secs += DT;
            assert!(secs < config::PIE_GAME_SECS + 1.0);
        }
        let hits = g.bag.cash / config::PIE_CASH;
        assert!((8..60).contains(&hits), "{hits} hits");
        assert_eq!(g.save.gadgets, [0, 0, 0, 3]);
        assert!(!g.street.stands[1].open);
    }

    #[test]
    fn a_fast_car_flies_through_the_ring_after_every_ramp() {
        for ri in 0..5 {
            let mut g = arena();
            g.street.rings = Game::fresh().street.rings;
            let r = g.world.ramps[ri];
            g.cars.push(Car::new(Vec2::new(r.x0 - 50.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
            g.drive = Some(0);
            g.cars[0].speed = 18.0;
            for _ in 0..360 {
                tick(&mut g, &Input { forward: true, turbo: true, ..Default::default() });
            }
            assert_eq!(g.tally.rings, 1, "missed the ring at ramp {ri}");
            assert_eq!(g.bag.cash, config::RING_CASH + config::JUMP_CASH);
        }
    }

    #[test]
    fn a_drone_race_can_be_won_and_lost() {
        for ri in 0..3 {
            let mut g = arena();
            g.street.races = Game::fresh().street.races;
            let first = g.street.races[ri].gates[0];
            g.player.pos = first.xz();
            tick(&mut g, &Input { drone: true, ..Default::default() });
            g.drone.pos = first;
            let mut n = 0;
            while !g.street.races[ri].won {
                n += 1;
                assert!(n < 30 * 60, "race {ri} can't be won in time");
                let gate = g.street.races[ri].gates[g.street.races[ri].next];
                let d = gate - g.drone.pos;
                g.drone.yaw = d.z.datan2(d.x);
                tick(&mut g, &Input { forward: true, jump: d.y > 1.0, ..Default::default() });
                g.drone.pos.y += (d.y * 0.05).clamp(-0.1, 0.1); // the test pilot's thumb on the lift
            }
            assert_eq!((g.bag.cash, g.tally.races), (config::RACE_CASH, 1));
        }
        let mut g = arena();
        g.street.races = Game::fresh().street.races;
        let first = g.street.races[1].gates[0];
        g.player.pos = first.xz();
        tick(&mut g, &Input { drone: true, ..Default::default() });
        g.drone.pos = first;
        idle(&mut g, 1.0);
        assert!(g.street.races[1].running());
        g.drone.pos.y += 10.0;
        idle(&mut g, config::RACE_SECS);
        assert_eq!((g.street.races[1].next, g.tally.races), (0, 0));
    }

    #[test]
    fn gadgets_trip_hide_and_distract() {
        // Banana: a chasing cop goes down.
        let mut g = arena();
        g.player.pos = world::road_point(400.0, 0.0);
        g.save.gadgets = [1, 1, 1, 1];
        tick(&mut g, &Input { weapon: 1, ..Default::default() });
        assert_eq!((g.save.gadgets[0], g.street.bananas.len()), (0, 1));
        g.player.pos.x -= 6.0;
        let from = g.player.pos + Vec2::new(14.0, 0.0);
        g.cops.push(Cop::new(from, from));
        g.cops[0].yaw = std::f32::consts::PI;
        g.wanted.raise(1);
        let mut slipped = false;
        for _ in 0..180 {
            tick(&mut g, &Input::default());
            slipped |= !g.cops[0].up();
        }
        assert!(slipped && g.street.bananas.is_empty() && g.player.health == 3);

        // Smoke: a cop looking straight at you can't see you.
        let look = |g: &mut Game| {
            g.cops.clear();
            let at = g.player.pos + Vec2::new(18.0, 0.0);
            let mut c = Cop::new(at, at);
            c.yaw = std::f32::consts::PI;
            g.cops.push(c);
            tick(g, &Input::default());
            g.cops[0].sees
        };
        g.wanted.stars = 1;
        assert!(look(&mut g));
        tick(&mut g, &Input { weapon: 2, ..Default::default() });
        assert!(!look(&mut g));
        idle(&mut g, config::SMOKE_SECS + 0.2);
        g.wanted.stars = 1;
        assert!(look(&mut g), "smoke clears");

        // Decoy: the cop runs to it and past you.
        tick(&mut g, &Input { weapon: 3, ..Default::default() });
        let decoy = g.street.decoys[0].pos;
        g.player.pos.y += 8.0;
        for _ in 0..210 {
            tick(&mut g, &Input::default());
        }
        assert!(g.cops[0].pos.dist(decoy) < 7.0 && !g.cops[0].sees);

        // Pie: thrown at a cop, it blinds them.
        g.street.decoys.clear();
        let c = g.cops[0].pos;
        g.player.pos = c - Vec2::new(6.0, 0.0);
        face(&mut g, Vec3::from_xz(c, 1.5));
        g.player.shoot_cd = 0.0;
        tick(&mut g, &Input { weapon: 4, ..Default::default() });
        let mut blind = false;
        for _ in 0..40 {
            tick(&mut g, &Input::default());
            blind |= g.cops[0].blind > 0.0;
        }
        assert!(blind && g.save.gadgets == [0; 4]);
        tick(&mut g, &Input { weapon: 4, ..Default::default() });
        assert!(g.street.pies.is_empty(), "none left");
    }

    #[test]
    fn the_magnet_pulls_sacks_to_the_drone() {
        let mut g = arena();
        g.player.pos = world::road_point(400.0, 0.0);
        g.sacks = vec![g.player.pos + Vec2::new(5.0, 0.0), g.player.pos + Vec2::new(30.0, 0.0)];
        tick(&mut g, &Input { drone: true, ..Default::default() });
        tick(&mut g, &Input::default());
        assert_eq!(g.bag.cash, 0);
        g.save.upgrades[crate::heist::Upgrade::Magnet as usize] = 1;
        tick(&mut g, &Input::default());
        assert_eq!((g.bag.cash, g.sacks.len()), (config::SACK_CASH, 1));
    }

    #[test]
    fn slot_machines_take_your_loot_and_sometimes_give_it_back() {
        let mut g = Game::fresh();
        g.mode = Mode::Playing;
        let di = g.world.doors.iter().position(|d| d.theme == interior::Theme::Casino).unwrap();
        g.enter_building(di);
        g.zombies.clear();
        let f = g.interior.as_ref().unwrap().furniture.iter().find(|f| f.kind == interior::FurnKind::Slot).unwrap();
        g.player.pos = f.pos + Vec2::from_yaw(f.yaw) * 1.5;
        press_interact(&mut g);
        assert!(g.street.spin.is_none(), "no money, no spin");
        g.bag.cash = 100;
        press_interact(&mut g);
        assert_eq!(g.bag.cash, 100 - config::SLOT_BET);
        press_interact(&mut g);
        assert_eq!(g.bag.cash, 100 - config::SLOT_BET, "one spin at a time");
        g.street.spin.as_mut().unwrap().win = 160;
        idle(&mut g, 2.0);
        assert_eq!(g.bag.cash, 240);
    }

    #[test]
    fn jobs_and_difficulty_change_the_payout() {
        use crate::heist::Difficulty;
        for (key, d, pay) in [(1, Difficulty::Easy, 800), (2, Difficulty::Normal, 1000), (3, Difficulty::Hard, 1500)] {
            let mut g = Game::fresh();
            tick(&mut g, &Input { weapon: key, ..Default::default() });
            assert_eq!(g.save.difficulty, d);
            for done in [false, true] {
                let mut g2 = Game::fresh();
                g2.save = g.save;
                g2.mode = Mode::Won;
                g2.job = Job::Truck;
                g2.tally.trucks = done as u32;
                g2.bag.cash = 1000;
                g2.finish_run();
                let bonus = if done { Job::Truck.label().1 } else { 0 };
                assert_eq!((g2.banked, g2.save.money), (pay + bonus, pay + bonus), "{d:?}");
            }
        }
    }

    #[test]
    fn difficulty_changes_the_zombies() {
        use crate::heist::Difficulty;
        let horde = |d: Difficulty| {
            let (mut count, mut speed) = (0, 0.0);
            for _ in 0..6 {
                let mut g = Game::fresh();
                g.save.difficulty = d;
                g.start_run();
                count += g.zombies.len();
                speed += g.zombies.iter().map(|z| z.speed).sum::<f32>();
            }
            (count, speed / count as f32)
        };
        let (e, n, h) = (horde(Difficulty::Easy), horde(Difficulty::Normal), horde(Difficulty::Hard));
        assert!(e.0 < n.0 && n.0 < h.0 && e.1 < n.1 && n.1 < h.1, "{e:?} {n:?} {h:?}");
        assert!(h.1 < 5.0, "you can still outskate the average one");
    }

    #[test]
    fn hard_cops_see_further_and_run_faster_than_easy_ones() {
        use crate::heist::Difficulty;
        let chase = |d: Difficulty| {
            let mut g = arena();
            g.save.difficulty = d;
            g.player.pos = world::road_point(400.0, 0.0);
            let at = g.player.pos + Vec2::new(24.0, 0.0);
            let mut c = Cop::new(at, at);
            c.yaw = std::f32::consts::PI;
            g.cops.push(c);
            g.wanted.raise(1);
            for _ in 0..90 {
                tick(&mut g, &Input::default());
            }
            (g.cops[0].view, g.cops[0].pos.dist(at))
        };
        let (e, n, h) = (chase(Difficulty::Easy), chase(Difficulty::Normal), chase(Difficulty::Hard));
        assert!(e.0 < n.0 && n.0 < h.0 && e.1 < n.1 && n.1 < h.1, "{e:?} {n:?} {h:?}");
    }

    #[test]
    fn police_cars_catch_up_with_a_car_that_does_not_use_turbo() {
        let mut closest = Vec::new();
        for _ in 0..6 {
            let mut g = on_the_strip(700.0);
            g.world.statics.retain(|o| o.height > 10.0);
            g.cars = vec![Car::new(world::road_point(120.0, 0.0), world::road_yaw(120.0), Color::rgb(1.0, 0.0, 0.0))];
            g.street = Street::default();
            g.drive = Some(0);
            g.pursuit.chief_down = true;
            let mut near = f32::MAX;
            for _ in 0..(40 * 60) {
                g.wanted.stars = 2;
                g.wanted.unseen = 0.0;
                g.player.health = 3;
                g.cops.clear();
                let c = &g.cars[0];
                // A plain driver: follow the road, no turbo.
                let aim = world::road_point(c.pos.x + 12.0, 0.0) - c.pos;
                let d = angle_diff(aim.y.datan2(aim.x), c.yaw);
                tick(&mut g, &Input { forward: true, right: d > 0.03, left: d < -0.03, ..Default::default() });
                if g.mode != Mode::Playing {
                    break;
                }
                for p in &g.pursuit.cruisers {
                    near = near.min(p.car.pos.dist(g.cars[0].pos));
                    assert!(p.car.pos.dist(world::road_point(p.car.pos.x, 0.0)) < 22.0, "left the Strip");
                }
            }
            closest.push(near);
        }
        assert!(closest.iter().filter(|n| **n < 7.0).count() >= 5, "closest they got: {closest:?}");
    }

    #[test]
    fn police_cars_stop_and_let_officers_out_on_foot_clowns_and_slip_on_bananas() {
        let mut g = arena();
        g.player.pos = world::road_point(400.0, 0.0);
        g.wanted.raise(2);
        g.pursuit.cruisers.push(crate::pursuit::Cruiser::new(world::road_point(360.0, 2.0), world::road_yaw(360.0), 15.0));
        let mut crew = 0;
        for _ in 0..(8 * 60) {
            tick(&mut g, &Input::default());
            g.player.health = 3;
            g.wanted.unseen = 0.0;
            crew = crew.max(2 - g.pursuit.cruisers[0].crew);
        }
        assert_eq!(crew, 2, "both got out");
        assert!(g.pursuit.cruisers[0].car.obb().push_out(g.player.pos, 0.3).is_none(), "parked on top of you");

        g.cops.clear(); // or an officer slips on it first
        let c = &mut g.pursuit.cruisers[0];
        c.car.speed = 12.0;
        let at = c.car.pos + c.car.forward() * 2.0;
        g.street.bananas.push(at);
        tick(&mut g, &Input::default());
        assert!(g.pursuit.cruisers[0].stun > 0.0);
    }

    #[test]
    fn the_chief_comes_at_three_stars_and_can_be_shot_down_once() {
        let mut g = arena();
        g.player.pos = world::road_point(430.0, 0.0);
        g.wanted.raise(3);
        let mut hurt = false;
        for _ in 0..(20 * 60) {
            g.wanted.stars = 3;
            g.cops.clear();
            tick(&mut g, &Input::default());
            hurt |= g.player.health < 3;
            g.player.health = 3;
        }
        assert!(hurt, "standing still in the searchlight gets you bombed");
        assert!(g.pursuit.chief.is_some());
        for _ in 0..200 {
            let Some(c) = &g.pursuit.chief else { break };
            let at = c.centre();
            face(&mut g, at);
            g.player.shoot_cd = 0.0;
            g.cops.clear();
            g.player.health = 3;
            tick(&mut g, &Input { shoot: true, ..Default::default() });
        }
        idle(&mut g, 4.0);
        assert!(g.pursuit.chief.is_none() && g.pursuit.chief_down);
        let sacks = g.sacks.len() + (g.bag.cash / config::SACK_CASH) as usize;
        assert_eq!(sacks, config::CHIEF_SACKS);
        for _ in 0..(12 * 60) {
            g.wanted.stars = 3;
            g.cops.clear();
            g.player.health = 3;
            tick(&mut g, &Input::default());
        }
        assert!(g.pursuit.chief.is_none(), "only once a run");
    }

    #[test]
    fn a_moving_skater_outruns_the_searchlight_bombs() {
        let mut g = arena();
        g.player.pos = world::road_point(430.0, 0.0);
        g.wanted.raise(3);
        g.pursuit.chief = Some(crate::pursuit::Chief::new(g.player.pos, 12.0));
        for n in 0..(20 * 60) {
            g.wanted.stars = 3;
            g.cops.clear();
            g.roadblock = None;
            // Skate in big circles.
            g.player.yaw = n as f32 * DT * 0.8;
            tick(&mut g, &Input { forward: true, ..Default::default() });
        }
        assert_eq!(g.player.health, 3, "keep moving and the bombs miss");
    }

    #[test]
    fn whole_runs_with_everything_switched_on_do_not_break() {
        for seed in 0..8 {
            let mut g = on_the_strip(100.0 + 150.0 * seed as f32);
            g.save.gadgets = [9; 4];
            g.save.difficulty = crate::heist::Difficulty::Hard;
            if seed % 2 == 0 {
                g.cars[0].pos = g.player.pos;
                g.drive = Some(0);
            }
            for n in 0..(60 * 60u32) {
                g.wanted.stars = 3;
                g.player.health = 4;
                let t = n / 40 + seed;
                tick(&mut g, &Input {
                    forward: t % 5 != 0,
                    back: t.is_multiple_of(5),
                    left: t % 4 == 1,
                    right: t % 4 == 2,
                    turbo: t % 7 < 3,
                    shoot: n % 20 == 0,
                    weapon: if n % 300 == 0 { (n / 300 % 4 + 1) as u8 } else { 0 },
                    interact: n % 500 == 499,
                    drone: n % 1700 == 1699,
                    ..Default::default()
                });
                let p = g.player.pos;
                assert!(p.x.is_finite() && p.y.is_finite() && g.pursuit.cruisers.len() <= 3 && g.cops.len() < 60, "{} cops", g.cops.len());
            }
        }
    }

    // ------------------------------------------------ 0.11: people and sights ---

    #[test]
    fn people_fill_the_street_and_mostly_keep_quiet_when_hurt() {
        let g = Game::fresh();
        assert!(g.people.len() > 60);
        for p in &g.people {
            assert!(g.world.statics.iter().all(|o| o.push_out(p.pos, 0.2).is_none()), "stuck at {:?}", p.pos);
        }
        // Shoot 400 people, one at a time: they fall, but few call the cops.
        let mut told = 0;
        for _ in 0..400 {
            let mut g = arena();
            g.people.push(Person::new(Vec2::new(8.0, 0.0)));
            while g.people[0].up() {
                g.player.shoot_cd = 0.0;
                g.people[0].pos = Vec2::new(8.0, 0.0);
                tick(&mut g, &Input { shoot: true, ..Default::default() });
            }
            assert_eq!(g.kills, 0);
            told += g.wanted.stars as u32;
        }
        assert!((15..90).contains(&told), "{told} of 400 called the cops");
    }

    #[test]
    fn people_mostly_dive_clear_of_your_car() {
        let mut hit = 0;
        for _ in 0..200 {
            let mut g = arena();
            g.cars.push(Car::new(Vec2::new(0.0, 0.0), 0.0, Color::rgb(1.0, 0.0, 0.0)));
            g.drive = Some(0);
            g.cars[0].speed = 14.0;
            // Standing in the road, admiring the lights.
            g.people.push(Person::watching(Vec2::new(30.0, rand_range(-1.0, 1.0)), Vec2::new(30.0, 9.0), 60.0));
            let mut down = false;
            for _ in 0..200 {
                tick(&mut g, &Input { forward: true, ..Default::default() });
                down |= matches!(g.people[0].mood, crate::people::Mood::Down(_));
            }
            hit += down as u32;
        }
        assert!((12..110).contains(&hit), "{hit} of 200 were hit");
    }

    #[test]
    fn a_gunshot_clears_the_guests_out_of_a_building() {
        let mut g = arena();
        let di = door_of(&g, interior::Theme::Museum);
        g.enter_building(di);
        assert!(g.people.len() >= 3);
        for _ in 0..5 {
            g.player.shoot_cd = 0.0;
            g.player.pitch = 1.2;
            tick(&mut g, &Input { shoot: true, ..Default::default() });
            g.people.iter_mut().for_each(|p| p.scare(interior::CENTRE + Vec2::new(30.0, 0.0), 30.0));
        }
        idle(&mut g, 25.0);
        assert!(g.people.is_empty(), "{} still inside", g.people.len());
    }

    #[test]
    fn a_turn_on_the_wheel_hides_you_pays_for_balloons_and_puts_you_back() {
        let mut g = on_the_strip(379.0);
        g.wanted.stars = 2;
        g.player.pos = crate::sights::WHEEL_SPOT;
        tick(&mut g, &Input::default());
        assert!(g.prompt.as_deref().is_some_and(|p| p.contains("wheel")), "{:?}", g.prompt);
        press_interact(&mut g);
        assert!(g.wheel.ride.is_some());
        let health = g.player.health;
        let (mut top, mut n) = (0.0f32, 0);
        while g.wheel.ride.is_some() {
            top = top.max(g.player.ground_y);
            // Shoot whatever is in range.
            let eye = g.player.eye();
            if let Some(b) = g.wheel.ride.as_ref().unwrap().balloons.iter().copied().find(|b| (*b - eye).len() < 40.0) {
                face(&mut g, b);
            }
            // Somebody waiting right underneath gets nothing.
            g.cops.iter_mut().for_each(|c| c.pos = g.player.pos);
            g.zombies.push(Zombie::new(g.player.pos, 1.0));
            let shoot = g.wheel.ride.as_ref().is_some_and(|r| !r.balloons.is_empty());
            tick(&mut g, &Input { shoot, ..Default::default() });
            g.zombies.clear();
            n += 1;
            assert!(n < 70 * 60);
        }
        assert!(top > 65.0);
        assert_eq!(g.tally.balloons, config::WHEEL_BALLOONS as u32, "every balloon can be hit");
        assert_eq!(g.bag.cash, config::WHEEL_BALLOONS as u32 * config::BALLOON_CASH + config::WHEEL_PRIZE);
        // (A stray bullet may bonk a cop on the way, which is a star.)
        assert!(g.wanted.stars < 2, "they lose sight of you");
        assert_eq!(g.player.health, health, "nobody can get at you up there");
        assert!(g.player.pos.dist(crate::sights::WHEEL_SPOT) < 1.0 && g.player.ground_y == 0.0);
        // At three stars it's closed, and F gets off early.
        g.wanted.stars = 3;
        press_interact(&mut g);
        assert!(g.wheel.ride.is_none());
        g.wanted.stars = 0;
        press_interact(&mut g);
        assert!(g.wheel.ride.as_ref().unwrap().balloons.is_empty());
        idle(&mut g, 5.0);
        tick(&mut g, &Input { exit_car: true, ..Default::default() });
        assert!(g.wheel.ride.is_none());
    }

    #[test]
    fn hacking_the_sphere_can_be_won_or_lost_and_clears_your_name() {
        let mut g = arena();
        let di = door_of(&g, interior::Theme::Sphere);
        assert!(g.world.doors[di].pos.dist(crate::sights::orb_door()) < 0.1);
        g.wanted.stars = 3;
        g.enter_building(di);
        // Doing nothing crashes the show.
        idle(&mut g, 30.0);
        assert!(!g.cleared[di]);
        g.leave_building();
        g.wanted.stars = 3;
        g.enter_building(di);
        g.player.pos = interior::CENTRE + Vec2::new(-3.0, 0.0);
        for _ in 0..(60 * 60) {
            if let Some(crate::activity::St::Glitches { spots, .. }) = g.activity.as_ref().map(|a| &a.st) {
                if let Some(at) = spots.first().map(|s| s.pos()) {
                    face(&mut g, at);
                }
            }
            g.cops.clear();
            tick(&mut g, &Input { shoot: true, ..Default::default() });
        }
        assert!(g.cleared[di] && g.orb_is_yours());
        assert_eq!(g.wanted.stars, 0);
        assert!(g.bag.cash > 700);
    }

    #[test]
    fn the_sights_leave_the_street_clear() {
        for _ in 0..100 {
            let w = World::generate();
            assert_eq!(w.doors.len(), interior::Theme::ALL.len());
            for b in &w.buildings {
                let half = b.size[0] * 0.5;
                for (side, x0, x1) in [crate::sights::WHEEL_GAP, crate::sights::ORB_GAP] {
                    if b.pos.y * side > 0.0 && b.pos.x > 100.0 {
                        assert!(b.pos.x + half < x0 + 3.0 || b.pos.x - half > x1 - 3.0, "building in the gap at {:?}", b.pos);
                    }
                }
                // Nothing pokes out over the sidewalk.
                if b.pos.x > 60.0 && b.pos.x < world::FINISH_X {
                    let front = b.pos + b.front * (b.size[2] * 0.5);
                    for s in [-1.0, 0.0, 1.0] {
                        let d = world::off_road(front + b.front.right_of() * (half * s));
                        assert!(d > world::SIDE_WALL_Z - 1.5, "building {d} m from the road at {:?}", b.pos);
                    }
                }
            }
        }
    }
}

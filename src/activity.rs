//! Activities: the mini-game behind every door on the Strip.
//!
//! Each building theme has its own game (a dance-off in the club, a barista rush in
//! the coffee shop, bowling, a laser maze in the bank...). An `Activity` is pure
//! simulation: `Game` feeds it a `Ctx` every tick (where you stand, where you look),
//! forwards your shots (`ray`), clicks (`click`) and E presses (`interact`), and
//! reacts to the `Event`s it emits (sounds, popups, "you won", "spawn a zombie").
//!
//! Every activity runs the same little state machine:
//!
//!   Ready (countdown) --> Play --goal reached--> Won   (pays out once)
//!                           \--too many strikes / time up--> Lost --3 s--> Ready
use crate::collision::{self, Obb};
use crate::heist::Difficulty;
use crate::interior::{self, Theme, CENTRE};
use crate::math::{DetMath, angle_diff, Vec2, Vec3};
use crate::platform::{rand_chance, rand_range};
use crate::sfx::Sfx;

/// Seconds of "GET READY" before each attempt.
const READY_SECS: f32 = 3.0;
/// Seconds the "FAILED" banner stays up before the next attempt.
const LOST_SECS: f32 = 3.0;
/// Base reward for winning an activity (the casino vault pays exactly this).
pub const WIN_POINTS: u32 = 500;
/// Casino: seconds next to the vault to crack it, then seconds to get back out.
pub const CRACK_SECS: f32 = 6.0;
pub const LOCKDOWN_SECS: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Ready(f32),
    Play,
    Won,
    Lost(f32),
}

/// Something the game has to act on.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Sfx(Sfx, f32),
    Popup(Vec3, &'static str),
    Say(String, f32),
    Shake(f32),
    /// Put the player here (laser maze: back to the start).
    MoveTo(Vec2),
    SpawnZombie(Vec2),
    /// Knock down every zombie inside (sunrise in the haunted hotel).
    ClearZombies,
    /// The casino alarm went off: guards and stars.
    Alarm,
    /// The activity was beaten: pay out this many points.
    Won(u32),
}

/// What the activity sees of the player each tick.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub pos: Vec2,
    /// Height of the current ollie (0 on the ground).
    pub hop: f32,
    pub dt: f32,
    /// Zombies still standing in this building.
    pub zombies_left: usize,
    /// Standing in a smoke cloud: nobody can see you.
    pub hidden: bool,
}

// ------------------------------------------------------------ kinds ---

/// Shooting gallery target sliding along a rail.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub rail: usize,
    pub z: f32,
    pub vel: f32,
    /// A zombie cut-out (shoot it) or a clown (don't).
    pub zombie: bool,
    /// None while standing; Some(seconds since hit) while flipping down.
    pub hit: Option<f32>,
}
pub const RAIL_X: [f32; 3] = [20.0, 25.0, 30.0];
pub const RAIL_Y: [f32; 3] = [2.1, 3.5, 4.9];
pub const RAIL_Z: f32 = 18.0;

/// The coffee stations, in the order they stand along the wall.
pub const STATIONS: [&str; 4] = ["ESPRESSO", "MILK", "CHOCOLATE", "WHIPPED CREAM"];
/// Drinks: name and the stations to visit, in order.
pub const RECIPES: [(&str, &[usize]); 5] = [
    ("ESPRESSO", &[0]),
    ("LATTE", &[0, 1]),
    ("MOCHA", &[0, 2, 1]),
    ("HOT CHOCOLATE", &[2, 1, 3]),
    ("CLOWNACCINO", &[0, 1, 2, 3]),
];

#[derive(Clone, Copy, Debug)]
pub struct Pin {
    pub pos: Vec2,
    pub vel: Vec2,
    pub down: bool,
    /// Which way it fell (yaw) and how far over it is (0..1).
    pub fall_yaw: f32,
    pub fall: f32,
}
pub const PIN_R: f32 = 0.2;
pub const BALL_R: f32 = 0.32;

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub pos: Vec2,
    pub vel: Vec2,
    pub gutter: bool,
    pub spin: f32,
}

/// One laser beam across the bank's hall (local x, spanning z0..z1).
#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub x: f32,
    pub z0: f32,
    pub z1: f32,
    /// Low beams can be ollied over.
    pub low: bool,
    /// (on seconds, off seconds, phase)
    pub blink: Option<(f32, f32, f32)>,
    /// The gap slides: (amplitude, speed). Applied to both halves of a gapped pair.
    pub slide: Option<(f32, f32)>,
    /// Part of a pair with a gap: -1 = the half below the gap, +1 = above, 0 = full width.
    pub half: i8,
    pub gap: f32,
    pub on: bool,
}
pub const LASER_START: Vec2 = Vec2::new(-28.0, 0.0);
pub const VAULT_X: f32 = 29.0;
const BEAM_W: f32 = 19.0;
const GAP: f32 = 2.4;

#[derive(Clone, Copy, Debug)]
pub struct Donut {
    pub pos: Vec2,
    pub y: f32,
    pub vel: f32,
    pub burnt: bool,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Balloon {
    pub pos: Vec2,
    pub y: f32,
    pub vel: f32,
    pub bomb: bool,
    pub col: usize,
    pub sway: f32,
}
pub const BALLOON_R: f32 = 0.75;
pub const BALLOON_TOP: f32 = 10.0;

#[derive(Clone, Copy, Debug)]
pub struct Bird {
    pub pos: Vec2,
    pub vel: Vec2,
    pub caught: bool,
    pub wander: f32,
    pub juke: f32,
    pub flap: f32,
}

#[derive(Clone, Debug)]
pub enum St {
    /// Seconds spent cracking the vault, then seconds left until lockdown.
    Heist { crack: f32, alarm: Option<f32> },
    Dance { tile: (i32, i32), beat: f32, beat_len: f32 },
    Gallery { targets: Vec<Target>, spawn: f32 },
    Barista { order: usize, cup: Vec<usize>, patience: f32, patience_max: f32 },
    Bowling { ball: Option<Ball>, pins: Vec<Pin>, balls_left: u32, settle: f32, last: u32 },
    Tokens { tokens: Vec<(Vec2, bool)> },
    Lasers { beams: Vec<Beam>, cooldown: f32, t: f32 },
    Donuts { donuts: Vec<Donut>, spawn: f32 },
    Bells { seq: Vec<usize>, show: Option<usize>, timer: f32, input: usize, flash: [f32; 4] },
    Balloons { balloons: Vec<Balloon>, spawn: f32 },
    Haunted { spawn: f32 },
    Chickens { birds: Vec<Bird> },
    Museum { guards: Vec<Guard>, got: bool },
    /// Which jewel cases are smashed.
    Jewels { smashed: [bool; interior::JEWEL_CASES.len()] },
    /// Broken patches on the dome screen.
    Glitches { spots: Vec<Glitch>, spawn: f32, last: f32 },
}

/// A patch of the Sphere's screen gone wrong. It grows until it crashes the show.
#[derive(Clone, Copy, Debug)]
pub struct Glitch {
    /// Which way to look from the middle of the room, and how far up.
    pub yaw: f32,
    pub up: f32,
    /// 0 = just appeared, 1 = crash.
    pub age: f32,
}
pub const GLITCH_R: f32 = 2.0;
/// Seconds from appearing to crashing.
const GLITCH_SECS: f32 = 7.5;

impl Glitch {
    pub fn pos(&self) -> Vec3 {
        let flat = Vec2::from_yaw(self.yaw) * (self.up.dcos() * (interior::DOME_R - 0.6));
        Vec3::from_xz(CENTRE + flat, self.up.dsin() * (interior::DOME_R - 0.6))
    }
}

/// Dance floor: 8 x 6 tiles of 3.5 m, centred on the room.
/// Museum: how far and how wide a guard sees, and how long until they are sure.
pub const GUARD_RANGE: f32 = 13.0;
pub const GUARD_HALF: f32 = 0.45;
const GUARD_SPEED: f32 = 2.6;
const GUARD_SURE: f32 = 0.45;

/// A museum guard walking up and down a lane.
#[derive(Clone, Copy, Debug)]
pub struct Guard {
    pub pos: Vec2,
    pub yaw: f32,
    ends: (Vec2, Vec2),
    out: bool,
    /// 0 = bored, 1 = "HEY!"
    pub alert: f32,
    pub phase: f32,
}

impl Guard {
    fn new(x: f32, z0: f32, z1: f32) -> Guard {
        Guard { pos: local(x, z0), yaw: (z1 - z0).datan2(0.0), ends: (local(x, z0), local(x, z1)), out: true, alert: 0.0, phase: 0.0 }
    }
    fn walk(&mut self, dt: f32) {
        let goal = if self.out { self.ends.1 } else { self.ends.0 };
        let to = goal - self.pos;
        if to.len() < 0.2 {
            self.out = !self.out;
        }
        // Turn round on the spot first, then walk.
        let turn = angle_diff(to.y.datan2(to.x), self.yaw);
        self.yaw += turn.clamp(-3.0 * dt, 3.0 * dt);
        if turn.abs() < 0.3 {
            self.pos += to.norm() * GUARD_SPEED * dt;
            self.phase += dt * 5.5;
        }
    }
    fn sees(&self, p: Vec2, solids: &[Obb]) -> bool {
        let d = p - self.pos;
        if d.len() > GUARD_RANGE || (d.len() > 1.5 && angle_diff(d.y.datan2(d.x), self.yaw).abs() > GUARD_HALF) {
            return false;
        }
        // Cases are chest high: enough to duck behind.
        let from = Vec3::from_xz(self.pos, 1.1);
        !solids.iter().any(|o| o.ray(from, Vec3::from_xz(d.norm(), 0.0), d.len()).is_some())
    }
}

pub const DANCE_NX: i32 = 8;
pub const DANCE_NZ: i32 = 6;
pub const DANCE_TILE: f32 = 3.5;
pub fn dance_tile_local(ix: i32, iz: i32) -> Vec2 {
    Vec2::new(
        (ix as f32 - DANCE_NX as f32 * 0.5 + 0.5) * DANCE_TILE,
        (iz as f32 - DANCE_NZ as f32 * 0.5 + 0.5) * DANCE_TILE,
    )
}

/// Where you stand to use coffee station `i`, and to serve.
pub fn station_spot(i: usize) -> Vec2 {
    CENTRE + Vec2::new(interior::COFFEE_STATION_X - 1.8, interior::COFFEE_STATION_Z[i])
}
pub fn serve_spot() -> Vec2 {
    CENTRE + interior::COFFEE_COUNTER + Vec2::new(-1.6, 0.0)
}

pub fn bell_pos(k: usize) -> Vec3 {
    Vec3::new(CENTRE.x + interior::BELL_X, interior::BELL_Y, CENTRE.y + interior::BELL_Z[k])
}

fn local(x: f32, z: f32) -> Vec2 {
    CENTRE + Vec2::new(x, z)
}

/// Per-attempt results collected while updating, applied afterwards.
#[derive(Default)]
struct Out {
    gain: u32,
    strike: u32,
    ev: Vec<Event>,
}
impl Out {
    fn sfx(&mut self, s: Sfx, v: f32) {
        self.ev.push(Event::Sfx(s, v));
    }
    fn pop(&mut self, at: Vec3, text: &'static str) {
        self.ev.push(Event::Popup(at, text));
    }
    fn say(&mut self, text: impl Into<String>, secs: f32) {
        self.ev.push(Event::Say(text.into(), secs));
    }
}

pub struct Activity {
    pub theme: Theme,
    pub phase: Phase,
    /// Seconds left (timed activities) or seconds elapsed.
    pub clock: f32,
    pub count: u32,
    pub goal: u32,
    pub strikes: u32,
    /// 0 = mistakes don't end the attempt.
    pub max_strikes: u32,
    /// 0 = no time limit.
    pub time_limit: f32,
    pub st: St,
    /// Walls and furniture of the room (chickens bump into them, tokens avoid them).
    solids: Vec<Obb>,
    half: Vec2,
    pub events: Vec<Event>,
    /// How fast things move and how long the clocks run (set by the difficulty).
    pace: f32,
    time: f32,
}

impl Activity {
    /// Fitted to the difficulty; call it right after `new`.
    pub fn tuned(mut self, d: Difficulty) -> Activity {
        self.pace = d.game_pace();
        self.time = d.game_time();
        self.max_strikes = d.game_strikes(self.max_strikes);
        // Surviving longer isn't easier, so the hotel's night keeps its length.
        if self.theme != Theme::Haunted {
            self.time_limit = (self.time_limit * self.time).round();
        }
        let phase = self.phase;
        self.reset();
        self.phase = phase;
        self
    }

    pub fn new(theme: Theme, solids: &[Obb]) -> Activity {
        let (goal, time_limit, max_strikes) = match theme {
            Theme::Casino => (1, 0.0, 0),
            Theme::Club => (12, 0.0, 3),
            Theme::Arcade => (15, 45.0, 3),
            Theme::Coffee => (5, 0.0, 3),
            Theme::Bowling => (30, 0.0, 0),
            Theme::SkatePark => (14, 50.0, 0),
            Theme::Bank => (1, 75.0, 3),
            Theme::Donut => (15, 0.0, 5),
            Theme::Chapel => (4, 0.0, 3),
            Theme::Balloon => (20, 0.0, 6),
            Theme::Haunted => (45, 45.0, 0),
            Theme::PetShop => (8, 60.0, 0),
            Theme::Museum => (1, 0.0, 3),
            Theme::Jewelry => (interior::JEWEL_CASES.len() as u32, 20.0, 0),
            Theme::Sphere => (18, 0.0, 4),
        };
        let mut a = Activity {
            theme,
            phase: Phase::Ready(READY_SECS),
            clock: time_limit,
            count: 0,
            goal,
            strikes: 0,
            max_strikes,
            time_limit,
            st: St::Haunted { spawn: 0.0 }, // `reset` sets the real one
            solids: solids.to_vec(),
            half: theme.half(),
            events: Vec::new(),
            pace: 1.0,
            time: 1.0,
        };
        a.reset();
        if theme == Theme::Casino {
            a.phase = Phase::Play; // no countdown: a few zombies are already coming
        }
        a
    }

    pub fn title(&self) -> &'static str {
        match self.theme {
            Theme::Casino => "VAULT HEIST",
            Theme::Club => "DANCE-OFF",
            Theme::Arcade => "SHOOTING GALLERY",
            Theme::Coffee => "BARISTA RUSH",
            Theme::Bowling => "CLOWN BOWLING",
            Theme::SkatePark => "TOKEN RUN",
            Theme::Bank => "LASER MAZE",
            Theme::Donut => "DONUT DROP",
            Theme::Chapel => "WEDDING BELLS",
            Theme::Balloon => "BALLOON POP",
            Theme::Haunted => "NIGHT OF THE CLOWN",
            Theme::PetShop => "CHICKEN CHASE",
            Theme::Museum => "THE GOLDEN CLOWN",
            Theme::Jewelry => "SMASH AND GRAB",
            Theme::Sphere => "HACK THE SPHERE",
        }
    }

    pub fn howto(&self) -> &'static str {
        match self.theme {
            Theme::Casino => "Stand by the vault at the far end to crack it, then run for the exit!",
            Theme::Club => "Skate onto the glowing tile before the beat runs out. 12 steps!",
            Theme::Arcade => "Shoot 15 zombie targets before time runs out. Don't hit the clowns!",
            Theme::Coffee => "Press E at the stations in the order shown, then serve at the counter.",
            Theme::Bowling => "Stand behind the rail, aim and click to roll. 30 pins with 5 balls!",
            Theme::SkatePark => "Grab all 14 floating tokens before time runs out. Shift = turbo!",
            Theme::Bank => "Reach the vault. SPACE hops low beams. Touch a laser: back to the start!",
            Theme::Donut => "Stand under the falling donuts to catch 15. Dodge the burnt ones!",
            Theme::Chapel => "Watch the bells ring, then shoot them in the same order.",
            Theme::Balloon => "Pop 20 balloons before they reach the ceiling. Not the black ones!",
            Theme::Haunted => "Survive 45 seconds until sunrise. The dead keep coming!",
            Theme::PetShop => "The rubber chickens escaped! Skate into all 8 to catch them.",
            Theme::Museum => "Grab the golden clown at the far end and carry it out. Stay out of the guards' sight!",
            Theme::Jewelry => "Quick! Press E at the glass cases. You keep whatever you grab.",
            Theme::Sphere => "Shoot 18 red glitches on the dome, all around and above you, before they crash the show!",
        }
    }

    /// Does a left click belong to the activity (instead of firing the pistol)?
    pub fn wants_click(&self) -> bool {
        self.theme == Theme::Bowling
    }

    #[cfg(test)]
    pub fn won(&self) -> bool {
        self.phase == Phase::Won
    }

    /// Start (or restart) an attempt from scratch.
    fn reset(&mut self) {
        self.count = 0;
        self.strikes = 0;
        self.clock = self.time_limit;
        self.st = match self.theme {
            Theme::Casino => St::Heist { crack: 0.0, alarm: None },
            Theme::Club => St::Dance { tile: (4, 2), beat: 4.0, beat_len: 3.4 * self.time },
            Theme::Arcade => St::Gallery { targets: Vec::new(), spawn: 0.0 },
            Theme::Coffee => St::Barista { order: 1, cup: Vec::new(), patience: 32.0 * self.time, patience_max: 32.0 * self.time },
            Theme::Bowling => St::Bowling { ball: None, pins: rack(), balls_left: 5, settle: 0.0, last: 0 },
            Theme::SkatePark => St::Tokens { tokens: self.place_tokens(14) },
            Theme::Bank => St::Lasers { beams: lasers(), cooldown: 0.0, t: 0.0 },
            Theme::Donut => St::Donuts { donuts: Vec::new(), spawn: 0.5 },
            Theme::Chapel => St::Bells { seq: random_seq(3), show: Some(0), timer: 1.0, input: 0, flash: [0.0; 4] },
            Theme::Balloon => St::Balloons { balloons: Vec::new(), spawn: 0.0 },
            Theme::Haunted => St::Haunted { spawn: 0.5 },
            Theme::PetShop => St::Chickens { birds: self.place_birds(8) },
            Theme::Museum => St::Museum { guards: guards(), got: false },
            Theme::Jewelry => St::Jewels { smashed: Default::default() },
            Theme::Sphere => St::Glitches { spots: Vec::new(), spawn: 0.2, last: 0.0 },
        };
    }

    fn free_spot(&self, x: (f32, f32), z: (f32, f32), clear: f32, avoid: &[Vec2], apart: f32) -> Vec2 {
        let mut best = local(x.0, z.0);
        for _ in 0..200 {
            let p = local(rand_range(x.0, x.1), rand_range(z.0, z.1));
            best = p;
            if self.solids.iter().all(|o| o.push_out(p, clear).is_none()) && avoid.iter().all(|a| a.dist(p) > apart) {
                return p;
            }
        }
        best
    }

    fn place_tokens(&self, n: usize) -> Vec<(Vec2, bool)> {
        let hx = self.half.x;
        let hz = self.half.y;
        let mut taken = vec![local(-hx + 4.0, 0.0)];
        let mut v = Vec::new();
        for _ in 0..n {
            let p = self.free_spot((-hx + 8.0, hx - 3.0), (-hz + 3.0, hz - 3.0), 1.6, &taken, 6.0);
            taken.push(p);
            v.push((p, false));
        }
        v
    }

    fn place_birds(&self, n: usize) -> Vec<Bird> {
        let mut taken = Vec::new();
        (0..n)
            .map(|_| {
                let p = self.free_spot((-8.0, self.half.x - 3.0), (-self.half.y + 3.0, self.half.y - 3.0), 1.0, &taken, 3.0);
                taken.push(p);
                Bird { pos: p, vel: Vec2::ZERO, caught: false, wander: rand_range(0.0, std::f32::consts::TAU), juke: if rand_chance(0.5) { 1.0 } else { -1.0 }, flap: rand_range(0.0, 6.0) }
            })
            .collect()
    }

    // ----------------------------------------------------------- tick ---

    pub fn update(&mut self, ctx: &Ctx) {
        let dt = ctx.dt;
        match self.phase {
            Phase::Ready(t) => {
                let left = t - dt;
                if left <= 0.0 {
                    self.phase = Phase::Play;
                    self.events.push(Event::Sfx(Sfx::Ding, 0.8));
                    self.events.push(Event::Say(format!("{}: GO!", self.title()), 2.0));
                } else {
                    self.phase = Phase::Ready(left);
                }
            }
            Phase::Lost(t) => {
                let left = t - dt;
                if left <= 0.0 {
                    self.reset();
                    self.phase = Phase::Ready(READY_SECS);
                } else {
                    self.phase = Phase::Lost(left);
                }
            }
            Phase::Won => {}
            Phase::Play => self.update_play(ctx),
        }
    }

    fn update_play(&mut self, ctx: &Ctx) {
        let dt = ctx.dt;
        let mut out = Out::default();
        if self.time_limit > 0.0 {
            self.clock -= dt;
        } else {
            self.clock += dt;
        }
        let half = self.half;
        let (pace, time) = (self.pace, self.time);
        match &mut self.st {
            St::Heist { crack, alarm: None } => {
                // Stepping away doesn't lose progress.
                if ctx.pos.dist(CENTRE + interior::CASINO_VAULT) < 4.0 {
                    let before = (*crack * 2.0) as i32;
                    *crack += dt;
                    if (*crack * 2.0) as i32 != before {
                        out.sfx(Sfx::Switch, 0.5);
                    }
                }
                if *crack >= CRACK_SECS {
                    self.st = St::Heist { crack: CRACK_SECS, alarm: Some(LOCKDOWN_SECS * time) };
                    out.pop(Vec3::from_xz(CENTRE + interior::CASINO_VAULT, 3.0), "VAULT OPEN!");
                    out.ev.push(Event::Alarm);
                    out.say("ALARM! Get to the exit before the lockdown!", 4.0);
                }
            }
            St::Heist { alarm: Some(left), .. } => {
                *left -= dt;
                if ctx.pos.dist(local(-half.x + 1.2, 0.0)) < 5.0 {
                    out.gain += 1;
                } else if *left <= 0.0 {
                    self.lose("LOCKDOWN!");
                }
            }
            St::Dance { tile, beat, beat_len } => {
                *beat -= dt;
                let c = CENTRE + dance_tile_local(tile.0, tile.1);
                let d = ctx.pos - c;
                let on = d.x.abs() < DANCE_TILE * 0.5 && d.y.abs() < DANCE_TILE * 0.5;
                if on || *beat <= 0.0 {
                    if on {
                        out.gain += 1;
                        out.sfx(Sfx::Ding, 0.7);
                        let words = ["GROOVY!", "FUNKY!", "NICE MOVES!", "BOOGIE!"];
                        out.pop(Vec3::from_xz(c, 2.4), words[(rand_range(0.0, 4.0) as usize) % 4]);
                        *beat_len = (*beat_len - 0.12).max(2.0 * time);
                    } else {
                        out.strike += 1;
                        out.sfx(Sfx::Buzz, 0.7);
                        out.pop(Vec3::from_xz(c, 2.4), "MISSED THE BEAT!");
                    }
                    *tile = next_tile(*tile);
                    *beat = *beat_len;
                }
            }
            St::Gallery { targets, spawn } => {
                *spawn -= dt;
                if *spawn <= 0.0 && targets.len() < 9 {
                    *spawn = rand_range(0.45, 0.85);
                    let rail = (rand_range(0.0, 3.0) as usize).min(2);
                    let dir = if rail == 1 { -1.0 } else { 1.0 };
                    let speed = (rand_range(4.0, 7.5) + rail as f32) * pace;
                    targets.push(Target { rail, z: -dir * RAIL_Z, vel: dir * speed, zombie: rand_chance(0.72), hit: None });
                }
                for tg in targets.iter_mut() {
                    match &mut tg.hit {
                        None => tg.z += tg.vel * dt,
                        Some(h) => *h += dt,
                    }
                }
                targets.retain(|tg| tg.z.abs() <= RAIL_Z + 0.5 && tg.hit.is_none_or(|h| h < 0.5));
            }
            St::Barista { order, cup, patience, patience_max } => {
                *patience -= dt;
                if *patience <= 0.0 {
                    out.strike += 1;
                    out.sfx(Sfx::Buzz, 0.7);
                    out.say("Too slow! The customer stormed out.", 3.0);
                    cup.clear();
                    *order = (rand_range(0.0, RECIPES.len() as f32) as usize).min(RECIPES.len() - 1);
                    *patience = *patience_max;
                }
            }
            St::Bowling { ball, pins, balls_left, settle, last } => {
                if let Some(b) = ball {
                    b.pos += b.vel * dt;
                    b.spin += b.vel.len() * dt / BALL_R;
                    let lz = b.pos.y - CENTRE.y;
                    if !b.gutter && lz.abs() > interior::LANE_HALF - BALL_R * 0.5 {
                        b.gutter = true;
                        out.pop(Vec3::from_xz(b.pos, 1.5), "GUTTER!");
                        out.sfx(Sfx::Buzz, 0.5);
                    }
                    if b.gutter {
                        b.vel = Vec2::new(b.vel.len(), 0.0);
                        b.pos.y = CENTRE.y + lz.signum() * (interior::LANE_HALF + 0.35);
                    } else {
                        let mut clatter = false;
                        for p in pins.iter_mut() {
                            let d = p.pos - b.pos;
                            if !p.down && d.len() < BALL_R + PIN_R + 0.05 {
                                let n = d.norm();
                                p.down = true;
                                p.vel = n * (b.vel.len() * 0.55) + b.vel.norm() * 2.5;
                                p.fall_yaw = p.vel.y.datan2(p.vel.x);
                                b.vel = (b.vel - n * 0.9) * 0.94;
                                clatter = true;
                            }
                        }
                        if clatter {
                            out.sfx(Sfx::Pins, 0.8);
                        }
                    }
                    let lx = b.pos.x - CENTRE.x;
                    if lx > interior::HEAD_PIN_X + 4.0 || b.vel.len() < 0.6 {
                        *ball = None;
                        *settle = 1.4;
                    }
                }
                // Flying pins knock over the ones they hit.
                for i in 0..pins.len() {
                    if !pins[i].down || pins[i].vel.len() < 0.8 {
                        continue;
                    }
                    for j in 0..pins.len() {
                        if i == j || pins[j].down {
                            continue;
                        }
                        let d = pins[j].pos - pins[i].pos;
                        if d.len() < PIN_R * 2.0 + 0.12 {
                            let v = pins[i].vel;
                            pins[j].down = true;
                            pins[j].vel = d.norm() * (v.len() * 0.7) + v * 0.2;
                            pins[j].fall_yaw = pins[j].vel.y.datan2(pins[j].vel.x);
                            pins[i].vel = v * 0.6;
                        }
                    }
                }
                for p in pins.iter_mut() {
                    p.pos += p.vel * dt;
                    p.vel = p.vel * (1.0 - 3.5 * dt).max(0.0);
                    if p.down {
                        p.fall = (p.fall + dt * 5.0).min(1.0);
                    }
                }
                if ball.is_none() && *settle > 0.0 {
                    *settle -= dt;
                    if *settle <= 0.0 {
                        let down = pins.iter().filter(|p| p.down).count() as u32;
                        *last = down;
                        out.gain += down;
                        *balls_left -= 1;
                        let at = Vec3::from_xz(local(interior::HEAD_PIN_X, 0.0), 3.0);
                        if down == 10 {
                            out.pop(at, "STRIKE!");
                            out.sfx(Sfx::Combo, 0.8);
                        } else if down >= 7 {
                            out.pop(at, "NICE ROLL!");
                            out.sfx(Sfx::Ding, 0.6);
                        } else if down == 0 {
                            out.pop(at, "WHIFF!");
                        }
                        out.say(format!("{down} pins! {} balls left.", *balls_left), 2.5);
                        *pins = rack();
                    }
                }
            }
            St::Tokens { tokens } => {
                for (p, got) in tokens.iter_mut() {
                    if !*got && p.dist(ctx.pos) < 1.7 {
                        *got = true;
                        out.gain += 1;
                        out.sfx(Sfx::Ding, 0.6);
                        out.pop(Vec3::from_xz(*p, 2.2), "+1");
                    }
                }
            }
            St::Lasers { beams, cooldown, t } => {
                *t += dt * pace;
                *cooldown -= dt;
                let mut hit = false;
                let l = ctx.pos - CENTRE;
                for b in beams.iter_mut() {
                    update_beam(b, *t);
                    if !b.on || *cooldown > 0.0 {
                        continue;
                    }
                    let crossing = (l.x - b.x).abs() < 0.2 + crate::player::RADIUS && l.y > b.z0 - 0.3 && l.y < b.z1 + 0.3;
                    let hopped = b.low && ctx.hop > 0.28;
                    if crossing && !hopped {
                        hit = true;
                    }
                }
                if hit {
                    *cooldown = 1.0;
                    out.strike += 1;
                    out.sfx(Sfx::Buzz, 0.9);
                    out.ev.push(Event::Shake(0.5));
                    out.pop(Vec3::from_xz(ctx.pos, 2.4), "ALARM!");
                    out.ev.push(Event::MoveTo(CENTRE + LASER_START));
                } else if l.x > VAULT_X {
                    out.gain += 1;
                }
            }
            St::Donuts { donuts, spawn } => {
                *spawn -= dt;
                let level = self.count as f32;
                if *spawn <= 0.0 && donuts.len() < 4 {
                    *spawn = (1.4 - level * 0.05).max(0.65) / pace;
                    let pos = local(rand_range(-14.0, 20.0), rand_range(-12.0, 12.0));
                    donuts.push(Donut { pos, y: 10.5, vel: (3.2 + level * 0.08) * pace, burnt: rand_chance(0.25), spin: 0.0 });
                }
                donuts.retain_mut(|d| {
                    d.y -= d.vel * dt;
                    d.spin += dt * 4.0;
                    if d.y < 2.4 && d.y > 0.6 && d.pos.dist(ctx.pos) < 1.6 {
                        if d.burnt {
                            out.strike += 1;
                            out.sfx(Sfx::Buzz, 0.7);
                            out.pop(Vec3::from_xz(d.pos, 2.5), "BURNT! YUCK!");
                        } else {
                            out.gain += 1;
                            out.sfx(Sfx::Ding, 0.6);
                            out.pop(Vec3::from_xz(d.pos, 2.5), "YUM!");
                        }
                        return false;
                    }
                    if d.y <= 0.15 {
                        if !d.burnt {
                            out.strike += 1;
                            out.sfx(Sfx::Pop, 0.6);
                            out.pop(Vec3::from_xz(d.pos, 1.2), "SPLAT!");
                        }
                        return false;
                    }
                    true
                });
            }
            St::Bells { seq, show, timer, input, flash } => {
                for f in flash.iter_mut() {
                    *f = (*f - dt * 2.5).max(0.0);
                }
                *timer -= dt;
                if *timer <= 0.0 {
                    if let Some(i) = *show {
                        if i < seq.len() {
                            let k = seq[i];
                            flash[k] = 1.0;
                            out.sfx(bell_sfx(k), 0.8);
                            *show = Some(i + 1);
                            *timer = 0.75;
                        } else {
                            *show = None;
                            *input = 0;
                            out.say("Your turn: shoot the bells in the same order!", 2.5);
                        }
                    }
                }
            }
            St::Balloons { balloons, spawn } => {
                *spawn -= dt;
                let level = self.count as f32;
                if *spawn <= 0.0 && balloons.len() < 9 {
                    *spawn = (0.95 - level * 0.015).max(0.6) / pace;
                    let pos = local(rand_range(-2.0, 24.0), rand_range(-14.0, 14.0));
                    let col = (rand_range(0.0, 6.0) as usize).min(5);
                    balloons.push(Balloon { pos, y: 0.6, vel: (rand_range(0.9, 1.5) + level * 0.03) * pace, bomb: rand_chance(0.2), col, sway: rand_range(0.0, std::f32::consts::TAU) });
                }
                balloons.retain_mut(|b| {
                    b.y += b.vel * dt;
                    b.sway += dt;
                    if b.y >= BALLOON_TOP {
                        if !b.bomb {
                            out.strike += 1;
                            out.sfx(Sfx::Buzz, 0.5);
                            out.pop(Vec3::from_xz(b.pos, BALLOON_TOP - 1.0), "GOT AWAY!");
                        }
                        return false;
                    }
                    true
                });
            }
            St::Haunted { spawn } => {
                self.count = (self.time_limit - self.clock).max(0.0) as u32;
                *spawn -= dt;
                if *spawn <= 0.0 {
                    let elapsed = self.time_limit - self.clock;
                    *spawn = (2.3 - elapsed * 0.03).max(1.0) / pace;
                    if ctx.zombies_left < 12 {
                        let options: Vec<Vec2> = interior::COFFINS
                            .iter()
                            .map(|(x, z)| local(*x - 1.9, *z))
                            .filter(|p| p.dist(ctx.pos) > 7.0)
                            .collect();
                        if !options.is_empty() {
                            let k = (rand_range(0.0, options.len() as f32) as usize).min(options.len() - 1);
                            out.ev.push(Event::SpawnZombie(options[k]));
                            out.sfx(Sfx::Zombie, 0.6);
                        }
                    }
                }
            }
            St::Museum { guards, got } => {
                let mut caught = None;
                for g in guards.iter_mut() {
                    g.walk(dt * pace);
                    let seen = !ctx.hidden && g.sees(ctx.pos, &self.solids);
                    g.alert = (g.alert + if seen { dt / GUARD_SURE } else { -dt }).clamp(0.0, 1.0);
                    if g.alert >= 1.0 {
                        caught = Some(g.pos);
                    }
                }
                if let Some(at) = caught {
                    out.strike += 1;
                    out.sfx(Sfx::Buzz, 0.9);
                    out.pop(Vec3::from_xz(at, 2.4), "HEY! YOU!");
                    out.say("Spotted! They threw you back to the entrance.", 3.0);
                    out.ev.push(Event::MoveTo(CENTRE + LASER_START));
                    *guards = self::guards();
                    *got = false;
                } else if !*got && ctx.pos.dist(CENTRE + interior::STATUE) < 2.4 {
                    *got = true;
                    out.sfx(Sfx::Pickup, 0.9);
                    out.pop(Vec3::from_xz(CENTRE + interior::STATUE, 3.0), "GOT IT!");
                    out.say("The golden clown! Now sneak it back to the exit.", 4.0);
                } else if *got && ctx.pos.dist(local(-half.x + 1.2, 0.0)) < 5.0 {
                    out.gain += 1;
                }
            }
            St::Jewels { .. } => {}
            St::Glitches { spots, spawn, last } => {
                *spawn -= dt * pace;
                if *spawn <= 0.0 && spots.len() < 6 {
                    *spawn = rand_range(1.0, 1.6);
                    // Never far round from the one before, so you can follow them.
                    *last += rand_range(0.35, 1.3) * if rand_chance(0.5) { 1.0 } else { -1.0 };
                    spots.push(Glitch { yaw: *last, up: rand_range(0.18, 0.95), age: 0.0 });
                    out.sfx(Sfx::Switch, 0.4);
                }
                spots.iter_mut().for_each(|g| g.age += dt / (GLITCH_SECS * time));
                if let Some(i) = spots.iter().position(|g| g.age >= 1.0) {
                    let g = spots.swap_remove(i);
                    out.strike += 1;
                    out.sfx(Sfx::Buzz, 0.8);
                    out.pop(g.pos(), "CRASH!");
                }
            }
            St::Chickens { birds } => {
                let solids = &self.solids;
                for b in birds.iter_mut().filter(|b| !b.caught) {
                    b.flap += dt * 12.0;
                    let away = b.pos - ctx.pos;
                    let dist = away.len();
                    let mut want = if dist < 10.0 {
                        let flee = away.norm() * 5.0;
                        // Juke sideways when you get close.
                        let side = away.norm().right_of() * (b.juke * if dist < 4.0 { 3.5 } else { 0.8 });
                        flee + side
                    } else {
                        b.wander += rand_range(-2.5, 2.5) * dt;
                        Vec2::from_yaw(b.wander) * 1.4
                    };
                    // Keep off the walls a little (they still end up in corners, which is how you catch them).
                    let l = b.pos - CENTRE;
                    if l.x > half.x - 3.0 {
                        want.x -= 3.0;
                    }
                    if l.x < -half.x + 3.0 {
                        want.x += 3.0;
                    }
                    if l.y > half.y - 3.0 {
                        want.y -= 3.0;
                    }
                    if l.y < -half.y + 3.0 {
                        want.y += 3.0;
                    }
                    if want.len() > 6.0 {
                        want = want.norm() * 6.0;
                    }
                    let dv = want - b.vel;
                    let step = 14.0 * dt;
                    b.vel += if dv.len() > step { dv.norm() * step } else { dv };
                    b.pos += b.vel * dt;
                    collision::resolve_circle(&mut b.pos, 0.4, solids);
                    if rand_chance(0.15 * dt) {
                        b.juke = -b.juke;
                    }
                    if b.pos.dist(ctx.pos) < 1.35 {
                        b.caught = true;
                        out.gain += 1;
                        out.sfx(Sfx::Squeak, 0.9);
                        out.pop(Vec3::from_xz(b.pos, 1.8), "BAWK!");
                    }
                }
            }
        }
        self.apply(out);
        // Ends of the attempt.
        if self.phase != Phase::Play {
            return;
        }
        if self.count >= self.goal {
            self.win();
        } else if self.max_strikes > 0 && self.strikes >= self.max_strikes {
            self.lose("Too many mistakes!");
        } else if self.time_limit > 0.0 && self.clock <= 0.0 {
            if self.theme == Theme::Haunted {
                self.count = self.goal;
                self.win();
            } else if self.theme == Theme::Jewelry && self.count > 0 {
                self.win(); // you keep what you grabbed
            } else {
                self.lose("Time's up!");
            }
        } else if let St::Bowling { balls_left: 0, .. } = self.st {
            self.lose("Out of balls!");
        }
    }

    fn apply(&mut self, out: Out) {
        self.count += out.gain;
        self.strikes += out.strike;
        self.events.extend(out.ev);
    }

    fn win(&mut self) {
        self.phase = Phase::Won;
        let bonus = if self.theme == Theme::Casino {
            0
        } else {
            let spare = self.max_strikes.saturating_sub(self.strikes) * 50;
            let time = if self.time_limit > 0.0 && self.theme != Theme::Haunted { self.clock.max(0.0) as u32 * 5 } else { 0 };
            spare + time
        };
        if self.theme == Theme::Haunted {
            self.events.push(Event::ClearZombies);
        }
        if let St::Gallery { targets, .. } = &mut self.st {
            targets.clear();
        }
        self.events.push(Event::Won(WIN_POINTS + bonus));
    }

    fn lose(&mut self, why: &str) {
        self.phase = Phase::Lost(LOST_SECS);
        self.events.push(Event::Sfx(Sfx::Hurt, 0.6));
        self.events.push(Event::Say(format!("{why} {} failed. Again in 3...", self.title()), LOST_SECS));
    }

    // -------------------------------------------------------- input ---

    /// A hitscan shot from `origin` along `dir`. If it hits one of the activity's
    /// targets before `max_t`, the hit is applied and its distance returned.
    pub fn ray(&mut self, origin: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        if self.phase != Phase::Play {
            return None;
        }
        let mut out = Out::default();
        let mut best: Option<f32> = None;
        match &mut self.st {
            St::Gallery { targets, .. } => {
                let mut pick = None;
                for (i, tg) in targets.iter().enumerate() {
                    if tg.hit.is_some() {
                        continue;
                    }
                    let c = target_pos(tg);
                    if let Some(t) = collision::ray_sphere(origin, dir, c, 0.85) {
                        if t < max_t && best.is_none_or(|b| t < b) {
                            best = Some(t);
                            pick = Some(i);
                        }
                    }
                }
                if let Some(i) = pick {
                    let tg = &mut targets[i];
                    tg.hit = Some(0.0);
                    let at = target_pos(tg) + Vec3::new(0.0, 1.2, 0.0);
                    if tg.zombie {
                        out.gain += 1;
                        out.sfx(Sfx::Ding, 0.6);
                        out.pop(at, "BULLSEYE!");
                    } else {
                        out.strike += 1;
                        out.sfx(Sfx::Buzz, 0.7);
                        out.pop(at, "NOT THE CLOWN!");
                    }
                }
            }
            St::Bells { seq, show, timer, input, flash } => {
                let mut pick = None;
                for k in 0..4 {
                    if let Some(t) = collision::ray_sphere(origin, dir, bell_pos(k), 1.0) {
                        if t < max_t && best.is_none_or(|b| t < b) {
                            best = Some(t);
                            pick = Some(k);
                        }
                    }
                }
                if let (Some(k), None) = (pick, *show) {
                    flash[k] = 1.0;
                    if seq.get(*input) == Some(&k) {
                        out.sfx(bell_sfx(k), 0.9);
                        *input += 1;
                        if *input == seq.len() {
                            out.gain += 1;
                            out.sfx(Sfx::Ding, 0.6);
                            out.pop(bell_pos(1) + Vec3::new(0.0, 2.0, 2.0), "LOVELY!");
                            *seq = random_seq(seq.len() + 1);
                            *show = Some(0);
                            *timer = 1.6;
                        }
                    } else {
                        out.strike += 1;
                        out.sfx(Sfx::Buzz, 0.8);
                        out.pop(bell_pos(k) + Vec3::new(0.0, 1.8, 0.0), "WRONG BELL!");
                        out.say("Wrong bell! Listen again...", 2.0);
                        *show = Some(0);
                        *timer = 1.4;
                    }
                }
            }
            St::Balloons { balloons, .. } => {
                let mut pick = None;
                for (i, b) in balloons.iter().enumerate() {
                    if let Some(t) = collision::ray_sphere(origin, dir, balloon_pos(b), BALLOON_R) {
                        if t < max_t && best.is_none_or(|bt| t < bt) {
                            best = Some(t);
                            pick = Some(i);
                        }
                    }
                }
                if let Some(i) = pick {
                    let b = balloons.remove(i);
                    let at = balloon_pos(&b) + Vec3::new(0.0, 1.0, 0.0);
                    if b.bomb {
                        out.strike += 1;
                        out.sfx(Sfx::Boom, 0.5);
                        out.ev.push(Event::Shake(0.35));
                        out.pop(at, "BANG! NOT THAT ONE!");
                    } else {
                        out.gain += 1;
                        out.sfx(Sfx::Pop, 0.8);
                        out.pop(at, "POP!");
                    }
                }
            }
            St::Glitches { spots, .. } => {
                let near = |g: &Glitch| collision::ray_sphere(origin, dir, g.pos(), GLITCH_R).filter(|t| *t < max_t);
                let pick = (0..spots.len()).filter_map(|i| near(&spots[i]).map(|t| (i, t))).min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((i, t)) = pick {
                    best = Some(t);
                    let g = spots.swap_remove(i);
                    out.gain += 1;
                    out.sfx(Sfx::Ding, 0.7);
                    out.pop(g.pos(), "FIXED!");
                }
            }
            _ => {}
        }
        self.apply(out);
        best
    }

    /// Left click when `wants_click` (bowling: roll the ball).
    pub fn click(&mut self, pos: Vec2, yaw: f32) {
        let ready = self.phase == Phase::Play;
        let St::Bowling { ball, settle, .. } = &mut self.st else { return };
        if !ready || ball.is_some() || *settle > 0.0 {
            return;
        }
        let l = pos - CENTRE;
        if l.x > interior::FOUL_X - 0.2 {
            return;
        }
        if l.x < interior::FOUL_X - 6.0 || l.y.abs() > 4.0 {
            self.events.push(Event::Say("Step up to the lane: stand right behind the rail.".to_owned(), 2.0));
            return;
        }
        let aim = angle_diff(yaw, 0.0).clamp(-0.1, 0.1);
        let start = local(interior::FOUL_X + 0.6, l.y.clamp(-interior::LANE_HALF + 0.4, interior::LANE_HALF - 0.4));
        *ball = Some(Ball { pos: start, vel: Vec2::from_yaw(aim) * 15.0, gutter: false, spin: 0.0 });
        self.events.push(Event::Sfx(Sfx::Board, 0.6));
    }

    /// Share of the building's loot you got away with.
    pub fn haul(&self) -> f32 {
        if self.theme == Theme::Jewelry { self.count as f32 / self.goal as f32 } else { 1.0 }
    }

    /// The jewel case within reach.
    fn case_at(&self, pos: Vec2) -> Option<usize> {
        let St::Jewels { smashed } = &self.st else { return None };
        let d = |i: usize| local(interior::JEWEL_CASES[i].0, interior::JEWEL_CASES[i].1).dist(pos);
        (0..smashed.len()).filter(|i| d(*i) < 2.6).min_by(|a, b| d(*a).total_cmp(&d(*b)))
    }
    fn smashed(&self, i: usize) -> bool {
        matches!(&self.st, St::Jewels { smashed } if smashed[i])
    }

    /// What E would do here (shown as the on-screen prompt).
    pub fn prompt(&self, pos: Vec2) -> Option<String> {
        if self.phase != Phase::Play {
            return None;
        }
        if let Some(i) = self.case_at(pos) {
            return (!self.smashed(i)).then(|| "E: Smash!".to_owned());
        }
        let St::Barista { order, cup, .. } = &self.st else { return None };
        let (name, steps) = RECIPES[*order];
        if pos.dist(serve_spot()) < 3.2 {
            return Some(if cup.len() == steps.len() { format!("E: Serve the {name}") } else { format!("The customer wants a {name}. Make it first!") });
        }
        for i in 0..STATIONS.len() {
            if pos.dist(station_spot(i)) < 2.6 {
                return Some(if cup.len() == steps.len() { "Cup's ready: serve it at the counter".to_owned() } else { format!("E: Add {}", STATIONS[i]) });
            }
        }
        None
    }

    /// E pressed (not at the exit). Returns true if the activity used it.
    pub fn interact(&mut self, pos: Vec2) -> bool {
        if self.phase != Phase::Play {
            return false;
        }
        let mut out = Out::default();
        if let Some(i) = self.case_at(pos) {
            if let St::Jewels { smashed } = &mut self.st {
                if !smashed[i] {
                    smashed[i] = true;
                    out.gain += 1;
                    out.sfx(Sfx::Pins, 0.8);
                    let (x, z) = interior::JEWEL_CASES[i];
                    out.pop(Vec3::from_xz(local(x, z), 2.2), ["SMASH!", "BLING!", "CRASH!"][i % 3]);
                }
            }
            self.apply(out);
            return true;
        }
        let used = {
            let St::Barista { order, cup, patience, patience_max } = &mut self.st else { return false };
            let (name, steps) = RECIPES[*order];
            if pos.dist(serve_spot()) < 3.2 {
                if cup.len() == steps.len() {
                    out.gain += 1;
                    out.sfx(Sfx::Pickup, 0.8);
                    out.pop(Vec3::from_xz(CENTRE + interior::COFFEE_COUNTER, 2.6), "BIG TIP!");
                    cup.clear();
                    *order = next_order(*order);
                    *patience_max = (*patience_max - 3.0).max(18.0);
                    *patience = *patience_max;
                    out.say(format!("Next customer: one {}, please!", RECIPES[*order].0), 3.0);
                }
                true
            } else if let Some(i) = (0..STATIONS.len()).find(|i| pos.dist(station_spot(*i)) < 2.6) {
                if cup.len() < steps.len() {
                    if steps[cup.len()] == i {
                        cup.push(i);
                        out.sfx(Sfx::Ding, 0.6);
                        if cup.len() == steps.len() {
                            out.say(format!("{name} ready! Serve it at the counter."), 2.5);
                        }
                    } else {
                        out.strike += 1;
                        out.sfx(Sfx::Buzz, 0.7);
                        out.pop(Vec3::from_xz(station_spot(i), 2.6), "WRONG! CUP TOSSED");
                        cup.clear();
                    }
                }
                true
            } else {
                false
            }
        };
        self.apply(out);
        used
    }

    // -------------------------------------------------------- HUD ---

    /// One status line: progress, clock and mistakes.
    pub fn status(&self) -> String {
        let unit = match self.theme {
            Theme::Casino => "vault",
            Theme::Club => "steps",
            Theme::Arcade => "targets",
            Theme::Coffee => "drinks served",
            Theme::Bowling => "pins",
            Theme::SkatePark => "tokens",
            Theme::Bank => "vault",
            Theme::Donut => "donuts",
            Theme::Chapel => "rounds",
            Theme::Balloon => "balloons",
            Theme::Haunted => "seconds survived",
            Theme::PetShop => "chickens",
            Theme::Museum => "clown",
            Theme::Jewelry => "cases",
            Theme::Sphere => "glitches",
        };
        if let St::Heist { crack, alarm } = &self.st {
            return match alarm {
                Some(left) => format!("GET OUT!    LOCKDOWN IN {:.0}", left.max(0.0).ceil()),
                None => format!("Crack the vault    {:.0}%", (crack / CRACK_SECS * 100.0).min(100.0)),
            };
        }
        if let St::Museum { got, .. } = &self.st {
            let what = if *got { "Sneak it to the EXIT!" } else { "Reach the golden clown" };
            return format!("{what}    SPOTTED {}/{}", self.strikes, self.max_strikes);
        }
        let mut s = if self.theme == Theme::Bank { "Reach the vault".to_owned() } else { format!("{} / {} {unit}", self.count.min(self.goal), self.goal) };
        if self.time_limit > 0.0 {
            s += &format!("    TIME {:.0}", self.clock.max(0.0).ceil());
        }
        if self.max_strikes > 0 {
            s += &format!("    MISSES {}/{}", self.strikes, self.max_strikes);
        }
        match &self.st {
            St::Bowling { balls_left, .. } => s += &format!("    BALLS LEFT {balls_left}"),
            St::Dance { beat, .. } => s += &format!("    BEAT {:.1}", beat.max(0.0)),
            _ => {}
        }
        s
    }

    /// Extra lines for activities that need them (the coffee order).
    pub fn detail(&self) -> Option<String> {
        match &self.st {
            St::Barista { order, cup, patience, .. } => {
                let (name, steps) = RECIPES[*order];
                let list: Vec<String> = steps.iter().enumerate().map(|(i, s)| if i < cup.len() { format!("[x] {}", STATIONS[*s]) } else { format!("[ ] {}", STATIONS[*s]) }).collect();
                Some(format!("ORDER: {name}  ({:.0}s)   {}", patience.max(0.0), list.join("  ")))
            }
            St::Bells { show: Some(_), .. } => Some("Listen...".to_owned()),
            St::Bells { seq, input, show: None, .. } => Some(format!("Bell {} of {}", input + 1, seq.len())),
            _ => None,
        }
    }
}

// ----------------------------------------------------------- helpers ---

fn next_tile(cur: (i32, i32)) -> (i32, i32) {
    for _ in 0..50 {
        let t = ((rand_range(0.0, DANCE_NX as f32) as i32).min(DANCE_NX - 1), (rand_range(0.0, DANCE_NZ as f32) as i32).min(DANCE_NZ - 1));
        let d = (t.0 - cur.0).abs().max((t.1 - cur.1).abs());
        if (1..=3).contains(&d) {
            return t;
        }
    }
    ((cur.0 + 2) % DANCE_NX, cur.1)
}

fn next_order(cur: usize) -> usize {
    for _ in 0..10 {
        let o = (rand_range(0.0, RECIPES.len() as f32) as usize).min(RECIPES.len() - 1);
        if o != cur {
            return o;
        }
    }
    (cur + 1) % RECIPES.len()
}

fn guards() -> Vec<Guard> {
    interior::GUARD_LANES.iter().map(|(x, a, b)| Guard::new(*x, *a, *b)).collect()
}

/// Ten pins in a triangle, head pin first.
fn rack() -> Vec<Pin> {
    let mut v = Vec::new();
    for row in 0..4 {
        for i in 0..=row {
            let z = (i as f32 - row as f32 * 0.5) * 0.62;
            let x = interior::HEAD_PIN_X + row as f32 * 0.55;
            v.push(Pin { pos: local(x, z), vel: Vec2::ZERO, down: false, fall_yaw: 0.0, fall: 0.0 });
        }
    }
    v
}

/// The bank's beams, from the entrance to the vault.
fn lasers() -> Vec<Beam> {
    let full = |x: f32, low: bool, blink: Option<(f32, f32, f32)>| Beam { x, z0: -BEAM_W, z1: BEAM_W, low, blink, slide: None, half: 0, gap: 0.0, on: true };
    let gapped = |x: f32, gap: f32, slide: Option<(f32, f32)>| {
        [-1i8, 1].map(|h| Beam { x, z0: -BEAM_W, z1: BEAM_W, low: false, blink: None, slide, half: h, gap, on: true })
    };
    let mut v = Vec::new();
    v.extend(gapped(-20.0, rand_range(-12.0, 12.0), None));
    v.push(full(-13.0, true, None));
    v.extend(gapped(-6.0, 0.0, Some((12.0, 0.7))));
    v.push(full(1.0, false, Some((1.7, 1.3, 0.0))));
    v.push(full(8.0, true, None));
    v.extend(gapped(11.0, rand_range(-12.0, 12.0), None));
    v.extend(gapped(17.0, 0.0, Some((13.0, 1.1))));
    v.push(full(23.0, false, Some((1.2, 1.1, 1.0))));
    v.push(full(26.0, true, Some((1.0, 1.0, 0.5))));
    for b in v.iter_mut() {
        update_beam(b, 0.0);
    }
    v
}

fn update_beam(b: &mut Beam, t: f32) {
    if let Some((on, off, ph)) = b.blink {
        let k = (t + ph) % (on + off);
        b.on = k < on;
    }
    let g = match b.slide {
        Some((amp, speed)) => amp * (t * speed).dsin(),
        None => b.gap,
    };
    match b.half {
        -1 => {
            b.z0 = -BEAM_W;
            b.z1 = g - GAP;
        }
        1 => {
            b.z0 = g + GAP;
            b.z1 = BEAM_W;
        }
        _ => {}
    }
}

fn random_seq(n: usize) -> Vec<usize> {
    let mut v: Vec<usize> = Vec::new();
    while v.len() < n {
        let k = (rand_range(0.0, 4.0) as usize).min(3);
        // No bell three times in a row (too easy to lose count).
        if v.len() >= 2 && v[v.len() - 1] == k && v[v.len() - 2] == k {
            continue;
        }
        v.push(k);
    }
    v
}

pub fn bell_sfx(k: usize) -> Sfx {
    [Sfx::Bell1, Sfx::Bell2, Sfx::Bell3, Sfx::Bell4][k.min(3)]
}

pub fn target_pos(tg: &Target) -> Vec3 {
    Vec3::new(CENTRE.x + RAIL_X[tg.rail], RAIL_Y[tg.rail], CENTRE.y + tg.z)
}

pub fn balloon_pos(b: &Balloon) -> Vec3 {
    Vec3::new(b.pos.x + 0.3 * b.sway.dsin(), b.y, b.pos.y + 0.3 * (b.sway * 0.7).dcos())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solids(theme: Theme) -> Vec<Obb> {
        interior::build(theme).solids
    }
    fn ctx(pos: Vec2) -> Ctx {
        Ctx { pos, hop: 0.0, dt: 1.0 / 60.0, zombies_left: 0, hidden: false }
    }
    fn start(theme: Theme) -> Activity {
        let mut a = Activity::new(theme, &solids(theme));
        for _ in 0..(READY_SECS * 60.0) as usize + 2 {
            a.update(&ctx(local(-theme.half().x + 4.0, 0.0)));
        }
        assert_eq!(a.phase, Phase::Play, "{theme:?}");
        a
    }
    fn won_points(a: &Activity) -> Option<u32> {
        a.events.iter().find_map(|e| if let Event::Won(p) = e { Some(*p) } else { None })
    }

    #[test]
    fn every_theme_has_its_own_activity() {
        let titles: std::collections::HashSet<&str> = Theme::ALL.iter().map(|t| Activity::new(*t, &solids(*t)).title()).collect();
        assert_eq!(titles.len(), Theme::ALL.len());
    }

    #[test]
    fn casino_cracks_the_vault_then_wins_at_the_exit_or_locks_down() {
        let vault = CENTRE + interior::CASINO_VAULT;
        let exit = local(-Theme::Casino.half().x + 1.2, 0.0);
        let cracked = || {
            let mut a = Activity::new(Theme::Casino, &solids(Theme::Casino));
            a.update(&ctx(exit));
            assert!(!a.won(), "nothing to escape with yet");
            for _ in 0..(CRACK_SECS * 60.0) as usize + 2 {
                a.update(&ctx(vault));
            }
            assert_eq!(a.events.iter().filter(|e| **e == Event::Alarm).count(), 1);
            a
        };
        let mut a = cracked();
        a.update(&ctx(exit));
        assert!(a.won() && won_points(&a).is_some());
        let mut a = cracked();
        for _ in 0..(LOCKDOWN_SECS * 60.0) as usize + 2 {
            a.update(&ctx(vault));
        }
        assert!(matches!(a.phase, Phase::Lost(_)));
    }

    #[test]
    fn dance_steps_on_the_lit_tile_win() {
        let mut a = start(Theme::Club);
        for _ in 0..12 {
            let St::Dance { tile, .. } = a.st else { panic!() };
            a.update(&ctx(CENTRE + dance_tile_local(tile.0, tile.1)));
        }
        assert!(a.won(), "count {}", a.count);
        assert!(won_points(&a).is_some());
    }

    #[test]
    fn dance_missing_three_beats_loses_and_restarts() {
        let mut a = start(Theme::Club);
        for _ in 0..(12 * 60) {
            a.update(&ctx(local(-25.0, 17.0))); // nowhere near the floor
        }
        assert!(matches!(a.phase, Phase::Lost(_) | Phase::Ready(_)), "{:?}", a.phase);
        for _ in 0..(8 * 60) {
            a.update(&ctx(local(-25.0, 17.0)));
        }
        assert!(a.strikes < 3, "a new attempt starts fresh");
    }

    #[test]
    fn gallery_shots_hit_zombie_targets_and_clowns_count_as_misses() {
        let mut a = start(Theme::Arcade);
        let eye = Vec3::new(CENTRE.x + 2.0, 1.55, CENTRE.y);
        let mut clowns = 0;
        for _ in 0..(44 * 60) {
            a.update(&ctx(local(2.0, 0.0)));
            if a.phase != Phase::Play {
                break;
            }
            // Only ever shoot the nearest standing target, so nothing is in the way.
            let St::Gallery { targets, .. } = &a.st else { panic!() };
            let near = targets
                .iter()
                .filter(|t| t.hit.is_none() && t.z.abs() < 12.0)
                .min_by(|p, q| (target_pos(p) - eye).len().partial_cmp(&(target_pos(q) - eye).len()).unwrap())
                .copied();
            // ...and not while another one is sliding past it.
            let alone = |t: &Target| targets.iter().filter(|o| o.hit.is_none() && (target_pos(o) - target_pos(t)).len() < 2.0).count() == 1;
            if let Some(tg) = near.filter(|t| alone(t) && (t.zombie || clowns < 1)) {
                let (count, strikes) = (a.count, a.strikes);
                let dir = (target_pos(&tg) - eye).norm();
                assert!(a.ray(eye, dir, 80.0).is_some());
                if tg.zombie {
                    assert_eq!((a.count, a.strikes), (count + 1, strikes));
                } else {
                    clowns += 1;
                    assert_eq!((a.count, a.strikes), (count, strikes + 1));
                }
            }
        }
        assert!(a.won(), "15 zombie targets in time: {} hit", a.count);
    }

    #[test]
    fn barista_follows_the_recipe_and_serves() {
        let mut a = start(Theme::Coffee);
        for _ in 0..5 {
            let St::Barista { order, .. } = a.st else { panic!() };
            for s in RECIPES[order].1 {
                assert!(a.prompt(station_spot(*s)).is_some_and(|p| p.contains(STATIONS[*s])));
                assert!(a.interact(station_spot(*s)));
            }
            assert!(a.prompt(serve_spot()).is_some_and(|p| p.contains("Serve")));
            assert!(a.interact(serve_spot()));
            a.update(&ctx(serve_spot()));
        }
        assert!(a.won(), "served {}", a.count);
        // A wrong station is a strike and tosses the cup.
        let mut b = start(Theme::Coffee);
        let St::Barista { order, .. } = b.st else { panic!() };
        let wrong = (RECIPES[order].1[0] + 1) % 4;
        b.interact(station_spot(wrong));
        assert_eq!(b.strikes, 1);
    }

    #[test]
    fn a_straight_bowl_knocks_down_pins_and_gutters_score_nothing() {
        let mut a = start(Theme::Bowling);
        let at = local(interior::FOUL_X - 1.5, 0.0);
        a.click(at, 0.0);
        for _ in 0..(5 * 60) {
            a.update(&ctx(at));
        }
        assert!(a.count >= 6, "a centred roll knocks most pins: {}", a.count);
        let St::Bowling { balls_left, ref pins, .. } = a.st else { panic!() };
        assert_eq!(balls_left, 4);
        assert!(pins.iter().all(|p| !p.down), "re-racked");
        let before = a.count;
        a.click(local(interior::FOUL_X - 1.5, 1.4), 0.1); // drifts into the gutter
        for _ in 0..(5 * 60) {
            a.update(&ctx(at));
        }
        assert_eq!(a.count, before, "gutter ball");
        // Clicking from far away doesn't roll.
        a.click(local(-30.0, 0.0), 0.0);
        let St::Bowling { ball, .. } = &a.st else { panic!() };
        assert!(ball.is_none());
    }

    #[test]
    fn tokens_are_reachable_and_collected() {
        let mut a = start(Theme::SkatePark);
        let St::Tokens { tokens } = a.st.clone() else { panic!() };
        for (p, _) in &tokens {
            assert!(a.solids.iter().all(|o| o.push_out(*p, 0.6).is_none()), "token inside a solid");
            a.update(&ctx(*p));
        }
        assert!(a.won());
    }

    #[test]
    fn lasers_send_you_back_and_the_vault_wins() {
        let mut a = start(Theme::Bank);
        // Walk straight down the middle: some beam catches you.
        let mut sent_back = false;
        let mut x = -26.0;
        for _ in 0..(10 * 60) {
            x += 7.0 / 60.0;
            a.update(&ctx(local(x, 0.0)));
            if a.events.iter().any(|e| matches!(e, Event::MoveTo(_))) {
                sent_back = true;
                break;
            }
        }
        assert!(sent_back && a.strikes == 1);
        a.update(&ctx(local(VAULT_X + 1.0, 0.0)));
        assert!(a.won());
    }

    #[test]
    fn low_beams_can_be_hopped() {
        let mut a = start(Theme::Bank);
        let mut c = ctx(local(-13.0, 0.0));
        c.hop = 0.5;
        a.update(&c);
        assert_eq!(a.strikes, 0);
        c.hop = 0.0;
        a.update(&c);
        assert_eq!(a.strikes, 1);
    }

    #[test]
    fn donuts_are_caught_underneath() {
        let mut a = start(Theme::Donut);
        for _ in 0..(120 * 60) {
            let St::Donuts { donuts, .. } = &a.st else { panic!() };
            let target = donuts.iter().filter(|d| !d.burnt).min_by(|p, q| p.y.partial_cmp(&q.y).unwrap()).map(|d| d.pos);
            let pos = target.unwrap_or(local(-24.0, -16.0));
            a.update(&ctx(pos));
            if a.phase != Phase::Play {
                break;
            }
        }
        assert!(a.won(), "caught {} strikes {}", a.count, a.strikes);
    }

    #[test]
    fn bells_must_be_shot_in_order() {
        let mut a = start(Theme::Chapel);
        let eye = Vec3::new(CENTRE.x - 15.0, 1.55, CENTRE.y);
        for round in 0..4 {
            // Wait for the show to end.
            for _ in 0..(10 * 60) {
                a.update(&ctx(local(-15.0, 0.0)));
                if let St::Bells { show: None, .. } = a.st {
                    break;
                }
            }
            let St::Bells { seq, .. } = a.st.clone() else { panic!() };
            assert_eq!(seq.len(), 3 + round);
            for k in seq {
                let dir = (bell_pos(k) - eye).norm();
                assert!(a.ray(eye, dir, 80.0).is_some());
            }
            a.update(&ctx(local(-15.0, 0.0)));
        }
        assert!(a.won(), "rounds {}", a.count);
    }

    #[test]
    fn balloons_pop_and_bombs_hurt() {
        let mut a = start(Theme::Balloon);
        let eye = Vec3::new(CENTRE.x - 20.0, 1.55, CENTRE.y);
        for _ in 0..(90 * 60) {
            a.update(&ctx(local(-20.0, 0.0)));
            let St::Balloons { balloons, .. } = &a.st else { panic!() };
            if let Some(b) = balloons.iter().find(|b| !b.bomb) {
                let dir = (balloon_pos(b) - eye).norm();
                a.ray(eye, dir, 80.0);
            }
            if a.phase != Phase::Play {
                break;
            }
        }
        assert!(a.won(), "popped {} strikes {}", a.count, a.strikes);
    }

    #[test]
    fn haunted_hotel_spawns_zombies_and_sunrise_wins() {
        let mut a = start(Theme::Haunted);
        let mut spawned = 0;
        for _ in 0..(46 * 60) {
            a.update(&ctx(local(-20.0, 0.0)));
            spawned += a.events.drain(..).filter(|e| matches!(e, Event::SpawnZombie(_))).count();
            if a.won() {
                break;
            }
        }
        assert!(spawned >= 10, "spawned {spawned}");
        assert!(a.won());
    }

    #[test]
    fn chickens_run_away_but_can_be_cornered() {
        let mut a = start(Theme::PetShop);
        // Chase the nearest chicken at skating speed.
        let mut pos = local(-20.0, 0.0);
        for _ in 0..(60 * 60) {
            let St::Chickens { birds } = &a.st else { panic!() };
            let Some(b) = birds.iter().filter(|b| !b.caught).min_by(|p, q| p.pos.dist(pos).partial_cmp(&q.pos.dist(pos)).unwrap()) else { break };
            let d = b.pos - pos;
            pos += d.norm() * (8.0f32 / 60.0).min(d.len());
            a.update(&ctx(pos));
            if a.phase != Phase::Play {
                break;
            }
        }
        assert!(a.won(), "caught {}", a.count);
        // They do run: a bird next to you moves away.
        let mut b = start(Theme::PetShop);
        let St::Chickens { birds } = &b.st else { panic!() };
        let p0 = birds[0].pos;
        let me = p0 - Vec2::new(3.0, 0.0);
        for _ in 0..30 {
            b.update(&ctx(me));
        }
        let St::Chickens { birds } = &b.st else { panic!() };
        assert!(birds[0].caught || birds[0].pos.dist(me) > 3.0);
    }

    #[test]
    fn museum_guards_catch_you_in_the_open_but_not_in_smoke() {
        let mut a = start(Theme::Museum);
        let St::Museum { guards, .. } = &a.st else { panic!() };
        let g = guards[0];
        let front = g.pos + Vec2::from_yaw(g.yaw) * 5.0;
        for _ in 0..40 {
            a.update(&Ctx { hidden: true, ..ctx(front) });
        }
        assert_eq!(a.strikes, 0, "smoke hides you");
        for _ in 0..35 {
            a.update(&ctx(front));
        }
        assert_eq!(a.strikes, 1);
        assert!(a.events.iter().any(|e| matches!(e, Event::MoveTo(_))));
        // Take it and get out.
        a.update(&ctx(CENTRE + interior::STATUE - Vec2::new(1.5, 0.0)));
        assert!(matches!(a.st, St::Museum { got: true, .. }));
        a.update(&ctx(local(-33.0, 0.0)));
        assert!(won_points(&a).is_some());
    }

    /// Flood-fill every place you could be, second by second, without ever being
    /// in a guard's sight: there must be a clean way to the statue and back.
    #[test]
    fn the_museum_can_be_robbed_without_being_seen() {
        let sol = solids(Theme::Museum);
        let (nx, nz) = (67usize, 43usize);
        let at = |i: usize| local((i % nx) as f32 - 33.0, (i / nx) as f32 - 21.0);
        let free: Vec<bool> = (0..nx * nz).map(|i| sol.iter().all(|o| o.push_out(at(i), 0.5).is_none())).collect();
        let nearest = |p: Vec2| (0..nx * nz).filter(|i| free[*i]).min_by(|a, b| at(*a).dist(p).total_cmp(&at(*b).dist(p))).unwrap();
        let mut gs = guards();
        let mut start = nearest(CENTRE + LASER_START);
        for goal in [nearest(CENTRE + interior::STATUE - Vec2::new(2.0, 0.0)), nearest(local(-31.0, 0.0))] {
            let mut here = vec![false; nx * nz];
            here[start] = true;
            let mut steps = 0;
            while !here[goal] {
                steps += 1;
                assert!(steps < 600, "no clean route");
                // One metre every 0.2 s: 5 m/s, an easy pace with a light bag.
                gs.iter_mut().for_each(|g| (0..12).for_each(|_| g.walk(1.0 / 60.0)));
                here = (0..nx * nz)
                    .map(|i| {
                        let (x, z) = (i % nx, i / nx);
                        let near = here[i] || (x > 0 && here[i - 1]) || (x + 1 < nx && here[i + 1]) || (z > 0 && here[i - nx]) || (z + 1 < nz && here[i + nx]);
                        near && free[i] && gs.iter().all(|g| !g.sees(at(i), &sol))
                    })
                    .collect();
            }
            start = goal;
        }
    }

    #[test]
    fn smash_and_grab_pays_for_what_you_smash() {
        let mut a = start(Theme::Jewelry);
        for (x, z) in interior::JEWEL_CASES.into_iter().take(7) {
            let p = local(x - 1.6, z);
            assert!(a.prompt(p).is_some());
            assert!(a.interact(p));
            assert!(a.prompt(p).is_none(), "already smashed");
        }
        for _ in 0..(21 * 60) {
            a.update(&ctx(local(-20.0, 0.0)));
        }
        assert!(won_points(&a).is_some());
        assert_eq!(a.haul(), 0.5);
        let mut b = start(Theme::Jewelry);
        for _ in 0..(20 * 60 + 5) {
            b.update(&ctx(local(-20.0, 0.0)));
        }
        assert!(matches!(b.phase, Phase::Lost(_)), "empty-handed");
    }

    #[test]
    fn harder_games_are_faster_and_less_forgiving() {
        let make = |t: Theme, d| Activity::new(t, &solids(t)).tuned(d);
        for t in Theme::ALL {
            let (e, n, h) = (make(t, Difficulty::Easy), make(t, Difficulty::Normal), make(t, Difficulty::Hard));
            let plain = Activity::new(t, &solids(t));
            assert_eq!((n.time_limit, n.max_strikes, n.phase), (plain.time_limit, plain.max_strikes, plain.phase), "{t:?}: normal is untouched");
            assert!(e.goal == n.goal && n.goal == h.goal && e.pace < n.pace && n.pace < h.pace);
            if n.max_strikes > 0 {
                assert!(e.max_strikes > n.max_strikes && n.max_strikes > h.max_strikes && h.max_strikes > 0, "{t:?}");
            } else {
                assert!(e.max_strikes == 0 && h.max_strikes == 0, "{t:?}: mistakes still don't count");
            }
            if n.time_limit > 0.0 && t != Theme::Haunted {
                assert!(e.clock > n.clock && n.clock > h.clock, "{t:?}");
            }
        }
    }
}

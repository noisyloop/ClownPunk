//! Replays: the recording of a run, its file format, and checking one.
//!
//! A replay holds the seed, the starting loadout and what the player pressed in
//! every tick, but never what happened. Checking it means playing it again and
//! seeing whether the same score and the same fingerprint come out.
//!
//! A replay file may come from a stranger, so `decode` trusts nothing in it.
//!
//! The file (little-endian):
//!
//! | Bytes | What |
//! |---|---|
//! | 4 | `CPRP` |
//! | 1, 2 | format version, simulation version |
//! | 1 + n | game version, as text |
//! | 8 | seed |
//! | 1, 7, 4, 1 | difficulty, upgrades, gadgets, job |
//! | 4, 8 | claimed score, claimed fingerprint |
//! | 4 | number of ticks |
//! | rest | the ticks, see `encode_ticks` |
use crate::config::{GADGET_MAX, UPGRADES};
use crate::heist::{Difficulty, Job};
use crate::platform::Input;
use crate::save::Save;
use crate::state::record::Digest;
use crate::state::{Game, Mode};

const MAGIC: &[u8; 4] = b"CPRP";
const FORMAT: u8 = 1;
/// Raise this whenever the same inputs could give a different run: any change to
/// the rules, the numbers in `config.rs`, the world or the order of random numbers.
/// The test `runs_are_the_same_on_every_computer` fails when that happens.
pub const SIM_VERSION: u16 = 1;
/// Two hours of play.
pub const MAX_TICKS: u32 = 2 * 60 * 60 * 60;
pub const MAX_BYTES: usize = 4 << 20;
/// Mouse movement is kept in sixteenths of a pixel.
const LOOK_STEPS: f32 = 16.0;

// ---------------------------------------------------------------- ticks ---

/// What the player did in one tick, in exactly the detail the simulation sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tick {
    buttons: u16,
    look: [i16; 2],
    weapon: u8,
    step: i8,
}

const BUTTONS: u32 = 14;
const MAX_WEAPON: u8 = 9;
const MAX_STEP: i8 = 3;

impl Tick {
    pub fn of(i: &Input) -> Tick {
        let held = [i.forward, i.back, i.left, i.right, i.jump, i.interact, i.exit_car, i.shoot, i.fire_held, i.turbo, i.up, i.down, i.laser, i.drone];
        // `as` turns NaN into 0 and cuts anything too big.
        let look = |v: f32| ((v * LOOK_STEPS).round() as i16).max(-i16::MAX);
        Tick {
            buttons: held.iter().enumerate().fold(0, |b, (k, on)| b | (*on as u16) << k),
            look: [look(i.look_dx), look(i.look_dy)],
            weapon: if i.weapon <= MAX_WEAPON { i.weapon } else { 0 },
            step: i.weapon_step.clamp(-MAX_STEP, MAX_STEP),
        }
    }

    /// The game always plays *this*, live and in a replay, so rounding can't differ.
    pub fn input(self) -> Input {
        let on = |k: u32| self.buttons >> k & 1 == 1;
        Input {
            forward: on(0),
            back: on(1),
            left: on(2),
            right: on(3),
            jump: on(4),
            interact: on(5),
            exit_car: on(6),
            shoot: on(7),
            fire_held: on(8),
            turbo: on(9),
            up: on(10),
            down: on(11),
            laser: on(12),
            drone: on(13),
            weapon: self.weapon,
            weapon_step: self.step,
            look_dx: self.look[0] as f32 / LOOK_STEPS,
            look_dy: self.look[1] as f32 / LOOK_STEPS,
            ..Input::default()
        }
    }

    pub fn bits(self) -> u64 {
        self.buttons as u64 | (self.look[0] as u16 as u64) << 16 | (self.look[1] as u16 as u64) << 32 | (self.weapon as u64) << 48 | (self.step as u8 as u64) << 56
    }
}

// --------------------------------------------------------------- replay ---

/// Everything a run starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub seed: u64,
    pub difficulty: Difficulty,
    pub upgrades: [u32; 7],
    pub gadgets: [u32; 4],
    pub job: Job,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    pub game_version: String,
    pub start: Start,
    pub ticks: Vec<Tick>,
    /// What the file claims. Checking works both out again.
    pub score: u32,
    pub digest: u64,
}

/// Records a run while it is played.
pub struct Recorder {
    pub start: Start,
    pub ticks: Vec<Tick>,
    pub digest: Digest,
}

impl Recorder {
    pub fn new(start: Start) -> Recorder {
        let mut digest = Digest::default();
        digest.add(start.seed);
        let small = [start.difficulty as u32, start.job as u32];
        small.iter().chain(&start.upgrades).chain(&start.gadgets).for_each(|v| digest.add(*v as u64));
        Recorder { start, ticks: Vec::new(), digest }
    }
    pub fn finish(self, score: u32) -> Replay {
        Replay { game_version: env!("CARGO_PKG_VERSION").to_owned(), start: self.start, ticks: self.ticks, score, digest: self.digest.0 }
    }
}

// --------------------------------------------------------------- format ---

/// Why a file isn't a replay we can play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad {
    Version,
    Invalid(&'static str),
}

const CHANGED: u8 = 1; // the held buttons follow
const LOOK: u8 = 2; // mouse movement follows
const EXTRA: u8 = 4; // weapon key and wheel follow

/// Most ticks hold the same buttons as the one before. So: one byte for up to 32
/// ticks where nothing happens, and otherwise a byte saying what follows.
fn encode_ticks(ticks: &[Tick], out: &mut Vec<u8>) {
    let mut held = 0u16;
    let mut k = 0;
    while k < ticks.len() {
        let t = ticks[k];
        let quiet = Tick { buttons: held, ..Tick::default() };
        let run = ticks[k..].iter().take(32).take_while(|t| **t == quiet).count();
        if run > 0 {
            out.push((run as u8 - 1) << 3);
            k += run;
            continue;
        }
        let head = out.len();
        out.push(0);
        if t.buttons != held {
            out[head] |= CHANGED;
            out.extend(t.buttons.to_le_bytes());
            held = t.buttons;
        }
        if t.look != [0, 0] {
            out[head] |= LOOK;
            for v in t.look {
                // Small numbers of either sign become small codes: 0, -1, 1, -2, 2...
                let mut z = ((v << 1) ^ (v >> 15)) as u16;
                while z >= 0x80 {
                    out.push(z as u8 | 0x80);
                    z >>= 7;
                }
                out.push(z as u8);
            }
        }
        if (t.weapon, t.step) != (0, 0) {
            out[head] |= EXTRA;
            out.push(t.weapon | ((t.step + 8) as u8) << 4);
        }
        k += 1;
    }
}

pub fn encode(r: &Replay) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + r.ticks.len() * 4);
    out.extend(MAGIC);
    out.push(FORMAT);
    out.extend(SIM_VERSION.to_le_bytes());
    out.push(r.game_version.len() as u8);
    out.extend(r.game_version.as_bytes());
    let s = &r.start;
    out.extend(s.seed.to_le_bytes());
    out.push(s.difficulty as u8);
    out.extend(s.upgrades.iter().chain(&s.gadgets).map(|v| *v as u8));
    out.push(s.job as u8);
    out.extend(r.score.to_le_bytes());
    out.extend(r.digest.to_le_bytes());
    out.extend((r.ticks.len() as u32).to_le_bytes());
    encode_ticks(&r.ticks, &mut out);
    out
}

/// Reads a file front to back. Every read can fail, and none can run past the end.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Bad> {
        let (a, rest) = self.0.split_first_chunk::<N>().ok_or(Bad::Invalid("the file is cut off"))?;
        self.0 = rest;
        Ok(*a)
    }
    fn byte(&mut self) -> Result<u8, Bad> {
        Ok(self.take::<1>()?[0])
    }
    fn look(&mut self) -> Result<i16, Bad> {
        let mut z = 0u32;
        for k in 0..3 {
            let b = self.byte()?;
            z |= ((b & 0x7f) as u32) << (7 * k);
            if b < 0x80 {
                break;
            }
        }
        // 65535 would be -32768, which `Tick::of` never makes.
        let z = u16::try_from(z).ok().filter(|z| *z != u16::MAX).ok_or(Bad::Invalid("impossible mouse movement"))?;
        Ok((z >> 1) as i16 ^ -((z & 1) as i16))
    }
}

fn check(ok: bool, why: &'static str) -> Result<(), Bad> {
    if ok {
        Ok(())
    } else {
        Err(Bad::Invalid(why))
    }
}

pub fn decode(bytes: &[u8]) -> Result<Replay, Bad> {
    check(bytes.len() <= MAX_BYTES, "the file is too big")?;
    let mut f = Reader(bytes);
    check(f.take::<4>()? == *MAGIC, "not a ClownPunk replay")?;
    if f.byte()? != FORMAT || u16::from_le_bytes(f.take()?) != SIM_VERSION {
        return Err(Bad::Version);
    }
    let len = f.byte()? as usize;
    check((1..=16).contains(&len), "impossible game version")?;
    let mut game_version = String::new();
    for _ in 0..len {
        let c = f.byte()? as char;
        // It gets printed, so nothing that could steer a terminal.
        check(c.is_ascii_alphanumeric() || ".-+".contains(c), "impossible game version")?;
        game_version.push(c);
    }
    let seed = u64::from_le_bytes(f.take()?);
    let d = f.byte()?;
    let difficulty = Difficulty::ALL.into_iter().find(|x| *x as u8 == d).ok_or(Bad::Invalid("unknown difficulty"))?;
    let upgrades = f.take::<7>()?.map(u32::from);
    check(upgrades.iter().zip(UPGRADES).all(|(v, u)| *v <= u.1), "an upgrade level that doesn't exist")?;
    let gadgets = f.take::<4>()?.map(u32::from);
    check(gadgets.iter().all(|v| *v <= GADGET_MAX), "more gadgets than fit in a pocket")?;
    let j = f.byte()?;
    let job = Job::ALL.into_iter().find(|x| *x as u8 == j).ok_or(Bad::Invalid("unknown job"))?;
    let score = u32::from_le_bytes(f.take()?);
    let digest = u64::from_le_bytes(f.take()?);
    let count = u32::from_le_bytes(f.take()?);
    check(count > 0 && count <= MAX_TICKS, "impossible length")?;

    // Grows with what is really there, not with what the file claims.
    let mut ticks: Vec<Tick> = Vec::new();
    let mut held = 0u16;
    while ticks.len() < count as usize {
        let head = f.byte()?;
        if head & 7 == 0 {
            let run = (head >> 3) as usize + 1;
            check(ticks.len() + run <= count as usize, "more ticks than it says")?;
            ticks.extend(std::iter::repeat_n(Tick { buttons: held, ..Tick::default() }, run));
            continue;
        }
        check(head < 8, "damaged ticks")?;
        let mut t = Tick::default();
        if head & CHANGED != 0 {
            held = u16::from_le_bytes(f.take()?);
            check(held >> BUTTONS == 0, "unknown buttons")?;
        }
        t.buttons = held;
        if head & LOOK != 0 {
            t.look = [f.look()?, f.look()?];
        }
        if head & EXTRA != 0 {
            let b = f.byte()?;
            (t.weapon, t.step) = (b & 15, (b >> 4) as i8 - 8);
            check(t.weapon <= MAX_WEAPON && t.step.abs() <= MAX_STEP, "unknown weapon")?;
        }
        ticks.push(t);
    }
    check(f.0.is_empty(), "extra bytes at the end")?;
    let r = Replay { game_version, start: Start { seed, difficulty, upgrades, gadgets, job }, ticks, score, digest };
    // One run, one file: no two spellings of the same replay.
    check(encode(&r) == bytes, "damaged ticks")?;
    Ok(r)
}

// ------------------------------------------------------------- checking ---

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Verified(Box<Replay>),
    Mismatch(String),
    Unsupported,
    Invalid(&'static str),
}

pub fn verify(bytes: &[u8]) -> Verdict {
    verify_up_to(bytes, MAX_TICKS)
}

/// Like `verify`, but refuses anything longer than `max` ticks (for fuzzing).
pub fn verify_up_to(bytes: &[u8], max: u32) -> Verdict {
    let r = match decode(bytes) {
        Ok(r) => r,
        Err(Bad::Version) => return Verdict::Unsupported,
        Err(Bad::Invalid(why)) => return Verdict::Invalid(why),
    };
    if r.ticks.len() > max as usize {
        return Verdict::Invalid("impossible length");
    }
    let (score, digest) = match play(&r) {
        Ok(v) => v,
        Err(tick) => return Verdict::Mismatch(format!("the run is already over after {:.1} seconds, but the file goes on", tick as f32 / 60.0)),
    };
    if score != r.score {
        Verdict::Mismatch(format!("the file claims {}, but these inputs score {score}", r.score))
    } else if digest != r.digest {
        Verdict::Mismatch("the score fits, but the run went differently from the recorded one".to_owned())
    } else {
        Verdict::Verified(Box::new(r))
    }
}

/// Turn any bytes into a well-formed replay file, so that fuzzing gets past the
/// format and into the simulation. Ten bytes choose the start, then every eight
/// bytes are one tick, repeated a few times.
pub fn file_from_any_bytes(data: &[u8]) -> Vec<u8> {
    let at = |k: usize| data.get(k).copied().unwrap_or(0);
    let start = Start {
        seed: at(0) as u64,
        difficulty: Difficulty::ALL[at(1) as usize % 3],
        upgrades: std::array::from_fn(|k| at(2 + k % 4) as u32 % (UPGRADES[k].1 + 1)),
        gadgets: std::array::from_fn(|k| at(6 + k % 3) as u32 % (GADGET_MAX + 1)),
        job: Job::ALL[at(9) as usize % Job::ALL.len()],
    };
    let mut ticks = Vec::new();
    for c in data.get(10..).unwrap_or(&[]).as_chunks::<8>().0 {
        let t = Tick {
            buttons: u16::from_le_bytes([c[0], c[1]]) & ((1 << BUTTONS) - 1),
            look: [i16::from_le_bytes([c[2], c[3]]).max(-i16::MAX), i16::from_le_bytes([c[4], c[5]]).max(-i16::MAX)],
            weapon: c[6] % (MAX_WEAPON + 1),
            step: (c[7] & 7).min(6) as i8 - MAX_STEP,
        };
        let held = Tick { buttons: t.buttons, ..Tick::default() };
        ticks.push(t);
        ticks.extend(std::iter::repeat_n(held, (c[7] >> 3) as usize * 4));
    }
    if ticks.is_empty() {
        ticks.push(Tick::default());
    }
    encode(&Replay { game_version: "fuzz".to_owned(), start, ticks, score: 0, digest: 0 })
}

/// Play the inputs again from the start. Gives the score and the fingerprint, or the
/// tick at which the run ended if there are inputs left over.
fn play(r: &Replay) -> Result<(u32, u64), usize> {
    let s = &r.start;
    let save = Save { difficulty: s.difficulty, upgrades: s.upgrades, gadgets: s.gadgets, ..Save::default() };
    let mut g = Game::new(s.seed, save);
    g.job = s.job;
    g.start_run();
    for (k, t) in r.ticks.iter().enumerate() {
        if g.mode != Mode::Playing {
            return Err(k);
        }
        g.update(&t.input(), crate::TICK);
        g.sfx.clear();
    }
    Ok((g.score, g.digest()))
}

/// `clownpunk --verify <file>`: prints the verdict and returns the exit code.
pub fn verify_command(path: Option<&std::ffi::OsStr>) -> i32 {
    let Some(path) = path else {
        eprintln!("Usage: clownpunk --verify <file>");
        return 3;
    };
    let verdict = match read(path.as_ref()) {
        Ok(bytes) => verify(&bytes),
        Err(why) => Verdict::Invalid(why),
    };
    match verdict {
        Verdict::Verified(r) => {
            let secs = r.ticks.len() / 60;
            println!("VERIFIED");
            println!("Score {} in {}:{:02} on {}", r.score, secs / 60, secs % 60, r.start.difficulty.label().0);
            println!("Started with upgrades {:?} and gadgets {:?}", r.start.upgrades, r.start.gadgets);
            println!("Seed {:016x}, game version {}", r.start.seed, r.game_version);
            0
        }
        Verdict::Mismatch(why) => {
            println!("MISMATCH\n{why}");
            1
        }
        Verdict::Unsupported => {
            println!("UNSUPPORTED VERSION\nThis replay was made with other rules. This game checks simulation version {SIM_VERSION}.");
            2
        }
        Verdict::Invalid(why) => {
            println!("INVALID FILE\n{why}");
            3
        }
    }
}

/// A regular file of a sensible size, and never more than that in memory.
pub fn read(path: &std::path::Path) -> Result<Vec<u8>, &'static str> {
    use std::io::Read;
    // Asking first matters: just opening a named pipe would wait forever.
    if !std::fs::metadata(path).map_err(|_| "can't open the file")?.is_file() {
        return Err("not a regular file");
    }
    let mut bytes = Vec::new();
    let f = std::fs::File::open(path).map_err(|_| "can't open the file")?;
    f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|_| "can't read the file")?;
    if bytes.len() > MAX_BYTES {
        return Err("the file is too big");
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::record::robot::Robot;

    fn mismatch(r: &Replay) -> bool {
        matches!(verify(&encode(r)), Verdict::Mismatch(_))
    }

    #[test]
    fn a_recorded_run_verifies_every_time_and_survives_the_file() {
        for seed in 1..=4 {
            let r = Robot::recording(seed, 5000);
            let file = encode(&r);
            assert_eq!(decode(&file).unwrap(), r);
            for _ in 0..2 {
                assert_eq!(verify(&file), Verdict::Verified(Box::new(r.clone())), "seed {seed}");
            }
            assert!(file.len() < r.ticks.len() * 6, "{} bytes for {} ticks", file.len(), r.ticks.len());
        }
    }

    #[test]
    fn changing_any_one_input_is_caught() {
        let r = Robot::recording(7, 900);
        for k in (0..r.ticks.len()).step_by(23) {
            let mut a = r.clone();
            a.ticks[k].look[0] += 1; // a sixteenth of a pixel
            assert!(mismatch(&a), "mouse at tick {k}");
            let mut b = r.clone();
            b.ticks[k].buttons ^= 1 << (k as u32 % BUTTONS);
            assert!(mismatch(&b), "button at tick {k}");
        }
        let mut c = r.clone();
        c.ticks.swap(100, 101);
        assert!(c.ticks == r.ticks || mismatch(&c));
        let mut d = r.clone();
        d.ticks.pop();
        assert!(mismatch(&d), "one tick missing");
    }

    #[test]
    fn changing_the_score_the_seed_or_the_loadout_is_caught() {
        let r = Robot::recording(4, 3000);
        assert!(r.score > 0);
        let changes: [fn(&mut Replay); 9] = [
            |r| r.score += 1,
            |r| r.score = u32::MAX,
            |r| r.start.seed ^= 1,
            |r| r.digest ^= 1,
            |r| r.start.difficulty = Difficulty::Easy,
            |r| r.start.upgrades[2] = 2,
            |r| r.start.upgrades[6] = 0,
            |r| r.start.gadgets[1] = 9,
            |r| r.start.job = if r.start.job == Job::Atms { Job::Truck } else { Job::Atms },
        ];
        for (k, change) in changes.iter().enumerate() {
            let mut bad = r.clone();
            change(&mut bad);
            assert!(mismatch(&bad), "change {k}");
        }
    }

    #[test]
    fn a_run_ends_when_it_ends() {
        // The robot isn't very good: find a run it loses.
        let lose = |seed: u64| {
            let mut g = Game::new(seed, Save { difficulty: Difficulty::Hard, ..Default::default() });
            let mut robot = Robot::new(seed);
            g.start_run();
            for _ in 0..4000 {
                let i = robot.play(&g);
                g.update(&i, crate::TICK);
                if g.finished.is_some() {
                    return Some(g);
                }
            }
            None
        };
        let mut g = (1..60).find_map(lose).expect("a lost run");
        assert_eq!(g.mode, Mode::GameOver);
        let r = g.finished.take().unwrap();
        assert!(matches!(verify(&encode(&r)), Verdict::Verified(_)));
        let mut longer = r.clone();
        longer.ticks.push(Tick::default());
        assert!(mismatch(&longer), "nothing happens after the end");
        // The next run in the same session records from scratch, and earlier ones don't leak in.
        g.update(&Input { restart: true, ..Default::default() }, crate::TICK);
        for _ in 0..300 {
            g.update(&Input { forward: true, look_dx: 1.3, ..Default::default() }, crate::TICK);
        }
        let (score, digest) = (g.score, g.digest());
        g.update(&Input { pause: true, ..Default::default() }, crate::TICK);
        assert_eq!((g.score, g.digest()), (score, digest));
        assert!(g.finished.is_none() && g.save.runs == 1);
    }

    #[test]
    fn quitting_from_the_pause_menu_still_gives_a_good_recording() {
        let mut g = Game::new(9, Save::default());
        let mut robot = Robot::new(9);
        g.start_run();
        while g.score == 0 && g.mode == Mode::Playing {
            let i = robot.play(&g);
            g.update(&i, crate::TICK);
        }
        g.update(&Input { pause: true, ..Default::default() }, crate::TICK);
        g.update(&Input { quit: true, ..Default::default() }, crate::TICK);
        let r = g.finished.take().unwrap();
        assert!(matches!(verify(&encode(&r)), Verdict::Verified(_)));
    }

    #[test]
    fn a_score_edited_in_memory_does_not_verify() {
        let mut g = Game::new(5, Save::default());
        g.start_run();
        for t in 0..400 {
            if t == 200 {
                g.score += 5000;
            }
            g.update(&Input { forward: true, ..Default::default() }, crate::TICK);
        }
        g.update(&Input { pause: true, ..Default::default() }, crate::TICK);
        g.update(&Input { quit: true, ..Default::default() }, crate::TICK);
        assert!(mismatch(&g.finished.take().unwrap()));
    }

    #[test]
    fn other_versions_are_unsupported_not_mismatched() {
        let file = encode(&Robot::recording(1, 60));
        for at in [4, 5, 6] {
            let mut f = file.clone();
            f[at] ^= 0x40;
            assert_eq!(verify(&f), Verdict::Unsupported);
        }
    }

    #[test]
    fn a_cut_off_file_fails_cleanly_wherever_it_is_cut() {
        let file = encode(&Robot::recording(2, 600));
        for n in 0..file.len() {
            assert!(matches!(verify(&file[..n]), Verdict::Invalid(_)), "cut at {n}");
        }
        let mut longer = file;
        longer.push(0);
        assert!(matches!(verify(&longer), Verdict::Invalid(_)));
    }

    #[test]
    fn mouse_movement_can_never_be_infinite_or_not_a_number() {
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30] {
            let i = Tick::of(&Input { look_dx: v, look_dy: v, weapon: 200, weapon_step: -128, ..Default::default() }).input();
            assert!(i.look_dx.abs() < 2048.0 && i.look_dy.abs() < 2048.0 && i.weapon == 0 && i.weapon_step == -3);
        }
    }

    #[test]
    fn lies_in_the_header_are_refused_before_anything_runs() {
        let r = Replay { ticks: vec![Tick::default(); 40], ..Robot::recording(1, 60) };
        let file = encode(&r);
        let v = 8 + r.game_version.len(); // where the seed starts
        let put = |at: usize, b: &[u8]| {
            let mut f = file.clone();
            f[at..at + b.len()].copy_from_slice(b);
            verify(&f)
        };
        for (what, verdict) in [
            ("difficulty", put(v + 8, &[3])),
            ("upgrade", put(v + 9, &[200])),
            ("gadget", put(v + 16, &[10])),
            ("job", put(v + 20, &[99])),
            ("four billion ticks", put(v + 33, &[255; 4])),
            ("no ticks", put(v + 33, &[0; 4])),
            ("two hours of ticks in a tiny file", put(v + 33, &MAX_TICKS.to_le_bytes())),
            ("a terminal escape in the version", put(8, &[0x1b])),
            ("huge file", verify(&vec![0; MAX_BYTES + 1])),
            ("empty file", verify(&[])),
        ] {
            assert!(matches!(verdict, Verdict::Invalid(_)), "{what}: {verdict:?}");
        }
        assert!(read("/dev/zero".as_ref()).is_err() && read("/".as_ref()).is_err() && read("/no/such/file".as_ref()).is_err());
    }

    #[test]
    fn randomly_damaged_files_never_crash_or_verify() {
        let good = encode(&Robot::recording(6, 240));
        let mut r = 0x1234_5678_9abc_def1u64;
        let mut roll = |n: usize| {
            r ^= r << 13;
            r ^= r >> 7;
            r ^= r << 17;
            (r >> 16) as usize % n
        };
        for _ in 0..1500 {
            let mut f = good.clone();
            for _ in 0..1 + roll(3) {
                let at = roll(f.len());
                match roll(3) {
                    0 => f[at] ^= 1 << roll(8),
                    1 => f[at] = roll(256) as u8,
                    _ => {
                        f.remove(at);
                    }
                }
            }
            if f != good {
                assert!(!matches!(verify_up_to(&f, 600), Verdict::Verified(_)));
            }
        }
        // Wild but well-formed inputs: every button at once, giant mouse swings...
        for _ in 0..60 {
            let bytes: Vec<u8> = (0..170).map(|_| roll(256) as u8).collect();
            assert!(matches!(verify(&file_from_any_bytes(&bytes)), Verdict::Mismatch(_)));
        }
    }

    /// Makes the sample for `tests/verify.rs`. Run it after raising `SIM_VERSION`:
    /// `cargo test --release write_the_sample -- --ignored`
    #[test]
    #[ignore]
    fn write_the_sample() {
        std::fs::write("tests/sample.replay", encode(&Robot::recording(4, 3600))).unwrap();
    }
}

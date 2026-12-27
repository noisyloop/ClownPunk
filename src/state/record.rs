//! What makes two runs "the same": a fingerprint of the game, taken every tick.
use super::*;

/// A running FNV-1a checksum. It shows whether two runs went the same way. It is
/// not a signature: anyone can calculate it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digest(pub u64);

impl Default for Digest {
    fn default() -> Digest {
        Digest(0xcbf2_9ce4_8422_2325)
    }
}

impl Digest {
    pub fn add(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    fn num(&mut self, v: f32) {
        self.add(v.to_bits() as u64);
    }
    fn at(&mut self, v: Vec2) {
        self.add((v.x.to_bits() as u64) << 32 | v.y.to_bits() as u64);
    }
}

impl Game {
    /// Add the tick just played to the recording.
    pub(super) fn record(&mut self, tick: Tick) {
        let Some(mut r) = self.recorder.take() else { return };
        if r.ticks.len() >= crate::replay::MAX_TICKS as usize {
            return; // too long to check: play on without a recording
        }
        r.digest.add(tick.bits());
        self.fingerprint(&mut r.digest, r.ticks.len().is_multiple_of(60));
        r.ticks.push(tick);
        self.recorder = Some(r);
    }

    /// The fingerprint of the run so far, or of the run that just ended.
    pub fn digest(&self) -> u64 {
        self.recorder.as_ref().map(|r| r.digest.0).or(self.finished.as_ref().map(|r| r.digest)).unwrap_or(0)
    }

    /// Mix the state of the game into `d`: you and the score every tick, everybody
    /// else once a second (`all`). The random generator's state is the sharpest part,
    /// because almost anything going differently moves it.
    fn fingerprint(&self, d: &mut Digest, all: bool) {
        d.add(crate::rng::state());
        d.add((self.score as u64) << 32 | self.bag.cash as u64);
        d.add((self.player.health as u64) << 8 | self.mode as u64);
        d.num(self.clock);
        d.at(self.player.pos);
        d.num(self.player.yaw);
        d.num(self.player.pitch);
        d.at(self.ufo.pos);
        d.num(self.ufo.y);
        if let Some(c) = self.drive.map(|i| &self.cars[i]) {
            d.at(c.pos);
            d.num(c.speed);
        }
        if self.drone.active {
            d.at(self.drone.pos.xz());
        }
        if all {
            self.zombies.iter().for_each(|z| d.at(z.pos));
            self.cops.iter().for_each(|c| d.at(c.pos));
            self.people.iter().for_each(|p| d.at(p.pos));
            self.allies.iter().for_each(|a| d.at(a.pos));
            self.saucers.iter().for_each(|u| d.at(u.pos));
            self.pursuit.cruisers.iter().for_each(|c| d.at(c.car.pos));
        }
    }
}

#[cfg(test)]
pub mod robot {
    use super::*;

    /// A clumsy player: skates, shoots at whatever is near, gets into cars, launches the
    /// drone and presses every button now and then. Same `seed`, same moves.
    pub struct Robot {
        r: u64,
        held: Input,
        t: u32,
    }

    impl Robot {
        pub fn new(seed: u64) -> Robot {
            Robot { r: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, held: Input::default(), t: 0 }
        }
        fn roll(&mut self) -> u32 {
            self.r ^= self.r << 13;
            self.r ^= self.r >> 7;
            self.r ^= self.r << 17;
            (self.r >> 24) as u32
        }
        /// Play a whole run (at most `ticks` long) and hand over the recording.
        pub fn recording(seed: u64, ticks: u32) -> Replay {
            let mut g = Game::new(seed, Save { upgrades: [1; 7], gadgets: [5; 4], ..Default::default() });
            let mut robot = Robot::new(seed);
            g.start_run();
            for _ in 0..ticks {
                let input = robot.play(&g);
                g.update(&input, crate::TICK);
                if g.mode != Mode::Playing {
                    break;
                }
            }
            g.finished.take().unwrap_or_else(|| g.recorder.take().unwrap().finish(g.score))
        }
        pub fn play(&mut self, g: &Game) -> Input {
            if self.t.is_multiple_of(20) {
                let v = self.roll();
                self.held = Input { forward: !v.is_multiple_of(7), back: v.is_multiple_of(23), left: v.is_multiple_of(5), right: v % 5 == 1, turbo: v.is_multiple_of(3), fire_held: v.is_multiple_of(2), up: v % 11 < 3, down: v % 11 == 4, ..Default::default() };
            }
            self.t += 1;
            let (v, w) = (self.roll(), self.roll());
            let aim = g.zombies.iter().filter(|z| z.state == ZState::Walking).map(|z| z.pos - g.player.pos).min_by(|a, b| a.len().total_cmp(&b.len()));
            let turn = aim.map_or(0.0, |d| angle_diff(d.y.datan2(d.x), g.player.yaw).clamp(-0.1, 0.1) * 200.0);
            Input {
                shoot: v.is_multiple_of(13),
                interact: v.is_multiple_of(97),
                exit_car: v.is_multiple_of(1801),
                laser: v.is_multiple_of(301),
                jump: v.is_multiple_of(111),
                drone: v.is_multiple_of(1501),
                weapon: if w.is_multiple_of(211) { (w / 211 % 4 + 1) as u8 } else { 0 },
                weapon_step: w.is_multiple_of(307) as i8,
                look_dx: (v % 21) as f32 - 10.0 + turn,
                look_dy: (w % 5) as f32 - 2.0,
                ..self.held
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::robot::Robot;
    use super::*;

    /// Play `ticks` ticks after `menu` ticks on the title screen, with a pause in the middle.
    fn run(seed: u64, ticks: u32, menu: u32, pause: u32) -> (u64, u32) {
        let mut g = Game::new(seed, Save { upgrades: [1; 7], gadgets: [5; 4], ..Default::default() });
        let mut robot = Robot::new(seed);
        for _ in 0..menu {
            g.update(&Input::default(), DT);
        }
        g.update(&Input { confirm: true, ..Default::default() }, DT);
        for t in 0..ticks {
            if t == ticks / 2 && pause > 0 {
                g.update(&Input { pause: true, ..Default::default() }, DT);
                for _ in 0..pause {
                    g.update(&Input { graphics: true, ..Default::default() }, DT);
                }
                g.update(&Input { pause: true, ..Default::default() }, DT);
            }
            let input = robot.play(&g);
            g.update(&input, DT);
            if g.mode != Mode::Playing {
                break;
            }
        }
        (g.digest(), g.score)
    }
    const DT: f32 = crate::TICK;

    #[test]
    fn the_same_seed_and_moves_always_give_the_same_run() {
        for seed in 1..=6 {
            let a = run(seed, 4000, 0, 0);
            assert_eq!(a, run(seed, 4000, 0, 0), "seed {seed}");
            assert_eq!(a, run(seed, 4000, 777, 0), "seed {seed}: waiting on the title screen");
            assert_eq!(a, run(seed, 4000, 3, 555), "seed {seed}: pausing");
        }
        assert_ne!(run(1, 500, 0, 0), run(2, 500, 0, 0));
    }

    #[test]
    fn runs_are_the_same_on_every_computer() {
        // Written down from a real run. If this fails on another computer, replays break
        // there. If you changed the game's rules on purpose, raise `replay::SIM_VERSION`
        // and write down the new numbers.
        let got: Vec<(u64, u32)> = (1..=4).map(|s| run(s, 6000, 0, 0)).collect();
        assert_eq!(got, GOLDEN);
    }
    const GOLDEN: [(u64, u32); 4] = [(14779463878780879195, 200), (9995020126472707181, 430), (628151958752943936, 590), (2983290962590397203, 2810)];
}

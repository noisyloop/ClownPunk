//! Smooth pictures between ticks.
//!
//! The simulation moves in steps of 1/60 second, but screens show 60, 75, 144 or 165
//! pictures a second. Showing only the newest step makes motion uneven: some steps stay
//! up for longer than others. So the main loop remembers where everything was one tick
//! ago, draws it part of the way to where it is now, and then puts it all back.
//!
//! The simulation never sees any of this, so it can't change a run or a replay.
use super::*;

/// How a number may be blended between two ticks.
#[derive(Clone, Copy)]
enum Blend {
    /// Part of a position. If any part moved further than this in one tick, it was a
    /// jump (through a door, or another thing took this place in the list): no blending.
    Place(f32),
    /// An angle: the short way round.
    Turn,
    /// Anything else, unless it changed by more than this (a shot, a reset).
    Slide(f32),
}
use Blend::*;

const GROUPS: usize = 16;
type Shot = [Vec<f32>; GROUPS];

#[derive(Default)]
pub struct Smooth {
    /// One tick ago, and now.
    before: Shot,
    now: Shot,
}

impl Smooth {
    /// Call right before a tick.
    pub fn remember(&mut self, g: &mut Game) {
        g.save_movers(&mut self.before);
    }

    /// Move everything back to `k` (0 to 1) of the way through the last tick.
    pub fn blend(&mut self, g: &mut Game, k: f32) {
        g.save_movers(&mut self.now);
        let (before, now) = (&self.before, &self.now);
        let mut next = [0usize; GROUPS];
        g.each_mover(&mut |group, parts| {
            let i = next[group];
            next[group] += parts.len();
            // Something left the list: who was who isn't certain, so skip one tick.
            if before[group].len() > now[group].len() || i + parts.len() > before[group].len() {
                return;
            }
            let old = &before[group][i..i + parts.len()];
            if parts.iter().zip(old).any(|((v, how), o)| matches!(how, Place(most) if (**v - o).abs() > *most)) {
                return;
            }
            for ((v, how), o) in parts.iter_mut().zip(old) {
                let step = match how {
                    Turn => crate::math::angle_diff(**v, *o),
                    _ => **v - o,
                };
                if !matches!(how, Slide(most) if step.abs() > *most) {
                    **v -= step * (1.0 - k);
                }
            }
        });
    }

    /// Put everything back, to the last bit. Call after drawing.
    pub fn restore(&self, g: &mut Game) {
        let mut next = [0usize; GROUPS];
        g.each_mover(&mut |group, parts| {
            for (v, _) in parts {
                **v = self.now[group][next[group]];
                next[group] += 1;
            }
        });
    }
}

type Part<'a> = (&'a mut f32, Blend);

fn car_parts(c: &mut Car) -> [Part<'_>; 8] {
    [
        (&mut c.pos.x, Place(3.0)),
        (&mut c.pos.y, Place(3.0)),
        (&mut c.y, Place(3.0)),
        (&mut c.yaw, Turn),
        (&mut c.pitch, Turn),
        (&mut c.steer, Slide(1.0)),
        (&mut c.wheel_spin, Turn),
        (&mut c.speed, Slide(8.0)),
    ]
}

fn ufo_parts(u: &mut Ufo) -> [Part<'_>; 8] {
    [
        (&mut u.pos.x, Place(3.0)),
        (&mut u.pos.y, Place(3.0)),
        (&mut u.y, Place(3.0)),
        (&mut u.yaw, Turn),
        (&mut u.pitch, Turn),
        (&mut u.spin, Turn),
        (&mut u.bank, Turn),
        (&mut u.tilt, Turn),
    ]
}

/// Somebody on foot.
fn walker<'a>(pos: &'a mut Vec2, yaw: &'a mut f32, phase: &'a mut f32) -> [Part<'a>; 4] {
    [(&mut pos.x, Place(1.0)), (&mut pos.y, Place(1.0)), (yaw, Turn), (phase, Slide(1.0))]
}

fn shot(pos: &mut Vec3) -> [Part<'_>; 3] {
    [(&mut pos.x, Place(6.0)), (&mut pos.y, Place(6.0)), (&mut pos.z, Place(6.0))]
}

impl Game {
    fn save_movers(&mut self, to: &mut Shot) {
        to.iter_mut().for_each(Vec::clear);
        self.each_mover(&mut |group, parts| to[group].extend(parts.iter().map(|(v, _)| **v)));
    }

    /// Visit everything that moves, always in the same order. Things in one group all
    /// have the same number of parts.
    fn each_mover(&mut self, f: &mut dyn FnMut(usize, &mut [Part])) {
        let p = &mut self.player;
        f(
            0,
            &mut [
                (&mut p.pos.x, Place(3.0)),
                (&mut p.pos.y, Place(3.0)),
                (&mut p.hop, Place(3.0)),
                (&mut p.ground_y, Place(3.0)),
                (&mut p.vel.x, Slide(8.0)),
                (&mut p.vel.y, Slide(8.0)),
                (&mut p.yaw, Turn),
                (&mut p.pitch, Turn),
                (&mut p.lean, Turn),
                (&mut p.bob, Slide(1.0)),
                (&mut p.sway_t, Slide(1.0)),
                (&mut p.recoil, Slide(0.5)),
            ],
        );
        let d = &mut self.drone;
        f(1, &mut [(&mut d.pos.x, Place(3.0)), (&mut d.pos.y, Place(3.0)), (&mut d.pos.z, Place(3.0)), (&mut d.yaw, Turn), (&mut d.pitch, Turn), (&mut d.bank, Turn)]);
        f(2, &mut ufo_parts(&mut self.ufo));
        f(
            3,
            &mut [
                (&mut self.anim_time, Slide(0.5)),
                (&mut self.clock, Slide(0.5)),
                (&mut self.shake, Slide(0.5)),
                (&mut self.cab_yaw, Turn),
                (&mut self.cab_pitch, Turn),
                (&mut self.wheel.turn, Turn),
            ],
        );
        self.cars.iter_mut().for_each(|c| f(4, &mut car_parts(c)));
        self.pursuit.cruisers.iter_mut().for_each(|c| f(5, &mut car_parts(&mut c.car)));
        self.saucers.iter_mut().for_each(|u| f(6, &mut ufo_parts(u)));
        self.zombies.iter_mut().for_each(|z| f(7, &mut walker(&mut z.pos, &mut z.yaw, &mut z.phase)));
        self.cops.iter_mut().for_each(|c| f(8, &mut walker(&mut c.pos, &mut c.yaw, &mut c.phase)));
        self.people.iter_mut().for_each(|q| f(9, &mut walker(&mut q.pos, &mut q.yaw, &mut q.phase)));
        for a in &mut self.allies {
            // They ride along in fast cars.
            f(10, &mut [(&mut a.pos.x, Place(3.0)), (&mut a.pos.y, Place(3.0)), (&mut a.y, Place(3.0)), (&mut a.yaw, Turn), (&mut a.phase, Slide(1.0))]);
        }
        self.bolts.iter_mut().for_each(|b| f(11, &mut shot(&mut b.pos)));
        self.rockets.iter_mut().for_each(|r| f(12, &mut shot(&mut r.pos)));
        self.street.pies.iter_mut().for_each(|p| f(13, &mut shot(&mut p.pos)));
        if let Some(c) = &mut self.pursuit.chief {
            f(15, &mut [(&mut c.pos.x, Place(3.0)), (&mut c.pos.y, Place(3.0)), (&mut c.pos.z, Place(3.0)), (&mut c.yaw, Turn), (&mut c.light.x, Slide(3.0)), (&mut c.light.y, Slide(3.0))]);
        }
        if let Some(t) = &mut self.street.truck {
            f(14, &mut [(&mut t.x, Place(3.0)), (&mut t.off, Place(3.0)), (&mut t.yaw, Turn), (&mut t.rolled, Slide(3.0))]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::record::robot::Robot;
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn drawing_between_ticks_never_changes_a_run() {
        for seed in [3, 8] {
            let play = |smoothly: bool| {
                let mut g = Game::new(seed, Save::default());
                let (mut robot, mut smooth) = (Robot::new(seed), Smooth::default());
                g.start_run();
                for t in 0..1500 {
                    let input = robot.play(&g);
                    if smoothly {
                        smooth.remember(&mut g);
                    }
                    g.update(&input, crate::TICK);
                    if smoothly {
                        for k in [0.0, 0.37, (t % 10) as f32 * 0.1] {
                            smooth.blend(&mut g, k);
                            smooth.restore(&mut g);
                        }
                    }
                }
                (g.digest(), g.score)
            };
            assert_eq!(play(false), play(true), "seed {seed}");
        }
    }

    /// Skating at a steady speed on screens of every kind: each picture must move on by
    /// the time it took. Without blending, the worst one is off by a whole tick.
    #[test]
    fn steady_motion_looks_steady_on_any_screen() {
        for hz in [60.5, 75.0, 144.0, 165.0, 240.0] {
            let mut g = Game::fresh();
            let mut s = Smooth::default();
            g.player.pos.x = 0.0;
            let per_tick = 0.2;
            let (mut left, mut last, mut worst, mut raw_last, mut raw_worst) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for frame in 0..600 {
                left += 1.0 / hz;
                while left >= crate::TICK {
                    s.remember(&mut g);
                    g.player.pos.x += per_tick;
                    left -= crate::TICK;
                }
                let raw = g.player.pos.x;
                s.blend(&mut g, left / crate::TICK);
                let x = g.player.pos.x;
                s.restore(&mut g);
                let ideal = per_tick * 60.0 / hz;
                if frame > 10 {
                    worst = worst.max((x - last - ideal).abs() / per_tick);
                    raw_worst = raw_worst.max((raw - raw_last - ideal).abs() / per_tick);
                }
                (last, raw_last) = (x, raw);
            }
            assert!(worst < 0.01 && raw_worst > 0.4, "{hz} Hz: off by {worst} ticks, {raw_worst} without");
        }
    }

    #[test]
    fn motion_is_even_and_jumps_are_not_smeared() {
        let mut g = Game::fresh();
        let mut s = Smooth::default();
        g.player.pos = Vec2::new(10.0, 0.0);
        g.player.yaw = PI - 0.05;
        g.zombies.truncate(2);
        s.remember(&mut g);
        g.player.pos.x = 10.4;
        g.player.yaw = -PI + 0.05;
        s.blend(&mut g, 0.25);
        assert!((g.player.pos.x - 10.1).abs() < 1e-4);
        assert!(crate::math::angle_diff(g.player.yaw, PI - 0.025).abs() < 1e-4, "the short way round");
        s.restore(&mut g);
        assert_eq!((g.player.pos.x, g.player.yaw), (10.4, -PI + 0.05));

        // Through a door: not half-way between.
        s.remember(&mut g);
        g.player.pos.x = 900.0;
        s.blend(&mut g, 0.5);
        assert_eq!(g.player.pos.x, 900.0);
        s.restore(&mut g);

        // One zombie gone: the one now in its place doesn't slide over.
        g.zombies[0].pos = Vec2::ZERO;
        g.zombies[1].pos = Vec2::new(0.5, 0.0);
        s.remember(&mut g);
        g.zombies.remove(0);
        s.blend(&mut g, 0.5);
        assert_eq!(g.zombies[0].pos.x, 0.5);
    }
}

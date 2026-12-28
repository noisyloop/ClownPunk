//! Sound effects, synthesised at startup like the music: no sample files.
//! Each effect is a short mono 16-bit WAV built from sines, sweeps and noise.
use crate::music::SAMPLE_RATE;

const TAU: f32 = std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Pistol,
    Cannon,
    Spread,
    Missile,
    Boom,
    Hit,
    Hurt,
    ShieldHit,
    ShieldDown,
    RaiderFire,
    Pickup,
    Laser,
    Zombie,
    Combo,
    Board,
    Switch,
    /// The four chapel bells, low to high.
    Bell1,
    Bell2,
    Bell3,
    Bell4,
    /// Wrong move in an activity.
    Buzz,
    /// Right move in an activity.
    Ding,
    /// A balloon popping.
    Pop,
    /// Bowling pins clattering.
    Pins,
    /// A rubber chicken squeak.
    Squeak,
    /// Wanted level went up.
    Siren,
    /// The drone's clown horn.
    Honk,
    /// Loot in the bag.
    Cash,
    /// The two horns from the shop.
    HornTruck,
    HornCircus,
    /// A pie or a banana landing.
    Splat,
    /// The chief's helicopter.
    Chopper,
}

impl Sfx {
    pub const ALL: [Sfx; 32] = [
        Sfx::Pistol,
        Sfx::Cannon,
        Sfx::Spread,
        Sfx::Missile,
        Sfx::Boom,
        Sfx::Hit,
        Sfx::Hurt,
        Sfx::ShieldHit,
        Sfx::ShieldDown,
        Sfx::RaiderFire,
        Sfx::Pickup,
        Sfx::Laser,
        Sfx::Zombie,
        Sfx::Combo,
        Sfx::Board,
        Sfx::Switch,
        Sfx::Bell1,
        Sfx::Bell2,
        Sfx::Bell3,
        Sfx::Bell4,
        Sfx::Buzz,
        Sfx::Ding,
        Sfx::Pop,
        Sfx::Pins,
        Sfx::Squeak,
        Sfx::Siren,
        Sfx::Honk,
        Sfx::Cash,
        Sfx::HornTruck,
        Sfx::HornCircus,
        Sfx::Splat,
        Sfx::Chopper,
    ];
}

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// `secs` of audio from `f(t, i)`, with a short fade-out so nothing clicks.
fn gen(secs: f32, mut f: impl FnMut(f32) -> f32) -> Vec<f32> {
    let n = (secs * SAMPLE_RATE as f32) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let fade = ((n - i) as f32 / 200.0).min(1.0);
            f(t) * fade
        })
        .collect()
}

/// A sine that sweeps from `f0` to `f1` over `secs` (phase accumulated, so no zipper noise).
struct Sweep {
    phase: f32,
    f0: f32,
    f1: f32,
    secs: f32,
}
impl Sweep {
    fn new(f0: f32, f1: f32, secs: f32) -> Sweep {
        Sweep { phase: 0.0, f0, f1, secs }
    }
    fn at(&mut self, t: f32) -> f32 {
        let k = (t / self.secs).clamp(0.0, 1.0);
        self.phase += (self.f0 + (self.f1 - self.f0) * k) / SAMPLE_RATE as f32;
        (self.phase * TAU).sin()
    }
    fn square(&mut self, t: f32) -> f32 {
        self.at(t).signum() * 0.6
    }
}

fn exp(t: f32, tau: f32) -> f32 {
    (-t / tau).exp()
}

pub fn render(s: Sfx) -> Vec<f32> {
    let mut nz = Noise(0x1234_5678 ^ (s as u32).wrapping_mul(2654435761));
    let mut lp = 0.0f32;
    match s {
        Sfx::Pistol => {
            // A crack, a thump, and a hint of a honk.
            let mut sw = Sweep::new(170.0, 48.0, 0.14);
            let mut honk = Sweep::new(520.0, 390.0, 0.12);
            gen(0.24, move |t| {
                let bang = nz.next() * 0.75 * exp(t, 0.022) + sw.at(t) * 0.8 * exp(t, 0.06);
                (bang + honk.square(t) * 0.16 * (t / 0.02).min(1.0) * exp(t, 0.07)).clamp(-1.0, 1.0)
            })
        }
        Sfx::Cannon => {
            let mut sw = Sweep::new(820.0, 220.0, 0.12);
            gen(0.16, move |t| (sw.square(t) * 0.5 + nz.next() * 0.15) * exp(t, 0.05))
        }
        Sfx::Spread => {
            let mut sw = Sweep::new(300.0, 70.0, 0.2);
            gen(0.3, move |t| {
                lp += (nz.next() - lp) * 0.35;
                (lp * 1.4 + sw.at(t) * 0.7) * exp(t, 0.09)
            })
        }
        Sfx::Missile => {
            let mut sw = Sweep::new(120.0, 520.0, 0.45);
            gen(0.5, move |t| {
                lp += (nz.next() - lp) * (0.1 + 0.5 * (t / 0.5));
                (lp * 0.9 + sw.at(t) * 0.4) * (t / 0.04).min(1.0) * exp(t, 0.3)
            })
        }
        Sfx::Boom => {
            let mut sw = Sweep::new(110.0, 28.0, 0.5);
            gen(0.75, move |t| {
                lp += (nz.next() - lp) * 0.18;
                (lp * 2.0 * exp(t, 0.22) + sw.at(t) * 0.9 * exp(t, 0.3)).clamp(-1.0, 1.0) * 0.9
            })
        }
        Sfx::Hit => {
            let mut sw = Sweep::new(1900.0, 1500.0, 0.05);
            gen(0.05, move |t| sw.at(t) * 0.6 * exp(t, 0.02))
        }
        Sfx::Hurt => {
            let mut sw = Sweep::new(140.0, 45.0, 0.3);
            gen(0.4, move |t| {
                lp += (nz.next() - lp) * 0.4;
                (lp * 1.2 + sw.at(t)) * exp(t, 0.12) * 0.9
            })
        }
        Sfx::ShieldHit => {
            let mut sw = Sweep::new(1300.0, 320.0, 0.25);
            gen(0.28, move |t| sw.at(t) * (1.0 + 0.5 * (t * 60.0 * TAU).sin()) * 0.45 * exp(t, 0.12))
        }
        Sfx::ShieldDown => {
            let mut a = Sweep::new(700.0, 700.0, 1.0);
            let mut b = Sweep::new(520.0, 520.0, 1.0);
            gen(0.6, move |t| {
                let v = if (t * 8.0) as i32 % 2 == 0 { a.at(t) } else { b.at(t) };
                v.signum() * 0.35 * exp(t, 0.5)
            })
        }
        Sfx::RaiderFire => {
            let mut sw = Sweep::new(420.0, 1500.0, 0.16);
            gen(0.2, move |t| sw.at(t) * 0.4 * exp(t, 0.1))
        }
        Sfx::Pickup => {
            let notes = [660.0f32, 880.0, 1320.0];
            let mut ph = 0.0f32;
            gen(0.36, move |t| {
                let f = notes[((t / 0.12) as usize).min(2)];
                ph += f / SAMPLE_RATE as f32;
                (ph * TAU).sin() * 0.45 * exp(t % 0.12, 0.12)
            })
        }
        Sfx::Laser => {
            let mut sw = Sweep::new(200.0, 1800.0, 0.55);
            gen(0.65, move |t| (sw.square(t) * 0.5 + nz.next() * 0.25) * (1.0 - t / 0.7).max(0.0))
        }
        Sfx::Zombie => {
            let mut sw = Sweep::new(170.0, 55.0, 0.15);
            gen(0.2, move |t| {
                lp += (nz.next() - lp) * 0.25;
                (lp * 1.1 + sw.at(t) * 0.8) * exp(t, 0.06)
            })
        }
        Sfx::Combo => {
            let mut a = Sweep::new(1046.0, 1046.0, 1.0);
            let mut b = Sweep::new(1568.0, 1568.0, 1.0);
            gen(0.26, move |t| if t < 0.08 { a.at(t) * 0.4 } else { b.at(t) * 0.4 * exp(t - 0.08, 0.1) })
        }
        Sfx::Board => {
            let mut sw = Sweep::new(90.0, 700.0, 0.5);
            gen(0.55, move |t| sw.at(t) * 0.5 * (t / 0.1).min(1.0) * (1.0 - t / 0.6))
        }
        Sfx::Switch => {
            let mut sw = Sweep::new(500.0, 900.0, 0.05);
            gen(0.07, move |t| sw.square(t) * 0.35 * exp(t, 0.04))
        }
        Sfx::Bell1 | Sfx::Bell2 | Sfx::Bell3 | Sfx::Bell4 => {
            let f = [392.0f32, 523.25, 659.25, 783.99][s as usize - Sfx::Bell1 as usize];
            // A bell: the fundamental plus a few inharmonic partials that die away faster.
            gen(0.9, move |t| {
                let w = |k: f32| (t * f * k * TAU).sin();
                (w(1.0) * 0.5 + w(2.0) * 0.25 * exp(t, 0.3) + w(2.76) * 0.2 * exp(t, 0.15) + w(5.4) * 0.1 * exp(t, 0.06)) * exp(t, 0.4)
            })
        }
        Sfx::Buzz => {
            let mut a = Sweep::new(110.0, 95.0, 0.35);
            gen(0.35, move |t| a.square(t) * 0.5 * (1.0 - t / 0.36))
        }
        Sfx::Ding => {
            gen(0.4, move |t| ((t * 1568.0 * TAU).sin() * 0.45 + (t * 3136.0 * TAU).sin() * 0.15) * exp(t, 0.12))
        }
        Sfx::Pop => gen(0.08, move |t| {
            lp += (nz.next() - lp) * 0.6;
            lp * 1.6 * exp(t, 0.015)
        }),
        Sfx::Pins => gen(0.6, move |t| {
            // Wooden clatter: bursts of filtered noise at random-ish moments.
            lp += (nz.next() - lp) * 0.5;
            let knock = exp(t % 0.07, 0.015) * (1.0 - t / 0.62);
            lp * 1.5 * knock + (t * 900.0 * TAU).sin() * 0.15 * exp(t, 0.05)
        }),
        Sfx::Squeak => {
            let mut sw = Sweep::new(900.0, 1500.0, 0.18);
            gen(0.2, move |t| {
                let v = sw.at(t) + 0.3 * (t * 40.0 * TAU).sin();
                v * 0.4 * (t / 0.02).min(1.0) * (1.0 - t / 0.21)
            })
        }
        Sfx::Siren => {
            let mut ph = 0.0f32;
            gen(0.95, move |t| {
                ph += (780.0 + 320.0 * (t * 2.1 * TAU).sin()) / SAMPLE_RATE as f32;
                (ph * TAU).sin() * 0.4 * (t / 0.05).min(1.0) * (1.0 - t / 0.96)
            })
        }
        Sfx::Honk => gen(0.5, move |t| {
            // Two reedy toots, the second lower.
            let (f, k) = if t < 0.2 { (330.0, t / 0.2) } else { (262.0, (t - 0.2) / 0.3) };
            let v = (t * f * TAU).sin() + 0.6 * (t * f * 2.0 * TAU).sin() + 0.4 * (t * f * 3.0 * TAU).sin();
            v * 0.35 * (k * 12.0).min(1.0) * (1.0 - k)
        }),
        Sfx::Cash => gen(0.45, move |t| {
            let click = nz.next() * 0.4 * exp(t, 0.01);
            let ring = if t > 0.08 { ((t * 2093.0 * TAU).sin() + (t * 2637.0 * TAU).sin()) * 0.25 * exp(t - 0.08, 0.12) } else { 0.0 };
            click + ring
        }),
        Sfx::HornTruck => gen(0.8, move |t| {
            let reed = |f: f32| ((t * f * TAU).sin() * 3.0).clamp(-1.0, 1.0);
            (reed(155.0) + reed(196.0) + reed(233.0)) * 0.16 * (t / 0.04).min(1.0) * ((0.8 - t) / 0.1).min(1.0)
        }),
        Sfx::HornCircus => gen(0.9, move |t| {
            // Da-da-dadada-da.
            let notes = [523.0, 494.0, 523.0, 554.0, 523.0, 698.0];
            let k = ((t / 0.15) as usize).min(5);
            let into = t - k as f32 * 0.15;
            ((t * notes[k] * TAU).sin() * 2.5).clamp(-1.0, 1.0) * 0.3 * (into / 0.01).min(1.0) * ((0.15 - into) / 0.03).clamp(0.0, 1.0)
        }),
        Sfx::Splat => gen(0.25, move |t| nz.next() * 0.5 * exp(t, 0.05) + (t * (300.0 - 700.0 * t) * TAU).sin() * 0.35 * exp(t, 0.07)),
        Sfx::Chopper => gen(0.4, move |t| {
            let beat = (t * 10.0) % 1.0;
            nz.next() * 0.35 * exp(beat, 0.25) * ((0.4 - t) / 0.05).min(1.0)
        }),
    }
}

/// The effect as a 16-bit mono WAV file in memory.
pub fn wav_bytes(s: Sfx) -> Vec<u8> {
    let mut samples = render(s);
    let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-4);
    let g = 0.9f32.min(0.9 / peak.max(0.9)).max(0.0);
    if peak > 0.9 {
        for v in &mut samples {
            *v *= g;
        }
    }
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for v in samples {
        out.extend_from_slice(&((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_is_short_finite_audible_and_deterministic() {
        for s in Sfx::ALL {
            let a = render(s);
            let secs = a.len() as f32 / SAMPLE_RATE as f32;
            assert!((0.04..1.0).contains(&secs), "{s:?} is {secs}s");
            assert!(a.iter().all(|v| v.is_finite()), "{s:?} not finite");
            let peak = a.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.1, "{s:?} is silent, peak {peak}");
            let w = wav_bytes(s);
            assert_eq!(&w[0..4], b"RIFF");
            assert_eq!(w, wav_bytes(s));
            assert_eq!(Sfx::ALL[s as usize], s, "ALL must be in enum order");
        }
    }
}

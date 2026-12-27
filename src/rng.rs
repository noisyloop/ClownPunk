//! The game's own random numbers (PCG-XSH-RR, 32 bits out of 64).
//!
//! The same seed gives the same run on every computer: that is what makes a
//! replay possible. Each thread has its own generator, so checking a replay in
//! the background can't disturb the game you're playing.
use std::cell::Cell;

const MUL: u64 = 6_364_136_223_846_793_005;
const INC: u64 = 1_442_695_040_888_963_407;

thread_local! {
    static STATE: Cell<u64> = Cell::new(start());
}

/// Tests get the same numbers every time. Set `CLOWN_TEST_SEED` to try others.
fn start() -> u64 {
    #[cfg(test)]
    if let Some(s) = std::env::var("CLOWN_TEST_SEED").ok().and_then(|s| s.parse::<u64>().ok()) {
        return s.wrapping_mul(MUL).wrapping_add(INC);
    }
    INC
}

pub fn seed(s: u64) {
    STATE.set(s.wrapping_add(INC).wrapping_mul(MUL).wrapping_add(INC));
}

/// Where the generator is now. Two runs that differ anywhere soon differ here.
#[cfg(test)]
pub fn state() -> u64 {
    STATE.get()
}

fn next() -> u32 {
    let old = STATE.get();
    STATE.set(old.wrapping_mul(MUL).wrapping_add(INC));
    ((((old >> 18) ^ old) >> 27) as u32).rotate_right((old >> 59) as u32)
}

pub fn rand_range(lo: f32, hi: f32) -> f32 {
    let r = next() as f64 / (u32::MAX as f64 + 1.0);
    (lo as f64 + r * (hi as f64 - lo as f64)) as f32
}

pub fn rand_chance(p: f32) -> bool {
    rand_range(0.0, 1.0) < p
}

/// A seed for a new run, from the operating system's randomness (which is where
/// Rust gets the keys of its hash maps) and not from the clock.
pub fn fresh_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_always_gives_the_same_numbers() {
        // Written down on purpose: if these change, every replay ever made breaks.
        seed(42);
        let got = [next(), next(), next(), next()];
        seed(42);
        assert_eq!(got, [next(), next(), next(), next()]);
        assert_eq!(got, KNOWN);
        seed(43);
        assert_ne!(next(), got[0]);
        assert!((0..1000).all(|_| (2.0..=5.0).contains(&rand_range(2.0, 5.0))));
        assert_ne!(fresh_seed(), fresh_seed());
    }
    const KNOWN: [u32; 4] = [3270867926, 1795671209, 1924641435, 1143034755];
}

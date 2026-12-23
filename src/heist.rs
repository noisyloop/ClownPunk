//! The rules of the heist, with no world or graphics: the loot bag, the wanted
//! level and the upgrade shop.
use crate::config::*;
use crate::interior::Theme;
use crate::save::Save;

// ---------------------------------------------------------------- loot ---

/// What robbing a building is worth: (cash, kilos).
pub fn loot(theme: Theme) -> (u32, f32) {
    match theme {
        Theme::Casino => (1500, 16.0),
        Theme::Bank => (1200, 14.0),
        Theme::Arcade => (500, 7.0),
        Theme::Bowling => (450, 8.0),
        Theme::Club => (600, 5.0),
        Theme::Haunted => (700, 7.0),
        Theme::Chapel => (550, 6.0),
        Theme::SkatePark => (400, 4.0),
        Theme::Coffee => (350, 4.0),
        Theme::Donut => (300, 4.0),
        Theme::Balloon => (300, 2.0),
        Theme::PetShop => (400, 5.0),
    }
}

/// Unbanked loot. Lost if the run ends anywhere but the finish arch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bag {
    pub cash: u32,
    pub kg: f32,
    pub cap: f32,
}

impl Bag {
    pub fn new(bag_level: u32) -> Bag {
        Bag { cash: 0, kg: 0.0, cap: BAG_KG + BAG_KG_PER_LEVEL * bag_level as f32 }
    }
    /// Stuff loot in. If it doesn't all fit you take the share that does.
    /// Returns the cash actually taken.
    pub fn add(&mut self, cash: u32, kg: f32) -> u32 {
        let share = if kg > 0.0 { ((self.cap - self.kg).max(0.0) / kg).min(1.0) } else { 1.0 };
        let got = (cash as f32 * share).round() as u32;
        self.cash += got;
        self.kg = (self.kg + kg * share).min(self.cap);
        got
    }
    /// Skateboard speed multiplier for this load.
    pub fn slowdown(&self) -> f32 {
        (1.0 - SLOW_PER_KG * self.kg).max(SLOWEST)
    }
}

// -------------------------------------------------------------- wanted ---

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wanted {
    pub stars: u8,
    /// Seconds since a cop last saw you.
    pub unseen: f32,
}

impl Wanted {
    pub fn raise(&mut self, by: u8) {
        self.stars = (self.stars + by).min(MAX_STARS);
        self.unseen = 0.0;
    }
    /// Returns true on the tick a star is lost.
    pub fn tick(&mut self, seen: bool, dt: f32) -> bool {
        if self.stars == 0 || seen {
            self.unseen = 0.0;
            return false;
        }
        self.unseen += dt;
        if self.unseen < COOL_SECS {
            return false;
        }
        self.stars -= 1;
        self.unseen = 0.0;
        true
    }
}

// ------------------------------------------------------------ upgrades ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upgrade {
    Bag,
    Board,
    Heart,
    Turbo,
    Battery,
}

impl Upgrade {
    pub const ALL: [Upgrade; 5] = [Upgrade::Bag, Upgrade::Board, Upgrade::Heart, Upgrade::Turbo, Upgrade::Battery];

    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Upgrade::Bag => ("BIGGER BAG", "+10 kg of loot"),
            Upgrade::Board => ("FASTER BOARD", "+6% skating speed"),
            Upgrade::Heart => ("EXTRA HEART", "+1 heart"),
            Upgrade::Turbo => ("LONGER TURBO", "turbo lasts 30% longer"),
            Upgrade::Battery => ("DRONE BATTERY", "+15 s of drone flight"),
        }
    }
    pub fn max_level(self) -> u32 {
        UPGRADES[self as usize].1
    }
    /// Price of the next level, or None when it's maxed out.
    pub fn price(self, level: u32) -> Option<u32> {
        (level < self.max_level()).then(|| UPGRADES[self as usize].0 * (level + 1))
    }
}

/// Buy the next level of `u`. Returns false (and changes nothing) if you can't.
pub fn buy(save: &mut Save, u: Upgrade) -> bool {
    let level = save.upgrades[u as usize];
    match u.price(level) {
        Some(p) if p <= save.money => {
            save.money -= p;
            save.upgrades[u as usize] += 1;
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bag_takes_only_what_fits_and_slows_you() {
        let mut b = Bag::new(0);
        assert_eq!(b.slowdown(), 1.0);
        assert_eq!(b.add(1000, 20.0), 1000);
        assert_eq!(b.add(1000, 10.0), 500, "half fits");
        assert_eq!((b.cash, b.kg), (1500, 25.0));
        assert_eq!(b.add(300, 4.0), 0, "full");
        assert!(b.slowdown() < 0.75 && b.slowdown() >= SLOWEST);
        assert!(Bag::new(2).cap > b.cap);
        for t in Theme::ALL {
            let (cash, kg) = loot(t);
            assert!(cash > 0 && kg > 0.0 && kg <= BAG_KG, "{t:?}");
        }
    }

    #[test]
    fn wanted_rises_to_three_and_cools_one_star_at_a_time_out_of_sight() {
        let mut w = Wanted::default();
        w.raise(2);
        w.raise(2);
        assert_eq!(w.stars, 3);
        for _ in 0..100 {
            assert!(!w.tick(true, 1.0), "never cools while seen");
        }
        let mut lost = 0;
        for _ in 0..(COOL_SECS as i32) {
            lost += w.tick(false, 1.0) as i32;
        }
        assert_eq!((lost, w.stars), (1, 2));
        w.tick(false, COOL_SECS - 1.0);
        w.tick(true, 0.1);
        assert!(!w.tick(false, 2.0), "being seen restarts the timer");
    }

    #[test]
    fn shop_charges_more_each_level_and_stops_at_the_top() {
        let mut s = Save { money: 1000, ..Default::default() };
        assert!(buy(&mut s, Upgrade::Bag));
        assert_eq!((s.money, s.upgrades[0]), (600, 1));
        assert!(!buy(&mut s, Upgrade::Bag), "second level costs 800");
        assert_eq!((s.money, s.upgrades[0]), (600, 1));
        s.money = 1_000_000;
        while buy(&mut s, Upgrade::Bag) {}
        assert_eq!(s.upgrades[0], Upgrade::Bag.max_level());
    }
}

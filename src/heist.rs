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
        Theme::Museum => (2500, 24.0),
        Theme::Jewelry => (1400, 3.0),
        Theme::Sphere => (900, 4.0),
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
    Gun,
    Magnet,
}

impl Upgrade {
    pub const ALL: [Upgrade; 7] = [Upgrade::Bag, Upgrade::Board, Upgrade::Heart, Upgrade::Turbo, Upgrade::Battery, Upgrade::Gun, Upgrade::Magnet];

    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Upgrade::Bag => ("BIGGER BAG", "+10 kg of loot"),
            Upgrade::Board => ("FASTER BOARD", "+6% skating speed"),
            Upgrade::Heart => ("EXTRA HEART", "+1 heart"),
            Upgrade::Turbo => ("LONGER TURBO", "turbo lasts 30% longer"),
            Upgrade::Battery => ("DRONE BATTERY", "+15 s of drone flight"),
            Upgrade::Gun => ("DRONE GUN", "shoots 30% faster"),
            Upgrade::Magnet => ("DRONE MAGNET", "pulls in money sacks"),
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

// ---------------------------------------------------------- difficulty ---

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    #[default]
    Normal,
    Easy,
    Hard,
}

impl Difficulty {
    /// In menu order (keys 1, 2, 3).
    pub const ALL: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard];

    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Difficulty::Easy => ("EASY", "fewer, slower cops and zombies, relaxed games, 80% pay"),
            Difficulty::Normal => ("NORMAL", "the real thing, full pay"),
            Difficulty::Hard => ("HARD", "sharp cops, zombie hordes, brutal games, 150% pay"),
        }
    }
    fn pick(self, easy: f32, hard: f32) -> f32 {
        match self {
            Difficulty::Easy => easy,
            Difficulty::Normal => 1.0,
            Difficulty::Hard => hard,
        }
    }
    /// Multipliers on the numbers in `config.rs`.
    pub fn cop_speed(self) -> f32 {
        self.pick(0.82, 1.1)
    }
    pub fn view(self) -> f32 {
        self.pick(0.72, 1.25)
    }
    pub fn cool(self) -> f32 {
        self.pick(0.65, 1.35)
    }
    pub fn chief_hp(self) -> f32 {
        self.pick(0.7, 1.5)
    }
    pub fn pay(self) -> f32 {
        self.pick(0.8, 1.5)
    }
    /// How many hunt you, given the normal number (cops, police cars). Never
    /// nobody when there should be somebody.
    pub fn crowd(self, normal: usize) -> usize {
        match (self, normal) {
            (_, 0) => 0,
            (Difficulty::Easy, n) => (n - 1).max(1),
            (Difficulty::Normal, n) => n,
            (Difficulty::Hard, n) => n + 1,
        }
    }
    /// Zombies: walking speed, how far they notice you, and how many there are.
    pub fn zombie_speed(self) -> f32 {
        self.pick(0.8, 1.25)
    }
    pub fn zombie_aggro(self) -> f32 {
        self.pick(0.75, 1.3)
    }
    pub fn zombie_count(self) -> f32 {
        self.pick(0.7, 1.4)
    }
    /// Mini-games: how fast things move, seconds on the clock, and mistakes allowed.
    pub fn game_pace(self) -> f32 {
        self.pick(0.8, 1.2)
    }
    pub fn game_time(self) -> f32 {
        self.pick(1.3, 0.85)
    }
    pub fn game_strikes(self, normal: u32) -> u32 {
        match (self, normal) {
            (_, 0) => 0, // 0 = mistakes don't count
            (Difficulty::Easy, n) => n + 2,
            (Difficulty::Normal, n) => n,
            (Difficulty::Hard, n) => (n - 1).max(1),
        }
    }
}

// ------------------------------------------------------------ gadgets ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gadget {
    Banana,
    Smoke,
    Decoy,
    Pie,
}

impl Gadget {
    pub const ALL: [Gadget; 4] = [Gadget::Banana, Gadget::Smoke, Gadget::Decoy, Gadget::Pie];

    pub fn label(self) -> (&'static str, &'static str) {
        match self {
            Gadget::Banana => ("BANANA PEEL", "trips cops, spins police cars"),
            Gadget::Smoke => ("SMOKE BOMB", "nobody sees through it"),
            Gadget::Decoy => ("DECOY CLOWN", "cops chase it, not you"),
            Gadget::Pie => ("CREAM PIE", "blinds a cop"),
        }
    }
}

pub fn buy_gadget(save: &mut Save, g: Gadget) -> bool {
    let i = g as usize;
    if save.gadgets[i] >= GADGET_MAX || save.money < GADGET_PRICE[i] {
        return false;
    }
    save.money -= GADGET_PRICE[i];
    save.gadgets[i] += 1;
    true
}

// -------------------------------------------------------------- style ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wear {
    Outfit,
    Horn,
    Paint,
}

/// Just for looks (and honks): (name, price, where it goes, two colours).
type Style = (&'static str, u32, Wear, [(f32, f32, f32); 2]);
pub const STYLES: [Style; 9] = [
    ("MIDNIGHT SUIT", 150, Wear::Outfit, [(0.12, 0.1, 0.22), (0.7, 0.3, 1.0)]),
    ("CIRCUS STRIPES", 250, Wear::Outfit, [(0.95, 0.95, 0.95), (0.95, 0.12, 0.15)]),
    ("SOLID GOLD SUIT", 900, Wear::Outfit, [(1.0, 0.78, 0.15), (1.0, 0.95, 0.6)]),
    ("TRUCK HORN", 200, Wear::Horn, [(0.6, 0.6, 0.7), (0.3, 0.3, 0.4)]),
    ("CIRCUS HORN", 350, Wear::Horn, [(1.0, 0.85, 0.1), (0.95, 0.12, 0.15)]),
    ("HOT PINK PAINT", 200, Wear::Paint, [(1.0, 0.15, 0.7), (1.0, 0.15, 0.7)]),
    ("SLIME GREEN PAINT", 200, Wear::Paint, [(0.45, 1.0, 0.2), (0.45, 1.0, 0.2)]),
    ("BLACKOUT PAINT", 300, Wear::Paint, [(0.06, 0.06, 0.08), (0.06, 0.06, 0.08)]),
    ("GOLD PAINT", 900, Wear::Paint, [(1.0, 0.78, 0.15), (1.0, 0.78, 0.15)]),
];

/// Buy style `i`, or put on / take off one you own. False if you can't afford it.
pub fn use_style(save: &mut Save, i: usize) -> bool {
    let (_, price, wear, _) = STYLES[i];
    let slot = wear as usize;
    let mine = i as u32 + 1;
    if save.owns(i) {
        save.worn[slot] = if save.worn[slot] == mine { 0 } else { mine };
        return true;
    }
    if save.money < price {
        return false;
    }
    save.money -= price;
    save.styles |= 1 << i;
    save.worn[slot] = mine;
    true
}

// ----------------------------------------------------------- presents ---

/// Hand out the starter pack (once ever) or the daily gift (once a day, if you
/// finished a run since the last one). Without the internet there is no clock to
/// trust, so the run is what keeps a moved clock from printing money.
/// `day` counts days since 1970. Returns the cash given.
pub fn presents(save: &mut Save, day: u32) -> u32 {
    let cash = if save.starter == 0 {
        save.starter = 1;
        for (have, more) in save.gadgets.iter_mut().zip(STARTER_GADGETS) {
            *have = (*have + more).min(GADGET_MAX);
        }
        STARTER_CASH
    } else if day < save.gift_day {
        // The clock was wrong before, or is now. Start counting from here.
        save.gift_day = day;
        return 0;
    } else if day > save.gift_day && save.runs > save.gift_runs {
        DAILY_CASH
    } else {
        return 0;
    };
    save.gift_day = day;
    save.gift_runs = save.runs;
    save.money = (save.money + cash).min(MAX_MONEY);
    cash
}

// --------------------------------------------------------------- jobs ---

/// One random job a run. Do it and reach the arch for the bonus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    QuietBank,
    BigHaul,
    Atms,
    Truck,
    Race,
    Rings,
    GoldenClown,
    Untouched,
    Balloons,
}

/// What the jobs count during a run.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub quiet_bank: bool,
    pub golden_clown: bool,
    pub atms: u32,
    pub trucks: u32,
    pub races: u32,
    pub rings: u32,
    pub hits: u32,
    pub balloons: u32,
}

impl Job {
    pub const ALL: [Job; 9] = [Job::QuietBank, Job::BigHaul, Job::Atms, Job::Truck, Job::Race, Job::Rings, Job::GoldenClown, Job::Untouched, Job::Balloons];

    /// What to do, and the bonus.
    pub fn label(self) -> (&'static str, u32) {
        match self {
            Job::QuietBank => ("Rob the bank with no stars", 800),
            Job::BigHaul => ("Bank $2000 in one run", 600),
            Job::Atms => ("Smash 3 ATMs", 400),
            Job::Truck => ("Wreck the armored truck", 500),
            Job::Race => ("Win a drone race", 400),
            Job::Rings => ("Fly a car through 3 rings", 400),
            Job::GoldenClown => ("Steal the golden clown", 1000),
            Job::Untouched => ("Escape without losing a heart", 500),
            Job::Balloons => ("Pop 10 balloons on the big wheel", 400),
        }
    }
    /// (done, needed) with `cash` in the bag.
    pub fn progress(self, t: &Tally, cash: u32) -> (u32, u32) {
        match self {
            Job::QuietBank => (t.quiet_bank as u32, 1),
            Job::BigHaul => (cash, 2000),
            Job::Atms => (t.atms, 3),
            Job::Truck => (t.trucks, 1),
            Job::Race => (t.races, 1),
            Job::Rings => (t.rings, 3),
            Job::GoldenClown => (t.golden_clown as u32, 1),
            Job::Untouched => ((t.hits == 0) as u32, 1),
            Job::Balloons => (t.balloons, 10),
        }
    }
    pub fn done(self, t: &Tally, cash: u32) -> bool {
        let (have, need) = self.progress(t, cash);
        have >= need
    }
}

// -------------------------------------------------------------- slots ---

pub const REEL: [&str; 5] = ["CLOWN", "7", "BELL", "CHERRY", "PIE"];

/// One pull of a slot machine for `r` in 0..1: the reels and the payout multiple.
/// Pays back 92% on average, so the house wins in the end.
pub fn slot_pull(r: f32, blank: usize) -> ([usize; 3], u32) {
    match r {
        r if r < 0.01 => ([0; 3], 20),
        r if r < 0.04 => ([1; 3], 8),
        r if r < 0.10 => ([2; 3], 4),
        r if r < 0.22 => ([3; 3], 2),
        // Never three alike.
        _ => ([blank % 5, (blank / 5) % 5, (blank % 5 + 1 + blank / 25 % 4) % 5], 0),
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

    #[test]
    fn presents_come_once_and_then_daily() {
        let mut s = Save { money: 40, ..Default::default() };
        assert_eq!(presents(&mut s, 100), STARTER_CASH);
        assert_eq!((s.money, s.gadgets), (40 + STARTER_CASH, STARTER_GADGETS));
        assert_eq!(presents(&mut s, 100), 0);
        assert_eq!(presents(&mut s, 101), 0, "play first");
        s.runs += 1;
        assert_eq!(presents(&mut s, 101), DAILY_CASH);
        s.runs += 1;
        assert_eq!((presents(&mut s, 101), presents(&mut s, 90), presents(&mut s, 90)), (0, 0, 0), "turning the clock back pays nothing");
    }

    #[test]
    fn moving_the_clock_forward_pays_at_most_one_gift_per_finished_run() {
        let mut s = Save { starter: 1, gift_day: 100, runs: 5, ..Default::default() };
        for day in 101..1101 {
            presents(&mut s, day);
        }
        assert!(s.money <= DAILY_CASH, "a thousand fake days paid ${}", s.money);
        s.runs += 1;
        assert_eq!(presents(&mut s, 1101), DAILY_CASH, "an honest player still gets theirs");
    }

    #[test]
    fn a_clock_that_was_wrong_once_does_not_stop_gifts_for_years() {
        let mut s = Save { starter: 1, gift_day: 30_000, runs: 5, ..Default::default() };
        assert_eq!(presents(&mut s, 20_000), 0, "nothing on the day the clock is put right");
        assert_eq!(presents(&mut s, 20_001), DAILY_CASH);
    }

    #[test]
    fn gadgets_and_styles_are_bought_once_paid_for() {
        let mut s = Save { money: 400, ..Default::default() };
        assert!(buy_gadget(&mut s, Gadget::Smoke));
        assert_eq!((s.money, s.gadgets), (340, [0, 1, 0, 0]));
        s.gadgets[0] = GADGET_MAX;
        assert!(!buy_gadget(&mut s, Gadget::Banana), "pockets full");
        assert!(use_style(&mut s, 0));
        assert_eq!((s.money, s.worn), (190, [1, 0, 0]));
        assert!(!use_style(&mut s, 1), "too dear");
        assert!(use_style(&mut s, 0) && s.worn[0] == 0 && s.money == 190, "taking it off is free");
    }

    #[test]
    fn slots_favour_the_house_slightly() {
        let n = 100_000;
        let back: u32 = (0..n).map(|i| slot_pull(i as f32 / n as f32, 0).1).sum();
        let rate = back as f32 / n as f32;
        assert!((0.88..0.96).contains(&rate), "pays back {rate}");
        for blank in 0..100 {
            let (r, win) = slot_pull(0.9, blank);
            assert!(win == 0 && !(r[0] == r[1] && r[1] == r[2]), "{r:?}");
        }
    }

    #[test]
    fn every_job_starts_undone_except_staying_untouched() {
        for j in Job::ALL {
            assert_eq!(j.done(&Tally::default(), 0), j == Job::Untouched, "{j:?}");
        }
        assert!(!Job::Untouched.done(&Tally { hits: 1, ..Default::default() }, 0));
        assert!(Job::BigHaul.done(&Tally::default(), 2000) && !Job::BigHaul.done(&Tally::default(), 1999));
    }
}

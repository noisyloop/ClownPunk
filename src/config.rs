//! Every number that tunes the heist: loot, cops, drone and upgrades.

// ---- loot ----
/// Weight the bag holds with no upgrades, and what each bag upgrade adds.
pub const BAG_KG: f32 = 25.0;
pub const BAG_KG_PER_LEVEL: f32 = 10.0;
/// Skateboard speed lost per kilo carried, and the slowest a full bag makes you.
pub const SLOW_PER_KG: f32 = 0.012;
pub const SLOWEST: f32 = 0.55;
/// The UFO won't lift off with more than this (it would make every getaway free).
pub const UFO_MAX_KG: f32 = 10.0;

/// Money sacks lying in the lot and along the Strip.
pub const SACK_CASH: u32 = 40;
pub const SACK_KG: f32 = 0.3;

// ---- wanted level ----
pub const MAX_STARS: u8 = 3;
/// Seconds out of every cop's sight to lose one star (frozen inside buildings).
pub const COOL_SECS: f32 = 13.0;

// ---- cops ----
/// On-foot chase speed at 1, 2 and 3 stars (an unloaded skater does 7).
pub const COP_SPEED: [f32; 3] = [5.5, 6.1, 6.7];
pub const COP_WALK: f32 = 2.0;
/// How many cops hunt you at 0..3 stars.
pub const COP_COUNT: [usize; 4] = [0, 2, 4, 6];
pub const COP_SPAWN_EVERY: f32 = 2.5;
pub const VIEW_RANGE: f32 = 31.0;
/// Half the width of a cop's vision cone, in radians.
pub const VIEW_HALF: f32 = 0.7;
/// Cops notice you this close whichever way they face.
pub const VIEW_NEAR: f32 = 4.0;
pub const STUN_SECS: f32 = 5.0;
pub const RUN_OVER_SECS: f32 = 10.0;
pub const SEARCH_SECS: f32 = 8.0;
pub const PISTOL_NOISE: f32 = 30.0;
/// A cop next to a car slower than this drags you out after `DRAG_SECS`.
pub const DRAG_SPEED: f32 = 3.0;
pub const DRAG_SECS: f32 = 1.2;

// ---- drone ----
pub const DRONE_SPEED: f32 = 16.0;
pub const DRONE_CLIMB: f32 = 7.0;
pub const DRONE_BATTERY: f32 = 45.0;
pub const DRONE_BATTERY_PER_LEVEL: f32 = 15.0;
/// Battery seconds regained per second while docked.
pub const DRONE_CHARGE: f32 = 0.4;
pub const DRONE_RANGE: f32 = 120.0;
/// Hitting something faster than this wrecks it for the run.
pub const DRONE_CRASH: f32 = 9.0;
pub const HONK_NOISE: f32 = 40.0;
pub const HONK_COOLDOWN: f32 = 4.0;
pub const DRONE_GUN_COOLDOWN: f32 = 0.25;
pub const DRONE_GUN_RANGE: f32 = 60.0;
/// Battery seconds each shot uses.
pub const DRONE_GUN_COST: f32 = 0.4;
pub const TAG_RANGE: f32 = 60.0;
pub const TAG_SECS: f32 = 25.0;
pub const PARCEL_CASH: u32 = 200;
pub const PARCEL_KG: f32 = 1.0;

// ---- upgrades: (first price, highest level); level n+1 costs price * (n + 1) ----
pub const UPGRADES: [(u32, u32); 7] = [(400, 3), (500, 3), (800, 2), (400, 3), (300, 3), (600, 2), (500, 2)];
/// Each gun level takes this share off the drone's time between shots.
pub const DRONE_GUN_PER_LEVEL: f32 = 0.3;
/// How far the magnet reaches at level 0, 1 and 2.
pub const MAGNET_REACH: [f32; 3] = [0.0, 8.0, 14.0];
pub const BOARD_PER_LEVEL: f32 = 0.06;
pub const TURBO_PER_LEVEL: f32 = 0.3;

// ---- presents ----
/// In your pocket the first time you play, and once a day after that.
pub const STARTER_CASH: u32 = 500;
pub const STARTER_GADGETS: [u32; 4] = [3, 1, 1, 3];
pub const DAILY_CASH: u32 = 100;

// ---- gadgets: banana, smoke, decoy, pie ----
pub const GADGET_PRICE: [u32; 4] = [30, 60, 80, 20];
pub const GADGET_MAX: u32 = 9;
pub const SLIP_SECS: f32 = 6.0;
pub const SMOKE_SECS: f32 = 10.0;
pub const SMOKE_RADIUS: f32 = 6.0;
pub const DECOY_SECS: f32 = 12.0;
pub const DECOY_RANGE: f32 = 55.0;
/// A cop with a face full of pie sees nothing for this long.
pub const PIE_SECS: f32 = 7.0;
pub const PIE_SPEED: f32 = 22.0;

// ---- street ----
pub const ATM_HP: f32 = 5.0;
pub const ATM_SACKS: usize = 6;
pub const TRUCK_SPEED: f32 = 9.0;
/// Rams to wreck it, sacks per ram, and sacks when it goes.
pub const TRUCK_HP: u32 = 4;
pub const TRUCK_SACKS: usize = 3;
pub const TRUCK_JACKPOT: usize = 8;
/// Hit it at least this hard (m/s).
pub const RAM_SPEED: f32 = 6.0;
pub const PIE_GAME_SECS: f32 = 20.0;
pub const PIE_CASH: u32 = 20;
pub const RING_CASH: u32 = 100;
pub const JUMP_CASH: u32 = 50;
pub const RACE_SECS: f32 = 18.0;
pub const RACE_CASH: u32 = 300;
pub const SLOT_BET: u32 = 20;

// ---- police cars and the chief ----
/// Police cars after you at 0..3 stars while you drive.
pub const CRUISERS: [usize; 4] = [0, 0, 1, 2];
/// Every this many hard rams costs a heart.
pub const DENTS_PER_HEART: u32 = 3;
pub const CHIEF_HP: f32 = 12.0;
/// Seconds at three stars before the chief takes off.
pub const CHIEF_DELAY: f32 = 8.0;
pub const CHIEF_SACKS: usize = 12;

// ---- people ----
/// Strollers along the whole Strip.
pub const PEOPLE: usize = 64;
/// How many of the people you hurt call the cops (0.12 = about one in eight).
pub const PEOPLE_TELL: f32 = 0.12;
/// Seconds they stay down.
pub const PEOPLE_DOWN_SECS: f32 = 3.5;
/// How far a gunshot scares them.
pub const PEOPLE_SCARE: f32 = 26.0;

// ---- the sights ----
/// Seconds for one turn of the big wheel.
pub const WHEEL_SECS: f32 = 60.0;
pub const WHEEL_BALLOONS: usize = 14;
pub const BALLOON_CASH: u32 = 30;
/// For popping every one of them.
pub const WHEEL_PRIZE: u32 = 300;

// ------------------------------------------------------------ limits ---

/// The highest combo multiplier.
pub const MAX_COMBO: u32 = 5;
/// Far beyond any real score or bank balance. A save file asking for more is cut to this.
pub const MAX_SCORE: u32 = 99_999_999;
pub const MAX_MONEY: u32 = 99_999_999;

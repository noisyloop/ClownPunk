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
pub const COOL_SECS: f32 = 12.0;

// ---- cops ----
/// On-foot chase speed at 1, 2 and 3 stars (an unloaded skater does 7).
pub const COP_SPEED: [f32; 3] = [5.2, 5.8, 6.4];
pub const COP_WALK: f32 = 2.0;
/// How many cops hunt you at 0..3 stars.
pub const COP_COUNT: [usize; 4] = [0, 2, 4, 6];
pub const COP_SPAWN_EVERY: f32 = 2.5;
pub const VIEW_RANGE: f32 = 28.0;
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
pub const UPGRADES: [(u32, u32); 5] = [(400, 3), (500, 3), (800, 2), (400, 3), (300, 3)];
pub const BOARD_PER_LEVEL: f32 = 0.06;
pub const TURBO_PER_LEVEL: f32 = 0.3;

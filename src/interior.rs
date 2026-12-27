//! Building interiors: small themed arenas you enter through a door on the Strip.
//!
//! An interior is just data (`Interior` for drawing, `solids` for collision) built
//! around `CENTRE`, a spot far away from the street, so nothing on the Strip ever
//! touches it. Entering moves the player there and adds the boxes to the world's
//! statics; leaving removes them again. A future real-city map can describe its
//! buildings the same way: a footprint, a door and a list of furniture.
use crate::collision::Obb;
use crate::math::Vec2;

/// Interiors are built around this point, far from the Strip and the lot.
pub const CENTRE: Vec2 = Vec2::new(5000.0, 5000.0);
/// Anything with x beyond this is inside a building (used to tell zombies apart).
pub const INSIDE_X: f32 = 3000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Casino,
    Club,
    Arcade,
    Coffee,
    Bowling,
    SkatePark,
    Bank,
    Donut,
    Chapel,
    Balloon,
    Haunted,
    PetShop,
    Museum,
    Jewelry,
    Sphere,
}

impl Theme {
    pub const ALL: [Theme; 15] = [
        Theme::Casino,
        Theme::Club,
        Theme::Arcade,
        Theme::Coffee,
        Theme::Bowling,
        Theme::SkatePark,
        Theme::Bank,
        Theme::Donut,
        Theme::Chapel,
        Theme::Balloon,
        Theme::Haunted,
        Theme::PetShop,
        Theme::Museum,
        Theme::Jewelry,
        Theme::Sphere,
    ];

    /// Half the floor size (x = length, z = width).
    pub fn half(self) -> Vec2 {
        match self {
            Theme::Casino => Vec2::new(36.0, 24.0),
            Theme::Club => Vec2::new(30.0, 20.0),
            Theme::Arcade => Vec2::new(32.0, 22.0),
            Theme::Coffee => Vec2::new(24.0, 16.0),
            Theme::Bowling => Vec2::new(34.0, 18.0),
            Theme::SkatePark => Vec2::new(36.0, 24.0),
            Theme::Bank => Vec2::new(34.0, 20.0),
            Theme::Donut => Vec2::new(26.0, 18.0),
            Theme::Chapel => Vec2::new(26.0, 18.0),
            Theme::Balloon => Vec2::new(28.0, 18.0),
            Theme::Haunted => Vec2::new(30.0, 20.0),
            Theme::PetShop => Vec2::new(30.0, 20.0),
            Theme::Museum => Vec2::new(34.0, 22.0),
            Theme::Jewelry => Vec2::new(26.0, 17.0),
            Theme::Sphere => Vec2::new(24.0, 24.0),
        }
    }
    /// Zombies waiting inside when you walk in (only the casino heist starts with any).
    pub fn zombies(self) -> usize {
        match self {
            Theme::Casino => 4,
            _ => 0,
        }
    }
    /// Index into `world::NEON` for the theme's main colour.
    pub fn neon(self) -> usize {
        match self {
            Theme::Casino => 3,
            Theme::Club => 2,
            Theme::Arcade => 1,
            Theme::Coffee => 5,
            Theme::Bowling => 1,
            Theme::SkatePark => 4,
            Theme::Bank => 3,
            Theme::Donut => 0,
            Theme::Chapel => 0,
            Theme::Balloon => 2,
            Theme::Haunted => 4,
            Theme::PetShop => 5,
            Theme::Museum => 3,
            Theme::Jewelry => 1,
            Theme::Sphere => 2,
        }
    }
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Theme::Casino => &["GOLDEN SLOT CASINO", "LUCKY CLOWN CASINO", "ROYAL FLUSH CASINO"],
            Theme::Club => &["NEON PIT NIGHTCLUB", "MOSH ROOM CLUB", "BASS DROP CLUB"],
            Theme::Arcade => &["PIXEL PALACE ARCADE", "TOKEN TOWN ARCADE", "JOYSTICK ARCADE"],
            Theme::Coffee => &["HONK & BEAN COFFEE", "THE DRIP CLOWN CAFE", "BIG CUP COFFEE"],
            Theme::Bowling => &["STRIKE CITY LANES", "GUTTER CLOWN BOWL", "SPLIT HAPPENS LANES"],
            Theme::SkatePark => &["GRIND HOUSE SKATEPARK", "HALFPIPE HEAVEN", "OLLIE DOME"],
            Theme::Bank => &["FIRST CLOWN BANK", "NEON SAVINGS & LOAN", "BIG TOP BANK"],
            Theme::Donut => &["SPRINKLE DONUTS", "GLAZED & CONFUSED", "HOLY DONUT"],
            Theme::Chapel => &["LITTLE CLOWN CHAPEL", "HONK OF LOVE CHAPEL", "TIL DEATH CHAPEL"],
            Theme::Balloon => &["BIG POP BALLOONS", "HOT AIR HOUSE", "BALLOON BOUTIQUE"],
            Theme::Haunted => &["HAUNTED HOTEL", "CRYPT NIGHT MOTEL", "GRAVE TIMES INN"],
            Theme::PetShop => &["RUBBER CHICKEN PETS", "CLUCK STOP PET SHOP", "BAWK BAWK PETS"],
            Theme::Museum => &["MUSEUM OF CLOWNS", "HALL OF HONKS", "THE RED NOSE GALLERY"],
            Theme::Jewelry => &["ICE ICE CLOWN", "BLING RING JEWELS", "CARATS & CREAM"],
            Theme::Sphere => &["THE HONKOSPHERE"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FurnKind {
    Slot,
    Table,
    Pillar,
    Bar,
    Booth,
    Speaker,
    Sofa,
    Cabinet,
    /// A long waist-high rail or counter (shooting-gallery counter, bowling foul line).
    Rail,
    /// Coffee counter with a till.
    Counter,
    /// Coffee station against the wall (espresso, milk...).
    Machine,
    QuarterPipe,
    FunBox,
    Pew,
    Altar,
    /// Bank teller desk.
    Desk,
    /// Glass display case / shelf.
    Display,
    Coffin,
    Tomb,
    Cage,
}

/// One piece of furniture. Its front faces local +x (heading `yaw`).
#[derive(Clone, Copy, Debug)]
pub struct Furn {
    pub pos: Vec2,
    pub yaw: f32,
    pub kind: FurnKind,
    /// Index into the neon palette.
    pub col: usize,
    /// Half-size of the footprint (x along the front, z across).
    pub half: Vec2,
}

impl FurnKind {
    /// Default half-size of the footprint (x along the front, z across).
    pub fn half(self) -> Vec2 {
        match self {
            FurnKind::Slot => Vec2::new(0.45, 0.8),
            FurnKind::Table => Vec2::new(1.1, 1.1),
            FurnKind::Pillar => Vec2::new(0.6, 0.6),
            FurnKind::Bar => Vec2::new(0.9, 10.0),
            FurnKind::Booth => Vec2::new(1.5, 3.0),
            FurnKind::Speaker => Vec2::new(0.7, 0.7),
            FurnKind::Sofa => Vec2::new(0.55, 1.3),
            FurnKind::Cabinet => Vec2::new(0.45, 0.5),
            FurnKind::Rail => Vec2::new(0.3, 4.0),
            FurnKind::Counter => Vec2::new(0.6, 3.0),
            FurnKind::Machine => Vec2::new(0.6, 1.1),
            FurnKind::QuarterPipe => Vec2::new(1.6, 5.0),
            FurnKind::FunBox => Vec2::new(1.6, 2.6),
            FurnKind::Pew => Vec2::new(0.4, 4.5),
            FurnKind::Altar => Vec2::new(0.8, 2.5),
            FurnKind::Desk => Vec2::new(0.6, 2.5),
            FurnKind::Display => Vec2::new(0.6, 3.0),
            FurnKind::Coffin => Vec2::new(1.1, 0.5),
            FurnKind::Tomb => Vec2::new(0.25, 0.6),
            FurnKind::Cage => Vec2::new(0.8, 0.8),
        }
    }
    pub fn height(self, ceiling: f32) -> f32 {
        match self {
            FurnKind::Slot => 2.0,
            FurnKind::Table => 1.0,
            FurnKind::Pillar => ceiling,
            FurnKind::Bar => 1.2,
            FurnKind::Booth => 1.3,
            FurnKind::Speaker => 2.6,
            FurnKind::Sofa => 0.9,
            FurnKind::Cabinet => 1.9,
            FurnKind::Rail => 1.05,
            FurnKind::Counter => 1.1,
            FurnKind::Machine => 1.9,
            FurnKind::QuarterPipe => 2.4,
            FurnKind::FunBox => 0.8,
            FurnKind::Pew => 1.0,
            FurnKind::Altar => 1.2,
            FurnKind::Desk => 1.2,
            FurnKind::Display => 1.3,
            FurnKind::Coffin => 0.7,
            FurnKind::Tomb => 1.3,
            FurnKind::Cage => 1.6,
        }
    }
}

impl Furn {
    /// Half-size of the footprint (x along the front, z across) and the height.
    pub fn footprint(&self, ceiling: f32) -> (Vec2, f32) {
        (self.half, self.kind.height(ceiling))
    }
}

pub struct Interior {
    pub theme: Theme,
    pub centre: Vec2,
    pub half: Vec2,
    pub height: f32,
    pub furniture: Vec<Furn>,
}

impl Interior {
    /// Where you stand to leave (just inside the west wall).
    pub fn exit_spot(&self) -> Vec2 {
        self.centre + Vec2::new(-self.half.x + 1.2, 0.0)
    }
    /// Where you arrive.
    pub fn entry_spot(&self) -> Vec2 {
        self.centre + Vec2::new(-self.half.x + 4.0, 0.0)
    }
}

pub struct Built {
    pub interior: Interior,
    /// Walls and furniture as collision boxes.
    pub solids: Vec<Obb>,
}

const HALF_PI: f32 = std::f32::consts::FRAC_PI_2;

// Fixed layout numbers shared with the activities (local coordinates, from `CENTRE`).
/// Arcade: the shooting-gallery counter you shoot over.
pub const GALLERY_COUNTER_X: f32 = 6.0;
/// Coffee shop: the stations along the east wall and the counter where you serve.
pub const COFFEE_STATION_X: f32 = 21.8;
pub const COFFEE_STATION_Z: [f32; 4] = [-9.0, -3.0, 3.0, 9.0];
pub const COFFEE_COUNTER: Vec2 = Vec2::new(2.0, 0.0);
/// Bowling: the foul line (a rail you roll the ball under) and the head pin.
pub const FOUL_X: f32 = -12.0;
pub const HEAD_PIN_X: f32 = 14.0;
pub const LANE_HALF: f32 = 1.8;
/// Chapel: where the four bells hang.
pub const BELL_X: f32 = 20.0;
pub const BELL_Z: [f32; 4] = [-6.0, -2.0, 2.0, 6.0];
pub const BELL_Y: f32 = 4.8;
/// Casino: where you stand to crack the vault in the east wall.
pub const CASINO_VAULT: Vec2 = Vec2::new(33.0, 0.0);
/// Haunted hotel: the coffins the dead climb out of.
pub const COFFINS: [(f32, f32); 6] = [(12.0, -12.0), (12.0, 12.0), (20.0, -6.0), (20.0, 6.0), (26.0, -14.0), (26.0, 14.0)];

/// Museum: the golden clown, and the lanes the guards walk (x, start z, end z).
pub const STATUE: Vec2 = Vec2::new(29.0, 0.0);
pub const GUARD_LANES: [(f32, f32, f32); 4] = [(-12.0, -18.0, 18.0), (0.0, 18.0, -18.0), (12.0, -18.0, 18.0), (23.0, 15.0, -15.0)];
/// Jewelry store: the glass cases.
pub const JEWEL_CASES: [(f32, f32); 14] = [
    (-10.0, -10.0), (-10.0, 0.0), (-10.0, 10.0), (-2.0, -10.0), (-2.0, 0.0), (-2.0, 10.0), (6.0, -10.0),
    (6.0, 0.0), (6.0, 10.0), (14.0, -10.0), (14.0, 0.0), (14.0, 10.0), (21.0, -5.0), (21.0, 5.0),
];

/// The Sphere: how big the dome screen is.
pub const DOME_R: f32 = 26.2;

pub fn build(theme: Theme) -> Built {
    let half = theme.half();
    let height = if theme == Theme::Sphere { DOME_R } else { 11.0 };
    let mut f: Vec<Furn> = Vec::new();
    let n = theme.neon();
    let mut put = |x: f32, z: f32, yaw: f32, kind: FurnKind, col: usize, h: Vec2| {
        f.push(Furn { pos: CENTRE + Vec2::new(x, z), yaw, kind, col, half: h });
    };
    macro_rules! add {
        ($x:expr, $z:expr, $yaw:expr, $kind:expr, $col:expr) => {
            put($x, $z, $yaw, $kind, $col, $kind.half())
        };
    }
    match theme {
        Theme::Casino => {
            // Slot machine rows along both walls and two back-to-back islands; a wide
            // hall down the middle with card tables.
            let mut x = -22.0;
            let mut k = 0usize;
            while x <= 30.0 {
                add!(x, -21.5, HALF_PI, FurnKind::Slot, k);
                add!(x, 21.5, -HALF_PI, FurnKind::Slot, k + 2);
                add!(x, -12.4, -HALF_PI, FurnKind::Slot, k + 1);
                add!(x, -11.2, HALF_PI, FurnKind::Slot, k + 3);
                add!(x, 11.2, -HALF_PI, FurnKind::Slot, k + 4);
                add!(x, 12.4, HALF_PI, FurnKind::Slot, k + 5);
                x += 3.2;
                k += 1;
            }
            for (x, z) in [(-8.0, 3.0), (6.0, -4.0), (20.0, 3.0)] {
                add!(x, z, 0.0, FurnKind::Table, 4);
            }
            for (x, z) in [(-14.0, -17.0), (-14.0, 17.0), (16.0, -17.0), (16.0, 17.0)] {
                add!(x, z, 0.0, FurnKind::Pillar, n);
            }
        }
        Theme::Club => {
            // The dance floor (x -14..14, z -10.5..10.5) stays clear.
            add!(0.0, -18.8, HALF_PI, FurnKind::Bar, 0);
            add!(27.5, 0.0, std::f32::consts::PI, FurnKind::Booth, 1);
            for z in [-6.0, 6.0] {
                add!(27.5, z, std::f32::consts::PI, FurnKind::Speaker, 0);
            }
            for x in [-16.0, -6.0, 4.0, 14.0] {
                add!(x, 18.0, -HALF_PI, FurnKind::Sofa, 2);
            }
            for (x, z) in [(-20.0, -13.0), (-20.0, 13.0), (20.0, -13.0), (20.0, 13.0)] {
                add!(x, z, 0.0, FurnKind::Pillar, n);
            }
        }
        Theme::Arcade => {
            // Cabinets in the west half; a counter right across the room, and the
            // shooting gallery's target rails beyond it.
            let mut x = -22.0;
            let mut k = 0usize;
            while x <= 2.0 {
                add!(x, -20.5, HALF_PI, FurnKind::Cabinet, k);
                add!(x, 20.5, -HALF_PI, FurnKind::Cabinet, k + 1);
                if x >= -18.0 {
                    add!(x, -12.6, -HALF_PI, FurnKind::Cabinet, k + 2);
                    add!(x, -11.4, HALF_PI, FurnKind::Cabinet, k + 3);
                    add!(x, 11.4, -HALF_PI, FurnKind::Cabinet, k + 4);
                    add!(x, 12.6, HALF_PI, FurnKind::Cabinet, k + 5);
                }
                x += 2.4;
                k += 1;
            }
            put(GALLERY_COUNTER_X, 0.0, 0.0, FurnKind::Rail, n, Vec2::new(0.4, half.y));
        }
        Theme::Coffee => {
            for (i, z) in COFFEE_STATION_Z.iter().enumerate() {
                add!(COFFEE_STATION_X, *z, std::f32::consts::PI, FurnKind::Machine, i);
            }
            add!(COFFEE_COUNTER.x, COFFEE_COUNTER.y, std::f32::consts::PI, FurnKind::Counter, n);
            for (x, z) in [(-12.0, -10.0), (-12.0, 10.0), (-4.0, -11.0), (-4.0, 11.0), (10.0, -12.0), (10.0, 12.0)] {
                add!(x, z, 0.0, FurnKind::Table, 5);
            }
            for x in [-14.0, -8.0, -2.0, 4.0, 10.0] {
                add!(x, 15.2, -HALF_PI, FurnKind::Sofa, 0);
            }
        }
        Theme::Bowling => {
            // You roll from the west end; the rail stops you at the foul line (the ball goes under).
            put(FOUL_X, 0.0, 0.0, FurnKind::Rail, n, Vec2::new(0.3, half.y));
            for z in [-12.0, 12.0] {
                add!(-26.0, z, 0.0, FurnKind::Sofa, 1);
                add!(-20.0, z, 0.0, FurnKind::Table, 1);
            }
            add!(-30.0, -15.0, 0.0, FurnKind::Cabinet, 2);
            add!(-30.0, 15.0, 0.0, FurnKind::Cabinet, 3);
        }
        Theme::SkatePark => {
            for x in [-18.0, 0.0, 18.0] {
                add!(x, -21.8, HALF_PI, FurnKind::QuarterPipe, 4);
                add!(x, 21.8, -HALF_PI, FurnKind::QuarterPipe, 1);
            }
            add!(33.5, 0.0, std::f32::consts::PI, FurnKind::QuarterPipe, 2);
            for (x, z, c) in [(-10.0, 8.0, 0), (6.0, -8.0, 1), (20.0, 6.0, 3), (-2.0, 0.0, 2)] {
                add!(x, z, 0.0, FurnKind::FunBox, c);
            }
            for (x, z) in [(12.0, 14.0), (-16.0, -10.0)] {
                put(x, z, HALF_PI, FurnKind::Rail, 3, Vec2::new(0.2, 3.5));
            }
        }
        Theme::Bank => {
            // The laser hall stays empty; teller desks and pillars line the walls.
            for x in [-20.0, -8.0, 4.0, 16.0] {
                add!(x, -18.2, HALF_PI, FurnKind::Desk, 3);
                add!(x, 18.2, -HALF_PI, FurnKind::Desk, 3);
            }
            for x in [-14.0, -2.0, 10.0, 22.0] {
                add!(x, -17.0, 0.0, FurnKind::Pillar, n);
                add!(x, 17.0, 0.0, FurnKind::Pillar, n);
            }
        }
        Theme::Donut => {
            for x in [-12.0, -4.0, 4.0, 12.0, 20.0] {
                add!(x, -16.4, HALF_PI, FurnKind::Display, 0);
                add!(x, 16.4, -HALF_PI, FurnKind::Display, 5);
            }
            add!(-20.0, -10.0, 0.0, FurnKind::Table, 0);
            add!(-20.0, 10.0, 0.0, FurnKind::Table, 0);
        }
        Theme::Chapel => {
            for x in [-12.0, -7.5, -3.0, 1.5, 6.0] {
                for z in [-8.0, 8.0] {
                    add!(x, z, 0.0, FurnKind::Pew, 0);
                }
            }
            add!(14.0, 0.0, std::f32::consts::PI, FurnKind::Altar, 0);
            for (x, z) in [(-18.0, -14.0), (-18.0, 14.0), (16.0, -14.0), (16.0, 14.0)] {
                add!(x, z, 0.0, FurnKind::Pillar, n);
            }
        }
        Theme::Balloon => {
            for x in [-14.0, -6.0, 2.0, 10.0, 18.0] {
                add!(x, -16.4, HALF_PI, FurnKind::Display, 2);
                add!(x, 16.4, -HALF_PI, FurnKind::Display, 1);
            }
            put(-8.0, 0.0, 0.0, FurnKind::Rail, n, Vec2::new(0.3, 3.0));
        }
        Theme::Haunted => {
            for (x, z) in COFFINS {
                add!(x, z, 0.0, FurnKind::Coffin, 4);
            }
            for (x, z) in [(-14.0, -12.0), (-6.0, 14.0), (2.0, -6.0), (4.0, 8.0), (16.0, 0.0), (-10.0, 4.0), (24.0, 0.0)] {
                add!(x, z, 0.0, FurnKind::Tomb, 4);
            }
            for (x, z) in [(-20.0, -16.0), (-20.0, 16.0), (8.0, -16.0), (8.0, 16.0)] {
                add!(x, z, 0.0, FurnKind::Pillar, n);
            }
        }
        Theme::PetShop => {
            for x in [-18.0, -10.0, -2.0, 6.0, 14.0, 22.0] {
                add!(x, -18.6, HALF_PI, FurnKind::Cage, 5);
                add!(x, 18.6, -HALF_PI, FurnKind::Cage, 1);
            }
            for (x, z) in [(-6.0, -7.0), (8.0, 7.0), (18.0, -6.0), (-8.0, 9.0)] {
                add!(x, z, 0.0, FurnKind::FunBox, 5);
            }
        }
        Theme::Museum => {
            // Rows of cases to hide behind, with the guards' lanes between them.
            for (i, x) in [-18.0, -6.0, 6.0, 18.0].into_iter().enumerate() {
                for z in [-14.0, -6.0, 6.0, 14.0] {
                    add!(x, z, 0.0, FurnKind::Display, i);
                }
                add!(x, 0.0, 0.0, FurnKind::Pillar, n);
            }
        }
        Theme::Jewelry => {
            for (i, (x, z)) in JEWEL_CASES.into_iter().enumerate() {
                put(x, z, 0.0, FurnKind::Display, i, Vec2::new(0.6, 1.2));
            }
        }
        Theme::Sphere => {
            // Rows of seats either side of a wide aisle, and a stage at the far end.
            for (k, x) in [-10.0, -5.0, 0.0, 5.0].into_iter().enumerate() {
                for z in [-12.5, -8.5, 8.5, 12.5] {
                    add!(x, z, 0.0, FurnKind::Sofa, k);
                }
            }
            add!(16.0, 0.0, std::f32::consts::PI, FurnKind::Booth, 2);
            for z in [-5.0, 5.0] {
                add!(16.5, z, std::f32::consts::PI, FurnKind::Speaker, 0);
            }
        }
    }

    let mut solids: Vec<Obb> = Vec::new();
    // Four walls, tall and thick, just outside the floor.
    let (cx, cz) = (CENTRE.x, CENTRE.y);
    solids.push(Obb::aabb(cx - half.x - 1.0, cz, 1.0, half.y + 2.0, height + 1.0));
    solids.push(Obb::aabb(cx + half.x + 1.0, cz, 1.0, half.y + 2.0, height + 1.0));
    solids.push(Obb::aabb(cx, cz - half.y - 1.0, half.x + 2.0, 1.0, height + 1.0));
    solids.push(Obb::aabb(cx, cz + half.y + 1.0, half.x + 2.0, 1.0, height + 1.0));
    if theme == Theme::Sphere {
        // The room is round: cut the corners.
        for k in 0..4 {
            let a = std::f32::consts::FRAC_PI_4 + k as f32 * HALF_PI;
            solids.push(Obb::new(CENTRE + Vec2::from_yaw(a) * (half.x + 1.0), Vec2::new(1.0, 12.0), a, height + 1.0));
        }
    }
    for fu in &f {
        let (h, ht) = fu.footprint(height);
        // Footprints are given for yaw 0 (x along the front); turn them with the piece.
        solids.push(Obb::new(fu.pos, h, fu.yaw, ht));
    }
    Built { interior: Interior { theme, centre: CENTRE, half, height, furniture: f }, solids }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_a_clear_entrance_and_furniture_inside_the_walls() {
        for theme in Theme::ALL {
            let b = build(theme);
            let it = &b.interior;
            assert!(it.furniture.len() >= 4, "{theme:?}");
            for fu in &it.furniture {
                let l = fu.pos - it.centre;
                assert!(l.x.abs() <= it.half.x && l.y.abs() <= it.half.y, "{theme:?} furniture outside: {l:?}");
            }
            // Nothing blocks the arrival spot or the exit spot.
            for spot in [it.entry_spot(), it.exit_spot()] {
                for o in &b.solids {
                    assert!(o.push_out(spot, 0.6).is_none(), "{theme:?}: {spot:?} is inside a solid");
                }
            }
        }
    }
}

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
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Casino, Theme::Club, Theme::Arcade];

    /// Half the floor size (x = length, z = width).
    pub fn half(self) -> Vec2 {
        match self {
            Theme::Casino => Vec2::new(36.0, 24.0),
            Theme::Club => Vec2::new(30.0, 20.0),
            Theme::Arcade => Vec2::new(32.0, 22.0),
        }
    }
    pub fn zombies(self) -> usize {
        match self {
            Theme::Casino => 8,
            Theme::Club => 10,
            Theme::Arcade => 9,
        }
    }
    /// Index into `world::NEON` for the theme's main colour.
    pub fn neon(self) -> usize {
        match self {
            Theme::Casino => 3,
            Theme::Club => 2,
            Theme::Arcade => 1,
        }
    }
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Theme::Casino => &["GOLDEN SLOT CASINO", "LUCKY CLOWN CASINO", "ROYAL FLUSH CASINO"],
            Theme::Club => &["NEON PIT NIGHTCLUB", "MOSH ROOM CLUB", "BASS DROP CLUB"],
            Theme::Arcade => &["PIXEL PALACE ARCADE", "TOKEN TOWN ARCADE", "JOYSTICK ARCADE"],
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
}

/// One piece of furniture. Its front faces local +x (heading `yaw`).
#[derive(Clone, Copy, Debug)]
pub struct Furn {
    pub pos: Vec2,
    pub yaw: f32,
    pub kind: FurnKind,
    /// Index into the neon palette.
    pub col: usize,
}

impl Furn {
    /// Half-size of the footprint (x along the front, z across) and the height.
    pub fn footprint(&self, ceiling: f32) -> (Vec2, f32) {
        match self.kind {
            FurnKind::Slot => (Vec2::new(0.45, 0.8), 2.0),
            FurnKind::Table => (Vec2::new(1.1, 1.1), 1.0),
            FurnKind::Pillar => (Vec2::new(0.6, 0.6), ceiling),
            FurnKind::Bar => (Vec2::new(0.9, 10.0), 1.2),
            FurnKind::Booth => (Vec2::new(1.5, 3.0), 1.3),
            FurnKind::Speaker => (Vec2::new(0.7, 0.7), 2.6),
            FurnKind::Sofa => (Vec2::new(0.55, 1.3), 0.9),
            FurnKind::Cabinet => (Vec2::new(0.45, 0.5), 1.9),
        }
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

pub fn build(theme: Theme) -> Built {
    let half = theme.half();
    let height = 11.0;
    let mut f: Vec<Furn> = Vec::new();
    let n = theme.neon();
    let mut add = |x: f32, z: f32, yaw: f32, kind: FurnKind, col: usize| {
        f.push(Furn { pos: CENTRE + Vec2::new(x, z), yaw, kind, col });
    };
    match theme {
        Theme::Casino => {
            // Slot machine rows along both walls and two back-to-back islands; a wide
            // hall down the middle with card tables.
            let mut x = -22.0;
            let mut k = 0usize;
            while x <= 30.0 {
                add(x, -21.5, HALF_PI, FurnKind::Slot, k);
                add(x, 21.5, -HALF_PI, FurnKind::Slot, k + 2);
                add(x, -12.4, -HALF_PI, FurnKind::Slot, k + 1);
                add(x, -11.2, HALF_PI, FurnKind::Slot, k + 3);
                add(x, 11.2, -HALF_PI, FurnKind::Slot, k + 4);
                add(x, 12.4, HALF_PI, FurnKind::Slot, k + 5);
                x += 3.2;
                k += 1;
            }
            for (x, z) in [(-8.0, 3.0), (6.0, -4.0), (20.0, 3.0)] {
                add(x, z, 0.0, FurnKind::Table, 4);
            }
            for (x, z) in [(-14.0, -17.0), (-14.0, 17.0), (16.0, -17.0), (16.0, 17.0)] {
                add(x, z, 0.0, FurnKind::Pillar, n);
            }
        }
        Theme::Club => {
            add(0.0, -18.8, HALF_PI, FurnKind::Bar, 0);
            add(27.5, 0.0, std::f32::consts::PI, FurnKind::Booth, 1);
            for z in [-6.0, 6.0] {
                add(27.5, z, std::f32::consts::PI, FurnKind::Speaker, 0);
            }
            for x in [-16.0, -6.0, 4.0, 14.0] {
                add(x, 18.0, -HALF_PI, FurnKind::Sofa, 2);
            }
            for (x, z) in [(-9.0, -9.0), (-9.0, 9.0), (10.0, -9.0), (10.0, 9.0)] {
                add(x, z, 0.0, FurnKind::Pillar, n);
            }
        }
        Theme::Arcade => {
            let mut x = -22.0;
            let mut k = 0usize;
            while x <= 28.0 {
                add(x, -20.5, HALF_PI, FurnKind::Cabinet, k);
                add(x, 20.5, -HALF_PI, FurnKind::Cabinet, k + 1);
                add(x, -7.6, -HALF_PI, FurnKind::Cabinet, k + 2);
                add(x, -6.4, HALF_PI, FurnKind::Cabinet, k + 3);
                add(x, 6.4, -HALF_PI, FurnKind::Cabinet, k + 4);
                add(x, 7.6, HALF_PI, FurnKind::Cabinet, k + 5);
                x += 2.4;
                k += 1;
            }
            for (x, z) in [(-14.0, -14.0), (-14.0, 14.0), (14.0, -14.0), (14.0, 14.0)] {
                add(x, z, 0.0, FurnKind::Pillar, n);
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
            assert!(it.furniture.len() > 8, "{theme:?}");
            for fu in &it.furniture {
                let l = fu.pos - it.centre;
                assert!(l.x.abs() < it.half.x && l.y.abs() < it.half.y, "{theme:?} furniture outside: {l:?}");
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

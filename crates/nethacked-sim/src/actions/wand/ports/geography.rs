//! The level a zap crosses: what it sees there, what it may change and
//! what it may tell the hero of its wand.

use super::InfalliblePort;
use nethacked_core::engraving::Engraving;
use nethacked_types::{Coord, Direction, Tile};

/// An effect C may call `learnwand` for, with what its test needs to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disclosure {
    /// A ray left the wand (zap.c `weffects`).
    Ray,
    /// The hero felt for secret doors, with or without success (`zapnodir`).
    SecretDoors,
    /// A wand of wishing was zapped (`zapnodir`): the caller asks for the
    /// wish and spends the hero's time.
    Wishing,
    /// A wand of create monster was zapped (`zapnodir`): the caller makes
    /// the monsters and spends the hero's time.
    CreateMonster,
    /// A wand of striking hit the monster here (`bhitm`).
    Struck(Coord),
    /// The monster here took another form (`bhitm`).
    Polymorphed(Coord),
    /// A wand of opening or locking hit the monster here (`bhitm`): the
    /// caller does what it does to the trap there.
    OpensOrLocks(Coord),
    /// A wand of striking broke the closed door here (`bhit`).
    DoorBroken(Coord),
    /// A wand of striking destroyed a drawbridge (`zap_map`).
    DrawbridgeDestroyed(Coord),
    /// A ray of cold passed the water, the lava or the ice here: the caller
    /// does what `zap_over_floor` does to it.
    Froze(Coord),
    /// The hero zapped inside an engulfer (`weffects` with `u.uswallow`):
    /// the caller does what the wand does to it.
    Engulfer,
}

pub trait GeographyFacts {
    /// C `u.uswallow`: the hero is inside an engulfer. Default: never.
    fn engulfed(&self) -> bool {
        false
    }
    fn tile(&self, coord: Coord) -> Tile;
    fn trajectory(&self, origin: Coord, direction: Direction, energy: u32) -> Vec<Coord>;
    fn engraving(&self, coord: Coord) -> Option<Engraving>;
}

pub trait Geography: GeographyFacts {
    /// The zap did what may tell the hero its wand. Default: not recorded.
    fn disclose(&mut self, _shown: Disclosure) {}
    fn reveal_secret_door(&mut self, coord: Coord) -> bool;
    fn collapse_drawbridge(&mut self, coord: Coord);
    fn break_door(&mut self, coord: Coord);
    fn freeze_pool(&mut self, coord: Coord);
    fn erase_engraving(&mut self, coord: Coord);
}

pub trait TryGeographyFacts<E> {
    /// See [`GeographyFacts::engulfed`]. Default: never.
    fn engulfed(&self) -> Result<bool, E> {
        Ok(false)
    }
    fn tile(&self, coord: Coord) -> Result<Tile, E>;
    fn trajectory(&self, origin: Coord, direction: Direction, energy: u32)
        -> Result<Vec<Coord>, E>;
    fn engraving(&self, coord: Coord) -> Result<Option<Engraving>, E>;
}
impl<T: GeographyFacts> TryGeographyFacts<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn engulfed(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.engulfed())
    }
    fn tile(&self, coord: Coord) -> Result<Tile, std::convert::Infallible> {
        Ok(self.0.tile(coord))
    }
    fn trajectory(
        &self,
        origin: Coord,
        direction: Direction,
        energy: u32,
    ) -> Result<Vec<Coord>, std::convert::Infallible> {
        Ok(self.0.trajectory(origin, direction, energy))
    }
    fn engraving(&self, coord: Coord) -> Result<Option<Engraving>, std::convert::Infallible> {
        Ok(self.0.engraving(coord))
    }
}

pub trait TryGeography<E>: TryGeographyFacts<E> {
    /// See [`Geography::disclose`]. Default: not recorded.
    fn disclose(&mut self, _shown: Disclosure) -> Result<(), E> {
        Ok(())
    }
    fn reveal_secret_door(&mut self, coord: Coord) -> Result<bool, E>;
    fn collapse_drawbridge(&mut self, coord: Coord) -> Result<(), E>;
    fn break_door(&mut self, coord: Coord) -> Result<(), E>;
    fn freeze_pool(&mut self, coord: Coord) -> Result<(), E>;
    fn erase_engraving(&mut self, coord: Coord) -> Result<(), E>;
}
impl<T: Geography> TryGeography<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn disclose(&mut self, shown: Disclosure) -> Result<(), std::convert::Infallible> {
        self.0.disclose(shown);
        Ok(())
    }
    fn reveal_secret_door(&mut self, coord: Coord) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.reveal_secret_door(coord))
    }
    fn collapse_drawbridge(&mut self, coord: Coord) -> Result<(), std::convert::Infallible> {
        self.0.collapse_drawbridge(coord);
        Ok(())
    }
    fn break_door(&mut self, coord: Coord) -> Result<(), std::convert::Infallible> {
        self.0.break_door(coord);
        Ok(())
    }
    fn freeze_pool(&mut self, coord: Coord) -> Result<(), std::convert::Infallible> {
        self.0.freeze_pool(coord);
        Ok(())
    }
    fn erase_engraving(&mut self, coord: Coord) -> Result<(), std::convert::Infallible> {
        self.0.erase_engraving(coord);
        Ok(())
    }
}

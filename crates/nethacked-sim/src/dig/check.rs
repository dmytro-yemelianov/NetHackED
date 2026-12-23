//! Whether a square may be dug down (dig.c `dig_check`), card D1.

use nethacked_arena::ActorId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{DigFail, Messages};
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::mtravel::is_pit;
use crate::trap::pits::is_hole;
use crate::trap::undestroyable_trap;
use crate::world::{say, SimulationWorld};

/// Who digs: C's `madeby`, `BY_YOU`, `BY_OBJECT` or a monster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DigBy {
    You,
    /// A wand that breaks, a land mine that blows up.
    Object,
    Monster(ActorId),
}

/// C `enum digcheck_result` (hack.h:328), in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DigCheck {
    Passed,
    PassedDestroyTrap,
    PassedPitOnly,
    FailOnStairs,
    FailOnLadder,
    FailThrone,
    FailAltar,
    FailAirLevel,
    FailWaterLevel,
    FailTooHard,
    FailUndestroyableTrap,
    FailCantDig,
    FailBoulder,
    FailObjPoolOrTrap,
}

impl DigCheck {
    /// C `>= DIGCHECK_FAILED`.
    pub(crate) fn failed(self) -> bool {
        self >= DigCheck::FailOnStairs
    }
}

impl SimulationWorld {
    /// C `Is_airlevel(&u.uz)`.
    // C: dungeon.h Is_airlevel
    pub(crate) fn is_airlevel(&self) -> bool {
        self.made_dungeon()
            .is_some_and(|d| d.is_level(self.u_uz(), d.topology.air_level))
    }

    /// C `Is_firelevel(&u.uz)`.
    // C: dungeon.h Is_firelevel
    pub(crate) fn is_firelevel(&self) -> bool {
        self.made_dungeon()
            .is_some_and(|d| d.is_level(self.u_uz(), d.topology.fire_level))
    }

    /// C `Is_earthlevel(&u.uz)`.
    // C: dungeon.h Is_earthlevel
    pub(crate) fn is_earthlevel(&self) -> bool {
        self.made_dungeon()
            .is_some_and(|d| d.is_level(self.u_uz(), d.topology.earth_level))
    }

    /// C `Is_waterlevel(&u.uz)`.
    // C: dungeon.h Is_waterlevel
    pub(crate) fn is_waterlevel(&self) -> bool {
        self.made_dungeon()
            .is_some_and(|d| d.is_level(self.u_uz(), d.topology.water_level))
    }

    /// C `dig_check(madeby, x, y)`: may `madeby` dig a hole at `at`?
    // C: dig.c dig_check
    pub(crate) fn dig_check(&self, madeby: DigBy, at: Coord) -> DigCheck {
        let trap = self.trap_at(at);
        let tile = self.level.get_tile(at);
        let sq = self.level.sq(at);
        let by_object = madeby == DigBy::Object;
        if self.on_ladder(at) {
            DigCheck::FailOnLadder
        } else if self.on_stairs(at) {
            DigCheck::FailOnStairs
        } else if matches!(tile, Tile::Throne { .. }) && !by_object {
            DigCheck::FailThrone
        } else if matches!(tile, Tile::Altar { sanctum: true, .. })
            || (matches!(tile, Tile::Altar { .. }) && !by_object)
        {
            DigCheck::FailAltar
        } else if self.is_airlevel() {
            DigCheck::FailAirLevel
        } else if self.is_waterlevel() {
            DigCheck::FailWaterLevel
        } else if tile.is_obstructed() && !matches!(tile, Tile::SecretDoor { .. }) && sq.nondiggable
        {
            DigCheck::FailTooHard
        } else if trap.is_some_and(undestroyable_trap) {
            DigCheck::FailUndestroyableTrap
        } else if !self.can_dig_down() && !sq.candig {
            match trap {
                Some(t) if !is_hole(t) && !is_pit(t) => DigCheck::PassedDestroyTrap,
                Some(_) => DigCheck::FailCantDig,
                None => DigCheck::PassedPitOnly,
            }
        } else if self.sobj_at(K::BOULDER, at) {
            DigCheck::FailBoulder
        } else if by_object && (trap.is_some() || tile.is_pool() || tile.is_lava()) {
            // the block against existing traps is mainly to prevent broken
            // wands from turning holes into pits; digging by player handles
            // pools separately
            DigCheck::FailObjPoolOrTrap
        } else {
            DigCheck::Passed
        }
    }

    /// C `digcheck_fail_message(digresult, madeby, x, y)`.
    // C: dig.c digcheck_fail_message
    pub(crate) fn digcheck_fail_message(
        &mut self,
        result: DigCheck,
        madeby: DigBy,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        let chop = madeby == DigBy::You && self.uwep().is_some_and(|w| self.is_axe(w));
        let why = match result {
            DigCheck::Passed
            | DigCheck::PassedDestroyTrap
            | DigCheck::PassedPitOnly
            | DigCheck::FailObjPoolOrTrap => return,
            DigCheck::FailAirLevel => DigFail::Air,
            DigCheck::FailAltar => DigFail::Altar,
            DigCheck::FailBoulder => DigFail::Boulder,
            DigCheck::FailOnLadder => DigFail::Ladder,
            DigCheck::FailOnStairs => DigFail::Stairs,
            DigCheck::FailThrone => DigFail::Throne,
            DigCheck::FailCantDig | DigCheck::FailTooHard | DigCheck::FailUndestroyableTrap => {
                DigFail::TooHard(self.surface(at))
            }
            DigCheck::FailWaterLevel => DigFail::Water,
        };
        say(events, &Messages::dig_fail(why, chop, self.locale));
    }
}

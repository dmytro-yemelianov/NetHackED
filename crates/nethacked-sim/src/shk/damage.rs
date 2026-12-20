//! The stubs of card S2 that other lanes call (X1): each enters `entered_stub` and does what
//! the engine does today at its C call site, until S2 replaces it.

#![allow(unused_imports, clippy::too_many_arguments, clippy::ptr_arg)]

use nethacked_arena::{ActorId, DLevel, ItemId};
use nethacked_dungeon::Stairway;
use nethacked_types::{BranchId, Coord, Direction};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `shk.c` `add_damage` (card S2): a stub until its card replaces it.
    // C: shk.c add_damage
    pub fn add_damage(&mut self, _at: Coord, _cost: i64) {
        self.entered_stub("add_damage");
    }

    /// C `shk.c` `discard_damage_owned_by` (card S2): a stub until its card replaces it.
    // C: shk.c discard_damage_owned_by
    pub fn discard_damage_owned_by(&mut self, _shkp: ActorId) {
        self.entered_stub("discard_damage_owned_by");
    }

    /// C `shk.c` `fix_shop_damage` (card S2): a stub until its card replaces it.
    // C: shk.c fix_shop_damage
    pub fn fix_shop_damage(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("fix_shop_damage");
    }

    /// C `dokick.c` `impact_drop` (card S2): a stub until its card replaces it.
    // C: dokick.c impact_drop
    pub fn impact_drop(
        &mut self,
        _missile: Option<ItemId>,
        _at: Coord,
        _dlev: i16,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("impact_drop");
    }

    /// C `shk.c` `pay_for_damage` (card S2): a stub until its card replaces it.
    // C: shk.c pay_for_damage
    pub fn pay_for_damage(
        &mut self,
        _dmgstr: &str,
        _cant_mollify: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("pay_for_damage");
    }

    /// C `shk.c` `shk_fixes_damage` (card S2): a stub until its card replaces it.
    // C: shk.c shk_fixes_damage
    pub fn shk_fixes_damage(&mut self, _shkp: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("shk_fixes_damage");
    }

    /// C `dig.c` `watch_dig` (card S2): a stub until its card replaces it.
    // C: dig.c watch_dig
    pub fn watch_dig(
        &mut self,
        _mtmp: Option<ActorId>,
        _at: Coord,
        _zap: bool,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("watch_dig");
    }
}

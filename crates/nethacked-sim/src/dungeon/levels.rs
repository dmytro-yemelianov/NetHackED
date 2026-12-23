//! C `dungeon.c`: which level is which. D1's.

use nethacked_arena::DLevel;

use super::{Branch, SLevel};
use crate::world::SimulationWorld;

impl SimulationWorld {
    // C: dungeon.c In_V_tower
    #[allow(non_snake_case)]
    pub fn In_V_tower(&self, _lev: DLevel) -> bool {
        self.entered_stub("In_V_tower");
        false
    }

    // C: dungeon.c In_W_tower
    #[allow(non_snake_case)]
    pub fn In_W_tower(&self, _x: i32, _y: i32, _lev: DLevel) -> bool {
        self.entered_stub("In_W_tower");
        false
    }

    // C: dungeon.c In_mines
    #[allow(non_snake_case)]
    pub fn In_mines(&self, _lev: DLevel) -> bool {
        self.entered_stub("In_mines");
        false
    }

    // C: dungeon.c In_quest
    #[allow(non_snake_case)]
    pub fn In_quest(&self, _lev: DLevel) -> bool {
        self.entered_stub("In_quest");
        false
    }

    // C: dungeon.c On_W_tower_level
    #[allow(non_snake_case)]
    pub fn On_W_tower_level(&self, _lev: DLevel) -> bool {
        self.entered_stub("On_W_tower_level");
        false
    }

    // C: dungeon.c Is_special
    #[allow(non_snake_case)]
    pub fn Is_special(&self, _lev: DLevel) -> Option<&SLevel> {
        self.entered_stub("Is_special");
        None
    }

    // C: dungeon.c find_level
    pub fn find_level(&self, _s: &str) -> Option<&SLevel> {
        self.entered_stub("find_level");
        None
    }

    // C: dungeon.c dungeon_branch
    pub fn dungeon_branch(&self, _s: &str) -> Option<&Branch> {
        self.entered_stub("dungeon_branch");
        None
    }

    // C: dungeon.c at_dgn_entrance
    pub fn at_dgn_entrance(&self, _s: &str) -> bool {
        self.entered_stub("at_dgn_entrance");
        false
    }

    // C: dungeon.c maxledgerno
    pub fn maxledgerno(&self) -> i16 {
        self.entered_stub("maxledgerno");
        0
    }

    // C: dungeon.c ledger_to_dnum
    pub fn ledger_to_dnum(&self, _ledgerno: i16) -> i16 {
        self.entered_stub("ledger_to_dnum");
        0
    }

    // C: dungeon.c ledger_to_dlev
    pub fn ledger_to_dlev(&self, _ledgerno: i16) -> i16 {
        self.entered_stub("ledger_to_dlev");
        0
    }

    // C: dungeon.c single_level_branch
    pub fn single_level_branch(&self, _lev: DLevel) -> bool {
        self.entered_stub("single_level_branch");
        false
    }
}

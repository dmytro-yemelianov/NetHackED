//! The stubs of card E1 of M7b: the card's port replaces each.

use crate::{GameEvent, SimulationWorld};
use nethacked_arena::ItemId;

impl SimulationWorld {
    // C: eat.c Hear_again
    #[allow(non_snake_case)] // C's name
    pub(crate) fn Hear_again(&mut self, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("Hear_again");
        0
    }

    // C: spell.c book_disappears
    pub(crate) fn book_disappears(&mut self, _obj: ItemId) {
        self.entered_stub("book_disappears");
    }

    // C: eat.c cprefx
    pub(crate) fn cprefx(&mut self, _pm: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("cprefx");
    }

    // C: eat.c eating_conducts
    pub(crate) fn eating_conducts(&mut self, _pd: i32) {
        self.entered_stub("eating_conducts");
    }

    // C: eat.c eating_dangerous_corpse
    pub(crate) fn eating_dangerous_corpse(&mut self, _res: i32) -> bool {
        self.entered_stub("eating_dangerous_corpse");
        false
    }

    // C: eat.c eating_glob
    pub(crate) fn eating_glob(&mut self, _glob: ItemId) -> bool {
        self.entered_stub("eating_glob");
        false
    }

    // C: eat.c eatmupdate
    pub(crate) fn eatmupdate(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("eatmupdate");
    }

    // C: eat.c floorfood
    pub(crate) fn floorfood(
        &mut self,
        _verb: &str,
        _corpsecheck: i32,
        _events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        self.entered_stub("floorfood");
        None
    }

    // C: eat.c food_disappears
    pub(crate) fn food_disappears(&mut self, _obj: ItemId) {
        self.entered_stub("food_disappears");
    }

    // C: eat.c maybe_cannibal
    pub(crate) fn maybe_cannibal(
        &mut self,
        _pm: i32,
        _allowmsg: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("maybe_cannibal");
        false
    }

    // C: rumors.c outrumor
    pub(crate) fn outrumor(&mut self, _truth: i32, _mechanism: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("outrumor");
    }
}

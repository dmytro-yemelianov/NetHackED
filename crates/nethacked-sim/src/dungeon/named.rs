//! A level by C's name, for the dev stage of the APIs: the hero goes there
//! as she goes anywhere (do.c `goto_level`).

use nethacked_types::BranchId;

use crate::actions::stairs::goto::Arrival;
use crate::events::GameEvent;
use crate::teleport::goto::branch_of;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The branch and the number in it of the special level `name` (its
    /// file, "oracle" or "castle", or what `lev_by_name` takes for it), or of
    /// the first level of the dungeon `name` ("Sokoban", "the Gnomish Mines"
    /// as "Gnomish Mines"). The hero need not have been there.
    // C: dungeon.c lev_by_name, find_level, find_branch
    pub fn level_by_name(&self, name: &str) -> Option<(BranchId, usize)> {
        let name = self.known_level_name(name.trim());
        let lev = match self.find_level(name) {
            Some(special) => special.dlevel,
            None => {
                let (_, ledger) = self.dungeon.find_branch(name)?;
                let ledger = ledger as i16;
                nethacked_arena::DLevel {
                    dnum: self.ledger_to_dnum(ledger),
                    dlevel: self.ledger_to_dlev(ledger),
                }
            }
        };
        Some((branch_of(lev.dnum), lev.dlevel as usize))
    }

    /// Takes the hero to a level of [`Self::level_by_name`], for a dev stage.
    /// False if the game did not let her arrive there.
    // C: do.c goto_level
    pub fn dev_goto(&mut self, to: (BranchId, usize), events: &mut Vec<GameEvent>) -> bool {
        let outside = self.current_branch != to.0;
        self.goto_level_by(to.0, to.1, Arrival::default(), events);
        // the endgame is entered at its first plane, wherever she was asked to
        if outside && self.current_branch == to.0 && self.depth != to.1 {
            self.goto_level_by(to.0, to.1, Arrival::default(), events);
        }
        (self.current_branch, self.depth) == to
    }
}

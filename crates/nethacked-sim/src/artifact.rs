//! Artifacts made and named (C artifact.c, do_name.c `oname`).

use std::sync::Arc;

use nethacked_arena::ItemId;
use nethacked_data::WornMask;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `exist_artifact(otyp, artiname(art))`: the artifact is in the game.
    // C: artifact.c exist_artifact
    pub(crate) fn exist_artifact(&mut self, art: &str) -> bool {
        self.register_existing_artifacts();
        self.arena.artifact_history.contains(art)
    }

    /// C `oname(obj, artiname(art), ...)`: the object becomes the artifact,
    /// unless it is one or the artifact is in the game already.
    // C: do_name.c oname
    pub(crate) fn oname_artifact(&mut self, obj: ItemId, art: &str, events: &mut Vec<GameEvent>) {
        if self.arena.items[obj].artifact_id.is_some() || self.exist_artifact(art) {
            return;
        }
        let rules = Arc::clone(&self.ruleset);
        let Some(a) = rules.artifacts.iter().find(|a| a.id == art) else {
            return;
        };
        let history = &mut self.arena.artifact_history;
        rules.christen_artifact(&mut self.arena.items[obj], a, history);
        // can't dual-wield with artifact as secondary weapon
        if self.uswapwep() == Some(obj) {
            self.untwoweapon(events);
        }
        // activate warning if you've just named your weapon "Sting"
        if self.uwep() == Some(obj) {
            let mut worn = self.worn_parts();
            worn.set_artifact_intrinsic(obj, true, WornMask::W_WEP);
        }
        // if obj is owned by a shop, increase your bill
        if self.arena.items[obj].obj.unpaid {
            self.alter_cost(obj, 0);
        }
    }
}

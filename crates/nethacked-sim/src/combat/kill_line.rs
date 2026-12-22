//! The line of a monster's death by the hero's hand.

use nethacked_arena::ActorId;
use nethacked_data::{mondata, ruleset::MonsterDef};
use nethacked_i18n::monnam::{victim_nam, Holy, MonsterView};
use nethacked_i18n::Messages;
use nethacked_types::Locale;

use crate::world::SimulationWorld;

/// C `xkilled`'s line for the hero who killed the monster of `view`, of the
/// species `def`: "You kill the jackal!", "You destroy the zombie!".
// C: part of xkilled (mon.c)
pub(crate) fn you_kill(view: &MonsterView, def: Option<&MonsterDef>, locale: Locale) -> String {
    let destroy = def.is_some_and(mondata::nonliving);
    Messages::you_kill(destroy, &victim_nam(view, locale), locale)
}

impl SimulationWorld {
    /// The monsters C `canspotmon` is false for: whom a zap kills as "it".
    pub(crate) fn unspotted_monsters(&self) -> Vec<ActorId> {
        let mons = self.fmon();
        let spot = |id: &ActorId| {
            let m = &self.arena.actors[*id];
            !m.is_dead && !self.canspotmon(m)
        };
        mons.into_iter().filter(spot).collect()
    }

    /// The priests and minions of the level, for their names in a zap.
    pub(crate) fn holy_monsters(&self) -> Vec<(ActorId, Holy)> {
        let holy = |id: ActorId| Some((id, self.holy_of(&self.arena.actors[id])?));
        self.fmon().into_iter().filter_map(holy).collect()
    }
}

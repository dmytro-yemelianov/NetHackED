//! A monster casts a spell (C mcastu.c). X1 wrote the seams; C1 fills them.
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::mon_types::MAttk;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::{Attack, MonsterAbility};

impl SimulationWorld {
    /// C `castmu(mon, mattk, thinks_it_foundyou, foundyou)` (mcastu.c). Stub (C1): an
    /// undirected call (`thinks_it_foundyou` false, from `dochug`) casts nothing; a directed
    /// one casts today's `cast_monster_spell` for the monster's spell.
    // not modelled: choose_monster_spell and the undirected spells (C1)
    // C: mcastu.c castmu
    pub fn castmu(
        &mut self,
        mon: ActorId,
        _mattk: &Attack,
        thinks_it_foundyou: bool,
        _foundyou: bool,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("castmu");
        if !thinks_it_foundyou {
            return MAttk::MISS;
        }
        self.todays_castmu(mon, events)
    }

    /// C `buzzmu(mon, mattk)` (mcastu.c). Stub (C1): a miss.
    // C: mcastu.c buzzmu
    pub fn buzzmu(
        &mut self,
        _mon: ActorId,
        _mattk: &Attack,
        _events: &mut Vec<GameEvent>,
    ) -> MAttk {
        self.entered_stub("buzzmu");
        MAttk::MISS
    }

    /// C `rndcurse()` (mcastu.c). Stub (C1): nothing.
    // C: mcastu.c rndcurse
    pub fn rndcurse(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("rndcurse");
    }

    /// C `death_inflicted_by(outbuf, deathreason, mtmp)` (mcastu.c:358):
    /// the cause of a death, then " inflicted by <monster>" when a monster
    /// caused it (`mtmp` may be null). Stub (C1): the cause alone.
    // C: mcastu.c death_inflicted_by
    pub fn death_inflicted_by(&mut self, deathreason: &str, _mon: Option<ActorId>) -> String {
        self.entered_stub("death_inflicted_by");
        deathreason.to_string()
    }
}

impl SimulationWorld {
    /// Today's spell of the monster (the first `Spellcaster` ability of its record), cast by `cast_monster_spell`.
    fn todays_castmu(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> MAttk {
        let Some(rec) = self.arena.actors.get(mon).cloned() else {
            return MAttk::MISS;
        };
        let spell = rec.abilities.iter().find_map(|a| match a {
            MonsterAbility::Spellcaster { spell, .. } => Some(*spell),
            _ => None,
        });
        if let Some(spell) = spell {
            self.cast_monster_spell(&rec, spell, events);
        }
        MAttk::MISS
    }
}

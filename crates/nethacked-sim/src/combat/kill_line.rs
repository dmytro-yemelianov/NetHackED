//! The line of a monster's death, by the hero's hand or another monster's.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::{ruleset::MonsterDef, MonsterSpeciesId};
use nethacked_i18n::{mon_nam, poor_pet, unseen_monster, Messages};
use nethacked_types::Locale;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `nonliving(ptr)`: the undead, manes, golems and vortices. The undead are
/// those of the flag; [`MonsterDef::is_undead`] knows a few names only.
// C: mondata.h nonliving
fn nonliving(def: Option<&MonsterDef>) -> bool {
    def.is_some_and(|d| {
        d.has_flag("undead")
            || d.id == Some(MonsterSpeciesId::MANES)
            || matches!(d.glyph, '\'' | 'v')
    })
}

/// C `xkilled`'s line for the hero who killed `mon`: "You kill the jackal!".
/// `spotted` is C `canspotmon(mtmp)`. Not modelled: a pet the player named
/// (M7).
// C: part of xkilled (mon.c)
pub(crate) fn you_kill(
    mon: &ActorRecord,
    def: Option<&MonsterDef>,
    spotted: bool,
    locale: Locale,
) -> String {
    let who = match (spotted, mon.is_tame) {
        (false, _) => unseen_monster(locale).into(),
        (true, true) => poor_pet(&mon.name, locale),
        (true, false) => mon_nam(&mon.name, !def.is_some_and(|d| d.is_unique), locale),
    };
    Messages::you_kill(nonliving(def), &who, locale)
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

    /// Says that `attacker` killed `mon`: C `xkilled` for the hero; C
    /// `monkilled` for another monster, whose kill is told only where she sees
    /// the square, and her own pet's death out of her sight makes her sad.
    /// Not modelled: what the monster died of ("by the fire", M5).
    // C: mon.c monkilled
    pub(super) fn say_killed(
        &self,
        attacker: ActorId,
        mon: &ActorRecord,
        events: &mut Vec<GameEvent>,
    ) {
        let def = self.ruleset.monster_for_actor(mon);
        if attacker == self.player_id {
            let spotted = self.canspotmon(mon);
            say(events, &you_kill(mon, def, spotted, self.locale));
        } else if self.canseemon(mon) {
            let who = self.mon_nam(mon);
            let line = Messages::is_killed(nonliving(def), &who, self.locale);
            say(events, &line);
        } else if mon.is_tame {
            say(events, Messages::sad_feeling(self.locale));
        }
    }
}

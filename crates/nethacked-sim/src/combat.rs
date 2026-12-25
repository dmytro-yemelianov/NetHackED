//! Melee combat resolution and damage application.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_i18n::monnam::{mon_nam, monnam_cap, MonsterView};
use nethacked_types::{DamageType, Locale};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

mod kill_line;
pub(crate) use kill_line::you_kill;

impl SimulationWorld {
    /// Copy the player actor's `hp`/`max_hp` (the single source of truth for
    /// hero HP) into the hero's current form before damage resolution: the
    /// polyform (`u.mh`/`u.mhmax`) when polymorphed, else the base form
    /// (`u.uhp`/`u.uhpmax`). C keeps one pair per form (`hack.c:4256` losehp).
    pub(crate) fn sync_hero_form_from_actor(hero: &mut nethacked_types::Hero, actor: &ActorRecord) {
        let hp = i32::try_from(actor.hp).unwrap_or(i32::MAX);
        let max_hp = i32::try_from(actor.max_hp).unwrap_or(i32::MAX);
        if hero.upolyd() {
            (hero.mh, hero.mhmax) = (hp, max_hp);
        } else {
            hero.base_hp = hp;
            hero.base_max_hp = max_hp;
        }
    }

    /// Takes `damage` off the hero's form: C's `u.mh -= n`, with
    /// [`Self::rehumanize`] below 1, else `u.uhp -= n`. The player actor's
    /// hp/max_hp are authoritative (healing, traps, prayer and regeneration
    /// change only them). Whether she died of it in her own form, for the
    /// caller to end the game; a death of `rehumanize` ended it already
    /// (`ending.game`). Shared by melee, breath and gaze damage.
    // C: part of losehp (hack.c), mdamageu (mhitu.c), explode (explode.c)
    pub(crate) fn damage_hero(&mut self, damage: i32, events: &mut Vec<GameEvent>) -> bool {
        let Some(target) = self.arena.actors.get_mut(self.player_id) else {
            return false;
        };
        target.hp = target.hp.saturating_sub(damage.max(0) as u32);
        Self::sync_hero_form_from_actor(&mut self.hero, target);
        if target.hp > 0 {
            return false;
        }
        if self.hero.upolyd() {
            self.rehumanize(events);
            return false;
        }
        target.is_dead = true;
        true
    }

    /// C's `u.mh = 0; rehumanize()`: the form dies, whatever it had left.
    pub(crate) fn form_dies(&mut self, events: &mut Vec<GameEvent>) {
        self.arena.actors[self.player_id].hp = 0;
        self.hero.mh = 0;
        self.rehumanize(events);
    }

    /// C `iter_mons(anger_quest_guardians)` (mon.c:3684): each monster of
    /// the role's guardian kind (`urole.guardnum`) gets `setmangry(mtmp,
    /// TRUE)`.
    // C: mon.c anger_quest_guardians
    pub fn anger_quest_guardians(&mut self, events: &mut Vec<GameEvent>) {
        let quest = nethacked_core::get_role_quest_config_or_default(self.role_name());
        let Some(guardnum) = self.ruleset.monster(quest.guardian_name).and_then(|d| d.id) else {
            return;
        };
        for mon in self.fmon() {
            let alive = self.arena.actors.get(mon).is_some_and(|m| m.hp > 0);
            if alive && self.mdat(mon).and_then(|d| d.id) == Some(guardnum) {
                self.setmangry(mon, true, events);
            }
        }
    }

    /// A blow, a missile or a spell of `attacker` killed `defender`: C's
    /// `xkilled` when the hero struck, else `monkilled` (mhitm.c
    /// `mdamagem`), after which the killer may grow up.
    // C: uhitm.c hmon_hitmon_msg_hit; mhitm.c mdamagem
    pub fn on_actor_killed(
        &mut self,
        attacker_id: ActorId,
        defender_id: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors.get(defender_id).is_none() || defender_id == self.player_id {
            return;
        }
        if attacker_id == self.player_id {
            self.xkilled(defender_id, crate::mdeath::XKILL_GIVEMSG, events);
            return;
        }
        let how = crate::mdeath::KilledHow::Attack(DamageType::Phys);
        self.monkilled(defender_id, Some(""), how, events);
        let dead = self.arena.actors[defender_id].hp == 0;
        if dead && attacker_id != defender_id && self.arena.actors.get(attacker_id).is_some() {
            self.grow_up(attacker_id, Some(defender_id), events);
        }
    }

    pub(crate) fn push_miss(
        &mut self,
        attacker_id: ActorId,
        attacker: &ActorRecord,
        defender_id: ActorId,
        defender: &ActorRecord,
        events: &mut Vec<GameEvent>,
    ) {
        events.push(GameEvent::AttackMissed {
            attacker: attacker_id,
            target: defender_id,
        });
        if attacker_id == self.player_id {
            self.missum(defender_id, events);
        } else {
            let (a, d) = self.names_in_a_blow(attacker, defender);
            let text = nethacked_i18n::Messages::attack_miss(&a, &d, self.locale);
            say(events, &text);
        }
        self.attacked_hero(defender_id, events);
    }

    /// Who strikes, at the start of the engine's own line of a blow, and who
    /// is struck: the lines of an attacker that is not the hero, whose lines
    /// are C's (`missum`, `hmon_hitmon_msg_hit`).
    fn names_in_a_blow(&self, attacker: &ActorRecord, defender: &ActorRecord) -> (String, String) {
        let name = |mon: &ActorRecord, of: fn(&MonsterView, Locale) -> String| match mon.is_player {
            true => mon.name.clone(),
            false => of(&self.view_of_record(mon), self.locale),
        };
        (name(attacker, monnam_cap), name(defender, mon_nam))
    }
}

#[cfg(test)]
mod tests;

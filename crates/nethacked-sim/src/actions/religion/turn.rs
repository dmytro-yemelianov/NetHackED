//! `#turn` (pray.c `doturn`, `maybe_turn_mon_iter`): a priest or a knight turns the undead.

use nethacked_arena::ActorId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{is_demon, is_undead};
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::{Messages, Turning};
use nethacked_types::{Alignment, BOLT_LIM, MAXULEV};

use crate::afflict::{NOTELL, TELL};
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::props::effects::dist2;
use crate::spell::SpellKnowledge;
use crate::world::{say, SimulationWorld};

/// C `ECMD_TIME`: the command took a move.
// C: hack.h
const ECMD_TIME: i32 = 1;

impl SimulationWorld {
    /// C `doturn()`.
    // C: pray.c doturn
    pub(crate) fn doturn(&mut self, events: &mut Vec<GameEvent>) {
        if !self.role_is(nethacked_data::RoleId::Priest) && !self.role_is(RoleId::Knight) {
            // try to use the "turn undead" spell
            if self.known_spell(K::SPE_TURN_UNDEAD) == SpellKnowledge::Unknown {
                say(events, Messages::cannot_turn_undead(self.locale));
            } else if self.spelleffects(K::SPE_TURN_UNDEAD, false, false, events) & ECMD_TIME != 0 {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            return;
        }
        let was_agnostic = self.conducts.gnostic == 0;
        nethacked_core::conducts::record_altar_action(&mut self.conducts);
        if self.turn_undead(was_agnostic, events) {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// The rest of `doturn`, for whom the gods hear: whether it took the move.
    // not modelled: halu_gname, another god's name for a hallucinating hero (display RNG, M8)
    // C: part of `doturn` (pray.c)
    fn turn_undead(&mut self, was_agnostic: bool, events: &mut Vec<GameEvent>) -> bool {
        let god = self.align_gname(Some(self.hero_alignment()));
        let line = |how, loc| Messages::turning(&god, how, loc);
        if !self.can_chant() {
            let strangled = self.strangled();
            say(
                events,
                &line(Turning::Speechless { strangled }, self.locale),
            );
            // violates agnosticism due to intent: a move if it is the first time
            return was_agnostic;
        }
        let form = self.youmonst_data();
        // C asks is_vampshifter of her too, but her `cham` is never a vampire's
        let evil = form.is_some_and(|d| is_demon(d) || is_undead(d));
        if (self.hero_alignment() != Alignment::Chaotic && evil) || self.gods.ugangr > 6 {
            say(events, &line(Turning::Ignored, self.locale)); // "Die, mortal!"
            self.aggravate(events);
            self.exercise(Attr::Wis, false, events);
            return true;
        }
        if self.inhell() {
            say(events, &Messages::no_help_in_gehennom(&god, self.locale));
            self.aggravate(events);
            return true;
        }
        say(events, &line(Turning::Chanting, self.locale));
        self.exercise(Attr::Wis, true, events);
        let range = i64::from(BOLT_LIM) + i64::from(self.hero_level() / 5); // 8 to 14
        let mut faltered = false;
        for mon in self.fmon() {
            if self.arena.actors.get(mon).is_some_and(|m| m.hp > 0) {
                self.maybe_turn_mon(mon, range * range, &mut faltered, events);
            }
        }
        let turns = 5 - (self.hero_level() - 1) / 6; // 5 .. 1
        self.nomul_wake(turns, true);
        self.moveloop.multi_reason = Some(MultiReason::TurningTheMonsters);
        true
    }

    /// C `maybe_turn_mon_iter(mtmp)`; `faltered` is C's `turn_undead_msg_cnt`.
    // C: pray.c maybe_turn_mon_iter
    fn maybe_turn_mon(
        &mut self,
        mon: ActorId,
        range: i64,
        faltered: &mut bool,
        events: &mut Vec<GameEvent>,
    ) {
        let (at, peaceful) = {
            let m = &self.arena.actors[mon];
            (m.coord, m.is_peaceful)
        };
        // not through walls; she need not see the place
        if !self.couldsee(at) || dist2(at, self.hero_coord()) > range || peaceful {
            return;
        }
        let experienced = self.hero_level() > MAXULEV / 2;
        let shifter = self.is_vampshifter(mon);
        let Some(data) = self.mdat(mon) else {
            return;
        };
        if !(is_undead(data) || shifter || is_demon(data) && experienced) {
            return;
        }
        let xlev = level_to_destroy(data.glyph);
        self.arena.actors[mon].mon.msleeping = false;
        if self.confusion() {
            if !*faltered {
                say(events, Messages::voice_falters(self.locale));
            }
            *faltered = true;
            let m = &mut self.arena.actors[mon];
            m.is_fleeing = false;
            (m.mon.mfrozen, m.mon.mcanmove) = (0, true);
        } else if !self.resist(mon, 0, 0, TELL, events) {
            let weak = xlev.is_some_and(|x| self.hero_level() >= x);
            if !weak || self.resist(mon, 0, 0, NOTELL, events) {
                self.monflee(mon, 0, false, true, events);
            } else if self.hero_alignment() == Alignment::Chaotic {
                self.arena.actors[mon].is_peaceful = true;
                self.set_malign(mon);
            } else {
                self.killed(mon, events); // damn them
            }
        }
    }
}

/// The level that destroys an undead of the class `mlet`: liches are tougher than zombies.
// C: part of `maybe_turn_mon_iter` (pray.c)
fn level_to_destroy(mlet: char) -> Option<u32> {
    let classes = ['Z', 'M', 'W', 'V', ' ', 'L']; // S_ZOMBIE .. S_LICH
    let place = classes.iter().position(|c| *c == mlet)?;
    Some(6 + 2 * place as u32)
}

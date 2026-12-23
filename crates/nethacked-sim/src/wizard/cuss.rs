//! Insults (C wizard.c `cuss`).

use nethacked_arena::ActorId;
use nethacked_data::attack_tables::{RANDOM_INSULT, RANDOM_MALEDICTION};
use nethacked_data::mondata;
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `cuss(mtmp)`: insult or intimidate the player; the Wizard by his
    /// lines, a lawful minion and the others by the quest pager's.
    // not modelled: the Hallucination line of a minion (C's own TODO)
    // C: wizard.c cuss
    pub fn cuss(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.deaf() {
            return;
        }
        let m = &self.arena.actors[mon];
        let renegade = m.mon.isminion && m.mon.emin.as_ref().is_some_and(|e| e.renegade);
        if m.mon.iswiz {
            self.wizard_cuss(mon, events);
        } else if self.is_lminion(mon) && !renegade {
            self.com_pager("angel_cuss", events);
        } else {
            let minion = self.mdat(mon).is_some_and(mondata::is_minion);
            if self.rn2(if minion { 100 } else { 5 }) == 0 {
                let view = self.monster_view(mon);
                say(events, &Messages::casts_aspersions(&view, self.locale));
            } else {
                self.com_pager("demon_cuss", events);
            }
        }
        let at = self.arena.actors[mon].coord;
        self.wake_nearto(at, 5 * 5, events);
    }

    /// C `cuss` for the Wizard: he laughs, wants the Amulet, sees her near
    /// death or his own, or curses.
    // C: wizard.c cuss
    fn wizard_cuss(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let line = if self.rn2(5) == 0 {
            // typical bad guy action
            Messages::laughs_fiendishly(&self.monster_view(mon), loc)
        } else if self.hero_has_amulet() && self.rn2(RANDOM_INSULT.len() as u32) == 0 {
            Messages::relinquish_amulet(self.random_insult(), loc)
        } else if self.u_uhp() < 5 && self.rn2(2) == 0 {
            // Panic
            let ebbs = self.rn2(2) != 0;
            Messages::life_ebbs(ebbs, self.random_insult(), loc)
        } else if self.arena.actors[mon].hp < 5 && self.rn2(2) == 0 {
            // Parthian shot
            Messages::wizard_returns(self.rn2(2) != 0, loc).to_string()
        } else {
            let n = self.rn2(RANDOM_MALEDICTION.len() as u32) as usize;
            Messages::malediction(RANDOM_MALEDICTION[n], self.random_insult(), loc)
        };
        say(events, &line);
    }

    /// C `ROLL_FROM(random_insult)`.
    fn random_insult(&mut self) -> &'static str {
        RANDOM_INSULT[self.rn2(RANDOM_INSULT.len() as u32) as usize]
    }

    /// C `u.uhp`: the hero's own form's hit points.
    fn u_uhp(&self) -> i32 {
        if self.hero.polymorph.is_some() {
            return self.hero.base_hp;
        }
        self.arena
            .actors
            .get(self.player_id)
            .map_or(0, |p| p.hp as i32)
    }
}

/// C `buf[0] = highc(buf[0])`.
pub(crate) fn highc(buf: &str) -> String {
    let mut rest = buf.chars();
    rest.next().map_or_else(String::new, |c| {
        c.to_ascii_uppercase().to_string() + rest.as_str()
    })
}

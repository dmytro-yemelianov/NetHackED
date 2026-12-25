//! The hero is poisoned (C attrib.c `poisoned`, `poiseff[]`).

use nethacked_i18n::Messages;

use super::{A_CHA, A_CON, A_STR};
use crate::attributes::{Attr, STR19_25};
use crate::end::Killer;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `poison_strdmg(strloss, dmg, knam, k_format)`: a loss of strength
    /// and of life. True when the game ended.
    // C: attrib.c poison_strdmg
    pub(crate) fn poison_strdmg(
        &mut self,
        strloss: i32,
        dmg: i32,
        killer: Killer,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        events.extend(self.losestr(strloss, killer.clone()));
        self.losehp(dmg, killer, events)
    }

    /// C `poisoned(reason, typ, pkiller, fatal, thrown_weapon)` (attrib.c:317):
    /// `reason` is C's, in English, and `told` its line in the hero's
    /// language; `fatal` 0 limits it to the attribute. True if the poison
    /// killed her.
    // not modelled: the shieldeff of a resisted blast (display, M8)
    pub(crate) fn poisoned(
        &mut self,
        (reason, told): (&str, &str),
        (typ, pkiller): (usize, &str),
        (fatal, thrown_weapon): (u32, bool),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // "blast" told of the gas; a "poison dart" and the like tell themselves
        if reason != "blast" && !reason.to_ascii_lowercase().contains("poison") {
            say(events, told);
        }
        if self.poison_resistance() {
            say(events, Messages::poison_doesnt_affect_you(self.locale));
            return false;
        }
        let i = match fatal {
            0 => 1,
            _ => self.rn2(fatal + if thrown_weapon { 20 } else { 0 }),
        };
        if i == 0 && typ != A_CHA {
            let loss: u32 = 6 + self.d(4, 6); // attrib.c:365
            let hp = self.arena.actors.get(self.player_id).map_or(0, |p| p.hp);
            if hp <= loss {
                say(events, Messages::poison_was_deadly(false, self.locale));
                let died = self.poisoned_to_death(pkiller, events);
                if !died {
                    self.encumber_msg(events); // attrib.c:407, saved
                }
                return died;
            }
            self.poison_drains(typ, loss, events);
        } else if i > 5 {
            // HP damage; more likely--but less severe--with missiles
            let loss = if thrown_weapon {
                self.rnd(6)
            } else {
                6 + self.rn2(10) // rn1(10, 6)
            };
            // a worn towel filters the gas
            let gas = matches!(reason, "blast" | "gas cloud");
            let loss = match gas && self.half_gas_damage() {
                true => loss.div_ceil(2),
                false => loss,
            };
            if self.losehp(loss as i32, self.poison_killer(pkiller), events) {
                return true;
            }
        } else {
            let loss = if thrown_weapon || fatal == 0 {
                1
            } else {
                self.d(2, 2) as i32 // attrib.c:395
            };
            if self.adjattrib_into(Attr::ALL[typ], -loss, 1, events) {
                say(events, &self.poisontell(typ, true));
            }
        }
        self.encumber_msg(events);
        false
    }

    /// attrib.c:373-382: a poison that is not deadly takes `loss` hit points
    /// and maximum hit points, and Constitution and `typ`.
    // C: part of `poisoned` (attrib.c)
    fn poison_drains(&mut self, typ: usize, loss: u32, events: &mut Vec<GameEvent>) {
        let level = self.hero_level();
        if let Some(p) = self.arena.actors.get_mut(self.player_id) {
            p.max_hp = p.max_hp.saturating_sub(loss / 2).max(level.max(3));
            p.hp = p.hp.saturating_sub(loss).min(p.max_hp).max(1);
        }
        let loss = if typ != A_CON { -1 } else { -3 };
        if self.adjattrib_into(Attr::Con, loss, 1, events) {
            say(events, &self.poisontell(A_CON, true));
        }
        if typ != A_CON && self.adjattrib_into(Attr::ALL[typ], -3, 1, events) {
            say(events, &self.poisontell(typ, true));
        }
    }

    /// The line of an attribute lost to poison: gear that holds strength or
    /// constitution at its maximum makes it "innately weaker", "sick inside".
    // C: attrib.c poisontell
    pub(crate) fn poisontell(&self, typ: usize, exclaim: bool) -> String {
        let fixed = match typ {
            A_STR => self.acurr(Attr::Str) == STR19_25,
            A_CON => self.acurr(Attr::Con) == 25,
            _ => false,
        };
        Messages::poisontell(typ, fixed, exclaim, self.locale)
    }
}

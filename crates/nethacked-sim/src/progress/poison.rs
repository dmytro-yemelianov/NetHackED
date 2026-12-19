//! The hero is poisoned (C attrib.c `poisoned`, `poiseff[]`).

use super::{A_CHA, A_CON};
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `poisoned(reason, typ, pkiller, fatal, thrown_weapon)` (attrib.c:317):
    /// `fatal` 0 limits it to the attribute. True if the poison killed her.
    // not modelled: Half_gas_damage of a worn towel (M7)
    pub(crate) fn poisoned(
        &mut self,
        (reason, typ, pkiller): (&str, usize, &str),
        (fatal, thrown_weapon): (u32, bool),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if reason != "blast" && !reason.contains("poison") {
            say(events, &format!("{reason} was poisoned!"));
        }
        if self.poison_resistance() {
            say(events, "The poison doesn't seem to affect you.");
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
                say(events, "The poison was deadly...");
                return self.poisoned_to_death(pkiller, events);
            }
            let level = self.hero_level();
            if let Some(p) = self.arena.actors.get_mut(self.player_id) {
                p.max_hp = p.max_hp.saturating_sub(loss / 2).max(level.max(3));
                p.hp = p.hp.saturating_sub(loss).min(p.max_hp).max(1);
            }
            let loss = if typ != A_CON { -1 } else { -3 };
            if self.adjattrib_into(Attr::Con, loss, 1, events) {
                say(events, poison_tell(A_CON));
            }
            if typ != A_CON && self.adjattrib_into(Attr::ALL[typ], -3, 1, events) {
                say(events, poison_tell(typ));
            }
        } else if i > 5 {
            // HP damage; more likely--but less severe--with missiles
            let loss = if thrown_weapon {
                self.rnd(6)
            } else {
                6 + self.rn2(10) // rn1(10, 6)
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
                say(events, poison_tell(typ));
            }
        }
        false
    }
}

/// C `poiseff[]` (attrib.c:283).
fn poison_tell(typ: usize) -> &'static str {
    match typ {
        0 => "You feel weaker!",
        1 => "Your brain is on fire!",
        2 => "Your judgement is impaired!",
        3 => "Your muscles won't obey you!",
        4 => "You feel very sick!",
        _ => "You break out in hives!",
    }
}

//! Schroedinger's cat (C pickup.c `observe_quantum_cat`): the box a quantum
//! mechanic carries, whose cat lives or is dead once somebody looks.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{Messages, QuantumCat};

use crate::end::more_experienced;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `sc`, the cat's name.
const SC: &str = "Schroedinger's Cat";

impl SimulationWorld {
    /// C `SchroedingersBox(obj)`.
    // C: obj.h SchroedingersBox
    pub(crate) fn is_schroedingers_box(&self, obj: ItemId) -> bool {
        self.otyp(obj) == Some(K::LARGE_BOX) && self.arena.items[obj].enchantment == 1
    }

    /// C `observe_quantum_cat(box, makecat, givemsg)`: the cat in `bx` is
    /// alive one time in two, and out of it if `makecat`; else its corpse
    /// begins to rot. The hero who opened the box learns from both.
    // C: pickup.c observe_quantum_cat
    pub(crate) fn observe_quantum_cat(
        &mut self,
        bx: ItemId,
        makecat: bool,
        givemsg: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let itsalive = self.rn2(2) == 0;
        // SchroedingersBox already has a cat corpse in it
        let deadcat = self.arena.items_in_container(bx).first().copied();
        if itsalive {
            if makecat {
                self.quantum_cat_lives(bx, deadcat, givemsg, events);
            }
            return;
        }
        self.arena.items[bx].enchantment = 0; // now an ordinary box
        if givemsg {
            // not modelled: rndmonnam of a hallucinating hero (M8)
            say(
                events,
                &Messages::quantum_cat(QuantumCat::Dead, self.locale),
            );
        }
        let Some(deadcat) = deadcat else {
            return;
        };
        // set_corpsenm() will start the rot timer that was removed when
        // makemon() created SchroedingersBox; start it from now
        let item = &mut self.arena.items[deadcat];
        (item.obj.age, item.corpse_age) = (self.scheduler.turn as i64, 0);
        let kind = self.species_index(M::HOUSECAT);
        self.set_corpsenm(deadcat, kind, self.birthplace());
        self.oname(deadcat, SC);
        self.learn_of_cat((20, 10), events);
    }

    /// The live cat jumps out of `bx`, and is at peace with the hero.
    // C: part of observe_quantum_cat (pickup.c)
    fn quantum_cat_lives(
        &mut self,
        bx: ItemId,
        deadcat: Option<ItemId>,
        givemsg: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let flags = MmFlags::NO_MINVENT | MmFlags::ADJACENTOK | MmFlags::NOMSG;
        let (at, kind) = (self.get_obj_location(bx), self.species_index(M::HOUSECAT));
        let Some(livecat) = at.and_then(|at| self.makemon(kind, Some(at), flags, events)) else {
            return;
        };
        self.arena.actors[livecat].is_peaceful = true;
        self.set_malign(livecat);
        if givemsg {
            let who = monnam_cap(&self.monster_view(livecat), self.locale);
            let what = match self.canspotmon(&self.arena.actors[livecat]) {
                true => QuantumCat::Alive { who: &who },
                false => QuantumCat::Brushed {
                    foot: self.body_part(self.player_id, Part::Foot),
                },
            };
            say(events, &Messages::quantum_cat(what, self.locale));
        }
        self.christen_monst(livecat, SC);
        if let Some(deadcat) = deadcat {
            self.extract_self(deadcat);
            self.obfree(deadcat);
        }
        self.arena.items[bx].enchantment = 0;
        self.set_own_weight(bx);
        self.learn_of_cat((10, 20), events);
    }

    /// The experience of the hero who opened the box, in her own move.
    // C: part of observe_quantum_cat (pickup.c)
    fn learn_of_cat(&mut self, (exper, rexp): (u64, i64), events: &mut Vec<GameEvent>) {
        if !self.attack.mon_moving {
            more_experienced(&mut self.progress, exper, rexp);
            self.newexplevel(events);
        }
    }
}

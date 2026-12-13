//! A monster's life saved by its amulet (D1; C mon.c `lifesaved_monster`,
//! `mlifesaver`, `set_mon_min_mhpmax`; mthrowu.c `m_useup`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{mondata, ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::AttackType;

use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mlifesaver(mon)`: the worn amulet of life saving that will save
    /// `mon`; the undead have no life to save, but a vampire in another shape
    /// has.
    // C: mon.c mlifesaver
    pub fn mlifesaver(&self, mon: ActorId) -> Option<ItemId> {
        let living = !self.mon_data(mon).is_some_and(mondata::nonliving);
        if !living && !self.is_vampshifter(mon) {
            return None;
        }
        let otmp = self.which_armor(mon, WornMask::W_AMUL)?;
        (self.otyp(otmp) == Some(K::AMULET_OF_LIFE_SAVING)).then_some(otmp)
    }

    /// C `lifesaved_monster(mon)`: the amulet saves `mon`, which gets back
    /// all its points, at least ten; a pet grows wary; a genocided species
    /// dies after all.
    // C: mon.c lifesaved_monster
    pub(crate) fn lifesaved_monster(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(lifesave) = self.mlifesaver(mon) else {
            return;
        };
        let at = self.arena.actors[mon].coord;
        if self.cansee(at) {
            self.medallion_glows(mon, events);
        }
        self.m_useup(mon, lifesave, events);
        // equip replacement amulet, if any, on next move
        self.check_gear_next_turn(mon);
        let surviver = !self.monsndx(mon).is_some_and(|m| self.is_genod(m));
        let m = &mut self.arena.actors[mon];
        (m.mon.mcanmove, m.mon.mfrozen) = (true, 0);
        if m.is_tame && !m.mon.isminion {
            self.wary_dog(mon, !surviver, events);
        }
        set_mon_min_mhpmax(&mut self.arena.actors[mon], 10);
        let m = &mut self.arena.actors[mon];
        (m.hp, m.is_dead) = (m.max_hp, false);
        if !surviver {
            // genocided monster can't be life-saved
            if self.cansee(at) {
                let view = self.monster_view(mon);
                say(events, &Messages::mon_still_genocided(&view, self.locale));
            }
            self.arena.actors[mon].hp = 0;
        }
    }

    /// C `lifesaved_monster`'s lines where the hero sees the square: the
    /// amulet is visible, but the monster might not be.
    // C: part of lifesaved_monster (mon.c)
    fn medallion_glows(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let view = self.monster_view(mon);
        say(events, Messages::but_wait(self.locale));
        say(events, &Messages::mon_medallion_glows(&view, self.locale));
        self.makeknown(K::AMULET_OF_LIFE_SAVING);
        if self.canseemon(&self.arena.actors[mon]) {
            let data = self.mon_data(mon);
            let explodes = data.is_some_and(|d| {
                attacktype(d, AttackType::Explode) || attacktype(d, AttackType::Boom)
            });
            say(
                events,
                &Messages::mon_lifesaved(&view, explodes, self.locale),
            );
        }
        say(events, Messages::medallion_crumbles(self.locale));
    }

    /// C `m_useup(mon, obj)`: one of the objects of the stack is used up.
    // C: mthrowu.c m_useup
    pub(crate) fn m_useup(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[obj].quantity > 1 {
            self.arena.items[obj].quantity -= 1;
            self.set_own_weight(obj);
        } else {
            // C m_useupall
            self.extract_from_minvent(mon, obj, true, false, events);
            self.dealloc_obj(obj);
        }
    }
}

/// C `set_mon_min_mhpmax(mon, minimum)`: a saved monster's maximum is at
/// least its level plus one, and at least `minimum`.
// C: mon.c set_mon_min_mhpmax
pub(crate) fn set_mon_min_mhpmax(mon: &mut nethacked_arena::ActorRecord, minimum: u32) {
    mon.max_hp = mon.max_hp.max(mon.level + 1).max(minimum);
}

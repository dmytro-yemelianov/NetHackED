//! What cannot be eaten after all (C eat.c `doeat`).

use nethacked_arena::ItemId;
use nethacked_data::items::Material;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::{MealLine, Messages};
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};
use crate::WornMask;

impl SimulationWorld {
    /// "You cannot eat that!", at no cost.
    // C: part of eat.c doeat
    pub(super) fn cannot_be_eaten(&self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let worn = WornMask::W_ARMOR | WornMask::W_TOOL | WornMask::W_AMUL | WornMask::W_SADDLE;
        if !self.is_edible(otmp) {
            say(events, Messages::cannot_eat_that(self.locale));
        } else if self.owornmask(otmp).intersects(worn) {
            // let them eat rings
            say(events, MealLine::CantEatWorn.text(self.locale));
        } else {
            return false;
        }
        true
    }

    /// The touch of an artifact, or of silver, blasts her before she eats.
    // C: part of eat.c doeat
    pub(super) fn blasted_by_meal(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let silver = self.material(otmp) == Material::Silver && self.hate_silver();
        let artifact = self.oartifact(otmp).is_some();
        match self.is_carried(otmp) {
            true if artifact || silver => self.retouch_object(&mut Some(otmp), false, events) == 0,
            false if artifact => self.touch_artifact(otmp, self.player_id, events) == 0,
            _ => false,
        }
    }

    /// What a rust monster spits out, and the ring that is indigestible.
    // C: part of eat.c doeat
    pub(super) fn spat_out(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let rusts = self.ruleset.monsters[self.hero.umonnum].id == Some(M::RUST_MONSTER);
        if rusts && self.is_metallic(otmp) && self.arena.items[otmp].proofed {
            self.rustproofed_meal(otmp, events);
        } else if self.otyp(otmp) == Some(K::RIN_SLOW_DIGESTION) {
            // KMH -- Slow digestion is... indigestible
            say(events, MealLine::RingIndigestible.text(self.locale));
            self.rottenfood(otmp, events);
            if self.arena.items[otmp].obj.dknown {
                self.trycall(otmp);
            }
        } else {
            return false;
        }
        true
    }

    // C: part of eat.c doeat
    fn rustproofed_meal(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let mut otmp = otmp;
        self.arena.items[otmp].obj.rknown = true;
        let quan = self.arena.items[otmp].quantity;
        let carried = self.is_carried(otmp);
        if quan > 1 && carried {
            otmp = self.splitobj(otmp, 1);
        } else if quan > 1 {
            self.splitobj(otmp, quan - 1);
        }
        let name = self.xname_observe(otmp);
        say(events, &Messages::was_rustproofed(&name, self.locale));
        // the regurgitated object's rustproofing is gone now
        self.arena.items[otmp].proofed = false;
        let more = self.rn2(10);
        let stunned = self.hero.afflictions.transient.stunned;
        self.make_stunned(stunned + more, true, events);
        let item = &self.arena.items[otmp];
        let cursed_ring =
            item.buc == Buc::Cursed && self.owornmask(otmp).intersects(WornMask::W_RING);
        let sticks = self.welded(Some(otmp)) || cursed_ring;
        let the_item = self.the_xname_observe(otmp);
        if sticks {
            self.set_bknown(otmp, true); // for ring; welded() does this for weapon
            say(events, &Messages::spit_out(&the_item, None, self.locale));
            return;
        }
        let here = self.surface(self.hero_coord());
        say(
            events,
            &Messages::spit_out(&the_item, Some(here), self.locale),
        );
        if carried {
            if self.owornmask(otmp).bits() != 0 {
                self.remove_worn_item(otmp, false, events);
            }
            self.freeinv(otmp);
            self.dropy(otmp, events);
        }
        self.stackobj(otmp, events);
    }
}

//! Burning oil: the potion the hero lights, and the one she drinks.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::mondata::likes_fire;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `light_cocktail(optr)`: she lights a potion of oil, or snuffs it.
    // C: apply.c light_cocktail
    pub(crate) fn light_cocktail(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if self.plight.uswallow {
            say(events, Messages::no_elbow_room(loc));
            return;
        }
        if self.arena.items[obj].obj.lamplit {
            say(events, Messages::you_snuff_the_potion(loc));
            self.end_burn(obj, true);
            // free and add it to merge the potion again, which averages the
            // ages; not one in a slot of its own
            if self.arena.items[obj].obj.owornmask == 0 {
                self.freeinv(obj, events);
                self.addinv(obj, events);
            }
            return;
        }
        if self.plight.uinwater {
            say(events, Messages::no_oxygen_for_fire(loc));
            return;
        }
        let split1off = self.arena.items[obj].quantity > 1;
        let obj = match split1off {
            true => self.splitobj(obj, 1),
            false => obj,
        };
        let whose = self.shk_your(obj);
        say(
            events,
            &Messages::you_light_potion(&whose, self.blind(), loc),
        );
        // normally we shouldn't both partially and fully charge for an item,
        // but (Yendorian Fuel) Taxes are inevitable
        self.burns_unpaid(obj, true, events);
        self.makeknown(K::POT_OIL);
        self.begin_burn(obj, false, events); // after shop billing
        if split1off {
            self.obj_extract_self(obj); // free from inv
            self.arena.items[obj].obj.nomerge = true;
            let drop = Messages::you_drop_potion(&self.doname_observe(obj), false, loc);
            if let Some(obj) = self.hold_another_object(obj, Some(drop), None, events) {
                self.arena.items[obj].obj.nomerge = false;
            }
        }
    }

    /// C `peffect_oil(otmp)`: burning oil burns her face, unless she is of a
    /// form that likes fire, and the slime on her.
    // C: potion.c peffect_oil
    pub(crate) fn peffect_oil(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        let mut good_for_you = false;
        if otmp.obj.lamplit {
            if self.youmonst_data().is_some_and(likes_fire) {
                say(events, Messages::refreshing_drink(self.locale));
                good_for_you = true;
            } else {
                let face = self.body_part(self.player_id, Part::Face);
                say(events, &Messages::you_burn_your_face(face, self.locale));
                let vulnerable = !self.fire_resistance() || self.cold_resistance();
                let dmg = self.d(if vulnerable { 4 } else { 2 }, 4) as i32;
                let how = Killer::by("quaffing a burning potion of oil");
                self.losehp(dmg, how, events);
            }
            self.burn_away_slime(events);
        } else {
            let castor = otmp.buc == Buc::Cursed;
            say(events, Messages::oil_goes_down(castor, self.locale));
        }
        self.exercise(Attr::Wis, good_for_you, events);
    }
}

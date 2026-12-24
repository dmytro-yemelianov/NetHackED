//! Stone to flesh at a thing (zap.c `stone_to_flesh_obj`).

use nethacked_arena::ItemId;
use nethacked_data::mondata::{carnivorous, is_golem, unique_corpstat, vegetarian};
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as M, RoleId};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass};

use crate::events::GameEvent;
use crate::mdeath::NC_VIA_WAND_OR_SPELL;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::trap::statue::Animate;
use crate::world::{say, SimulationWorld};
use crate::ObjectTimerTarget;

impl SimulationWorld {
    /// C `stone_to_flesh_obj(obj)`: a thing of stone becomes meat, or the
    /// statue or the figurine lives. Nonzero if the spell did something.
    // C: zap.c stone_to_flesh_obj
    pub(crate) fn stone_to_flesh_obj(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        if !matches!(self.material(obj), Material::Mineral | Material::Gemstone) {
            return 0;
        }
        // Heart of Ahriman usually resists; ordinary items rarely do
        if self.obj_resists(obj, 2, 98) {
            return 0;
        }
        let Some(at) = self.get_obj_location(obj) else {
            return 0;
        };
        let meat = match (self.arena.items[obj].class, self.otyp(obj)) {
            (_, Some(K::BOULDER)) => K::ENORMOUS_MEATBALL,
            (_, Some(K::STATUE | K::FIGURINE)) => {
                let ptr = self.corpsenm(obj).map(|m| &self.ruleset.monsters[m]);
                if ptr.is_none_or(|p| is_golem(p) || !vegetarian(p)) {
                    return i32::from(self.stone_lives(obj, at, events));
                }
                K::MEATBALL // Don't animate monsters that aren't flesh
            }
            (ItemClass::Ring, _) => K::MEAT_RING, // some of the rings are stone
            (ItemClass::Wand, _) => K::MEAT_STICK, // marble wand
            (ItemClass::Gem, _) => K::MEATBALL,   // stones & gems
            _ => return 0,
        };
        self.poly_obj(obj, Some(meat), events);
        // monks are considered non-meat eaters regardless of behavior
        let vegetarian = self.role_is(RoleId::Monk)
            || self.conducts.unvegetarian == 0
            || !self.youmonst_data().is_some_and(carnivorous);
        self.norep(events, Messages::smell_of_meat(!vegetarian, self.locale));
        1
    }

    /// The statue or the figurine lives, or its flesh is a corpse.
    // C: part of zap.c stone_to_flesh_obj
    fn stone_lives(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let Some(own) = self.corpsenm(obj) else {
            return false;
        };
        let flesh = self.species_index(M::FLESH_GOLEM);
        let mon = match self.otyp(obj) {
            // animate_statue() forces all golems to become flesh golems
            Some(K::STATUE) => self.animate_statue(obj, at, Animate::Spell, events).ok(),
            _ => self.figurine_lives(obj, (own, at), events),
        };
        if let Some(mon) = mon {
            // this golem handling is redundant...
            if self.mdat(mon).is_some_and(is_golem) && self.monsndx(mon) != flesh {
                self.newcham(mon, flesh, NC_VIA_WAND_OR_SPELL, false, events);
            }
            return true;
        }
        let figurine = self.otyp(obj) == Some(K::FIGURINE);
        let golem = is_golem(&self.ruleset.monsters[own]);
        let ptr = flesh.filter(|_| figurine && golem).unwrap_or(own);
        if self.no_corpse(ptr) || unique_corpstat(&self.ruleset.monsters[ptr]) {
            return false; // didn't revive but can't leave corpse either
        }
        for item in self.arena.items_in_container(obj) {
            self.bypass_obj(item, events); // make stone-to-flesh miss it
            self.obj_extract_self(item);
            self.place_object(item, at);
        }
        self.poly_obj(obj, Some(K::CORPSE), events);
        true
    }

    // C: part of zap.c stone_to_flesh_obj
    fn figurine_lives(
        &mut self,
        obj: ItemId,
        (own, at): (Mndx, Coord),
        events: &mut Vec<GameEvent>,
    ) -> Option<nethacked_arena::ActorId> {
        let flesh = self.species_index(M::FLESH_GOLEM)?;
        let golem_xform = is_golem(&self.ruleset.monsters[own]) && own != flesh;
        let ptr = if golem_xform { flesh } else { own };
        let flags = MmFlags::NO_MINVENT | MmFlags::NOMSG;
        let mon = self.makemon(Some(ptr), Some(at), flags, events)?;
        let carried = self.is_carried(obj);
        let state = &self.arena.items[obj].obj;
        let shops = if carried {
            state.unpaid
        } else {
            !state.no_charge
        };
        if self.costly_spot(at) && shops {
            let shop = self.in_rooms(at, SHOPBASE).first().copied();
            let shkp = shop.and_then(|r| self.shop_keeper(r));
            let peaceful = shkp.is_some_and(|s| self.arena.actors[s].is_peaceful);
            self.stolen_value(obj, at, peaceful, false, events);
        }
        self.cancel_object_timers(ObjectTimerTarget::Active(obj));
        if carried {
            self.useup(obj);
        } else {
            self.delobj(obj, events);
        }
        if self.cansee(self.arena.actors[mon].coord) {
            say(
                events,
                Messages::figurine_animates(golem_xform, self.locale),
            );
        }
        Some(mon)
    }
}

//! The familiar of a spell (C dog.c `make_familiar`, `pick_familiar_pm`).

use nethacked_arena::ActorId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{AttackType, Coord};

use crate::events::GameEvent;
use crate::mgear::species::attacktype;
use crate::mgear::NEED_HTH_WEAPON;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `make_familiar((struct obj *) 0, x, y, quietly)`: a pet comes to
    /// the caster of the spell.
    // not modelled: the figurine, `otmp`: its own kind, its temper by a
    // draw and its name (apply.c use_figurine, M7c)
    // C: dog.c make_familiar
    pub(crate) fn make_familiar(
        &mut self,
        at: Coord,
        quietly: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let mmflags = MmFlags::EDOG | MmFlags::IGNOREWATER | MmFlags::NO_MINVENT | MmFlags::NOMSG;
        let mut made = None;
        for _ in 0..100 {
            let pm = self.pick_familiar_pm(quietly, events)?;
            made = self.makemon(Some(pm), Some(at), mmflags, events);
            if made.is_some() {
                break;
            }
        }
        let mon = made?;
        if self.is_pool(self.arena.actors[mon].coord) && self.minliquid(mon, false, events) {
            return None;
        }
        self.initedog(mon, true);
        self.arena.actors[mon].mon.msleeping = false;
        self.set_malign(mon); // more alignment changes
                              // must wield weapon immediately since pets will otherwise drop it
        let armed = self
            .mdat(mon)
            .is_some_and(|d| attacktype(d, AttackType::Weapon));
        if self.arena.actors[mon].is_tame && armed {
            self.arena.actors[mon].mon.weapon_check = NEED_HTH_WEAPON;
            self.mon_wield_item(mon, events);
        }
        Some(mon)
    }

    /// C `pick_familiar_pm((struct obj *) 0, quietly)`: her own kind of pet,
    /// or a monster her skill can call.
    // C: dog.c pick_familiar_pm
    fn pick_familiar_pm(&mut self, quietly: bool, events: &mut Vec<GameEvent>) -> Option<Mndx> {
        if self.rn2(3) == 0 {
            let pet = self.pet_type(self.preferred_pet);
            return self.species_index(pet);
        }
        let max = 3 * self.spell_skill(K::SPE_CREATE_FAMILIAR) as i32;
        let place = self.birthplace();
        let pm = self.rndmonst_adj(place, 0, max);
        if pm.is_none() && !quietly {
            say(events, Messages::no_familiar(self.locale));
        }
        pm
    }
}

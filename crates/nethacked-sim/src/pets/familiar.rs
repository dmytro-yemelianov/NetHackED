//! The familiar of a spell or of a figurine (C dog.c `make_familiar`, `pick_familiar_pm`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{FigurineLine, Messages};
use nethacked_types::{AttackType, Buc, Coord, CORPSTAT_FEMALE, CORPSTAT_GENDER, CORPSTAT_MALE};

use crate::events::GameEvent;
use crate::makemon::{mbirth_limit, MAXMONNO};
use crate::mgear::species::attacktype;
use crate::mgear::NEED_HTH_WEAPON;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::mvitals::G_EXTINCT;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `make_familiar(otmp, x, y, quietly)`: a pet comes to the caster of
    /// the spell, or the figurine `otmp` comes to life, tame or not.
    // C: dog.c make_familiar
    pub(crate) fn make_familiar(
        &mut self,
        otmp: Option<ItemId>,
        at: Coord,
        quietly: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let mut mmflags =
            MmFlags::EDOG | MmFlags::IGNOREWATER | MmFlags::NO_MINVENT | MmFlags::NOMSG;
        match otmp.map(|o| self.arena.items[o].enchantment & CORPSTAT_GENDER) {
            Some(CORPSTAT_FEMALE) => mmflags = mmflags | MmFlags::FEMALE,
            Some(CORPSTAT_MALE) => mmflags = mmflags | MmFlags::MALE,
            _ => {}
        }
        let mut made = None;
        for _ in 0..100 {
            let pm = self.pick_familiar_pm(otmp, quietly, events)?;
            made = self.makemon(Some(pm), Some(at), mmflags, events);
            if made.is_some() || otmp.is_some() {
                break;
            }
        }
        // the monster has been genocided or the target spot is occupied
        if made.is_none() && otmp.is_some() && !quietly {
            say(events, FigurineLine::Shatters.text(self.locale));
        }
        let mon = made?;
        let m = &mut self.arena.actors[mon].mon;
        if otmp.is_some() && m.isminion {
            // an Angel out of a figurine is an ordinary monster
            m.isminion = false;
            m.emin = None;
        }
        if self.is_pool(self.arena.actors[mon].coord) && self.minliquid(mon, false, events) {
            return None;
        }
        if otmp.is_none_or(|o| self.figurine_is_tame(o, mon, quietly, events)) {
            self.initedog(mon, true);
        }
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

    /// The temper of what came out of the figurine, and the figurine's name.
    /// Blessed 80% tame, 10% peaceful, 10% hostile; uncursed 10, 80, 10;
    /// cursed 10, 10, 80.
    // C: part of `make_familiar` (dog.c)
    fn figurine_is_tame(
        &mut self,
        otmp: ItemId,
        mon: ActorId,
        quietly: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let chance = match (self.rn2(10), self.arena.items[otmp].buc) {
            (n @ 0..=2, _) => n,
            (_, Buc::Blessed) => 0,
            (_, Buc::Uncursed) => 1,
            (_, Buc::Cursed) => 2,
        };
        if chance == 2 {
            if !quietly {
                say(events, FigurineLine::BadFeeling.text(self.locale));
            }
            self.arena.actors[mon].is_peaceful = false;
            self.set_malign(mon);
        }
        // if figurine has been named, give same name to the monster
        if let Some(name) = self.oname_of(&self.arena.items[otmp]) {
            self.christen_monst(mon, &name);
        }
        chance == 0
    }

    /// C `pick_familiar_pm(otmp, quietly)`: the figurine's kind, her own kind
    /// of pet, or a monster her skill can call.
    // C: dog.c pick_familiar_pm
    fn pick_familiar_pm(
        &mut self,
        otmp: Option<ItemId>,
        quietly: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<Mndx> {
        if let Some(otmp) = otmp {
            let mndx = self.corpsenm(otmp)?;
            // a figurine may exceed the most of its kind, unless that is a
            // special limit (erinys, Nazgul)
            let gone = self.ruleset.monsters[mndx]
                .id
                .is_some_and(|m| self.mvflags(m) & G_EXTINCT != 0 && mbirth_limit(m) != MAXMONNO);
            if gone && !quietly {
                say(events, FigurineLine::PileOfDust.text(self.locale));
            }
            return (!gone).then_some(mndx);
        }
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

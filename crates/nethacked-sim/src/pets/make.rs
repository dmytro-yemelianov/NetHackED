//! A pet's extension, and the pet of a new game (P1; C dog.c `newedog`,
//! `free_edog`, `initedog`, `pet_type`, `makedog`).

use nethacked_arena::{ActorId, Edog, MCoord};
use nethacked_data::mondata::is_domestic;
use nethacked_data::roles::role_stats;
use nethacked_data::ruleset::role_monster;
use nethacked_data::{MonsterSpeciesId as M, PetType, RoleId};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::progress::A_CHA;
use crate::world::SimulationWorld;

/// C `makedog`'s default names of a little dog (dog.c:240-249), by the
/// role's monster (C `Role_if`).
fn dog_name(role: Option<RoleId>) -> &'static str {
    match role.map(role_monster) {
        Some(M::CAVE_DWELLER) => "Slasher", // The Warrior
        Some(M::SAMURAI) => "Hachi",        // Shibuya Station
        Some(M::BARBARIAN) => "Idefix",     // Obelix
        Some(M::RANGER) => "Sirius",        // Orion's dog
        _ => "",
    }
}

impl SimulationWorld {
    /// C `mtmp->mtame = n`; the record's `is_tame` follows it.
    pub(crate) fn set_mtame(&mut self, mon: ActorId, n: u32) {
        let m = &mut self.arena.actors[mon];
        (m.tameness, m.is_tame) = (n, n > 0);
    }

    /// C `newedog(mtmp)`: `mtmp` gets a pet's extension, all zero but the
    /// `m_id` of its owner, unless it has one.
    // C: dog.c newedog
    pub fn newedog(&mut self, mon: ActorId) {
        let m = &mut self.arena.actors[mon];
        if m.mon.edog.is_none() {
            m.mon.edog = Some(Edog {
                parentmid: m.mon.m_id,
                ..Edog::default()
            });
        }
    }

    /// C `free_edog(mtmp)`: the extension is gone, and the monster is not
    /// tame.
    // C: dog.c free_edog
    pub fn free_edog(&mut self, mon: ActorId) {
        self.arena.actors[mon].mon.edog = None;
        self.set_mtame(mon, 0);
    }

    /// C `initedog(mtmp, everything)`: a pet, tame 10 if domestic and 5 if
    /// not, never less than it was; `everything` starts its training at the
    /// hero's charisma. It gets hungry in 1000 turns at the earliest.
    // not modelled: the livelog of the first pet (M8)
    // C: dog.c initedog
    pub fn initedog(&mut self, mon: ActorId, everything: bool) {
        let minhungry = self.scheduler.turn as i64 + 1000;
        let domestic = self.mdat(mon).is_some_and(is_domestic);
        let minimumtame = if domestic { 10 } else { 5 };
        let tame = self.arena.actors[mon].tameness.max(minimumtame);
        self.set_mtame(mon, tame);
        self.arena.actors[mon].is_peaceful = true;
        self.arena.actors[mon].mon.mavenge = false;
        self.set_malign(mon); // recalc alignment now that it's tamed
        let apport = self.hero_attr(A_CHA);
        let m = &mut self.arena.actors[mon];
        let Some(edog) = m.mon.edog.as_mut() else {
            return;
        };
        if everything {
            m.mon.mleashed = false;
            m.mon.meating = 0;
            *edog = Edog {
                parentmid: edog.parentmid,
                hungrytime: edog.hungrytime,
                dropdist: 10000,
                apport,
                ogoal: MCoord { x: -1, y: -1 }, // force error if used before set
                ..Edog::default()
            };
        } else if edog.apport <= 0 {
            edog.apport = 1;
        }
        // hungrytime might already be higher when taming magic affects an
        // already tame monster
        edog.hungrytime = edog.hungrytime.max(minhungry);
        self.conducts.pets += 1;
    }

    /// C `pet_type()`: the role's own pet, else the player's choice, else a
    /// kitten or a little dog by `rn2(2)`.
    // C: dog.c pet_type
    pub fn pet_type(&mut self, preferred: PetType) -> M {
        // C `urole.petnum`, of the role table (role.c)
        if let Some(pet) = role_stats(self.role_name()).and_then(|r| r.pet) {
            return pet;
        }
        match preferred {
            PetType::Cat => M::KITTEN,
            PetType::Dog => M::LITTLE_DOG,
            _ if self.rn2(2) != 0 => M::KITTEN,
            _ => M::LITTLE_DOG,
        }
    }

    /// C `makedog()`: the hero's starting pet, next to her, with no things of
    /// its own; a pony wears a saddle and a little dog has the role's name.
    /// No pet (`'n'`) draws nothing.
    // not modelled: the options dogname, catname and horsename, and
    // petname_used (A2); a pauper hero, whose pony has no saddle (M8)
    // C: dog.c makedog
    pub fn makedog(&mut self, preferred: PetType, events: &mut Vec<GameEvent>) -> Option<ActorId> {
        if preferred == PetType::None {
            return None;
        }
        let pettype = self.pet_type(preferred);
        let petname = if pettype == M::LITTLE_DOG {
            dog_name(self.role_id)
        } else {
            ""
        };
        let species = self.species_index(pettype)?;
        let here = self.hero_coord();
        let mon = self.makemon(
            Some(species),
            Some(here),
            MmFlags::EDOG | MmFlags::NO_MINVENT,
            events,
        )?; // pets were genocided [how?]
        if self.startingpet_mid == 0 {
            self.startingpet_mid = self.arena.actors[mon].mon.m_id;
            if pettype == M::PONY {
                self.put_saddle_on_mon(None, mon, events);
            }
            // its type has been seen up close; a tourist's, photographed
            self.attack.bhitpos = Some(self.arena.actors[mon].coord);
            self.attack.notonhead = false;
            let photo = self.carrying(nethacked_data::ItemKindId::EXPENSIVE_CAMERA);
            self.see_monster_closeup(mon, photo.is_some(), events);
        }
        if !petname.is_empty() {
            self.christen_monst(mon, petname);
        }
        self.initedog(mon, true);
        Some(mon)
    }
}

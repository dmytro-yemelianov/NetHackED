//! C `mkmaze.c` `stolen_booty`: Orcish Town was ransacked, and the orcs are on their way down
//! the Mines with what they took.

use nethacked_arena::ActorId;
use nethacked_data::mflags::M2_ORC;
use nethacked_data::mondata::is_orc;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, ObjIdx};
use nethacked_i18n::capitalize_first;
use nethacked_types::ItemClass;

use crate::carry_over::migr;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// C `orcfruit[]` has two: "paddle cactus" and "dwarven root".
const ORCFRUITS: u32 = 2;

impl SimulationWorld {
    // C: mkmaze.c check_ransacked
    pub(super) fn check_ransacked(&mut self, s: &str) {
        // this kludge only works as long as orctown is minetn-1
        let ransacked = self.In_mines(self.u_uz()) && s == "minetn-1";
        self.making_mut().ransacked = ransacked;
    }

    /// An orc of the gang goes to a level further down the Mines; the leader to the last, but
    /// once in a blue moon, with all that the others have not taken.
    // C: mkmaze.c migrate_orc
    fn migrate_orc(&mut self, mtmp: ActorId, leader: bool) {
        let mut first = self.u_uz();
        let cur_depth = self.depth(first);
        first.dlevel = 1;
        let levels = self.dunlevs_in_dungeon(self.current_branch) as i32;
        let max_depth = levels + (self.depth(first) - 1);
        let leftovers = i64::from(migr::LEFTOVERS);
        let nlev = if leader {
            let late = self.rn2(40) == 0;
            self.arena.actors[mtmp].mon.migflags |= leftovers;
            max_depth - i32::from(late)
        } else {
            let nlev = self.rn2((max_depth - cur_depth + 1) as u32) as i32 + cur_depth;
            self.arena.actors[mtmp].mon.migflags &= !leftovers;
            (nlev + i32::from(nlev == cur_depth)).min(max_depth)
        };
        let dest = self.get_level(nlev);
        // no orc of the gang is on a leash, so nothing is said
        self.migrate_to_level(mtmp, dest, (migr::RANDOM as i16, None), &mut Vec::new());
    }

    /// The gold, a gem and a shiny ring that an orc may have; the captain is richer.
    // C: mkmaze.c shiny_orc_stuff
    fn shiny_orc_stuff(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let captain = self
            .mdat(mtmp)
            .is_some_and(|d| d.id == Some(M::ORC_CAPTAIN));
        let goldprob = if captain { 600 } else { 300 };
        let gemprob = goldprob / 4;
        if self.rn2(1000) < goldprob {
            let otmp = self.mksobj(K::GOLD_PIECE, true, false);
            let quan = 1 + self.rnd(goldprob);
            self.arena.items[otmp].quantity = quan;
            self.arena.items[otmp].weight = self.weight(otmp);
            self.add_to_minv(mtmp, otmp, events);
        }
        if self.rn2(1000) < gemprob {
            let otmp = self.mkobj(Some(ItemClass::Gem), false);
            if self.otyp(otmp) == Some(K::ROCK) {
                self.dealloc_obj(otmp);
            } else {
                self.add_to_minv(mtmp, otmp, events);
            }
        }
        if captain || self.rn2(8) == 0 {
            if let Some(otyp) = self.shiny_obj(ItemClass::Ring) {
                let place = self.birthplace();
                let otmp = self.mksobj_at_index(otyp, false, place);
                self.add_to_minv(mtmp, otmp, events);
            }
        }
    }

    /// C `mksobj_migr_to_species(otyp, M2_ORC, TRUE, FALSE)` with the gang's name on it: loot
    /// that waits for an orc on another level.
    // C: mkmaze.c migr_booty_item, mkobj.c mksobj_migr_to_species
    fn migr_booty_item(&mut self, otyp: ObjIdx, gang: &str) {
        let place = self.birthplace();
        let otmp = self.mksobj_at_index(otyp, false, place);
        self.add_to_migration(otmp);
        let entry = &mut self.carry.migrating_objs[0];
        (entry.flags, entry.species) = (migr::TO_SPECIES, Some(M2_ORC as i32));
        self.arena.items[otmp].obj.new_oname(gang);
        if self.arena.items[otmp].class == ItemClass::Food {
            if self.otyp(otmp) == Some(K::SLIME_MOLD) {
                // not modelled: fruitadd, the orcs' own fruits by their names (M8)
                let _ = self.rn2(ORCFRUITS);
            }
            let more = self.rn2(3);
            self.arena.items[otmp].quantity += more;
            self.arena.items[otmp].weight = self.weight(otmp);
        }
    }

    /// The stuff that the gang took.
    // C: mkmaze.c stolen_booty
    fn gang_took(&mut self, gang: &str) {
        for _ in 0..self.rnd(4) {
            let tallow = self.rn2(4) != 0;
            let candle = if tallow {
                K::TALLOW_CANDLE
            } else {
                K::WAX_CANDLE
            };
            self.migr_booty_item(candle.obj_index(), gang);
        }
        for _ in 0..self.rnd(3) {
            self.migr_booty_item(K::SKELETON_KEY.obj_index(), gang);
        }
        let gloves = self.one_from(K::LEATHER_GLOVES, K::GAUNTLETS_OF_DEXTERITY);
        self.migr_booty_item(gloves, gang);
        for _ in 0..self.rnd(10) {
            // Food items - but no lembas! (or some other weird things)
            let otyp = self.one_from(K::TRIPE_RATION, K::TIN);
            let kind = otyp.kind();
            // no meat <anything>, globs of <anything>, kelp, which all have random generation
            // probability of 0 (K-/C-rations do too, but we want to include those), nor food
            // that needs its `corpsenm`, which C overloads for the delivery
            let made =
                self.objects.row(otyp).prob != 0 || matches!(kind, Some(K::C_RATION | K::K_RATION));
            let barred = matches!(kind, Some(K::LEMBAS_WAFER | K::CORPSE | K::EGG | K::TIN));
            if made && !barred {
                self.migr_booty_item(otyp, gang);
            }
        }
        let long = self.rn2(2) != 0;
        let sword = if long { K::LONG_SWORD } else { K::SILVER_SABER };
        self.migr_booty_item(sword.obj_index(), gang);
    }

    /// C `rn1(last - first + 1, first)` of two object types.
    fn one_from(&mut self, first: K, last: K) -> ObjIdx {
        let (first, last) = (first.obj_index().c_otyp(), last.obj_index().c_otyp());
        let otyp = self.rn1(u32::from(last - first) + 1, first.into());
        ObjIdx::from_c_otyp(otyp as u16).expect("between two objects")
    }

    /// C `stolen_booty()`: a gang of orcs overran Frontier Town. Its loot, its captain and
    /// some of its orcs are on the levels below; most orcs still here bear its name.
    // C: mkmaze.c stolen_booty
    pub(super) fn stolen_booty(&mut self, events: &mut Vec<GameEvent>) {
        let gang = self.rndorcname();
        self.gang_took(&gang);
        // the leader of the orc gang
        let captain = self.species_index(M::ORC_CAPTAIN);
        if let Some(mtmp) = self.makemon(captain, None, MmFlags::NONAME, events) {
            self.christen_monst(mtmp, &capitalize_first(&gang));
            self.arena.actors[mtmp].is_peaceful = false;
            self.set_malign(mtmp);
            self.shiny_orc_stuff(mtmp, events);
            self.migrate_orc(mtmp, true);
        }
        // Make most of the orcs on the level be part of the invading gang
        for mtmp in self.fmon() {
            let m = &self.arena.actors[mtmp];
            let named = m.mon.mgivenname.is_some();
            if m.hp == 0 || named || !self.mdat(mtmp).is_some_and(is_orc) || self.rn2(10) == 0 {
                continue;
            }
            // the orc captain from the level description is of a rival horde, there to see
            // what has transpired
            if self.mdat(mtmp).is_none_or(|d| d.id != Some(M::ORC_CAPTAIN)) {
                self.christen_orc(mtmp, Some(&gang), None);
            }
        }
        // Lastly, several more orcs from the gang along the way. They aren't actually
        // identified as members of it until they get their spoils.
        for _ in 0..self.rn2(10) + 5 {
            let kinds = u32::from(M::ORC_SHAMAN.0 - M::ORC.0) + 1;
            let mtyp = self.rn2(kinds) as u16 + M::ORC.0;
            let mtyp = self.species_index(M(mtyp));
            if let Some(mtmp) = self.makemon(mtyp, None, MmFlags::NONAME, events) {
                self.shiny_orc_stuff(mtmp, events);
                self.migrate_orc(mtmp, false);
            }
        }
        self.making_mut().ransacked = false;
    }
}

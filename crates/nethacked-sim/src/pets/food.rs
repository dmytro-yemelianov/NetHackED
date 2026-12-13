//! What a pet makes of an object (P1; C dog.c `dogfood`).

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as M, Prop};
use nethacked_types::{Buc, DamageType, ItemClass};

use super::race::same_race;
use crate::mon_types::DogFood;
use crate::monmove::resist::dmgtype;
use crate::world::SimulationWorld;

/// C `MAX_EGG_HATCH_TIME` (timeout.c), of `stale_egg` (obj.h:316).
const MAX_EGG_HATCH_TIME: i64 = 200;

/// What `dogfood` asks of the eater.
struct Eater<'a> {
    mptr: &'a MonsterDef,
    carni: bool,
    herbi: bool,
    /// A starving pet will eat almost anything.
    starving: bool,
    /// Even carnivores will eat carrots if they are temporarily blind.
    mblind: bool,
}

impl SimulationWorld {
    /// C `dogfood(mon, obj)`: the quality of `obj` as food for `mon`, the
    /// lower the better. It draws `rn2(100)` through `obj_resists` for every
    /// object that is not poison to it, so a caller asks once.
    // not modelled: the quest artifact, which is always APPORT or TABU (M7)
    // C: dog.c dogfood
    pub fn dogfood(&mut self, mon: ActorId, obj: ItemId) -> DogFood {
        let rules = Arc::clone(&self.ruleset);
        let Some(mptr) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return DogFood::Undef;
        };
        let item = &self.arena.items[obj];
        let cursed = item.buc == Buc::Cursed;
        if item.poisoned && !self.resists_elem(mon, Prop::PoisonRes) {
            return DogFood::Poison;
        }
        if self.obj_resists(obj, 0, 95) {
            return if cursed {
                DogFood::Tabu
            } else {
                DogFood::Apport
            };
        }
        let m = &self.arena.actors[mon];
        let eater = Eater {
            mptr,
            carni: carnivorous(mptr),
            herbi: herbivorous(mptr),
            starving: m.tameness > 0
                && !m.mon.isminion
                && m.mon.edog.as_ref().is_some_and(|e| e.mhpmax_penalty != 0),
            mblind: !m.mon.mcansee && haseyes(mptr),
        };
        match self.arena.items[obj].class {
            ItemClass::Food => self.food_quality(mon, obj, &eater),
            ItemClass::Rock => DogFood::Undef,
            _ => self.thing_quality(mon, obj, mptr),
        }
    }

    /// `dogfood` of `FOOD_CLASS`, up to the switch on the type.
    // C: dog.c dogfood
    fn food_quality(&mut self, mon: ActorId, obj: ItemId, e: &Eater) -> DogFood {
        let otyp = self.otyp(obj);
        let cursed = self.arena.items[obj].buc == Buc::Cursed;
        // corpsenm might be NON_PM (special tin, unhatchable egg); mons[NUMMONS]
        // fails every predicate
        let fx = matches!(otyp, Some(K::CORPSE | K::TIN | K::EGG))
            .then(|| self.corpsenm(obj))
            .flatten();
        let rules = Arc::clone(&self.ruleset);
        let fptr = fx.map(|f| &rules.monsters[f]);
        let fptr_is = |p: fn(&MonsterDef) -> bool| fptr.is_some_and(p);
        if otyp == Some(K::CORPSE) && fptr_is(is_rider) {
            return DogFood::Tabu;
        }
        if matches!(otyp, Some(K::CORPSE | K::EGG))
            && fptr_is(flesh_petrifies) // c*ckatrice or Medusa
            && !self.resists_elem(mon, Prop::StoneRes)
        {
            return DogFood::Poison;
        }
        if otyp == Some(K::LUMP_OF_ROYAL_JELLY) && e.mptr.id == Some(M::KILLER_BEE) {
            // a queen bee on the level, and the jelly is not eaten; else it
            // grows into a queen
            return if self.find_pmmonst(M::QUEEN_BEE) {
                DogFood::Tabu
            } else {
                DogFood::Dogfood
            };
        }
        if !e.carni && !e.herbi {
            return if cursed {
                DogFood::Undef
            } else {
                DogFood::Apport
            };
        }
        if e.mptr.id == Some(M::GHOUL) {
            return self.ghoul_food(obj, fptr, e);
        }
        self.food_by_type(mon, obj, fptr, e)
    }

    /// Ghouls prefer old corpses and unhatchable eggs; they eat fresh
    /// non-veggy corpses and hatchable eggs when starving, and never meat
    /// made of stone.
    // C: dog.c dogfood
    fn ghoul_food(&self, obj: ItemId, fptr: Option<&MonsterDef>, e: &Eater) -> DogFood {
        match self.otyp(obj) {
            Some(K::CORPSE) => {
                if self.corpse_is_old(obj) && !lizard_or_lichen(fptr) {
                    DogFood::Dogfood
                } else if e.starving && !fptr.is_some_and(vegan) {
                    DogFood::Accfood
                } else {
                    DogFood::Poison
                }
            }
            Some(K::EGG) if self.stale_egg(obj) => DogFood::Cadaver,
            Some(K::EGG) if e.starving => DogFood::Accfood,
            Some(K::EGG) => DogFood::Poison,
            _ => DogFood::Tabu,
        }
    }

    /// The switch on the food's type.
    // C: dog.c dogfood
    fn food_by_type(
        &self,
        mon: ActorId,
        obj: ItemId,
        fptr: Option<&MonsterDef>,
        e: &Eater,
    ) -> DogFood {
        use DogFood::{Accfood, Cadaver, Dogfood, Manfood, Poison, Tabu};
        let (carni, herbi, starving) = (e.carni, e.herbi, e.starving);
        let pick = |yes: bool, a: DogFood, b: DogFood| if yes { a } else { b };
        match self.otyp(obj) {
            Some(
                K::TRIPE_RATION | K::MEATBALL | K::MEAT_RING | K::MEAT_STICK | K::ENORMOUS_MEATBALL,
            ) => pick(carni, Dogfood, Manfood),
            Some(K::EGG) if fptr.and_then(|f| f.id) == Some(M::PYROLISK) && !likes_fire(e.mptr) => {
                Poison
            }
            Some(K::EGG) => pick(carni, Cadaver, Manfood),
            Some(K::CORPSE) => self.corpse_food(mon, obj, fptr, e),
            // turning into slime is preferable to starvation
            Some(K::GLOB_OF_GREEN_SLIME) => pick(starving || slimeproof(e.mptr), Accfood, Poison),
            Some(K::CLOVE_OF_GARLIC) if is_undead(e.mptr) || self.is_vampshifter(mon) => Tabu,
            Some(K::CLOVE_OF_GARLIC) => pick(herbi || starving, Accfood, Manfood),
            Some(K::TIN) => pick(metallivorous(e.mptr), Accfood, Manfood),
            Some(K::APPLE) if herbi => Dogfood,
            Some(K::APPLE) => pick(starving, Accfood, Manfood),
            Some(K::CARROT) if herbi || e.mblind => Dogfood,
            Some(K::CARROT) => pick(starving, Accfood, Manfood),
            // monkeys and apes (tamable) plus sasquatch prefer these, yetis
            // only eat them if starving
            Some(K::BANANA) if e.mptr.glyph == 'Y' && herbi => Dogfood, // S_YETI
            Some(K::BANANA) => pick(herbi || starving, Accfood, Manfood),
            _ if starving => Accfood,
            Some(t) if t > K::SLIME_MOLD => pick(carni, Accfood, Manfood),
            _ => pick(herbi, Accfood, Manfood),
        }
    }

    /// `dogfood` of a corpse.
    // C: dog.c dogfood
    fn corpse_food(
        &self,
        mon: ActorId,
        obj: ItemId,
        fptr: Option<&MonsterDef>,
        e: &Eater,
    ) -> DogFood {
        let fptr_is = |p: fn(&MonsterDef) -> bool| fptr.is_some_and(p);
        let old = self.corpse_is_old(obj) && !lizard_or_lichen(fptr) && e.mptr.glyph != 'F'; // S_FUNGUS
        if old
            || (fptr_is(acidic) && !self.resists_elem(mon, Prop::AcidRes))
            || (fptr_is(poisonous) && !self.resists_elem(mon, Prop::PoisonRes))
        {
            return DogFood::Poison;
        }
        // polymorph is avoided unless starving or abused (then the pet takes
        // the chance to become more powerful)
        if self.polyfood(obj) && self.arena.actors[mon].tameness > 1 && !e.starving {
            return DogFood::Manfood;
        }
        if fptr_is(vegan) {
            return if e.herbi {
                DogFood::Cadaver
            } else {
                DogFood::Manfood
            };
        }
        // most humanoids avoid cannibalism unless starving; elves never eat
        // other elves
        let kin = fptr.is_some_and(|f| {
            same_race(e.mptr, f) && !is_undead(e.mptr) && !matches!(f.glyph, 'k' | 'o' | 'O')
            // S_KOBOLD, S_ORC, S_OGRE
        });
        if humanoid(e.mptr) && kin {
            return if e.starving && e.carni && !is_elf(e.mptr) {
                DogFood::Accfood
            } else {
                DogFood::Tabu
            };
        }
        if e.carni {
            DogFood::Cadaver
        } else {
            DogFood::Manfood
        }
    }

    /// `dogfood` of what is not food.
    // C: dog.c dogfood
    fn thing_quality(&self, mon: ActorId, obj: ItemId, mptr: &MonsterDef) -> DogFood {
        let otyp = self.otyp(obj);
        if matches!(
            otyp,
            Some(K::AMULET_OF_STRANGULATION | K::RIN_SLOW_DIGESTION)
        ) {
            return DogFood::Tabu;
        }
        let material = self.material(obj);
        if self.mon_hates_silver(mon) && material == Material::Silver {
            return DogFood::Tabu;
        }
        // is_organic
        if mptr.id == Some(M::GELATINOUS_CUBE) && material <= Material::Wood {
            return DogFood::Accfood;
        }
        let metallic = (Material::Iron..=Material::Mithril).contains(&material);
        let rustprone = material == Material::Iron;
        if metallivorous(mptr) && metallic && (rustprone || mptr.id != Some(M::RUST_MONSTER)) {
            // non-rustproofed ferrous-based metals are preferred
            return if rustprone && !self.arena.items[obj].proofed {
                DogFood::Dogfood
            } else {
                DogFood::Accfood
            };
        }
        let item = &self.arena.items[obj];
        if item.buc != Buc::Cursed && !matches!(item.class, ItemClass::Ball | ItemClass::Chain) {
            return DogFood::Apport;
        }
        DogFood::Undef
    }

    /// `peek_at_iced_corpse_age(obj) + 50 <= moves`: the corpse is old. The
    /// engine keeps the age of a corpse as the turns it lay (`corpse_age`),
    /// which an ice box stops.
    // C: mkobj.c peek_at_iced_corpse_age
    pub(crate) fn corpse_is_old(&self, obj: ItemId) -> bool {
        i64::from(self.arena.items[obj].corpse_age) >= 50
    }

    /// C `stale_egg(egg)` (obj.h:316).
    fn stale_egg(&self, obj: ItemId) -> bool {
        self.scheduler.turn as i64 - self.arena.items[obj].obj.age > 2 * MAX_EGG_HATCH_TIME
    }

    /// C `polyfood(obj)` (obj.h:321): the flesh of a shapeshifter, or of one
    /// that polymorphs.
    pub(crate) fn polyfood(&self, obj: ItemId) -> bool {
        let ofood = matches!(self.otyp(obj), Some(K::CORPSE | K::EGG | K::TIN));
        let Some(m) = self.corpsenm(obj).filter(|_| ofood) else {
            return false;
        };
        self.pm_to_cham(m).is_some() || dmgtype(&self.ruleset.monsters[m], DamageType::Polymorph)
    }

    /// C `find_pmmonst(pm) != NULL`: a live monster of the species is on the
    /// level.
    // C: mon.c find_pmmonst
    fn find_pmmonst(&self, pm: M) -> bool {
        self.fmon().into_iter().any(|m| {
            let a = &self.arena.actors[m];
            a.hp > 0 && self.ruleset.monster_for_actor(a).and_then(|d| d.id) == Some(pm)
        })
    }
}

/// `fx == PM_LIZARD || fx == PM_LICHEN`.
fn lizard_or_lichen(fptr: Option<&MonsterDef>) -> bool {
    matches!(fptr.and_then(|f| f.id), Some(M::LIZARD | M::LICHEN))
}

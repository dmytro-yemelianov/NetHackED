//! Which objects a monster has a use for (W2; C muse.c `searches_for_item`
//! and its helpers).

use nethacked_arena::{ActorId, ItemId, ItemLocation, MSpeed};
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{
    ItemKindId as K, MonsterSound, MonsterSpeciesId as M, Prop, Skill, WandDir, WornMask,
};
use nethacked_types::{AttackType, Buc, ItemClass};

use crate::actions::equipment::resolve_item_def;
use crate::world::SimulationWorld;

/// C `attacktype(ptr, atyp)`: one of its attacks is of this type.
// C: mondata.c attacktype
fn attacktype(ptr: &MonsterDef, atyp: AttackType) -> bool {
    ptr.attacks.iter().any(|a| a.at == atyp)
}

/// C `can_blow(mon)` for a monster: it can blow a horn or a whistle.
// C: mondata.c can_blow
pub fn can_blow(ptr: &MonsterDef) -> bool {
    !((is_silent(ptr) || ptr.msound == MonsterSound::Buzz)
        && (breathless(ptr) || verysmall(ptr) || !has_head(ptr) || ptr.glyph == ';'))
}

impl SimulationWorld {
    /// The species of a corpse, a tin or an egg (C `&mons[obj->corpsenm]`);
    /// `None` for `NON_PM`.
    pub(crate) fn species_of(&self, item: ItemId) -> Option<&MonsterDef> {
        self.ruleset.monsters.get(self.corpsenm(item)?)
    }

    /// C `mwelded(obj)`: a monster's weapon that it cannot put away.
    // C: wield.c mwelded
    pub(crate) fn mwelded(&self, obj: ItemId) -> bool {
        let worn = self.arena.items.get(obj).map_or(0, |o| o.obj.owornmask);
        WornMask(worn).intersects(WornMask::W_WEP) && self.will_weld(obj)
    }

    /// C `mcould_eat_tin(mon)`: it has something to open a tin with.
    // C: muse.c mcould_eat_tin
    fn mcould_eat_tin(&self, mon: ActorId) -> bool {
        // monkeys who steal tins cannot open them
        if self.mdat(mon).is_none_or(is_animal) {
            return false;
        }
        let mwep = self.arena.actors[mon].mon.mw;
        let welded = mwep.filter(|w| self.mwelded(*w));
        self.minvent(mon)
            .into_iter()
            .filter(|id| welded.is_none_or(|w| *id == w))
            .any(|id| {
                let blade = |o: &crate::weapon::WeaponObj| {
                    o.class == ItemClass::Weapon
                        && matches!(o.skill, Some((Skill::Dagger | Skill::Knife, false)))
                };
                self.otyp(id) == Some(K::TIN_OPENER)
                    || self.weapon_obj(id).as_ref().is_some_and(blade)
            })
    }

    /// C `cures_stoning(mon, obj, tinok)`: eating or drinking it stops a
    /// monster from turning to stone.
    // C: muse.c cures_stoning
    fn cures_stoning(&self, mon: ActorId, obj: ItemId, tinok: bool) -> bool {
        match self.otyp(obj) {
            Some(K::POT_ACID) => true,
            Some(K::GLOB_OF_GREEN_SLIME) => self.mdat(mon).is_some_and(slimeproof),
            Some(K::CORPSE) => self.lizard_or_acidic(obj),
            Some(K::TIN) => tinok && self.lizard_or_acidic(obj),
            _ => false,
        }
    }

    /// The last line of `cures_stoning`.
    // C: muse.c cures_stoning
    fn lizard_or_acidic(&self, obj: ItemId) -> bool {
        self.species_of(obj)
            .is_some_and(|d| d.id == Some(M::LIZARD) || acidic(d))
    }

    /// C `searches_for_item(mon, obj)`: a thing that a monster with a mind
    /// knows how to use.
    // C: muse.c searches_for_item
    pub fn searches_for_item(&self, mon: ActorId, obj: ItemId) -> bool {
        let m = &self.arena.actors[mon];
        let Some(mdat) = self.mdat(mon) else {
            return false;
        };
        let otmp = &self.arena.items[obj];
        // nothing on its own square that scares it
        if otmp.location == ItemLocation::Floor(m.coord) && self.onscary(m.coord, mon) {
            return false;
        }
        if is_animal(mdat) || mindless(mdat) || mdat.id == Some(M::GHOST) {
            return false;
        }
        let typ = self.otyp(obj);
        match typ {
            Some(K::WAN_MAKE_INVISIBLE | K::POT_INVISIBILITY) => {
                !m.mon.minvis && !m.mon.invis_blkd && !attacktype(mdat, AttackType::Gaze)
            }
            Some(K::WAN_SPEED_MONSTER | K::POT_SPEED) => m.mon.mspeed != MSpeed::Fast,
            Some(typ) => match otmp.class {
                ItemClass::Wand => self.searches_for_wand(obj, typ, mdat),
                ItemClass::Potion => match typ {
                    K::POT_BLINDNESS => !attacktype(mdat, AttackType::Gaze),
                    K::POT_HEALING | K::POT_EXTRA_HEALING | K::POT_FULL_HEALING => true,
                    K::POT_POLYMORPH | K::POT_GAIN_LEVEL | K::POT_PARALYSIS => true,
                    K::POT_SLEEPING | K::POT_ACID | K::POT_CONFUSION => true,
                    _ => false,
                },
                ItemClass::Scroll => matches!(
                    typ,
                    K::SCR_TELEPORTATION | K::SCR_CREATE_MONSTER | K::SCR_EARTH | K::SCR_FIRE
                ),
                ItemClass::Amulet => match typ {
                    K::AMULET_OF_LIFE_SAVING => !(nonliving(mdat) || self.is_vampshifter(mon)),
                    _ => matches!(typ, K::AMULET_OF_REFLECTION | K::AMULET_OF_GUARDING),
                },
                ItemClass::Tool => self.searches_for_tool(obj, typ, mdat),
                ItemClass::Food => self.searches_for_food(mon, obj, typ),
                _ => false,
            },
            None => false,
        }
    }

    /// The wands of `searches_for_item`.
    // C: muse.c searches_for_item
    fn searches_for_wand(&self, obj: ItemId, typ: K, mdat: &MonsterDef) -> bool {
        let otmp = &self.arena.items[obj];
        if otmp.enchantment <= 0 {
            return false;
        }
        match typ {
            K::WAN_DIGGING => !is_floater(mdat),
            // C asks the species, so a custom one has its own difficulty
            K::WAN_POLYMORPH => mdat.difficulty < 6,
            K::WAN_STRIKING | K::WAN_UNDEAD_TURNING => true,
            K::WAN_TELEPORTATION | K::WAN_CREATE_MONSTER => true,
            _ => {
                let def = resolve_item_def(otmp, &self.ruleset);
                def.and_then(|d| d.wand_dir) == Some(WandDir::Ray)
            }
        }
    }

    /// The tools of `searches_for_item`.
    // C: muse.c searches_for_item
    fn searches_for_tool(&self, obj: ItemId, typ: K, mdat: &MonsterDef) -> bool {
        let otmp = &self.arena.items[obj];
        let cursed = otmp.buc == Buc::Cursed;
        match typ {
            K::PICK_AXE => needspick(mdat),
            K::UNICORN_HORN => !cursed && !is_unicorn(mdat) && mdat.id != Some(M::KI_RIN),
            K::FROST_HORN | K::FIRE_HORN => otmp.enchantment > 0 && can_blow(mdat),
            K::EXPENSIVE_CAMERA => otmp.enchantment > 0,
            K::BAG_OF_HOLDING | K::BAG_OF_TRICKS if cursed => false,
            _ => otmp.is_container && !otmp.locked,
        }
    }

    /// The food of `searches_for_item`: what keeps it from turning to stone,
    /// and what turns others to stone if it has gloves.
    // C: muse.c searches_for_item
    fn searches_for_food(&self, mon: ActorId, obj: ItemId, typ: K) -> bool {
        let petrifies = || self.species_of(obj).is_some_and(touch_petrifies);
        let cures =
            |tinok| !self.resists_elem(mon, Prop::StoneRes) && self.cures_stoning(mon, obj, tinok);
        match typ {
            K::CORPSE => {
                let worn = WornMask(self.arena.actors[mon].mon.misc_worn_check);
                (worn.intersects(WornMask::W_ARMG) && petrifies()) || cures(false)
            }
            K::TIN => self.mcould_eat_tin(mon) && cures(true),
            K::EGG => petrifies(),
            _ => false,
        }
    }
}

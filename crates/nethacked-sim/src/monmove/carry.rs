//! What a monster can carry, touch and reach (W1; C mon.c `can_carry`,
//! `can_touch_safely`, `curr_mon_load`, `max_mon_load`, dogmove.c
//! `could_reach_item`, `cursed_object_at`, mthrowu.c `m_carrying`) and what
//! its pack keeps it from (monmove.c `stuff_prevents_passage`, hack.c
//! `cant_squeeze_thru`).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, Material, MonsterSize, MonsterSpeciesId as M, Prop};
use nethacked_data::{Skill, WornMask};
use nethacked_types::{AttackType, Buc, Coord, ItemClass, LARGEST_INT};

use crate::actions::equipment::resolve_item_def;
use crate::mkobj::msize;
use crate::world::SimulationWorld;

/// C `MAX_CARR_CAP` (weight.h).
const MAX_CARR_CAP: i64 = 1000;
/// C `WT_HUMAN` (weight.h).
const WT_HUMAN: i64 = 1450;
/// C `WT_TOOMUCH_DIAGONAL` (weight.h): a heavier load does not pass a tight
/// diagonal.
pub(crate) const WT_TOOMUCH_DIAGONAL: i64 = 600;

/// The part of `load`, what a human can carry, that a monster of this type
/// can by its weight, or its size.
// C: mon.c max_mon_load, hack.c weight_cap
fn load_by_weight(mdat: &MonsterDef, load: i64) -> i64 {
    let cwt = i64::from(mdat.body_weight);
    if cwt == 0 {
        load * i64::from(msize(mdat.size)) / i64::from(msize(MonsterSize::Medium))
    } else if !strongmonst(mdat) || cwt > WT_HUMAN {
        load * cwt / WT_HUMAN
    } else {
        load
    }
}

/// `weight_cap` of a hero in the form `mdat`: a nymph's is the most.
// C: part of hack.c weight_cap
pub(crate) fn form_load(mdat: &MonsterDef, carrcap: i64) -> i64 {
    match mdat.glyph {
        'n' => MAX_CARR_CAP,
        _ => load_by_weight(mdat, carrcap),
    }
}

/// C `max_mon_load(mon)`: what a monster of this type can carry at most, a
/// human's capacity by its weight (or size), half of it when not strong.
// C: mon.c max_mon_load
pub fn max_mon_load(mdat: &MonsterDef) -> i64 {
    let maxload = load_by_weight(mdat, MAX_CARR_CAP);
    (if strongmonst(mdat) {
        maxload
    } else {
        maxload / 2
    })
    .max(1)
}

/// The kinds C's `stuff_prevents_passage` names one by one: small and soft
/// enough to go under a door.
const SLIPS_UNDER: [K; 22] = [
    K::SLING,
    K::FEDORA,
    K::LEATHER_JACKET,
    K::CREDIT_CARD,
    K::FORTUNE_COOKIE,
    K::CANDY_BAR,
    K::PANCAKE,
    K::LEMBAS_WAFER,
    K::LUMP_OF_ROYAL_JELLY,
    K::SACK,
    K::BAG_OF_HOLDING,
    K::BAG_OF_TRICKS,
    K::OILSKIN_SACK,
    K::LEASH,
    K::STETHOSCOPE,
    K::BLINDFOLD,
    K::TOWEL,
    K::TIN_WHISTLE,
    K::MAGIC_WHISTLE,
    K::MAGIC_MARKER,
    K::TIN_OPENER,
    K::SKELETON_KEY,
];

impl SimulationWorld {
    /// C `mon->minvent`, in its order; the hero's `invent` for the hero.
    pub fn minvent(&self, mon: ActorId) -> Vec<ItemId> {
        nethacked_arena::chain(&self.arena.items, &ItemLocation::CarriedBy(mon))
    }

    /// C `m_carrying(mon, type)`: the first object of the type it carries.
    // C: mthrowu.c m_carrying
    pub fn m_carrying(&self, mon: ActorId, otyp: K) -> Option<ItemId> {
        let mut pack = self.minvent(mon).into_iter();
        pack.find(|id| self.otyp(*id) == Some(otyp))
    }

    /// C `curr_mon_load(mon)`: the weight of its pack, without the boulders
    /// of one that throws them.
    // C: mon.c curr_mon_load
    pub fn curr_mon_load(&self, mon: ActorId) -> i64 {
        let giant = self.mdat(mon).is_some_and(throws_rocks);
        (self.arena.items_carried_by(mon).into_iter())
            .filter(|id| !giant || self.otyp(*id) != Some(K::BOULDER))
            .map(|id| i64::from(self.weight(id)))
            .sum()
    }

    /// C `can_touch_safely(mon, item)`: not a cockatrice corpse with bare
    /// hands, a Rider's corpse, or silver for one that hates it.
    // C: mon.c can_touch_safely
    pub fn can_touch_safely(&self, mon: ActorId, item: ItemId) -> bool {
        let (Some(mdat), Some(otmp)) = (self.mdat(mon), self.arena.items.get(item)) else {
            return true;
        };
        let def = resolve_item_def(otmp, &self.ruleset);
        let otyp = def.and_then(|d| d.id);
        if let Some(corpse) = self.corpse_def(otmp).filter(|_| otyp == Some(K::CORPSE)) {
            let gloves = WornMask(self.arena.actors[mon].mon.misc_worn_check);
            let safe = gloves.intersects(WornMask::W_ARMG);
            if touch_petrifies(corpse) && !safe && !self.resists_elem(mon, Prop::StoneRes) {
                return false;
            }
            if is_rider(corpse) {
                return false;
            }
        }
        if !self.mon_may_touch(item, mon) {
            return false;
        }
        !(def.is_some_and(|d| d.material() == Material::Silver)
            && self.mon_hates_silver(mon)
            && (otyp != Some(K::BELL_OF_OPENING) || !is_covetous(mdat)))
    }

    /// C `can_carry(mon, item)`: how many of the stack `mon` can pick up, 0
    /// for none. A stack larger than an `int` is given as a part, by chance.
    // C: mon.c can_carry
    pub fn can_carry(&mut self, mon: ActorId, item: ItemId) -> i32 {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return 0;
        };
        if notake(mdat) || !self.can_touch_safely(mon, item) {
            return 0;
        }
        let (class, quan) = {
            let o = &self.arena.items[item];
            (o.class, o.quantity)
        };
        let iquan = if quan > LARGEST_INT {
            20000 + self.rn2(LARGEST_INT - 20000 + 1) as i32
        } else {
            quan as i32
        };
        // a dragon can always carry gold and gems; an engulfer anything
        let glomper = (mdat.glyph == 'D' && matches!(class, ItemClass::Coin | ItemClass::Gem))
            || mdat.attacks.iter().any(|a| a.at == AttackType::Engulf);
        if iquan > 1 && nohands(mdat) && !glomper {
            return 1;
        }
        // steeds don't pick up stuff (to avoid shop abuse)
        if self.is_usteed(mon) {
            return 0;
        }
        let m = &self.arena.actors[mon];
        if m.mon.isshk {
            return iquan;
        }
        if m.is_peaceful && m.tameness == 0 {
            return 0;
        }
        if throws_rocks(mdat) && self.otyp(item) == Some(K::BOULDER) {
            return iquan;
        }
        if mdat.glyph == 'n' {
            // nymphs deal in stolen merchandise, but not boulders or statues
            return if class == ItemClass::Rock { 0 } else { iquan };
        }
        let newload = i64::from(self.weight(item));
        if self.curr_mon_load(mon) + newload > max_mon_load(mdat) {
            0
        } else {
            iquan
        }
    }

    /// C `could_reach_item(mon, x, y)`: no water, lava or boulder keeps `mon`
    /// from the objects at `c`.
    // C: dogmove.c could_reach_item
    pub fn could_reach_item(&self, mon: ActorId, c: Coord) -> bool {
        self.mdat(mon).is_some_and(|mdat| {
            (!self.is_pool(c) || is_swimmer(mdat))
                && (!self.level.get_tile(c).is_lava() || likes_lava(mdat))
                && (!self.sobj_at(K::BOULDER, c) || throws_rocks(mdat))
        })
    }

    /// C `cursed_object_at(x, y)`: a cursed object lies at `c`.
    // C: dogmove.c cursed_object_at
    pub fn cursed_object_at(&self, c: Coord) -> bool {
        let pile = self.arena.items_at_floor(c);
        pile.iter()
            .any(|id| self.arena.items[*id].buc == Buc::Cursed)
    }

    /// C `stuff_prevents_passage(mon)`: something in the pack does not go
    /// under a door. For the hero too. Any gold stops it: C asks the limit of
    /// 100 pieces of the object's type, where its class was meant
    /// (monmove.c:2329).
    // C: monmove.c stuff_prevents_passage
    pub fn stuff_prevents_passage(&self, mon: ActorId) -> bool {
        // the hero's gold is no object of the engine's, but one of C's `invent`
        (mon == self.player_id && self.player_gold > 0)
            || self
                .minvent(mon)
                .into_iter()
                .any(|id| !self.slips_under(id))
    }

    /// Whether one object of `stuff_prevents_passage` goes under a door.
    // C: monmove.c stuff_prevents_passage
    fn slips_under(&self, id: ItemId) -> bool {
        let obj = &self.arena.items[id];
        let def = resolve_item_def(obj, &self.ruleset);
        let slot = def.and_then(|d| d.armor.as_ref()).map(|a| a.slot);
        let typ = def.and_then(|d| d.id);
        let between = |lo: K, hi: K| {
            typ.is_some_and(|t| (lo.obj_index()..=hi.obj_index()).contains(&t.obj_index()))
        };
        let small_corpse = typ == Some(K::CORPSE) && self.corpse_def(obj).is_some_and(verysmall);
        let passes = matches!(
            obj.class,
            ItemClass::Gem | ItemClass::Amulet | ItemClass::Ring | ItemClass::Venom
        ) || between(K::ARROW, K::BOOMERANG)
            || between(K::DAGGER, K::CRYSKNIFE)
            || matches!(
                slot,
                Some(ArmorSlot::Cloak | ArmorSlot::Gloves | ArmorSlot::Shirt)
            )
            || matches!(typ, Some(K::TALLOW_CANDLE | K::WAX_CANDLE | K::LOCK_PICK))
            || typ.is_some_and(|t| SLIPS_UNDER.contains(&t))
            || small_corpse;
        passes && (!obj.is_container || self.arena.items_in_container(id).is_empty())
    }

    /// C `can_ooze(mon)`: it is amorphous and carries nothing that stops it.
    // C: monmove.c can_ooze
    pub fn can_ooze(&self, mon: ActorId) -> bool {
        self.mdat(mon).is_some_and(amorphous) && !self.stuff_prevents_passage(mon)
    }

    /// C `can_fog(mon)`: a vampire that could become a fog cloud.
    // C: monmove.c can_fog
    pub fn can_fog(&self, mon: ActorId) -> bool {
        let fog = self.ruleset.monster_by_id(M::FOG_CLOUD);
        fog.is_some_and(|d| !self.actor_is_genocided(&d.name))
            && self.is_vampshifter(mon)
            && !self.protection_from_shape_changers()
            && !self.stuff_prevents_passage(mon)
    }

    /// C `cant_squeeze_thru(mon)` for a monster: it is too big, or carries
    /// too much, for a tight diagonal.
    // C: hack.c cant_squeeze_thru
    pub fn cant_squeeze_thru(&self, mon: ActorId) -> bool {
        // not modelled: the hero as `mon`, and Sokoban's rule for her (test_move)
        let Some(ptr) = self.mdat(mon) else {
            return false;
        };
        if passes_walls(ptr) {
            return false;
        }
        let soft = amorphous(ptr) || is_whirly(ptr) || noncorporeal(ptr) || slithy(ptr);
        (bigmonst(ptr) && !soft && !self.can_fog(mon))
            || self.curr_mon_load(mon) > WT_TOOMUCH_DIAGONAL
    }

    /// Whether `obj` is a weapon or a tool used with `skill`: C `is_pick`
    /// and `is_axe` (obj.h).
    pub(crate) fn is_tool_of(&self, obj: ItemId, skill: Skill) -> bool {
        self.weapon_obj(obj)
            .is_some_and(|o| crate::weapon::weapon_or_tool_of(&o, skill))
    }
}

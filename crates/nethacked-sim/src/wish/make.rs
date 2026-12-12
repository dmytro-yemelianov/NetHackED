//! Making the wished-for object: objnam.c `readobjnam` from its label
//! `typfnd` on (card Q2). Each step tests and draws what C's does, in C's
//! order. Here are the type, the count and the enchantment; `state` has the
//! rest of what the wish says of the object.

use nethacked_arena::ItemId;
use nethacked_data::{
    item_skill_id, objclass_of, ItemKindId as K, MonGender, MonsterSpeciesId as M,
};
use nethacked_data::{MonsterDef, ObjIdx};
use nethacked_types::ItemClass;

use super::{Parsed, TinContents, WishData};
use crate::actions::items::UNWISHABLE;
use crate::mkobj::kinds::{is_pudding, oc_merge};
use crate::weapon::{is_ammo, is_missile, is_weptool};
use crate::world::SimulationWorld;

/// What a wish gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wished {
    /// The player asked for "nothing" (C's `no_wish`).
    Nothing,
    /// The wish is spent and nothing comes of it (C's `&hands_obj`). Not
    /// modelled: the quest artifacts, whose refusal this is (M7).
    Refused,
    /// Nothing in the game fits (C's null object).
    NoMatch,
    /// The object, at `Limbo`: the caller places it.
    Object(ItemId),
}

/// C's `d` once `d.otmp` is made: what the wish says, and the object.
pub(super) struct Making {
    pub(super) d: WishData,
    pub(super) otmp: ItemId,
    /// `d.typ`, what came of the wish; a dragon's scale mail stays a plain
    /// one here. `None` for a pack's own item.
    pub(super) typ: Option<K>,
    /// `d.oclass`.
    pub(super) oclass: ItemClass,
    /// C's debug mode, only for a replay.
    pub(super) wizard: bool,
}

// C: obj.h CORPSTAT_RANDOM
const CORPSTAT_RANDOM: i32 = 0;
const CORPSTAT_FEMALE: i32 = 1;
const CORPSTAT_MALE: i32 = 2;
const CORPSTAT_NEUTER: i32 = 3;
const CORPSTAT_HISTORIC: i32 = 4;

impl SimulationWorld {
    /// C `readobjnam(bp, no_wish)`: the object the wish `text` asks for;
    /// `None` is a random one. `wizard` is C's debug mode, only for a replay.
    // C: objnam.c readobjnam
    pub fn readobjnam(&mut self, text: Option<&str>, wizard: bool) -> Wished {
        let mut d = match self.parse_wish_text(text.unwrap_or_default(), wizard) {
            Parsed::Nothing => return Wished::Nothing,
            Parsed::NoMatch => return Wished::NoMatch,
            Parsed::Gold(d) => return Wished::Object(self.wished_gold(&d)),
            Parsed::Type(d) | Parsed::Any(d) => d,
        };
        if !wizard && !self.wishable(&mut d.typ) {
            return Wished::NoMatch;
        }
        self.glob_for_corpse(&mut d);
        let otmp = match d.typ {
            Some(idx) => self.mksobj_at_index(idx, false, self.birthplace()),
            None => self.mkobj(d.oclass, false),
        };
        // the list of the owner runtime's own wish: here C's rules keep it
        debug_assert!(wizard || !self.otyp(otmp).is_some_and(|t| UNWISHABLE.contains(&t)));
        let mut w = Making {
            typ: self.otyp(otmp), // what we actually got
            oclass: self.arena.items[otmp].class,
            d,
            otmp,
            wizard,
        };
        self.wished_count(&mut w);
        self.wished_light(&w);
        self.wished_enchantment(&mut w);
        self.wished_monster(&w);
        self.wished_state(&w);
        Wished::Object(otmp)
    }

    /// Gold is made as it is, without the prefixes.
    // C: objnam.c readobjnam_postparse1
    fn wished_gold(&mut self, d: &WishData) -> ItemId {
        let gold = self.mksobj(K::GOLD_PIECE, false, false);
        self.arena.items[gold].quantity = d.cnt as u32;
        self.set_own_weight(gold);
        gold
    }

    /// The types only debug mode gives: another one in their place, or false.
    // C: objnam.c readobjnam
    fn wishable(&mut self, typ: &mut Option<ObjIdx>) -> bool {
        let Some(kind) = typ.and_then(ObjIdx::kind) else {
            return true;
        };
        let given = match kind {
            K::AMULET_OF_YENDOR => K::FAKE_AMULET_OF_YENDOR,
            K::CANDELABRUM_OF_INVOCATION => self.rnd_class(K::TALLOW_CANDLE, K::WAX_CANDLE),
            K::BELL_OF_OPENING => K::BELL,
            K::SPE_BOOK_OF_THE_DEAD => K::SPE_BLANK_PAPER,
            K::MAGIC_LAMP => K::OIL_LAMP,
            // any other that cannot be wished for (venom)
            _ if objclass_of(kind).nowish => return false,
            _ => return true,
        };
        *typ = Some(given.obj_index());
        true
    }

    /// The corpse of a monster that leaves a glob behind is the glob.
    // C: objnam.c readobjnam
    fn glob_for_corpse(&self, d: &mut WishData) {
        let pudding = |&m: &M| {
            self.ruleset
                .monster_by_id(m)
                .is_some_and(|p| p.glyph == 'P')
        };
        if d.typ != Some(K::CORPSE.obj_index()) {
            return;
        }
        if let Some(m) = d.mntmp.take_if(|m| pudding(m)) {
            let nth = m.0 - M::GRAY_OOZE.0;
            d.typ = Some(ObjIdx(K::GLOB_OF_GRAY_OOZE.obj_index().0 + nth));
        }
    }

    /// A reasonable count is maybe honoured. For globs it is a weight.
    // C: objnam.c readobjnam
    fn wished_count(&mut self, w: &mut Making) {
        if is_pudding(w.typ) {
            self.wished_glob(w);
            return;
        }
        let cnt = w.d.cnt;
        if cnt > 0 && oc_merge(w.oclass, w.typ) && (w.wizard || self.count_allowed(w)) {
            self.arena.items[w.otmp].quantity = cnt as u32;
        }
    }

    /// Whether so many may come: up to 5 of anything, by a draw, 7 candles,
    /// 20 rocks, flint stones, missiles or ammunition.
    // C: objnam.c readobjnam
    fn count_allowed(&mut self, w: &Making) -> bool {
        let cnt = w.d.cnt;
        let skill = w.typ.and_then(item_skill_id);
        cnt < self.rnd(6) as i32
            || (cnt <= 7 && matches!(w.typ, Some(K::TALLOW_CANDLE | K::WAX_CANDLE)))
            || (cnt <= 20
                && (matches!(w.typ, Some(K::ROCK | K::FLINT))
                    || is_missile(w.oclass, skill)
                    // the class excludes gems and gray stones
                    || (w.oclass == ItemClass::Weapon && is_ammo(w.oclass, skill))))
    }

    /// One glob, heavier by the size asked for and by the count.
    // C: objnam.c readobjnam
    fn wished_glob(&mut self, w: &Making) {
        let (gsize, mut cnt) = (w.d.gsize, w.d.cnt);
        self.arena.items[w.otmp].quantity = 1;
        let mut owt = self.weight(w.otmp) as i32;
        if gsize > 1 {
            owt += (5 + (gsize - 2) * 10) * owt;
        }
        if cnt > 1 {
            // not modelled: debug mode's "Override glob weight limit?"
            cnt = cnt.min(self.rn1(5, 2).min(6 - gsize));
            owt *= cnt;
        }
        self.arena.items[w.otmp].weight = owt as u32;
    }

    /// "lit": a lamp, a candle or burning oil, if there is anything to burn.
    /// Not modelled: `begin_burn`'s light source on the map and the timer that
    /// uses the fuel up (M7).
    // C: objnam.c readobjnam
    fn wished_light(&mut self, w: &Making) {
        let burns = matches!(
            w.typ,
            Some(
                K::OIL_LAMP
                    | K::MAGIC_LAMP
                    | K::BRASS_LANTERN
                    | K::TALLOW_CANDLE
                    | K::WAX_CANDLE
                    | K::POT_OIL
            )
        );
        if w.d.islit && burns {
            let obj = &mut self.arena.items[w.otmp].obj;
            obj.lamplit = obj.age != 0 || w.typ == Some(K::MAGIC_LAMP);
        }
    }

    /// `otmp->spe`, which may or may not be what the wish says.
    // C: objnam.c readobjnam
    fn wished_enchantment(&mut self, w: &mut Making) {
        let given = i32::from(self.arena.items[w.otmp].enchantment);
        if w.d.spesgn == 0 {
            w.d.spe = given; // not specified: the random one stays
        } else if !w.wizard {
            self.limit_enchantment(w, given);
        }
        if w.d.spesgn == -1 {
            w.d.spe = -w.d.spe;
        }
        if let Some(spe) = self.spe_of_type(w, given) {
            self.arena.items[w.otmp].enchantment = spe as i8;
        }
    }

    /// C's caps: above `rnd(5)` and above the random one is 0; above 2 a bad
    /// Luck makes it negative. A wand, a tool or any other object gets no more
    /// than it has.
    // C: objnam.c readobjnam
    fn limit_enchantment(&mut self, w: &mut Making, given: i32) {
        let skill = w.typ.and_then(item_skill_id);
        let charged_ring = w.oclass == ItemClass::Ring && self.oc_charged(w.typ);
        let d = &mut w.d;
        if matches!(w.oclass, ItemClass::Armor | ItemClass::Weapon)
            || is_weptool(w.oclass, skill)
            || charged_ring
        {
            if d.spe > self.rnd(5) as i32 && d.spe > given {
                d.spe = 0;
            }
            if d.spe > 2 && self.player_luck < 0 {
                d.spesgn = -1;
            }
            return;
        }
        // a crystal ball cancels like a wand, to (n:-1)
        let cancels = w.oclass == ItemClass::Wand || w.typ == Some(K::CRYSTAL_BALL);
        let least = i32::from(cancels);
        if d.spesgn == -1 {
            d.spe = d.spe.min(least);
        }
        d.spe = d.spe.min(given);
    }

    /// What `spe` becomes by the type; `None` leaves it.
    // C: objnam.c readobjnam
    fn spe_of_type(&mut self, w: &Making, given: i32) -> Option<i32> {
        let d = &w.d;
        Some(match w.typ {
            Some(K::TIN) => {
                if d.contents != TinContents::Undefined {
                    self.put_corpsenm(w.otmp, None);
                }
                i32::from(d.contents == TinContents::Spinach)
            }
            Some(K::TOWEL) if d.wetness != 0 => d.wetness,
            Some(K::TOWEL) => given,
            Some(K::SLIME_MOLD) => d.ftype.into(),
            Some(
                K::SKELETON_KEY | K::CHEST | K::LARGE_BOX | K::HEAVY_IRON_BALL | K::IRON_CHAIN,
            ) => return None,
            Some(K::STATUE | K::FIGURINE | K::CORPSE) => {
                let historic = d.ishistoric && w.typ == Some(K::STATUE);
                self.wished_gender(d.mntmp, d.mgend) | if historic { CORPSTAT_HISTORIC } else { 0 }
            }
            // not delivered in the game; not a monster's, which would vanish
            Some(K::SCR_MAIL | K::ACID_VENOM | K::BLINDING_VENOM) => 1,
            Some(K::WAN_WISHING) if !w.wizard => match self.rn2(10) {
                0 => 0,
                _ => -1,
            },
            _ => d.spe,
        })
    }

    /// The gender of a corpse, a statue or a figurine: the species' only one,
    /// else the one asked for, else an even draw.
    // C: objnam.c readobjnam
    fn wished_gender(&mut self, mntmp: Option<M>, mgend: Option<MonGender>) -> i32 {
        let only = |p: &MonsterDef| {
            let flags = ["neuter", "male", "female"];
            flags.map(|flag| p.has_flag(flag))
        };
        let species = mntmp.and_then(|m| self.ruleset.monster_by_id(m));
        let Some([neuter, male, female]) = species.map(only) else {
            return CORPSTAT_RANDOM;
        };
        match mgend {
            _ if neuter => CORPSTAT_NEUTER,
            Some(MonGender::Female) if !male => CORPSTAT_FEMALE,
            Some(MonGender::Male) if !female => CORPSTAT_MALE,
            // not said, or it cannot be
            _ if male => CORPSTAT_MALE,
            _ if female => CORPSTAT_FEMALE,
            _ if self.rn2(2) != 0 => CORPSTAT_MALE,
            _ => CORPSTAT_FEMALE,
        }
    }
}

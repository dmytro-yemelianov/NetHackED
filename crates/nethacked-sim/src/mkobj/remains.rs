//! What a dead monster leaves besides its corpse (C `mon.c` `make_corpse`):
//! a dragon's scales, a unicorn's horn, a long worm's tooth, a golem's
//! remains.

use nethacked_arena::{ActorId, ActorRecord, ItemId};
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSpeciesId as M, ObjIdx};
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use super::corpstat::{corpse_gender, CorpstatFlags};
use super::species::Mndx;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// What a dragon (its scales, one time in 3, in 20 if it was revived), a
    /// unicorn (its horn, which crumbles to dust half the times a revived
    /// one dies) or a long worm (its tooth) leaves beside its corpse.
    // not modelled: degraded_horn of a revived unicorn's horn, a bit the
    // object does not keep (M7)
    // C: mon.c make_corpse
    pub(super) fn corpse_extras(
        &mut self,
        mon: ActorId,
        mtmp: &ActorRecord,
        pm: Option<M>,
        events: &mut Vec<GameEvent>,
    ) {
        let (at, revived) = (mtmp.coord, mtmp.mon.mrevived);
        match pm {
            Some(
                M::GRAY_DRAGON
                | M::GOLD_DRAGON
                | M::SILVER_DRAGON
                | M::RED_DRAGON
                | M::ORANGE_DRAGON
                | M::WHITE_DRAGON
                | M::BLACK_DRAGON
                | M::BLUE_DRAGON
                | M::GREEN_DRAGON
                | M::YELLOW_DRAGON,
            ) => {
                // This assumes that the order of the dragons is the same as
                // the order of the scales.
                if self.rn2(if revived { 20 } else { 3 }) == 0 {
                    let nth = pm.map_or(0, |m| m.0 - M::GRAY_DRAGON.0);
                    let scales = ObjIdx(K::GRAY_DRAGON_SCALES.obj_index().0 + nth).kind();
                    if let Some(num) = scales {
                        let obj = self.mksobj_at(num, at, false, false);
                        let item = &mut self.arena.items[obj];
                        (item.enchantment, item.buc) = (0, Buc::Uncursed);
                    }
                }
            }
            Some(M::WHITE_UNICORN | M::GRAY_UNICORN | M::BLACK_UNICORN) => {
                if revived && self.rn2(2) != 0 {
                    if self.canseemon(mtmp) {
                        let view = self.monster_view(mon);
                        say(events, &Messages::regrown_horn_crumbles(&view, self.locale));
                    }
                } else {
                    self.mksobj_at(K::UNICORN_HORN, at, true, false);
                }
            }
            Some(M::LONG_WORM) => _ = self.mksobj_at(K::WORM_TOOTH, at, true, false),
            _ => {}
        }
    }

    /// A golem's remains, the last object made (C's `obj`; `Some(None)` for
    /// a rope golem that leaves nothing); `None` for any other monster.
    // C: mon.c make_corpse
    pub(super) fn golem_remains(
        &mut self,
        mtmp: &ActorRecord,
        def: &MonsterDef,
        mndx: Mndx,
    ) -> Option<Option<ItemId>> {
        let at = mtmp.coord;
        let (count, pick): (u32, fn(&mut Self) -> K) = match def.id? {
            M::IRON_GOLEM => (self.d(2, 6), |_| K::IRON_CHAIN),
            // very low chance of creating all glass gems
            M::GLASS_GOLEM => (self.d(2, 4), glass_gem),
            M::CLAY_GOLEM => {
                let obj = self.mksobj_at(K::ROCK, at, false, false);
                self.arena.items[obj].quantity = self.rn2(20) + 50;
                self.set_own_weight(obj);
                return Some(Some(obj));
            }
            M::STONE_GOLEM => {
                let flags = CorpstatFlags {
                    init: false,
                    spe: corpse_gender(mtmp, def),
                };
                return Some(Some(self.mkcorpstat(
                    K::STATUE,
                    None,
                    Some(mndx),
                    Some(at),
                    flags,
                )));
            }
            M::WOOD_GOLEM => (self.d(2, 4), wooden_remains),
            M::ROPE_GOLEM => (self.rn2(3), rope_remains),
            M::LEATHER_GOLEM => (self.d(2, 4), leather_remains),
            // good luck gives more coins
            M::GOLD_GOLEM => {
                let amount = 200 - self.rnl(101);
                return Some(Some(self.mkgold(amount, at)));
            }
            M::PAPER_GOLEM => (self.rnd(4), |_| K::SCR_BLANK_PAPER),
            _ => return None,
        };
        let mut obj = None;
        for _ in 0..count {
            let otyp = pick(self);
            obj = Some(self.mksobj_at(otyp, at, true, false));
        }
        Some(obj)
    }
}

/// A glass golem's gem: `FIRST_GLASS_GEM + rn2(NUM_GLASS_GEMS)`.
// C: mon.c make_corpse
fn glass_gem(w: &mut SimulationWorld) -> K {
    let first = K::WORTHLESS_WHITE_GLASS.obj_index().0;
    let num = K::WORTHLESS_VIOLET_GLASS.obj_index().0 - first + 1;
    let nth = w.rn2(u32::from(num)) as u16;
    ObjIdx(first + nth)
        .kind()
        .unwrap_or(K::WORTHLESS_WHITE_GLASS)
}

/// A wood golem's piece: a quarterstaff, a small shield, a club, an elven
/// spear or a boomerang.
// C: mon.c make_corpse
fn wooden_remains(w: &mut SimulationWorld) -> K {
    if w.rn2(2) != 0 {
        K::QUARTERSTAFF
    } else if w.rn2(3) != 0 {
        K::SMALL_SHIELD
    } else if w.rn2(3) != 0 {
        K::CLUB
    } else if w.rn2(3) != 0 {
        K::ELVEN_SPEAR
    } else {
        K::BOOMERANG
    }
}

/// A rope golem's piece: a leash, a bullwhip or a grappling hook.
// C: mon.c make_corpse
fn rope_remains(w: &mut SimulationWorld) -> K {
    if w.rn2(2) != 0 {
        K::LEASH
    } else if w.rn2(3) != 0 {
        K::BULLWHIP
    } else {
        K::GRAPPLING_HOOK
    }
}

/// A leather golem's piece: a leather armor, a leather cloak or a saddle.
// C: mon.c make_corpse
fn leather_remains(w: &mut SimulationWorld) -> K {
    if w.rn2(4) != 0 {
        K::LEATHER_ARMOR
    } else if w.rn2(3) != 0 {
        K::LEATHER_CLOAK
    } else {
        K::SADDLE
    }
}

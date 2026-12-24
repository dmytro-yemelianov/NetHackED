//! What an impact at a stairway drops to the level below (card S2, C dokick.c): `drop_to`
//! and `impact_drop`, with the `down_gate` they read.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemClass, ItemKindId as K};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{GateStr, Messages};
use nethacked_types::{BranchId, Coord, TrapType};

use crate::carry_over;
use crate::dungeon::branch_level;
use crate::events::GameEvent;
use crate::mtravel::migr;
use crate::shk::cstr;
use crate::trap::pits::is_hole;
use crate::world::{say, SimulationWorld};
use nethacked_arena::DLevel;

/// C `MIGR_NOWHERE` (dungeon.h).
const MIGR_NOWHERE: i16 = -1;

/// What the shopkeeper of the square holds before the goods fall.
struct Before {
    shkp: ActorId,
    debit: i64,
    robbed: i64,
    angry: bool,
}

impl SimulationWorld {
    /// C `down_gate(x, y)`: how an object at `at` leaves for the level below, a `MIGR_*`.
    // C: dokick.c down_gate
    pub(crate) fn down_gate(&self, at: Coord) -> i16 {
        match self.gate_str(at) {
            None => MIGR_NOWHERE,
            Some(GateStr::Ladder) => migr::LADDER_UP,
            Some(GateStr::Hole | GateStr::TrapDoor) => carry_over::migr::RANDOM as i16,
            Some(GateStr::Stairs) => match self.stairway_at(at).map(|s| s.tolev) {
                Some((dnum, _)) if dnum != self.u_uz().dnum => migr::SSTAIRS,
                _ => migr::STAIRS_UP,
            },
        }
    }

    /// C `gg.gate_str`, which `down_gate` sets: what leads down from `at`.
    // C: dokick.c down_gate
    pub(crate) fn gate_str(&self, at: Coord) -> Option<GateStr> {
        // this matches the player restriction in goto_level()
        if self.quest_shut() {
            return None;
        }
        if let Some(stway) = self.stairway_at(at).filter(|s| !s.up) {
            return Some(match stway.isladder {
                true => GateStr::Ladder,
                false => GateStr::Stairs,
            });
        }
        // hole will always be flagged as seen; trap drop might or might not
        let ttmp = self.level.traps.get(&at).filter(|t| t.tseen);
        match ttmp.map(|t| t.trap_type) {
            Some(TrapType::TrapDoor) => Some(GateStr::TrapDoor),
            Some(typ) if is_hole(typ) => Some(GateStr::Hole),
            _ => None,
        }
    }

    /// C `drop_to(cc, loc, x, y)`: the level an object at `at` falls to by `loc`, `None` for
    /// nowhere.
    // C: dokick.c drop_to
    pub fn drop_to(&self, loc: i16, at: Coord) -> Option<(BranchId, usize)> {
        // C MIGR_RANDOM, a trap door or a hole, is 0
        match loc {
            0 if self.Is_stronghold() => Some(self.valley_level()),
            0 if self.in_endgame() || self.is_botlevel() => None,
            0 | migr::STAIRS_UP | migr::LADDER_UP | migr::SSTAIRS => match self.stairway_at(at) {
                Some(stway) => Some(branch_level(DLevel {
                    dnum: stway.tolev.0,
                    dlevel: stway.tolev.1,
                })),
                None => Some((self.current_branch, self.depth + 1)),
            },
            _ => None,
        }
    }

    /// C `impact_drop(missile, x, y, dlev)`: the hero or `missile` hits `at`, and what lies
    /// there falls to the level below, `dlev` with her if not 0; a shop's goods are charged.
    // C: dokick.c impact_drop
    pub fn impact_drop(
        &mut self,
        missile: Option<ItemId>,
        at: Coord,
        dlev: i16,
        events: &mut Vec<GameEvent>,
    ) {
        let pile = self.arena.items_at_floor(at);
        let Some(gate) = self.gate_str(at).filter(|_| !pile.is_empty()) else {
            return;
        };
        let mut toloc = self.down_gate(at) as u32;
        let Some((branch, below)) = self.drop_to(self.down_gate(at), at) else {
            return;
        };
        let mut cc = (branch as i16, below as i16);
        if dlev != 0 {
            // send objects next to player falling through trap door
            (toloc, cc.1) = (carry_over::migr::WITH_HERO, dlev);
        }
        let costly = self.costly_spot(at);
        let rmno = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        // a record of ESHK(shkp) before the calls to stolen_value
        let before = if costly { self.shk_before(rmno) } else { None };
        let isrock = missile.is_some_and(|m| self.otyp(m) == Some(K::ROCK));
        let (mut oct, mut dct, mut price) = (0i64, 0i64, 0i64);
        for obj in pile {
            if Some(obj) == missile {
                continue;
            }
            let quan = i64::from(self.arena.items[obj].quantity);
            oct += quan; // number of objects in the pile
            if self.is_bc(obj) {
                continue;
            }

            // boulders can fall too, but rarely & never due to rocks
            let boulder = self.otyp(obj) == Some(K::BOULDER);
            if (isrock && boulder) || self.rn2(if boulder { 30 } else { 3 }) != 0 {
                continue;
            }
            self.obj_extract_self(obj);
            if costly {
                price += self.fallen_goods_value(obj, at, rmno, events);
            }
            self.migrate_object(obj, cc, toloc);
            dct += quan; // number of fallen objects
        }
        if dct != 0 && self.cansee(at) {
            let line =
                Messages::impact_objects_fall(missile.is_some(), dct, oct, gate, self.locale);
            say(events, &line);
        }
        if let Some(before) = before.filter(|_| price != 0) {
            self.charge_for_fallen(&before, price, events);
        }
    }

    fn shk_before(&mut self, rmno: u8) -> Option<Before> {
        let shkp = self.shop_keeper(rmno)?;
        let eshk = self.eshk(shkp)?;
        Some(Before {
            shkp,
            debit: eshk.debit,
            robbed: eshk.robbed,
            angry: self.shk_angry(shkp),
        })
    }

    /// What the hero owes for `obj`, which fell out of the shop `rmno`.
    // C: dokick.c impact_drop
    fn fallen_goods_value(
        &mut self,
        obj: ItemId,
        at: Coord,
        rmno: u8,
        events: &mut Vec<GameEvent>,
    ) -> i64 {
        let peaceful =
            self.costly_spot(self.hero_coord()) && cstr(&self.hero_rooms.urooms).contains(&rmno);
        let price = self.stolen_value(obj, at, peaceful, true, events);
        // set obj->no_charge to 0
        if self.has_contents(obj) {
            self.picked_container(obj); // does the right thing
        }
        if self.arena.items[obj].class != ItemClass::Coin {
            self.arena.items[obj].obj.no_charge = false;
        }
        price
    }

    /// The shopkeeper takes the hero for a thief, or adds to her debt.
    // C: dokick.c impact_drop
    fn charge_for_fallen(&mut self, before: &Before, price: i64, events: &mut Vec<GameEvent>) {
        let (loc, shkp) = (self.locale, before.shkp);
        let Some(eshk) = self.eshk(shkp) else {
            return;
        };
        let (robbed, debit) = (eshk.robbed, eshk.debit);
        if robbed > before.robbed {
            let unit = self.currency(price);
            say(events, &Messages::you_removed_goods(price, &unit, loc));
            if self.cansee(self.arena.actors[shkp].coord) {
                let plname = self.plname();
                let customer = &mut self.eshk_mut(shkp).expect("a shopkeeper").customer;
                if customer.is_empty() {
                    customer.clone_from(&plname);
                }
                if before.angry {
                    say(
                        events,
                        &Messages::shk_infuriated(&self.shknam_cap(shkp), loc),
                    );
                } else {
                    say(events, &Messages::shk_you_are_a_thief(&plname, loc));
                }
            } else if let Some(you) = self.you_hear() {
                say(events, &Messages::hears_thief(you, loc));
            }
            self.hot_pursuit(shkp, events);
            self.angry_guards(false, events);
        } else if debit > before.debit {
            let amt = debit - before.debit;
            let (shk, unit) = (self.shkname(shkp), self.currency(amt));
            say(events, &Messages::you_owe_for_goods(&shk, amt, &unit, loc));
        }
    }
}

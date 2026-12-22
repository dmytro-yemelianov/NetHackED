//! What an impact at a stairway drops to the level below (card S2, C dokick.c): `drop_to`
//! and `impact_drop`, with the `down_gate` they read.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemClass, ItemKindId as K};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Coord};

use crate::events::GameEvent;
use crate::mtravel::migr;
use crate::shk::cstr;
use crate::world::{say, SimulationWorld};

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
    // not modelled: a ladder, a hole and a trap door, which the engine has not, and
    // qstart_level closed to a hero who may not go on her quest (M6)
    // C: dokick.c down_gate
    pub(crate) fn down_gate(&self, at: Coord) -> i16 {
        match self.stairway_at(at).filter(|s| !s.up).map(|s| s.to) {
            Some(Some((branch, _))) if branch != self.current_branch => migr::SSTAIRS,
            Some(_) => migr::STAIRS_UP,
            None => MIGR_NOWHERE,
        }
    }

    /// C `drop_to(cc, loc, x, y)`: the level an object at `at` falls to by `loc`, `None` for
    /// nowhere.
    // not modelled: Is_stronghold, whose holes lead to the Valley (M6)
    // C: dokick.c drop_to
    pub fn drop_to(&self, loc: i16, at: Coord) -> Option<(BranchId, usize)> {
        // C MIGR_RANDOM, a trap door or a hole, is 0
        match loc {
            0 if self.in_endgame() || self.is_botlevel() => None,
            0 | migr::STAIRS_UP | migr::LADDER_UP | migr::SSTAIRS => match self.stairway_at(at) {
                Some(stway) => stway.to,
                None => Some((self.current_branch, self.depth + 1)),
            },
            _ => None,
        }
    }

    /// C `impact_drop(missile, x, y, dlev)`: the hero or `missile` hits `at`, and what lies
    /// there falls to the level below, `dlev` with her if not 0; a shop's goods are charged.
    // not modelled: add_to_migration with the level, the place and `dlev` of what fell, which
    // obj_delivery puts there: the engine has no list of migrating objects, and they stay off
    // the map (M6); uball and uchain, which do not fall (M7)
    // C: dokick.c impact_drop
    pub fn impact_drop(
        &mut self,
        missile: Option<ItemId>,
        at: Coord,
        _dlev: i16,
        events: &mut Vec<GameEvent>,
    ) {
        let pile = self.arena.items_at_floor(at);
        if pile.is_empty() || self.drop_to(self.down_gate(at), at).is_none() {
            return;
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

            // boulders can fall too, but rarely & never due to rocks
            let boulder = self.otyp(obj) == Some(K::BOULDER);
            if (isrock && boulder) || self.rn2(if boulder { 30 } else { 3 }) != 0 {
                continue;
            }
            self.arena.set_location(obj, ItemLocation::Limbo); // obj_extract_self
            if costly {
                price += self.fallen_goods_value(obj, at, rmno, events);
            }
            dct += quan; // number of fallen objects
        }
        if dct != 0 && self.cansee(at) {
            let line = Messages::impact_objects_fall(missile.is_some(), dct, oct, self.locale);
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

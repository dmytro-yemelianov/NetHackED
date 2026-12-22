//! What a monster goes for, and what it keeps away from (W2; C monmove.c
//! `mon_would_take_item`, `mon_would_consume_item`, `m_search_items`,
//! `leppie_avoidance`, `m_balks_at_approaching`).

use std::collections::BTreeSet;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::*;
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as M};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_types::{Buc, Coord, ItemClass};

use super::traps::ttyp;
use crate::actions::equipment::resolve_item_def;
use crate::mon_types::DogFood;
use crate::props::effects::dist2;
use crate::weapon::is_pole;
use crate::world::SimulationWorld;

/// C `SQSRCHRADIUS` (monmove.c): how far a monster looks for objects.
pub(crate) const SQSRCHRADIUS: usize = 5;
/// C `MON_POLE_DIST` (monst.h): how far (squared) it strikes with a polearm.
pub(crate) const MON_POLE_DIST: i64 = 5;

/// Where a monster is going (C's `ggx`, `ggy`, `appr` and the preferred range
/// of `m_move`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aim {
    /// `ggx`, `ggy`.
    pub goal: Coord,
    /// `appr`: 1 it comes nearer, -1 it goes away, 0 it wanders, -2 it keeps
    /// within `range`.
    pub appr: i32,
    /// `preferredrange_min`, `preferredrange_max`, squared distances.
    pub range: (i64, i64),
}

impl SimulationWorld {
    /// C `mon_would_take_item(mon, item)`: `mon` would love to have `item`,
    /// by what it likes and how much it carries already.
    // C: monmove.c mon_would_take_item
    pub fn mon_would_take_item(&self, mon: ActorId, item: ItemId) -> bool {
        let Some(mdat) = self.mdat(mon) else {
            return false;
        };
        let otmp = &self.arena.items[item];
        let (class, otyp) = (otmp.class, self.otyp(item));
        let def = resolve_item_def(otmp, &self.ruleset);
        let material = def.map(|d| d.material());
        let pctload = self.curr_mon_load(mon) * 100 / super::carry::max_mon_load(mdat);
        // not modelled: the ball and chain (uball, uchain; M7)
        if self.arena.actors[mon].tameness > 0 && otmp.buc == Buc::Cursed {
            return false; // overridden if mon will eat it
        }
        if is_unicorn(mdat) && material != Some(Material::Gemstone) {
            return false;
        }
        let practical = matches!(
            class,
            ItemClass::Weapon | ItemClass::Armor | ItemClass::Gem | ItemClass::Food
        );
        let magical = matches!(
            class,
            ItemClass::Amulet
                | ItemClass::Potion
                | ItemClass::Scroll
                | ItemClass::Wand
                | ItemClass::Ring
                | ItemClass::Spellbook
        );
        let gem = class == ItemClass::Gem && material != Some(Material::Mineral);
        let boulder = otyp == Some(K::BOULDER) && !self.sokoban_rules();
        (!mindless(mdat) && !is_animal(mdat) && pctload < 75 && self.searches_for_item(mon, item))
            || (likes_gold(mdat) && otyp == Some(K::GOLD_PIECE) && pctload < 95)
            || (likes_gems(mdat) && gem && pctload < 85)
            || (likes_objs(mdat) && practical && pctload < 75)
            || (likes_magic(mdat) && magical && pctload < 85)
            || (throws_rocks(mdat) && boulder && pctload < 50)
            || (mdat.id == Some(M::GELATINOUS_CUBE)
                && !matches!(class, ItemClass::Rock | ItemClass::Ball)
                && !(otyp == Some(K::CORPSE) && self.species_of(item).is_some_and(touch_petrifies)))
    }

    /// C `mon_would_consume_item(mon, item)`: it would eat `item` where it
    /// lies.
    // C: monmove.c mon_would_consume_item
    pub fn mon_would_consume_item(&mut self, mon: ActorId, item: ItemId) -> bool {
        let corpse = self.otyp(item) == Some(K::CORPSE)
            && !self.species_of(item).is_some_and(touch_petrifies);
        if corpse && self.mdat(mon).is_some_and(corpse_eater) {
            return true;
        }
        let m = &self.arena.actors[mon];
        // has_edog(): not a guardian angel
        let Some(hungrytime) = m
            .mon
            .edog
            .as_ref()
            .filter(|_| m.tameness > 0)
            .map(|e| e.hungrytime)
        else {
            return false;
        };
        // dogfood draws (P1)
        let ftyp = self.dogfood(mon, item);
        ftyp < DogFood::Manfood
            && (ftyp < DogFood::Accfood || hungrytime <= self.scheduler.turn as i64)
    }

    /// C `leppie_avoidance(mon)`: a leprechaun with more gold than the hero
    /// keeps away from her.
    // C: monmove.c leppie_avoidance
    pub fn leppie_avoidance(&self, mon: ActorId) -> bool {
        self.mdat(mon).and_then(|d| d.id) == Some(M::LEPRECHAUN)
            && (self.m_carrying(mon, K::GOLD_PIECE))
                .is_some_and(|gold| self.arena.items[gold].quantity > self.player_gold)
    }

    /// C `m_balks_at_approaching(oldappr, mon, &pdistmin, &pdistmax)`: one
    /// that fights from afar keeps its distance; the range is for a weapon
    /// that comes back.
    // C: monmove.c m_balks_at_approaching
    pub fn m_balks_at_approaching(&mut self, oldappr: i32, mon: ActorId) -> (i32, (i64, i64)) {
        let edist = dist2(self.arena.actors[mon].coord, self.mux(mon));
        // peaceful, far away, or cannot see the hero
        if self.arena.actors[mon].is_peaceful || edist >= 5 * 5 || !self.m_canseeu(mon) {
            return (oldappr, (0, 0));
        }
        if self.m_has_launcher_and_ammo(mon) {
            return (-1, (0, 0));
        }
        if let Some(mwep) = self.arena.actors[mon].mon.mw {
            let pole = self.weapon_obj(mwep).as_ref().is_some_and(is_pole);
            if pole && edist <= MON_POLE_DIST {
                return (-1, (0, 0));
            }
            if let Some(arw) = self.autoreturn_weapon(mwep) {
                return (-2, (2 * 2, i64::from(arw.range)));
            }
        }
        // attacks from a distance, and is hurt or has not used the attack
        if self.ranged_attk_available(mon) {
            let m = &self.arena.actors[mon];
            if m.hp < (m.max_hp + 1) / 3 || m.mspec_used == 0 {
                return (-1, (0, 0));
            }
        }
        (oldappr, (0, 0))
    }

    /// C `m_search_items(mon, &ggx, &ggy, &mmoved, &appr)`: the nearest
    /// object it wants becomes the goal. True when that lies under it.
    // C: monmove.c m_search_items
    pub fn m_search_items(&mut self, mon: ActorId, aim: &mut Aim) -> bool {
        let om = self.arena.actors[mon].coord;
        let m = &self.arena.actors[mon];
        let (peaceful, isshk) = (m.is_peaceful, m.mon.isshk);
        let mut minr = SQSRCHRADIUS;
        // a smaller radius if it thinks that the hero is closer
        if self.mux(mon).chebyshev_distance(om) < SQSRCHRADIUS && !peaceful {
            minr -= 1;
        }
        // guards should not get too distracted
        if !peaceful && self.mdat(mon).is_some_and(is_mercenary) {
            minr = 1;
        }
        // in a shop it mostly does not look
        let shop = !self.in_rooms(om, SHOPBASE).is_empty();
        if !(shop && (self.rn2(25) != 0 || isshk)) {
            for c in self.squares_with_objects(om, minr) {
                let near = om.chebyshev_distance(c);
                if minr < near || !self.looks_at_pile(mon, c, aim) {
                    continue;
                }
                if self.wants_of_pile(mon, c) {
                    minr = near;
                    aim.goal = c;
                    if c == om {
                        return true;
                    }
                }
            }
        }
        if minr < SQSRCHRADIUS && aim.appr == -1 {
            if om.chebyshev_distance(self.mux(mon)) <= 3 {
                aim.goal = self.mux(mon);
            } else {
                aim.appr = 1;
            }
        }
        false
    }

    /// The squares with an object on the floor up to `minr` from `om`, in C's
    /// order (x outside, y inside).
    // C: monmove.c m_search_items
    fn squares_with_objects(&self, om: Coord, minr: usize) -> Vec<Coord> {
        let mut found = BTreeSet::new();
        for (_, item) in &self.arena.items {
            if let ItemLocation::Floor(c) = item.location {
                if om.chebyshev_distance(c) <= minr {
                    found.insert((c.x, c.y));
                }
            }
        }
        let squares = found.into_iter();
        squares.map(|(x, y)| Coord::new_unchecked(x, y)).collect()
    }

    /// Whether `mon` looks through the objects at `c`: it can get there, is
    /// not afraid, and nobody sits on them. A goal on a trap it knows is given
    /// up.
    // C: monmove.c m_search_items
    fn looks_at_pile(&self, mon: ActorId, c: Coord, aim: &mut Aim) -> bool {
        if !self.could_reach_item(mon, c) {
            return false;
        }
        // hiders avoid the hero's line of sight
        if self.mdat(mon).is_some_and(hides_under) && self.cansee(c) {
            return false;
        }
        // not around an object under an immobile or hidden monster
        if let Some(mtoo) = self.m_at(c) {
            let m = &self.arena.actors[mtoo].mon;
            let immobile = self.mdat(mtoo).is_some_and(|d| d.speed == 0);
            let helpless = m.msleeping || !m.mcanmove;
            if helpless || m.mundetected || (m.mappearance != 0 && !m.iswiz) || immobile {
                return false;
            }
        }
        // nor around an Elbereth
        if self.onscary(c, mon) {
            return false;
        }
        let trap = self.trap_at(c);
        if trap.is_some_and(|t| self.mon_knows_traps(mon, ttyp(t))) {
            if aim.goal == c {
                aim.goal = self.mux(mon);
            }
            return false;
        }
        // nor outside of a niche
        self.m_cansee(mon, c)
    }

    /// Whether the pile at `c` has something that `mon` takes or eats.
    // C: monmove.c m_search_items
    fn wants_of_pile(&mut self, mon: ActorId, c: Coord) -> bool {
        // not modelled: the prizes of the Mines and of Sokoban, which are left
        // alone (M6b)
        let costly = self.costly_spot(c);
        self.arena.items_at_floor(c).into_iter().any(|otmp| {
            // it may pick up rocks, but does not go out of its way for them
            self.otyp(otmp) != Some(K::ROCK)
                // skip shop merchandise
                && (!costly || self.arena.items[otmp].obj.no_charge)
                && ((self.mon_would_take_item(mon, otmp) && self.can_carry(mon, otmp) > 0)
                    || self.mon_would_consume_item(mon, otmp))
                && self.can_touch_safely(mon, otmp)
        })
    }
}

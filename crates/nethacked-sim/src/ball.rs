//! The hero's ball and chain: C's `u.bc_order` to `u.cglyph`, and ball.c. The
//! things themselves are the worn slots `uball` and `uchain`.

mod drag;
mod drop;
mod fall;

pub(crate) use drag::Dragged;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::{amorphous, is_whirly, unsolid};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, ItemClass};
use serde::{Deserialize, Serialize};

use crate::events::GameEvent;
use crate::wish::WT_IRON_BALL_INCR;
use crate::world::{say, SimulationWorld};

/// C `struct you`, the ball and chain of a blind hero (you.h:413-416).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BallChain {
    /// C `u.bc_order`: which lies on top (ball.c bc_order).
    pub bc_order: i32,
    /// C `u.bc_felt`: `BC_BALL` and `BC_CHAIN`, which she feels.
    pub bc_felt: i32,
    /// C `u.bglyph`: the glyph under the ball.
    pub bglyph: i32,
    /// C `u.cglyph`: the glyph under the chain.
    pub cglyph: i32,
    /// C `uball->ox, uball->oy`: where the ball was last put down, which it
    /// keeps while it is off the map (mkobj.c place_object).
    pub ball_xy: Option<Coord>,
    /// C `uchain->ox, uchain->oy`.
    pub chain_xy: Option<Coord>,
}

/// The bits of `bc_felt`, and of `move_bc`'s `control` (you.h:411).
pub(crate) const BC_BALL: i32 = 0x01;
pub(crate) const BC_CHAIN: i32 = 0x02;

/// The values of `bc_order` (ball.c:108): apart, the chain on top of the
/// ball, the ball on top of the chain.
const BCPOS_DIFFER: i32 = 0;
const BCPOS_CHAIN: i32 = 1;
const BCPOS_BALL: i32 = 2;

/// C `override_restriction` (hack.h:110): the pin that always fits.
pub(crate) const OVERRIDE_RESTRICTION: i32 = -1;

impl SimulationWorld {
    /// C `Punished`: she wears a ball (youprop.h:77).
    pub fn punished(&self) -> bool {
        self.worn.uball.is_some()
    }

    /// The ball and the chain, if she has both, and whether the ball is
    /// carried.
    fn ball_and_chain(&self) -> Option<(ItemId, ItemId, bool)> {
        let (ball, chain) = (self.worn.uball?, self.worn.uchain?);
        let carried = self.arena.items[ball].location == ItemLocation::CarriedBy(self.player_id);
        Some((ball, chain, carried))
    }

    /// C `placebc()`: the ball and the chain, off the map, go under the hero.
    /// Not while she is swallowed, but on the Plane of Water.
    // C: ball.c placebc, check_restriction
    pub(crate) fn placebc(&mut self, events: &mut Vec<GameEvent>) {
        if self.marks.bc_restriction != 0 {
            return;
        }
        let free = |w: &Self, chain: ItemId| w.arena.items[chain].location == ItemLocation::Limbo;
        if self.worn.uchain.is_some_and(|chain| free(self, chain)) {
            self.placebc_core(events);
        }
    }

    /// C `lift_covet_and_placebc(pin)`: [`Self::placebc`] for the one who
    /// holds `pin`, and for [`OVERRIDE_RESTRICTION`]; it ends the restriction.
    // C: ball.c lift_covet_and_placebc, check_restriction
    pub(crate) fn lift_covet_and_placebc(&mut self, pin: i32, events: &mut Vec<GameEvent>) {
        let bars = self.marks.bc_restriction;
        if bars != 0 && pin != OVERRIDE_RESTRICTION && pin != bars {
            return; // paniclog: denied
        }
        let free = |c: ItemId| self.arena.items[c].location == ItemLocation::Limbo;
        if self.worn.uchain.is_some_and(free) {
            self.placebc_core(events);
        }
    }

    /// C `unplacebc_and_covet_placebc()`: the ball and the chain leave the
    /// map, and none but the caller, by the pin it gets, puts them back.
    // C: ball.c unplacebc_and_covet_placebc
    pub(crate) fn unplacebc_and_covet_placebc(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        if self.marks.bc_restriction != 0 {
            return 0; // impossible("denied, already restricted")
        }
        let pin = self.rnd(400) as i32;
        self.unplacebc(events);
        self.marks.bc_restriction = pin;
        pin
    }

    // not modelled: u.bglyph and u.cglyph, the glyph she remembers under them (M8)
    // C: ball.c placebc_core
    fn placebc_core(&mut self, events: &mut Vec<GameEvent>) {
        let Some((ball, chain, carried)) = self.ball_and_chain() else {
            return; // impossible("Where are your ball and chain?")
        };
        let u = self.hero_coord();
        self.flooreffects(chain, u, "", events); // chain might rust
        if carried {
            self.ball_chain.bc_order = BCPOS_DIFFER;
        } else {
            // ball might rust -- already checked when carried
            self.flooreffects(ball, u, "", events);
            self.place_object_with(ball, u, events);
            self.ball_chain.bc_order = BCPOS_CHAIN;
        }
        self.place_object_with(chain, u, events);
        self.marks.bc_restriction = 0;
    }

    /// C `bc_order()`: how the ball and the chain of a punished hero lie.
    // C: ball.c bc_order
    fn bc_order(&self) -> i32 {
        let Some((ball, chain, carried)) = self.ball_and_chain() else {
            return BCPOS_DIFFER;
        };
        let (at, under) = (self.floor_of(ball), self.floor_of(chain));
        if carried || at != under || self.plight.uswallow {
            return BCPOS_DIFFER;
        }
        let pile = at.map_or(Vec::new(), |at| self.arena.items_at_floor(at));
        match pile.into_iter().find(|o| *o == ball || *o == chain) {
            Some(top) if top == chain => BCPOS_CHAIN,
            Some(_) => BCPOS_BALL,
            None => BCPOS_DIFFER, // impossible
        }
    }

    /// Where `obj` lies on the floor.
    pub(crate) fn floor_of(&self, obj: ItemId) -> Option<Coord> {
        match self.arena.items[obj].location {
            ItemLocation::Floor(at) => Some(at),
            _ => None,
        }
    }

    /// C `place_object`'s `ox, oy` of the ball and the chain, which they keep
    /// off the map; the engine's other objects have a place on it alone.
    // C: mkobj.c place_object
    pub(crate) fn note_bc_place(&mut self, obj: ItemId, at: Coord) {
        if self.worn.uball == Some(obj) {
            self.ball_chain.ball_xy = Some(at);
        }
        if self.worn.uchain == Some(obj) {
            self.ball_chain.chain_xy = Some(at);
        }
    }

    /// `gulpmu`: the ball and the chain are off the map while she is
    /// swallowed; their place is the swallower's.
    // C: mhitu.c gulpmu
    pub(crate) fn bc_go_with_engulfer(&mut self, mon: ActorId) {
        let at = self.arena.actors[mon].coord;
        let free = |o: ItemId| self.arena.items[o].location == ItemLocation::Limbo;
        if self.worn.uchain.is_some_and(free) {
            self.ball_chain.chain_xy = Some(at);
        }
        if self.worn.uball.is_some_and(free) {
            self.ball_chain.ball_xy = Some(at);
        }
    }

    /// C `uball->ox, uball->oy`; under her when it was never put down.
    fn ball_xy(&self) -> Coord {
        let on_floor = self.worn.uball.and_then(|b| self.floor_of(b));
        let at = on_floor.or(self.ball_chain.ball_xy);
        at.unwrap_or_else(|| self.hero_coord())
    }

    /// C `uchain->ox, uchain->oy`; under her when it was never put down.
    fn chain_xy(&self) -> Coord {
        let on_floor = self.worn.uchain.and_then(|c| self.floor_of(c));
        let at = on_floor.or(self.ball_chain.chain_xy);
        at.unwrap_or_else(|| self.hero_coord())
    }

    /// C `Punished && !carried(uball)`.
    pub(crate) fn ball_on_floor(&self) -> Option<Coord> {
        self.worn.uball.and_then(|ball| self.floor_of(ball))
    }

    /// C `uball->where == OBJ_FREE`: off the map with the chain.
    pub(crate) fn ball_is_free(&self) -> bool {
        let free = |b| self.arena.items[b].location == ItemLocation::Limbo;
        self.worn.uball.is_some_and(free)
    }

    /// C `obj == uball || obj == uchain`.
    pub(crate) fn is_bc(&self, obj: ItemId) -> bool {
        [self.worn.uball, self.worn.uchain].contains(&Some(obj))
    }

    /// Whether the ball or the chain lies at `at`.
    pub(crate) fn bc_lies_at(&self, at: Coord) -> bool {
        let both = [self.worn.uball, self.worn.uchain];
        let mut there = both.into_iter().flatten();
        there.any(|o| self.floor_of(o) == Some(at))
    }

    /// C `unplacebc()`: the ball, unless she carries it, and the chain leave
    /// the map. Not while she is swallowed, but on the Plane of Water.
    // not modelled: the glyphs dropped where she felt them (M8)
    // C: ball.c unplacebc, unplacebc_core
    pub(crate) fn unplacebc(&mut self, events: &mut Vec<GameEvent>) {
        if self.marks.bc_restriction != 0 {
            return; // impossible("unplacebc denied, restriction in place")
        }
        let Some((ball, chain, carried)) = self.ball_and_chain() else {
            return;
        };
        if self.plight.uswallow {
            // so that movebubbles() disregards them
            if self.is_waterlevel() {
                if !carried {
                    self.obj_extract_self(ball);
                }
                self.obj_extract_self(chain);
            }
            return;
        }
        if !carried {
            self.lift_from_floor(ball, events);
        }
        self.lift_from_floor(chain, events);
        self.ball_chain.bc_felt = 0; // feel nothing
    }

    /// C `set_bc(already_blind)`: the hero goes blind, or is blind and just
    /// punished; from now on she feels the ball and the chain.
    // not modelled: u.bglyph and u.cglyph, for which C lifts the two and puts
    // them back as they lay (M8)
    // C: ball.c set_bc
    pub(crate) fn set_bc(&mut self, already_blind: bool) {
        let Some((ball, chain, carried)) = self.ball_and_chain() else {
            return;
        };
        let order = self.bc_order();
        self.ball_chain.bc_order = order;
        self.ball_chain.bc_felt = match carried {
            true => BC_CHAIN,
            false => BC_BALL | BC_CHAIN,
        };
        if already_blind || self.plight.uswallow {
            return;
        }
        // the two end on top of their piles
        let first_last = match order {
            BCPOS_CHAIN => [ball, chain],
            _ => [chain, ball],
        };
        for obj in first_last {
            if let Some(at) = self.floor_of(obj) {
                self.take_off_floor(obj, at);
                self.place_object(obj, at);
            }
        }
    }

    /// C `move_bc(before, control, ballx, bally, chainx, chainy)`: called
    /// twice for every move, before it to pick up the ball and the chain and
    /// after it to put them down at `ball_at` and `chain_at`. `control` says
    /// which of the two moves.
    // C: ball.c move_bc
    pub(crate) fn move_bc(
        &mut self,
        before: bool,
        control: i32,
        ball_at: Coord,
        chain_at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        let Some((ball, chain, carried)) = self.ball_and_chain() else {
            return;
        };
        if self.blind() {
            if !before {
                self.move_felt_bc(control, (ball, ball_at), (chain, chain_at), events);
            }
        } else if before {
            if control == 0 {
                // neither is moving: remember which was on top
                self.ball_chain.bc_order = self.bc_order();
            }
            self.lift_from_floor(chain, events);
            if !carried {
                self.lift_from_floor(ball, events);
            }
        } else {
            let chain_on_top = control & BC_CHAIN != 0
                || (control == 0 && self.ball_chain.bc_order == BCPOS_CHAIN);
            if chain_on_top && !carried {
                self.place_object_with(ball, ball_at, events);
            }
            self.place_object_with(chain, chain_at, events);
            if !chain_on_top && !carried {
                self.place_object_with(ball, ball_at, events);
            }
        }
    }

    /// `move_bc` of a hero who sees: `remove_object`, and what hid under it.
    // C: part of ball.c move_bc
    fn lift_from_floor(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if let Some(from) = self.floor_of(obj) {
            self.take_off_floor(obj, from);
            self.maybe_unhide_at(from, events);
        }
    }

    /// `move_bc` of a blind hero, after her move: what moved she no longer
    /// feels where it was.
    // not modelled: the glyphs dropped and picked up (M8)
    // C: part of ball.c move_bc
    fn move_felt_bc(
        &mut self,
        control: i32,
        (ball, ball_at): (ItemId, Coord),
        (chain, chain_at): (ItemId, Coord),
        events: &mut Vec<GameEvent>,
    ) {
        self.ball_chain.bc_felt &= !(control & (BC_BALL | BC_CHAIN));
        if control & BC_BALL != 0 {
            self.movobj(ball, ball_at, events);
        }
        if control & BC_CHAIN != 0 {
            self.movobj(chain, chain_at, events);
        }
        self.ball_chain.bc_order = self.bc_order();
    }

    /// C `punish(sobj)`: the hero is chained to a ball, `sobj` itself if it
    /// is one; a punished one finds hers heavier, the more for a cursed
    /// scroll. `None` is the anger of a god.
    // C: read.c punish
    pub(crate) fn punish(&mut self, sobj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        // "use ball as flag for unearthed buried ball"
        let reuse_ball = sobj.filter(|o| self.otyp(*o) == Some(K::HEAVY_IRON_BALL));
        let cursed = sobj.is_some_and(|o| self.arena.items[o].buc == Buc::Cursed);
        if reuse_ball.is_none() {
            say(events, Messages::being_punished(self.locale));
        }
        if let Some(uball) = self.worn.uball {
            say(events, Messages::iron_ball_gets_heavier(self.locale));
            self.arena.items[uball].weight += WT_IRON_BALL_INCR * (1 + u32::from(cursed));
            return;
        }
        let slips = |d: &_| amorphous(d) || is_whirly(d) || unsolid(d);
        if self.youmonst_data().is_some_and(slips) {
            let ball = reuse_ball.unwrap_or_else(|| {
                say(events, Messages::ball_and_chain_fall_away(self.locale));
                self.mkobj(Some(ItemClass::Ball), true)
            });
            self.dropy(ball, events);
            return;
        }
        let chain = self.mkobj(Some(ItemClass::Chain), true);
        self.setworn(Some(chain), WornMask::W_CHAIN);
        let ball = reuse_ball.unwrap_or_else(|| self.mkobj(Some(ItemClass::Ball), true));
        self.setworn(Some(ball), WornMask::W_BALL);
        // if swallowed, the next placebc() sets the variables
        if !self.plight.uswallow {
            self.placebc(events);
            if self.blind() {
                self.set_bc(true); // set up ball and chain variables
            }
        }
    }

    /// C `unpunish()`: the chain goes away; the ball stays, attached to
    /// nobody.
    // C: read.c unpunish
    pub(crate) fn unpunish(&mut self, events: &mut Vec<GameEvent>) {
        let savechain = self.worn.uchain;
        self.setworn(None, WornMask::W_CHAIN);
        if let Some(chain) = savechain {
            self.delobj(chain, events);
        }
        self.setworn(None, WornMask::W_BALL);
    }
}

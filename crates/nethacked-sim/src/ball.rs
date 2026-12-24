//! The hero's ball and chain: C's `u.bc_order` to `u.cglyph`, and ball.c. The
//! things themselves are the worn slots `uball` and `uchain`.

use nethacked_arena::{ItemId, ItemLocation};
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
}

/// The bits of `bc_felt`, and of `move_bc`'s `control` (you.h:411).
pub(crate) const BC_BALL: i32 = 0x01;
pub(crate) const BC_CHAIN: i32 = 0x02;

/// The values of `bc_order` (ball.c:108): apart, the chain on top of the
/// ball, the ball on top of the chain.
const BCPOS_DIFFER: i32 = 0;
const BCPOS_CHAIN: i32 = 1;
const BCPOS_BALL: i32 = 2;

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
    // not modelled: bcrestriction, which unplacebc_and_covet_placebc sets (M7b)
    // C: ball.c placebc, check_restriction
    pub(crate) fn placebc(&mut self, events: &mut Vec<GameEvent>) {
        let free = |w: &Self, chain: ItemId| w.arena.items[chain].location == ItemLocation::Limbo;
        if self.worn.uchain.is_some_and(|chain| free(self, chain)) {
            self.placebc_core(events);
        }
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
    fn floor_of(&self, obj: ItemId) -> Option<Coord> {
        match self.arena.items[obj].location {
            ItemLocation::Floor(at) => Some(at),
            _ => None,
        }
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
        let from = self.floor_of(obj);
        self.obj_extract_self(obj);
        if let Some(from) = from {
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

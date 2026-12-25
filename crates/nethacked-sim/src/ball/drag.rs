//! The ball and the chain follow a punished hero (C ball.c `drag_ball`).

use nethacked_arena::ActorId;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_i18n::{BallLine, Messages, Sense};
use nethacked_types::Coord;

use super::{BC_BALL, BC_CHAIN};
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::mtravel::is_pit;
use crate::props::effects::dist2;
use crate::throw::closed_door;
use crate::trap::pits::is_hole;
use crate::uhitm::{Blow, Hmon};
use crate::vault::typ::{is_obstructed, typ_of, POOL};
use crate::world::{say, SimulationWorld};

/// What `drag_ball` hands to `move_bc` once she has moved: C's `bc_control`,
/// `ballx` to `chainy` and `cause_delay`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dragged {
    control: i32,
    ball: Coord,
    chain: Coord,
    /// The ball was dragged: her next move waits.
    pub(crate) cause_delay: bool,
}

/// Where the chain goes while the ball stays.
enum Chain {
    Goes(Coord),
    /// C `SKIP_TO_DRAG`: rock is in the way.
    Rock,
}

/// C `distmin`.
fn distmin(a: Coord, b: Coord) -> usize {
    a.chebyshev_distance(b)
}

/// The square halfway from `a` to `b`, as C's integers have it.
fn middle(a: Coord, b: Coord) -> Coord {
    Coord::new_unchecked((a.x + b.x) / 2, (a.y + b.y) / 2)
}

/// The two squares between her and a ball two squares off one way and one
/// the other, in C's order (`tempx, tempy`, then `tempx2, tempy2`).
fn knights_move(to: Coord, ball: Coord) -> (Coord, Coord) {
    if to.x.abs_diff(ball.x) == 1 {
        let y = (ball.y + to.y) / 2;
        (
            Coord::new_unchecked(to.x, y),
            Coord::new_unchecked(ball.x, y),
        )
    } else {
        let x = (ball.x + to.x) / 2;
        (
            Coord::new_unchecked(x, to.y),
            Coord::new_unchecked(x, ball.y),
        )
    }
}

impl SimulationWorld {
    /// `drag_ball` for a step to `to`, if she is punished: `None` when the
    /// ball holds her back.
    // C: hack.c domove_core, trap.c move_into_trap
    pub(crate) fn drag_along(&mut self, to: Coord, events: &mut Vec<GameEvent>) -> Option<Dragged> {
        if self.punished() {
            return self.drag_ball(to, true, events);
        }
        Some(Dragged {
            control: 0,
            ball: to,
            chain: to,
            cause_delay: false,
        })
    }

    /// `drag_ball` for a square `to` of her flight, which goes on though the
    /// ball holds her back: the square she flies from, where a jerk may have
    /// put her. `None` when it killed her.
    // C: part of dothrow.c hurtle_step
    pub(crate) fn drag_in_flight(
        &mut self,
        to: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<Coord> {
        if let Some(d) = self.drag_along(to, events) {
            self.put_bc_back(d, events);
        }
        (self.ending.game.is_none()).then(|| self.hero_coord())
    }

    /// C `if (Punished) move_bc(0, ...)`: put back ball and chain.
    pub(crate) fn put_bc_back(&mut self, d: Dragged, events: &mut Vec<GameEvent>) {
        if self.punished() {
            self.move_bc(false, d.control, d.ball, d.chain, events);
        }
    }

    /// A step that ends after all where it began: both go back to their
    /// places. (C leaves them off the map when a region holds her, and its
    /// next step fails on them.)
    // C: hack.c domove_core
    pub(crate) fn undo_drag(&mut self, d: Dragged, events: &mut Vec<GameEvent>) {
        let (ball, chain) = (self.ball_xy(), self.chain_xy());
        self.put_bc_back(Dragged { ball, chain, ..d }, events);
    }

    /// `domove_core`'s end: the next move waits after a drag of the ball.
    // C: hack.c domove_core
    pub(crate) fn delay_of_dragging(&mut self, d: Dragged) {
        if d.cause_delay {
            self.nomul_wake(2, false);
            self.moveloop.multi_reason = Some(MultiReason::DraggingAnIronBall);
            self.moveloop.nomovemsg = Some(NoMoveMsg::Silent);
        }
    }

    /// C `drag_ball(x, y, ...)`: called before she moves to `to`, it lifts
    /// the ball and the chain and says where they come down. `None` when the
    /// caller has nothing to put down: she cannot drag the ball, or was
    /// jerked back. `allow_drag` is false for a teleport, which may only
    /// drag the chain.
    // C: ball.c drag_ball
    pub(crate) fn drag_ball(
        &mut self,
        to: Coord,
        allow_drag: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<Dragged> {
        let (ball, chain) = (self.ball_xy(), self.chain_xy());
        let carried = self.ball_and_chain().is_some_and(|(_, _, carried)| carried);
        let mut d = Dragged {
            control: 0,
            ball,
            chain,
            cause_delay: false,
        };
        if dist2(to, chain) <= 2 {
            self.move_bc(true, d.control, ball, chain, events); // nothing moved
            return Some(d);
        }
        // only need to move the chain?
        if carried || distmin(to, ball) <= 2 {
            d.control = BC_CHAIN;
            self.move_bc(true, d.control, ball, chain, events);
            if carried {
                // move chain only if necessary
                if distmin(to, chain) > 1 {
                    d.chain = self.hero_coord();
                }
                return Some(d);
            }
            match self.chain_between(to, ball, chain, allow_drag) {
                Chain::Goes(at) => {
                    d.chain = at;
                    return Some(d);
                }
                Chain::Rock => self.move_bc(false, d.control, ball, chain, events),
            }
        }
        self.drag_both(to, ball, chain, events)
    }

    /// C `IS_CHAIN_ROCK(x, y)`.
    fn is_chain_rock(&self, at: Coord) -> bool {
        let tile = self.level.get_tile(at);
        is_obstructed(typ_of(tile).0) || closed_door(tile)
    }

    /// `drag_ball`'s switch: the chain's place between her and a ball that
    /// need not move. Never into solid rock, unless one of them is in it.
    // C: ball.c drag_ball
    fn chain_between(&mut self, to: Coord, ball: Coord, chain: Coord, allow_drag: bool) -> Chain {
        let u = self.hero_coord();
        let already_in_rock = [u, chain, ball].iter().any(|&c| self.is_chain_rock(c));
        let in_middle = |c: Coord| distmin(to, c) <= 1 && distmin(c, ball) <= 1;
        let goes = |w: &Self, at: Coord| match w.is_chain_rock(at) && !already_in_rock {
            true => Chain::Rock,
            false => Chain::Goes(at),
        };
        match dist2(to, ball) {
            // two spaces diagonal from ball, move chain in-between
            8 => goes(self, middle(ball, to)),
            5 if already_in_rock => {
                let (a, b) = knights_move(to, ball);
                Chain::Goes(self.nearer_to_chain(a, b, chain))
            }
            5 => self.chain_at_knights_move(to, ball, chain, allow_drag),
            // two spaces horizontal or vertical from her, unless the chain
            // is well where it is
            4 if in_middle(chain) => Chain::Goes(chain),
            4 => goes(self, middle(to, ball)),
            2 if dist2(to, chain) == 4 => goes(
                self,
                match chain.y == to.y {
                    true => Coord::new_unchecked(ball.x, chain.y),
                    false => Coord::new_unchecked(chain.x, ball.y),
                },
            ),
            // do nothing if possible, else her old position, else her new
            // one: she must have teleported
            0..=2 => Chain::Goes([chain, u].into_iter().find(|&c| in_middle(c)).unwrap_or(to)),
            _ => Chain::Goes(chain), // impossible("bad chain movement")
        }
    }

    /// `drag_ball`'s case 5, the chain not in rock already: a square of the
    /// two that is free, but not in the pathological cases, where a drag
    /// (not a teleport) would pull the chain round a corner.
    // C: ball.c drag_ball
    fn chain_at_knights_move(
        &mut self,
        to: Coord,
        ball: Coord,
        chain: Coord,
        allow_drag: bool,
    ) -> Chain {
        let (a, b) = knights_move(to, ball);
        let (free, rock) = match (self.is_chain_rock(a), self.is_chain_rock(b)) {
            (true, true) => return Chain::Rock,
            (false, false) => return Chain::Goes(self.nearer_to_chain(a, b, chain)),
            (true, false) => (b, a),
            (false, true) => (a, b),
        };
        let was = dist2(self.hero_coord(), ball);
        let off = dist2(to, rock);
        if allow_drag && ((was == 5 && off == 1) || (was == 4 && off == 2)) {
            return Chain::Rock;
        }
        Chain::Goes(free)
    }

    /// The nearer of two squares to the chain, either if they are as near.
    // C: ball.c drag_ball
    fn nearer_to_chain(&mut self, a: Coord, b: Coord, chain: Coord) -> Coord {
        let (to_a, to_b) = (dist2(a, chain), dist2(b, chain));
        if to_a < to_b || (to_a == to_b && self.rn2(2) != 0) {
            a
        } else {
            b
        }
    }

    /// `drag_ball`'s `drag:`: the ball comes along too, unless it holds her.
    // C: ball.c drag_ball
    fn drag_both(
        &mut self,
        to: Coord,
        ball: Coord,
        chain: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<Dragged> {
        let u = self.hero_coord();
        let near = dist2(to, u) <= 2;
        if near && self.hero_encumbrance() > EncumbranceTier::Burdened {
            let carries = !self.invent().is_empty() || self.player_gold > 0;
            let line = BallLine::CannotDrag { carries };
            self.say_ball(line, events);
            self.nomul();
            return None;
        }
        if self.chain_over_a_drop(ball, chain) {
            if !self.levitation() {
                self.jerked_back(ball, chain, events);
                return None;
            }
            let feel = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
            say(events, &Messages::ball_tug(feel, self.locale));
            if let Some(t) = self.level.traps.get_mut(&chain) {
                t.tseen = true;
            }
        }
        let control = BC_BALL | BC_CHAIN;
        self.move_bc(true, control, ball, chain, events);
        // she teleported out of the ball's reach, and the chain's square was
        // rock: both go with her; else the ball comes to the chain's place
        let (ball, chain) = match near {
            false => (to, to),
            true => (chain, self.chain_behind(to, chain)),
        };
        Some(Dragged {
            control,
            ball,
            chain,
            cause_delay: true,
        })
    }

    /// The chain's place when the ball follows: her old one, or the square
    /// straight between her and the ball.
    // C: ball.c drag_ball
    fn chain_behind(&self, to: Coord, chain: Coord) -> Coord {
        let u = self.hero_coord();
        if dist2(to, chain) == 4 && !self.is_chain_rock(u) {
            let between = middle(to, chain);
            if !self.is_chain_rock(between) {
                return between;
            }
        }
        u
    }

    /// Whether the chain lies over water that is no mere continuation of
    /// the ball's, or over a pit or a hole.
    // C: ball.c drag_ball
    fn chain_over_a_drop(&self, ball: Coord, chain: Coord) -> bool {
        let pool = |c: Coord| typ_of(self.level.get_tile(c)).0 == POOL;
        let water = self.is_pool(chain) && (pool(chain) || !self.is_pool(ball) || pool(ball));
        let trap = self.level.traps.get(&chain).map(|t| t.trap_type);
        water || trap.is_some_and(|t| is_pit(t) || is_hole(t))
    }

    /// `drag_ball`: the ball falls in and she after it, unless a monster
    /// there survives the blow.
    // C: ball.c drag_ball
    fn jerked_back(&mut self, ball: Coord, chain: Coord, events: &mut Vec<GameEvent>) {
        self.say_ball(BallLine::JerkedBack, events);
        if let Some(victim) = self.m_at(chain) {
            self.ball_hits(victim, events);
        }
        if self.m_at(chain).is_none() {
            self.u_on_newpos(chain);
        }
        self.nomul();
        self.move_bc(true, BC_BALL, ball, chain, events);
        self.move_bc(false, BC_BALL, chain, chain, events);
        self.spoteffects_here(true, events);
    }

    /// The dragged ball against whoever is in its way.
    // C: ball.c drag_ball
    fn ball_hits(&mut self, victim: ActorId, events: &mut Vec<GameEvent>) {
        let Some(wobj) = self.worn.uball.and_then(|b| self.weapon_obj(b)) else {
            return;
        };
        let dieroll = self.rnd(20) as i32;
        let target = self.weapon_target(victim);
        let tmp = -2 + self.luck() + self.find_mac(victim);
        if tmp + self.omon_adj(victim, &wobj, &target, true) >= dieroll {
            let blow = Blow::of_object(Hmon::Dragged, dieroll);
            self.hmon(victim, Some(&wobj), blow, events);
        } else {
            let name = self.obj_name_observe(wobj.id);
            let who = self.hit_target(victim);
            let line = Messages::missile_misses(name.obj(), None, &who, self.locale);
            say(events, &line);
        }
    }
}

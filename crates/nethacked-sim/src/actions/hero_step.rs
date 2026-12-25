//! The pieces of the hero's step (C `domove`): its cost, swapping places,
//! pushing a boulder, and what happens on the square the hero arrives on.

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_i18n::LiquidLine;
use nethacked_types::{Coord, TrapType};

use crate::ball::Dragged;
use crate::events::GameEvent;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::mtravel::is_pit;
use crate::object_timers::ObjectTimerKind;

use crate::world::{say, SimulationWorld, SpotGuard};
use nethacked_data::props::intrinsic::{I_SPECIAL, TIMEOUT};
use nethacked_data::Prop;

impl SimulationWorld {
    /// The hero at `hero_from` and `other` at `to` swap places
    /// (C `domove_swap_with_pet`, hack.c:2154-2176).
    pub(crate) fn swap_hero_with(
        &mut self,
        other: ActorId,
        hero_from: Coord,
        to: Coord,
    ) -> [GameEvent; 2] {
        if let Some(m) = self.arena.actors.get_mut(other) {
            m.coord = hero_from;
        }
        self.u_on_newpos(to);
        [
            GameEvent::ActorMoved {
                actor: self.player_id,
                from: hero_from,
                to,
            },
            GameEvent::ActorMoved {
                actor: other,
                from: to,
                to: hero_from,
            },
        ]
    }

    /// The first boulder of the pile at `c` (C `sobj_at(BOULDER, x, y)`).
    pub(crate) fn floor_boulder_at(&self, c: Coord) -> Option<ItemId> {
        self.sobj_here(nethacked_data::ItemKindId::BOULDER, c)
    }

    /// The hero steps from `from` onto the free square `to` (C `domove`
    /// after `test_move`): engravings, traps and the shop door; it takes a
    /// move.
    // not modelled: a displacer beast that swaps places with the hero, with
    // `minliquid` and `mintrap` (M7)
    // C: hack.c domove_core
    pub(crate) fn step_hero_onto(
        &mut self,
        from: Coord,
        to: Coord,
        move_cost: u32,
        dragged: Dragged,
    ) -> Vec<GameEvent> {
        self.u_on_newpos(to);
        let mut events = vec![GameEvent::ActorMoved {
            actor: self.player_id,
            from,
            to,
        }];
        self.earth_sense(&mut events);
        self.m_postmove_effect(self.player_id, &mut events);
        self.exercise_steed(&mut events);
        self.reset_occupations();
        self.run_stops_on(to);
        self.tread_disturbs_zombies();
        self.moved_hero_hides(&mut events);
        self.check_leash(from, &mut events);
        self.update_memory(); // vision_recalc(1): the view from here, before what happens here
        self.invocation_message(&mut events);
        self.put_bc_back(dragged, &mut events);
        self.spoteffects(from, to, &mut events);
        self.delay_of_dragging(dragged);
        self.scheduler.hero_act(move_cost);
        events
    }

    /// A hider hides again where she steps, and who poses as an object or a
    /// piece of furniture becomes noticeable by the move.
    // C: part of hack.c domove_core
    pub(crate) fn moved_hero_hides(&mut self, events: &mut Vec<GameEvent>) {
        self.hideunder(self.player_id, events);
        if matches!(self.u_ap_type(), MApType::Object | MApType::Furniture) {
            self.hero_stops_posing();
        }
    }

    /// C `spoteffects(TRUE)` after a step from `from` to `to`: the room is
    /// entered, then what lies here is picked up before a trap springs, or
    /// after it for a pit; then a monster here is met.
    // C: hack.c spoteffects
    pub(crate) fn spoteffects(&mut self, from: Coord, _to: Coord, events: &mut Vec<GameEvent>) {
        self.spoteffects_from(from, true, events);
    }

    /// C `spoteffects(pick)`: what the hero's square does to her. The water
    /// and the lava come first.
    // C: hack.c spoteffects
    pub(crate) fn spoteffects_here(&mut self, pick: bool, events: &mut Vec<GameEvent>) {
        self.spoteffects_from(self.plight.u0(), pick, events);
    }

    // not modelled: `iflags.terrain_typ`, which classify_terrain of the option
    // `terrainstatus`, off by default, keeps (M8)
    // C: hack.c spoteffects
    pub(crate) fn spoteffects_from(
        &mut self,
        from: Coord,
        pick: bool,
        events: &mut Vec<GameEvent>,
    ) {
        self.spoteffects_flagged(from, pick, NO_TRAP_FLAGS, events);
    }

    /// `spoteffects`, whose trap springs with `trapflag`: `FAILEDUNTRAP` for
    /// C's `iflags.failing_untrap`.
    // C: hack.c spoteffects
    pub(crate) fn spoteffects_flagged(
        &mut self,
        from: Coord,
        pick: bool,
        trapflag: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let to = self.hero_coord();
        let terrain = std::mem::discriminant(self.level.get_tile(to));
        let outer = self.move_ctx.spot;
        // she who turns human again on the way is not affected all over again,
        // but for a terrain or a trap that changed
        let again = outer.is_some_and(|spot| {
            let trap = self.level.traps.get(&to).map(|t| t.trap_type);
            let same_trap = spot.trap.is_none() || trap.is_none() || spot.trap == trap;
            spot.at == to && spot.terrain == terrain && same_trap
        });
        if again || self.move_ctx.in_lava_effects {
            return;
        }
        self.move_ctx.spot = Some(SpotGuard {
            at: to,
            terrain,
            trap: outer.and_then(|spot| spot.trap),
        });
        self.spot_affects(from, pick, trapflag, events);
        // C clears its statics when the outermost call ends
        if outer.is_none() {
            self.move_ctx.spot = None;
        }
    }

    /// `spoteffects` past its guard against itself.
    // C: hack.c spoteffects
    fn spot_affects(
        &mut self,
        from: Coord,
        pick: bool,
        trapflag: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let to = self.hero_coord();
        let typ = |w: &Self, c| std::mem::discriminant(w.level.get_tile(c));
        // moving onto different terrain might cause Lev or Fly to toggle
        if typ(self, from) != typ(self, to) {
            self.switch_terrain(events);
        }
        if self.pooleffects(true, events) {
            return;
        }
        events.extend(self.check_special_room(false, from, to));
        if matches!(self.level.get_tile(to), crate::Tile::Sink { .. }) && self.levitation() {
            self.dosinkfall(events);
            if self.ending.game.is_some() {
                return; // C: done() does not come back
            }
        }
        if !self.marks.in_steed_dismounting {
            // else she is checked again later
            self.trap_and_pickup(to, pick, trapflag, events);
        }
        self.warns_of_thin_ice(events);
        self.monster_at_hero_spot(events);
    }

    /// C's static `spottraptyp`.
    // C: hack.c spoteffects
    fn set_spottrap(&mut self, trap: Option<TrapType>) {
        if let Some(spot) = &mut self.move_ctx.spot {
            spot.trap = trap;
        }
    }

    /// `spoteffects`' trap and autopickup.
    // C: hack.c spoteffects
    fn trap_and_pickup(
        &mut self,
        to: Coord,
        mut pick: bool,
        trapflag: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let mut trap = self.level.traps.get(&to).map(|t| t.trap_type);
        // a levitation that runs out on this move: no trap twice
        if trap.is_some() && self.levitation_ends_now() {
            if self.rn2(2) != 0 {
                self.incr_itimeout(Prop::Levitation, 1); // defer timeout
            } else if self.float_down(I_SPECIAL | TIMEOUT, 0, events) {
                (trap, pick) = (None, false);
            }
        }
        // if not a pit, pickup before triggering trap; if pit, after
        let pit = trap.is_some_and(is_pit);
        if pick && !pit {
            let _ = self.autopickup(events);
        }
        // a fire trap that melts the ice leads here again: the same trap does
        // not spring twice, one it turned into does
        let springing = self.move_ctx.spot.and_then(|spot| spot.trap);
        if trap.is_some() && springing != trap {
            self.set_spottrap(trap);
            self.dotrap(to, trapflag, events);
            self.set_spottrap(None);
        }
        if pick && pit {
            let _ = self.autopickup(events);
        }
    }

    /// `spoteffects`: Warning alerts the hero to ice danger.
    // C: hack.c spoteffects
    fn warns_of_thin_ice(&self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        if !self.warning() || !self.level.get_tile(here).is_ice() {
            return;
        }
        let line = match self.spot_time_left(here, ObjectTimerKind::MeltIceAway) {
            1..5 => LiquidLine::IceBreaks,
            5..10 => LiquidLine::IceShifts,
            10..15 => LiquidLine::IceSlushy,
            _ => return,
        };
        say(events, line.text(self.locale));
    }

    /// C `(HLevitation & TIMEOUT) == 1L && !(ELevitation || (HLevitation &
    /// ~(I_SPECIAL | TIMEOUT)))`.
    fn levitation_ends_now(&self) -> bool {
        let w = self.uprop(Prop::Levitation);
        w.intrinsic & TIMEOUT == 1 && w.extrinsic == 0 && w.intrinsic & !(I_SPECIAL | TIMEOUT) == 0
    }
}

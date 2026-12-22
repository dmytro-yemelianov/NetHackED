//! The pieces of the hero's step (C `domove`): its cost, swapping places,
//! pushing a boulder, and what happens on the square the hero arrives on.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::sokoban::PushOutcome;
use nethacked_i18n::{LiquidLine, Messages};
use nethacked_types::{Coord, Direction, Tile, TrapType};

use crate::events::GameEvent;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::mtravel::is_pit;
use crate::object_timers::ObjectTimerKind;
use crate::world::{say, SimulationWorld};
use nethacked_data::props::intrinsic::{I_SPECIAL, TIMEOUT};
use nethacked_data::Prop;

impl SimulationWorld {
    /// The energy one hero step costs: a steed's speed sets it, as
    /// `NORMAL_SPEED * 12 / speed`, when that is cheaper than walking.
    pub(crate) fn hero_move_cost(&self) -> u32 {
        let mount_cost = self.hero.mount.as_ref().and_then(|m| {
            self.arena
                .actors
                .get(m.steed_id)
                .map(|s| (NORMAL_SPEED * 12) / s.speed.max(1))
        });
        nethacked_core::ranged::effective_movement_cost(NORMAL_SPEED, mount_cost)
    }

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

    /// A boulder lying on the floor at `c`.
    pub(crate) fn floor_boulder_at(&self, c: Coord) -> Option<ItemId> {
        self.arena.items.iter().find_map(|(id, item)| {
            (item.location == ItemLocation::Floor(c)
                && self.otyp_of(item) == Some(nethacked_data::ItemKindId::BOULDER))
            .then_some(id)
        })
    }

    /// The hero pushes the boulder at `at` one square towards `dir`.
    /// A boulder that will not budge costs no time.
    // C: part of `moverock` (hack.c)
    pub(crate) fn push_boulder(
        &mut self,
        boulder_id: ItemId,
        at: Coord,
        dir: Direction,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let wont_budge = |w: &Self| GameEvent::LogMessage {
            text: Messages::boulder_wont_budge(w.locale).into(),
        };
        let Some(next_c) = at.step(dir) else {
            return vec![wont_budge(self)];
        };
        let is_occupied =
            self.actor_at(next_c).is_some() || self.floor_boulder_at(next_c).is_some();
        let outcome = nethacked_core::sokoban::push_boulder(
            at,
            dir,
            self.level.get_tile(next_c),
            self.level
                .traps
                .get(&next_c)
                .is_some_and(|t| is_pit(t.trap_type)),
            is_occupied,
        );
        let mut events = Vec::new();
        let text = match outcome {
            PushOutcome::Moved(new_pos) => {
                self.arena
                    .set_location(boulder_id, ItemLocation::Floor(new_pos));
                Messages::push_boulder(self.locale)
            }
            PushOutcome::FilledPit(pit_pos) => {
                self.arena.destroy_item(boulder_id);
                // the boulder fills the pit, or the moat
                match self.trap_at(pit_pos) {
                    Some(_) => self.deltrap(pit_pos, &mut events),
                    None => self.level.set_tile(pit_pos, Tile::Room),
                }
                Messages::boulder_falls_into_pit(self.locale)
            }
            PushOutcome::Blocked => return vec![wont_budge(self)],
        };
        self.scheduler.hero_act(move_cost);
        events.insert(0, GameEvent::LogMessage { text: text.into() });
        events
    }

    /// The hero steps from `from` onto the free square `to` (C `domove`
    /// after `test_move`): engravings, traps and the shop door; it takes a
    /// move.
    // not modelled: a displacer beast that swaps places with the hero, with
    // `minliquid` and `mintrap` (M7); `hideunder` of a hero polymorphed
    // into a hider (M7)
    // C: hack.c domove_core
    pub(crate) fn step_hero_onto(
        &mut self,
        from: Coord,
        to: Coord,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        self.u_on_newpos(to);
        let mut events = vec![GameEvent::ActorMoved {
            actor: self.player_id,
            from,
            to,
        }];
        self.m_postmove_effect(self.player_id, &mut events);
        self.run_stops_on(to);
        self.spoteffects(from, to, &mut events);
        self.scheduler.hero_act(move_cost);
        events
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

    // not modelled: `dosinkfall` (F1); `inspoteffects`, which a hero who
    // turns human again on the way needs (M7); `iflags.terrain_typ` of a new
    // level (E1); `in_steed_dismounting` (M7)
    // C: hack.c spoteffects
    fn spoteffects_from(&mut self, from: Coord, mut pick: bool, events: &mut Vec<GameEvent>) {
        if self.move_ctx.in_lava_effects {
            return;
        }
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
        if trap.is_some() {
            self.dotrap(to, NO_TRAP_FLAGS, events);
        }
        if pick && pit {
            let _ = self.autopickup(events);
        }
        self.warns_of_thin_ice(events);
        self.monster_at_hero_spot(events);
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

    /// A trap at `at` springs on the hero.
    // C: part of `dotrap` (trap.c)
    pub(crate) fn spring_trap_on_hero(&mut self, at: Coord) -> Vec<GameEvent> {
        // C trap.c check_in_air: Levitation, or Flying && !plunged (a hero
        // stepping on a trap has not plunged)
        let is_flying = self.levitation() || self.flying();
        // C `rn2(5)` seen-trap escape draw, once per encounter (C: part of `dotrap`, trap.c).
        let rn2_5: u32 = if self.level.traps.contains_key(&at) {
            self.rn2(5) as _
        } else {
            1
        };
        let triggered = self
            .level
            .traps
            .get_mut(&at)
            .and_then(|trap| nethacked_core::traps::trigger_trap(trap, is_flying, rn2_5));
        match triggered {
            Some(kind) => self.trap_springs(kind),
            None => vec![],
        }
    }

    /// What a sprung trap of `kind` does to the hero.
    fn trap_springs(&mut self, kind: TrapType) -> Vec<GameEvent> {
        let locale = self.locale;
        let say = |text: String| GameEvent::LogMessage { text };
        match kind {
            TrapType::Arrow | TrapType::Dart => {
                let mut events = vec![say(Messages::trap_shoots(&format!("{kind:?}"), locale))];
                // C trap.c: thitu(8, .., "arrow"), thitu(7, .., "little dart").
                let missile = if kind == TrapType::Arrow {
                    "arrow"
                } else {
                    "little dart"
                };
                events.extend(self.damage_player(2, missile));
                events
            }
            // Teleport logic omitted for brevity, just send event
            TrapType::Teleport => vec![say(Messages::trap_teleport(locale).into())],
            TrapType::LevelTeleport => vec![say(Messages::trap_level_teleport(locale).into())],
            TrapType::Pit | TrapType::SpikedPit => {
                vec![say(Messages::trap_fall_into_pit(locale).into())]
            }
            _ => vec![say(Messages::trap_trigger_generic(
                &format!("{kind:?}"),
                locale,
            ))],
        }
    }
}

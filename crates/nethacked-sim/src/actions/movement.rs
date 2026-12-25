//! Movement action handling, shopkeeper theft detection, and engraving interaction.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::grid::{diagonal_door_block, DiagonalDoorBlock};
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Coord, Direction, DoorState, Tile};

use crate::ball::Dragged;
use crate::events::GameEvent;
use crate::monmove::flags::passes_bars;
use crate::question::PendingQuestion;
use crate::world::{say, SimulationWorld};
use crate::Attr;
use nethacked_data::Prop;

impl SimulationWorld {
    /// The door rule of C `test_move` for the single step `from` -> `to`:
    /// no diagonal move into an intact doorway (hack.c:1141, checked first) or
    /// out of one (hack.c:1209); `doorless_door` (hack.c:4063) makes broken
    /// and empty doorways passable diagonally. Monsters use the same rule
    /// (`mfndpos`, mon.c:2250-2257: a door with any `doormask` bit but
    /// `D_BROKEN` blocks; a `D_NODOOR` doorway has none and a closed one is
    /// impassable anyway). Not modelled: `Passes_walls`, the Rogue level.
    pub(crate) fn diagonal_door_block_between(
        &self,
        from: Coord,
        to: Coord,
    ) -> Option<DiagonalDoorBlock> {
        diagonal_door_block(
            self.level.get_tile(from),
            self.level.get_tile(to),
            to.x as isize - from.x as isize,
            to.y as isize - from.y as isize,
        )
    }

    /// Whether a single step `from` -> `to` between two passable squares is
    /// legal with respect to doors (`test_move` hack.c:1141, :1209; monsters
    /// `mfndpos` mon.c:2250-2257). Used as the edge predicate of the monster
    /// distance fields and for random monster steps.
    pub fn can_step(&self, from: Coord, to: Coord) -> bool {
        self.diagonal_door_block_between(from, to).is_none()
    }

    /// The hero steps (C `domove`, hack.c:2794-2843). Attacks are resolved
    /// before `test_move` (hack.c:2794-2810). A closed door is auto-opened
    /// first (hack.c:1074-1100). Then a diagonal step into (hack.c:1141) or
    /// out of (hack.c:1209) an intact doorway is refused, costing no time
    /// (hack.c:2843); broken and empty doorways (`doorless_door`,
    /// hack.c:4063) allow it. Pet and peaceful swaps are refused the same way
    /// (`test_move` precedes `domove_swap_with_pet`, hack.c:2098).
    // not modelled: the `m` prefix's bump into a monster, `domove_bump_mon`
    // (M8)
    pub(crate) fn handle_move(&mut self, dir: Direction) -> Vec<GameEvent> {
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return Vec::new();
        };

        if let Some(events) = self.carrying_too_much() {
            return events;
        }

        let move_cost = self.hero_move_cost();
        let (dx, dy) = dir.delta();
        let nx = player.coord.x as isize + dx;
        let ny = player.coord.y as isize + dy;
        let Some(target_coord) = crate::monmove::isok(nx as i32, ny as i32) else {
            return self.move_out_of_bounds();
        };
        // C nomul(0) and no time when it says so
        if !self.plight.uswallow && self.avoid_running_into_trap_or_liquid(target_coord) {
            return Vec::new();
        }
        let mut events = Vec::new();
        if self.escape_from_sticky_mon(target_coord, &mut events) {
            self.scheduler.hero_act(move_cost);
            return events;
        }
        if self.run_stops_at_monster(target_coord) {
            return events;
        }
        self.plight.set_u0(player.coord); // C hack.c:2780
        if let Some(target_id) = self.actor_at(target_coord) {
            let to = (player.coord, target_coord);
            events.extend(self.move_into_actor(target_id, to.0, to.1, move_cost));
            return events;
        }
        if self.domove_fight_empty(target_coord, false, &mut events) {
            self.scheduler.hero_act(move_cost);
            return events;
        }
        self.unmap_invisible(target_coord);
        events.extend(self.rooted_or_onto_tile(player.coord, target_coord, move_cost));
        events
    }

    /// The hero moves into the actor `target_id` at `to`: a safe monster
    /// (a pet or a peaceful one she spots) is passed or swapped with, any
    /// other is attacked ([`Self::do_attack`]) if she knows it is there or it
    /// hides under something or in water. Under a ceiling hider she does not
    /// know of she walks on ([`Self::walks_under`]).
    // not modelled: a displacer beast that swaps places with the hero
    // instead, `goodpos` (M7)
    // C: hack.c domove_attackmon_at, domove_swap_with_pet
    pub(crate) fn move_into_actor(
        &mut self,
        target_id: nethacked_arena::ActorId,
        from: Coord,
        to: Coord,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let safe = self.is_safemon(target_id);
        if !safe {
            self.nomul(); // C domove_core, before domove_bump_mon
        }
        if self.walks_under(target_id, safe) {
            self.unmap_invisible(to);
            return self.rooted_or_onto_tile(from, to, move_cost);
        }
        if safe && !self.blade_wants(target_id) {
            if self.bump_safemon(target_id, to, &mut events) {
                self.scheduler.hero_act(move_cost);
            } else {
                events.extend(self.rooted_or_onto_tile(from, to, move_cost));
            }
        } else if self.do_attack((target_id, to), false, &mut events) {
            self.scheduler.hero_act(move_cost);
        } else {
            // C do_attack's FALSE: she stumbles on into the square
            events.extend(self.rooted_or_onto_tile(from, to, move_cost));
        }
        events
    }

    /// `domove_core` once no monster stops the hero: her steed may be stuck
    /// (`stucksteed`, hack.c:2815), she may be rooted
    /// (`u_rooted`, hack.c:2820; the move takes its time) or be asked first
    /// ([`Self::avoid_trap_andor_region`]), else she goes on.
    // C: hack.c domove_core
    fn rooted_or_onto_tile(&mut self, from: Coord, to: Coord, move_cost: u32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.stucksteed(false, &mut events) {
            self.nomul();
            self.scheduler.hero_act(move_cost);
            return events;
        }
        if self.u_rooted(&mut events) {
            self.scheduler.hero_act(move_cost);
            return events;
        }
        if self.avoid_trap_andor_region(to, false, &mut events) {
            return events;
        }
        events.extend(self.domove_goes_on(from, to, move_cost));
        events
    }

    /// `domove_core` once nothing is asked, or the answer was yes: a hero in
    /// a trap tries to leave it, then `test_move`, and she swaps with her
    /// pet or steps.
    // C: hack.c domove_core
    pub(crate) fn domove_goes_on(
        &mut self,
        from: Coord,
        to: Coord,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.plight.utrap != 0 {
            let moved = self.trapmove(to, None, &mut events);
            if self.plight.utrap == 0 {
                self.reset_utrap(true, &mut events); // might resume levitation or flight
            }
            // might not have escaped, or did escape but remain in the same spot
            if !moved {
                self.scheduler.hero_act(move_cost);
                return events;
            }
        }
        let safe =
            |w: &Self, m: &nethacked_arena::ActorId| w.is_safemon(*m) && !w.walks_under(*m, true);
        if let Some(pet) = self.m_at(to).filter(|m| safe(self, m)) {
            // test_move refuses the diagonal, in no time
            if self.hero_door_blocked(from, to, &mut events) {
                return events;
            }
            if let Some(dragged) = self.step_is_free(to, move_cost, &mut events) {
                let swapped = self.domove_swap_with_pet(pet, from, to, &mut events);
                if !swapped {
                    self.nomul();
                }
                self.reset_occupations(); // also when she did not move after all
                self.run_stops_on(to); // hack.c:2958
                self.tread_disturbs_zombies();
                self.check_leash(from, &mut events);
                if swapped {
                    self.update_memory(); // hack.c:2972, vision_recalc(1)
                    self.invocation_message(&mut events);
                }
                self.put_bc_back(dragged, &mut events);
                if swapped {
                    self.spoteffects(from, to, &mut events);
                }
                self.delay_of_dragging(dragged);
                self.scheduler.hero_act(move_cost);
            }
            return events;
        }
        events.extend(self.move_onto_tile(from, to, move_cost));
        events
    }

    /// The end of `test_move`, a boulder at `to`, and `domove_core` after it:
    /// water or lava she would swim in stops the step, which takes no time,
    /// and the ball she drags or a region may hold her, which does. What
    /// she drags comes down after the step ([`Self::put_bc_back`]).
    // C: hack.c domove_core
    fn step_is_free(
        &mut self,
        to: Coord,
        move_cost: u32,
        events: &mut Vec<GameEvent>,
    ) -> Option<Dragged> {
        if !self.passes_boulder(to, events) || self.swim_move_danger(to, events) {
            self.nomul();
            return None;
        }
        let Some(dragged) = self.drag_along(to, events) else {
            self.scheduler.hero_act(move_cost);
            return None;
        };
        if !self.in_out_region(to, events) {
            self.undo_drag(dragged, events);
            self.scheduler.hero_act(move_cost);
            return None;
        }
        Some(dragged)
    }

    /// `test_move`'s boulder (hack.c:1217): a runner who sees it stops unless
    /// she could move onto it, any other pushes it ([`Self::moverock`]).
    /// Whether she goes on.
    // not modelled: a hero who tunnels without a pick, `still_chewing` (M7);
    // the message of `mention_walls`, off (M8)
    // C: hack.c test_move
    fn passes_boulder(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let free = self.passes_walls() && !self.sokoban_rules();
        if free || self.floor_boulder_at(at).is_none() {
            return true;
        }
        if self.move_ctx.run >= 2
            && !(self.blind() || self.hallucination())
            && !self.could_move_onto_boulder(at)
        {
            return false;
        }
        let hero = self.hero_coord();
        let step = (at.x as i32 - hero.x as i32, at.y as i32 - hero.y as i32);
        // a mine under the boulder may have killed her
        self.moverock(step, events) >= 0 && self.ending.game.is_none()
    }

    /// `test_move`'s doorways for the hero's step `from` -> `to`: a diagonal
    /// step into (hack.c:1141) or out of (hack.c:1209) a doorway is refused
    /// when its door is intact, or when the shopkeeper blocks the doorless
    /// one (`block_door` into his shop, `block_entry` out of it). Between the
    /// two, the squeeze between rocks or a worm's segments ([`Self::squeeze_blocked`]).
    // not modelled: Passes_walls, the Rogue level's doors (M7)
    // C: hack.c test_move
    pub(crate) fn hero_door_blocked(
        &mut self,
        from: Coord,
        to: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if from.x == to.x || from.y == to.y {
            return false;
        }
        let door = |t: &Tile| matches!(t, Tile::Door { .. });
        let into = self.level.get_tile(to).clone();
        if door(&into) && (into.has_intact_door() || self.block_door(to, events)) {
            if self.blind() {
                self.feel_location(to, events);
            }
            if self.plight.uinwater {
                say(events, Messages::no_diagonal_into_doorway(self.locale));
            }
            return true;
        }
        if self.squeeze_blocked(from, to, events) {
            return true;
        }
        let out = self.level.get_tile(from).clone();
        door(&out) && (out.has_intact_door() || self.block_entry(to, events))
    }

    /// C `test_move`'s diagonal step between two squares of rock, at `<ux, y>`
    /// and `<x, uy>`, where she may not fit (hack.c:1154), else between two
    /// consecutive segments of a long worm.
    // C: hack.c test_move
    fn squeeze_blocked(&self, from: Coord, to: Coord, events: &mut Vec<GameEvent>) -> bool {
        let sides = [
            Coord::new_unchecked(from.x, to.y),
            Coord::new_unchecked(to.x, from.y),
        ];
        let Some(you) = self.youmonst_data() else {
            return false;
        };
        if !sides.iter().all(|&c| self.bad_rock(you, c)) {
            return self.worm_in_your_way(from, to, events);
        }
        let Some(why) = self.hero_cant_squeeze_thru(you, self.passes_walls()) else {
            return false;
        };
        say(events, Messages::cannot_squeeze(why, self.locale));
        true
    }

    /// C `test_move`'s diagonal step between two consecutive segments of a
    /// long worm, at `<ux, y>` and `<x, uy>`: "%s is in your way."
    // C: hack.c test_move
    fn worm_in_your_way(&self, from: Coord, to: Coord, events: &mut Vec<GameEvent>) -> bool {
        let (ux, uy, x, y) = (from.x as i32, from.y as i32, to.x as i32, to.y as i32);
        if ux == x || uy == y || !self.worm_cross(ux, uy, x, y) {
            return false;
        }
        if let Some(worm) = self.m_at(Coord::new_unchecked(from.x, to.y)) {
            let line = Messages::worm_in_your_way(&self.monster_view(worm), self.locale);
            say(events, &line);
        }
        true
    }

    /// The hero moves onto the empty square `to`: opens a closed door, lowers
    /// a raised drawbridge, steps, or bumps a wall.
    fn move_onto_tile(&mut self, from: Coord, to: Coord, move_cost: u32) -> Vec<GameEvent> {
        let tile = self.level.get_tile(to).clone();
        let mut events = Vec::new();
        match tile {
            Tile::Door {
                state: DoorState::Closed | DoorState::Locked,
                ..
            } => self.closed_door_in_the_way(from, to, move_cost),
            Tile::Drawbridge {
                open: false,
                dir,
                under,
            } => {
                let open = true;
                self.level
                    .set_tile(to, Tile::Drawbridge { open, dir, under });
                self.scheduler.hero_act(move_cost);
                vec![GameEvent::LogMessage {
                    text: Messages::drawbridge_lower(self.locale).into(),
                }]
            }
            // hack.c:1141 (into) / :1209 (out of): refused, no time
            // (:2843), silently without `mention_walls` (:1146).
            _ if test_move_passes(&tile) && self.hero_door_blocked(from, to, &mut events) => {
                self.nomul();
                events
            }
            _ if test_move_passes(&tile) => {
                if let Some(dragged) = self.step_is_free(to, move_cost, &mut events) {
                    events.extend(self.step_hero_onto(from, to, move_cost, dragged));
                }
                events
            }
            _ => {
                if self.passes_obstacle(to, &mut events)
                    && !self.hero_door_blocked(from, to, &mut events)
                {
                    if let Some(dragged) = self.step_is_free(to, move_cost, &mut events) {
                        events.extend(self.step_hero_onto(from, to, move_cost, dragged));
                    }
                } else {
                    self.nomul(); // C test_move fails: no time
                }
                events
            }
        }
    }

    /// `test_move`'s rock, wall or iron bars at `to`: whether she passes.
    // not modelled: the hero who eats bars or rock, still_chewing (M7); the
    // options `autodig` and `mention_walls`, both off, with the lines "You
    // cannot pass through the bars." and "It's %s." of the latter (M8)
    // C: hack.c test_move
    fn passes_obstacle(&mut self, to: Coord, events: &mut Vec<GameEvent>) -> bool {
        if self.blind() {
            self.feel_location(to, events);
        }
        let passes = self.passes_walls();
        if passes && self.may_passwall(to) {
            return true;
        }
        if self.plight.uinwater {
            say(events, Messages::there_is_an_obstacle(self.locale));
            return false;
        }
        if *self.level.get_tile(to) == Tile::IronBars {
            return passes || self.youmonst_data().is_some_and(passes_bars);
        }
        if self.is_db_wall(to) {
            say(events, Messages::drawbridge_is_up(self.locale));
        } else if passes && self.current_branch == BranchId::Sokoban {
            // the restriction stays even after the puzzle is solved
            say(events, Messages::sokoban_walls_resist(self.locale));
        }
        false
    }

    /// C `carrying_too_much()`'s test: `Some(overloaded)` when the load
    /// stops the step (an overload, or more than a burden with the hit points low).
    // C: hack.c carrying_too_much
    pub(crate) fn too_much_to_move(&self) -> Option<bool> {
        use nethacked_core::inventory::EncumbranceTier as E;
        let wtcap = self.hero_encumbrance();
        let p = self.arena.actors.get(self.player_id)?;
        // polymorphed, the actor's points are `u.mh`
        let few = if self.hero.upolyd() { 5 } else { 10 };
        let weak = p.hp < few && p.hp != p.max_hp;
        let heavy = wtcap >= E::Overloaded || (wtcap > E::Burdened && weak);
        (heavy && !self.is_airlevel()).then_some(wtcap >= E::Overloaded)
    }

    /// C `carrying_too_much()`: the hero who carries too much does not
    /// move; it takes the move.
    // C: hack.c carrying_too_much
    pub(crate) fn carrying_too_much(&mut self) -> Option<Vec<GameEvent>> {
        let overloaded = self.too_much_to_move()?;
        let mut events = Vec::new();
        say(
            &mut events,
            Messages::too_much_to_move(overloaded, self.locale),
        );
        if !overloaded {
            self.exercise(Attr::Con, false, &mut events);
        }
        self.nomul();
        self.scheduler.hero_act(NORMAL_SPEED);
        Some(events)
    }

    /// C `test_move`'s closed door for a step: the hero tries to open it
    /// (`doopen_indir`), which takes no time (C `context.move = (ux != u.ux
    /// || uy != u.uy)`); confused, stunned or fumbling, straight at it, she
    /// bumps into it (and spends the move) if impaired, else is told so.
    // not modelled: the option `autoopen`, on (M8); the forms that pass,
    // ooze or tunnel through (M7); a steed (M7)
    // C: hack.c test_move
    fn closed_door_in_the_way(&mut self, from: Coord, to: Coord, move_cost: u32) -> Vec<GameEvent> {
        let (confused, stunned) = (self.confusion(), self.stunned());
        let fumble = self.uprop(Prop::Fumbling);
        let fumbling = fumble.intrinsic != 0 || fumble.extrinsic != 0;
        let mut events = Vec::new();
        if self.blind() {
            self.feel_location(to, &mut events);
        }
        if self.plight.uinwater {
            say(&mut events, Messages::there_is_an_obstacle(self.locale));
            self.nomul();
            return events;
        }
        if self.move_ctx.run == 0 && !confused && !stunned && !fumbling {
            _ = self.doopen_indir(to, &mut events);
            // the answer about her key takes no time either
            if let Some(PendingQuestion::Lock(q)) = &mut self.pending {
                q.moving = true;
            }
            let still = |s: &DoorState| matches!(s, DoorState::Closed | DoorState::Locked);
            if matches!(self.level.get_tile(to), Tile::Door { state, .. } if still(state)) {
                self.nomul();
            }
            return events;
        }
        if from.x == to.x || from.y == to.y {
            let impaired = self.blind() || stunned || self.acurr(Attr::Dex) < 10 || fumbling;
            say(
                &mut events,
                Messages::closed_door_ahead(impaired, self.locale),
            );
            if impaired {
                self.exercise(Attr::Dex, false, &mut events);
                self.scheduler.hero_act(move_cost);
            }
        }
        self.nomul();
        events
    }
}

/// Whether `test_move` lets the hero onto `tile`: it stops her at rock and
/// iron bars, not at water or lava (`swim_move_danger` asks about those).
// C: hack.c test_move
fn test_move_passes(tile: &Tile) -> bool {
    tile.is_passable() || tile.is_pool() || tile.is_lava()
}

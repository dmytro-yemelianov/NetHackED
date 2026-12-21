//! Movement action handling, shopkeeper theft detection, and engraving interaction.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::grid::{diagonal_door_block, DiagonalDoorBlock};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Direction, DoorState, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};
use crate::Attr;
use nethacked_data::Prop;

/// C `TRAVP_TRAVEL` (hack.c:68): `findtravelpath`'s mode for the path itself.
pub(crate) const TRAVP_TRAVEL: i32 = 0;
/// C `TRAVP_GUESS` (hack.c:69): the mode that guesses a step when no path is found.
pub(crate) const TRAVP_GUESS: i32 = 1;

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
        self.travel_step_path();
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
        self.plight.set_u0(player.coord); // C hack.c:2780
        if let Some(target_id) = self.actor_at(target_coord) {
            let to = (player.coord, target_coord);
            events.extend(self.move_into_actor(target_id, to.0, to.1, move_cost));
            return events;
        }
        // not modelled: iron bars and webs (M6)
        if self.domove_fight_empty(target_coord, false, &mut events) {
            self.scheduler.hero_act(move_cost);
            return events;
        }
        self.unmap_invisible(target_coord);
        if self.u_rooted(&mut events) {
            self.scheduler.hero_act(move_cost); // hack.c:2820
            return events;
        }
        if self.worm_in_your_way(player.coord, target_coord, &mut events) {
            return events; // C test_move fails: no time passes
        }
        let stepped = if let Some(boulder_id) = self.floor_boulder_at(target_coord) {
            if !self.may_push_boulder(target_coord) {
                return events;
            }
            // Boulder pushing mechanics are modeled in Lean 4
            self.push_boulder(boulder_id, target_coord, dir, move_cost)
        } else {
            self.move_onto_tile(player.coord, target_coord, move_cost)
        };
        events.extend(stepped);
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
    fn move_into_actor(
        &mut self,
        target_id: nethacked_arena::ActorId,
        from: Coord,
        to: Coord,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let safe = self.is_safemon(target_id);
        if self.walks_under(target_id, safe) {
            if !safe {
                self.nomul();
            }
            self.unmap_invisible(to);
            return self.rooted_or_onto_tile(from, to, move_cost);
        }
        if safe {
            let took_time;
            (events, took_time) = self.bump_safemon(target_id, from, to);
            if took_time {
                self.scheduler.hero_act(move_cost);
            }
        } else if self.do_attack((target_id, to), false, &mut events) {
            self.scheduler.hero_act(move_cost);
        } else {
            // C do_attack's FALSE: she stumbles on into the square
            events.extend(self.rooted_or_onto_tile(from, to, move_cost));
        }
        events
    }

    /// `domove_core` once no monster stops the hero: she may be rooted
    /// (`u_rooted`, hack.c:2820; the move takes its time), else `test_move`
    /// and the step.
    // C: hack.c domove_core
    fn rooted_or_onto_tile(&mut self, from: Coord, to: Coord, move_cost: u32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.u_rooted(&mut events) {
            self.scheduler.hero_act(move_cost);
            return events;
        }
        self.move_onto_tile(from, to, move_cost)
    }

    /// C `domove_core`'s path of a traveller (hack.c:2724): the travel path,
    /// or a guess at one, and `travel1` cleared.
    // C: hack.c domove_core
    fn travel_step_path(&mut self) {
        if self.move_ctx.travel {
            if !self.findtravelpath(TRAVP_TRAVEL) {
                let _ = self.findtravelpath(TRAVP_GUESS);
            }
            self.move_ctx.travel1 = false;
        }
    }

    /// `test_move`'s boulder for a runner (hack.c:1217): with `context.run`
    /// 2 or more and the hero seeing, she does not push it unless she could
    /// move onto it; refused, she stops and the move takes no time.
    // not modelled: Passes_walls, the message of `mention_walls` (M8)
    // C: hack.c test_move
    fn may_push_boulder(&mut self, at: Coord) -> bool {
        if self.move_ctx.run >= 2
            && !(self.blind() || self.hallucination())
            && !self.could_move_onto_boulder(at)
        {
            self.nomul();
            return false;
        }
        true
    }

    /// `test_move`'s doorways for the hero's step `from` -> `to`: a diagonal
    /// step into (hack.c:1141) or out of (hack.c:1209) a doorway is refused
    /// when its door is intact, or when the shopkeeper blocks the doorless
    /// one (`block_door` into his shop, `block_entry` out of it).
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
            return true;
        }
        let out = self.level.get_tile(from).clone();
        door(&out) && (out.has_intact_door() || self.block_entry(to, events))
    }

    /// C `test_move`'s diagonal step between two consecutive segments of a
    /// long worm, at `<ux, y>` and `<x, uy>`: "%s is in your way."
    // not modelled: the squeeze between two squares of rock before it, which
    // the hero's step does not test (M6)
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
            Tile::Drawbridge { open: false } => {
                self.level.set_tile(to, Tile::Drawbridge { open: true });
                self.scheduler.hero_act(move_cost);
                vec![GameEvent::LogMessage {
                    text: Messages::drawbridge_lower(self.locale).into(),
                }]
            }
            // hack.c:1141 (into) / :1209 (out of): refused, no time
            // (:2843), silently without `mention_walls` (:1146).
            _ if tile.is_passable() && self.hero_door_blocked(from, to, &mut events) => events,
            _ if tile.is_passable() => self.step_hero_onto(from, to, move_cost),
            // Impassable obstacle; do not consume energy
            _ => vec![GameEvent::LogMessage {
                text: Messages::bump_wall(self.locale).into(),
            }],
        }
    }

    /// C `carrying_too_much()`'s test: `Some(overloaded)` when the load
    /// stops the step (an overload, or a strain with the hit points low).
    // not modelled: Is_airlevel, where any load moves (M6)
    pub(crate) fn too_much_to_move(&self) -> Option<bool> {
        use nethacked_core::inventory::EncumbranceTier as E;
        let wtcap = self.hero_encumbrance();
        let p = self.arena.actors.get(self.player_id)?;
        // not modelled: a polymorphed hero's `u.mh < 5 && u.mh != u.mhmax` (M7)
        let weak = p.hp < 10 && p.hp != p.max_hp;
        (wtcap >= E::Overloaded || (wtcap > E::Stressed && weak)).then_some(wtcap >= E::Overloaded)
    }

    /// C `carrying_too_much()`: the hero who carries too much does not
    /// move; it takes the move.
    // C: hack.c carrying_too_much
    fn carrying_too_much(&mut self) -> Option<Vec<GameEvent>> {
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
    // ooze or tunnel through (M7); a steed (M7); `feel_location` of a
    // blind hero (M6)
    // C: hack.c test_move
    fn closed_door_in_the_way(&mut self, from: Coord, to: Coord, move_cost: u32) -> Vec<GameEvent> {
        let t = &self.hero.afflictions.transient;
        let (confused, stunned) = (t.confused > 0, t.stunned > 0);
        let fumble = self.uprop(Prop::Fumbling);
        let fumbling = fumble.intrinsic != 0 || fumble.extrinsic != 0;
        let mut events = Vec::new();
        if self.move_ctx.run == 0 && !confused && !stunned && !fumbling {
            let energy = self.scheduler.hero_energy;
            events = self.handle_open_door(to);
            self.scheduler.hero_energy = energy;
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

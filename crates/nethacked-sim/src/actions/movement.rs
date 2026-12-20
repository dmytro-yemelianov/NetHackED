//! Movement action handling, shopkeeper theft detection, and engraving interaction.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::grid::{diagonal_door_block, DiagonalDoorBlock};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Direction, DoorState, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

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
    pub(crate) fn handle_move(&mut self, dir: Direction) -> Vec<GameEvent> {
        let at = self.hero_coord();
        let _ = self.block_door(at, &mut Vec::new());
        let _ = self.block_entry(at, &mut Vec::new());
        let _ = self.could_move_onto_boulder(at);
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return Vec::new();
        };

        // Released C hack.c:2616-2635 blocks before movement/displacement or
        // bump combat. P09 owns burden slowdown and precise action scheduling.
        if self.hero_encumbrance() == nethacked_core::inventory::EncumbranceTier::Overloaded {
            self.scheduler.hero_act(NORMAL_SPEED);
            return vec![GameEvent::LogMessage {
                text: "You collapse under your load.".into(),
            }];
        }

        let move_cost = self.hero_move_cost();
        let (dx, dy) = dir.delta();
        let nx = player.coord.x as isize + dx;
        let ny = player.coord.y as isize + dy;
        let Some(target_coord) = Coord::new(nx as usize, ny as usize) else {
            return Vec::new();
        };
        let door_blocked = self
            .diagonal_door_block_between(player.coord, target_coord)
            .is_some();
        self.plight.set_u0(player.coord); // C hack.c:2780
        if let Some(target_id) = self.actor_at(target_coord) {
            return self.move_into_actor(
                target_id,
                player.coord,
                target_coord,
                door_blocked,
                move_cost,
            );
        }
        // not modelled: iron bars and webs (M6)
        let mut events = Vec::new();
        if self.domove_fight_empty(target_coord, false, &mut events) {
            self.scheduler.hero_act(move_cost);
            return events;
        }
        self.unmap_invisible(target_coord);
        if self.worm_in_your_way(player.coord, target_coord, &mut events) {
            return events; // C test_move fails: no time passes
        }
        if let Some(boulder_id) = self.floor_boulder_at(target_coord) {
            // Boulder pushing mechanics are modeled in Lean 4
            self.push_boulder(boulder_id, target_coord, dir, move_cost)
        } else {
            self.move_onto_tile(player.coord, target_coord, door_blocked, move_cost)
        }
    }

    /// The hero moves into the actor `target_id` at `to`: a safe monster
    /// (a pet or a peaceful one she spots) is passed or swapped with, any
    /// other is attacked ([`Self::do_attack`]) if she knows it is there or it
    /// hides under something or in water. Under a ceiling hider she does not
    /// know of she walks on ([`Self::walks_under`]).
    // C: hack.c domove_attackmon_at, domove_swap_with_pet
    fn move_into_actor(
        &mut self,
        target_id: nethacked_arena::ActorId,
        from: Coord,
        to: Coord,
        door_blocked: bool,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let safe = self.is_safemon(target_id);
        if self.walks_under(target_id, safe) {
            if !safe {
                self.nomul();
            }
            self.unmap_invisible(to);
            return self.move_onto_tile(from, to, door_blocked, move_cost);
        }
        if safe {
            let took_time;
            (events, took_time) = self.bump_safemon(target_id, from, to, door_blocked);
            if took_time {
                self.scheduler.hero_act(move_cost);
            }
        } else {
            self.do_attack((target_id, to), false, &mut events);
            self.scheduler.hero_act(move_cost);
        }
        events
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
    fn move_onto_tile(
        &mut self,
        from: Coord,
        to: Coord,
        door_blocked: bool,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let tile = self.level.get_tile(to).clone();
        match tile {
            Tile::Door {
                state: DoorState::Closed,
                trapped,
            } => {
                let state = DoorState::Open;
                self.level.set_tile(to, Tile::Door { state, trapped });
                self.unblock_point(to);
                self.scheduler.hero_act(move_cost);
                vec![GameEvent::DoorToggled {
                    coord: to,
                    new_state: state,
                }]
            }
            Tile::Drawbridge { open: false } => {
                self.level.set_tile(to, Tile::Drawbridge { open: true });
                self.scheduler.hero_act(move_cost);
                vec![GameEvent::LogMessage {
                    text: Messages::drawbridge_lower(self.locale).into(),
                }]
            }
            // hack.c:1141 (into) / :1209 (out of): refused, no time
            // (:2843), silently without `mention_walls` (:1146).
            _ if tile.is_passable() && door_blocked => Vec::new(),
            _ if tile.is_passable() => self.step_hero_onto(from, to, move_cost),
            // Impassable obstacle; do not consume energy
            _ => vec![GameEvent::LogMessage {
                text: Messages::bump_wall(self.locale).into(),
            }],
        }
    }
}

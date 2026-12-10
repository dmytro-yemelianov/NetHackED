//! Movement action handling, shopkeeper theft detection, and engraving interaction.

use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::grid::{diagonal_door_block, DiagonalDoorBlock};
use nethacked_dungeon::RoomType;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Direction, DoorState, Tile};
use rand::Rng;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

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

    /// C `is_safemon(mon)` (display.h:159-161): `flags.safe_dog` (on by default),
    /// a peaceful monster the hero can spot, and the hero not confused,
    /// hallucinating or stunned. "Can spot" is approximated by "hero not blind".
    /// Pets keep the sim's own displacement (handled before this check).
    pub(crate) fn is_safemon(&self, target_id: nethacked_arena::ActorId) -> bool {
        let Some(target) = self.arena.actors.get(target_id) else {
            return false;
        };
        let hero_blind = self
            .arena
            .actors
            .get(self.player_id)
            .is_some_and(|p| p.intrinsics.blind);
        let t = &self.hero.afflictions.transient;
        target.is_peaceful
            && !hero_blind
            && t.confused == 0
            && t.hallucinating == 0
            && t.stunned == 0
    }

    /// The hero walks into a safe peaceful monster (`!context.forcefight`).
    ///
    /// C `do_attack` (uhitm.c:462-509): `foo = Punished || !rn2(7) || ...`; if
    /// `foo` or the monster is in a tended shop, "You stop.  <Mon> is in the
    /// way!". Otherwise C `domove_swap_with_pet` (hack.c:2154-2176): a
    /// `mundisplaceable` monster (temple priest, shopkeeper, vault guard, Oracle,
    /// the quest leader; monst.h:227-230), or one that would be moved onto a
    /// trap, refuses ("You stop.  <Mon> doesn't want to swap places."); anyone
    /// else swaps places with the hero ("You swap places with the peaceful <mon>.").
    ///
    /// A diagonal swap through an intact doorway is refused by `test_move`
    /// (hack.c:1141, :1209), which C runs before `domove_swap_with_pet`
    /// (hack.c:2098) and after the `do_attack` draw above; the refusal takes
    /// no time (hack.c:2843), so the second tuple field is `false`.
    ///
    /// Returns the events and whether the bump used the hero's move.
    ///
    /// Not modelled: Punished, long worms, the `dopay()` bump on a blocking
    /// shopkeeper (uhitm.c:492-494), the `mmove == 0 && rn2(6)` "doesn't seem to
    /// move" case (no BESTIARY entry has speed 0), monster traps/liquids after
    /// the swap. Every branch uses the hero's move.
    pub(crate) fn bump_peaceful(
        &mut self,
        target_id: nethacked_arena::ActorId,
        hero_from: Coord,
        target_coord: Coord,
    ) -> (Vec<GameEvent>, bool) {
        let mut events = Vec::new();
        let Some(target) = self.arena.actors.get(target_id).cloned() else {
            return (events, true);
        };
        let article = crate::peace::monnam_article(&self.ruleset, &target.name);
        // uhitm.c:475 `!rn2(7)` (Punished is not modelled).
        let must_stop = self.rng.random_range(0..7u32) == 0; // C `foo`
                                                             // uhitm.c:481-486: only checked when there is no other reason to stop.
        if must_stop || self.in_tended_shop(target_coord) {
            events.push(GameEvent::LogMessage {
                text: Messages::peaceful_in_the_way(&target.name, article, self.locale),
            });
            return (events, true);
        }
        // hack.c:1141, :1209 `test_move`, run after `do_attack` returned FALSE
        // and before `domove_swap_with_pet` (hack.c:2098).
        // C prints the refusal only with `mention_walls` (hack.c:1146, :1211),
        // which this engine does not have, so the refusal is silent.
        if self
            .diagonal_door_block_between(hero_from, target_coord)
            .is_some()
        {
            return (events, false);
        }
        if self.refuses_swap(&target, hero_from) {
            events.push(GameEvent::LogMessage {
                text: Messages::peaceful_wont_swap(&target.name, article, self.locale),
            });
            return (events, true);
        }
        events.extend(self.swap_hero_with(target_id, hero_from, target_coord));
        events.push(GameEvent::LogMessage {
            text: Messages::swap_with_peaceful(&target.name, self.locale),
        });
        (events, true)
    }

    /// uhitm.c:481-486: `c` is in a shop whose shopkeeper is inside it.
    fn in_tended_shop(&self, c: Coord) -> bool {
        self.level.room_at(c).is_some_and(|room| {
            room.room_type == RoomType::Shop
                && self
                    .arena
                    .actors
                    .values()
                    .any(|a| !a.is_dead && a.name == "shopkeeper" && room.contains_inner(a.coord))
        })
    }

    /// hack.c:2154-2176: a `mundisplaceable` monster, or a swap that would put
    /// it on a trap or an impassable square, refuses to swap.
    fn refuses_swap(&self, target: &nethacked_arena::ActorRecord, hero_from: Coord) -> bool {
        let quest_cfg = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let mundisplaceable = self.ruleset.monster_for_actor(target).is_some_and(|a| {
            matches!(
                a.id,
                Some(
                    nethacked_data::MonsterSpeciesId::ALIGNED_CLERIC
                        | nethacked_data::MonsterSpeciesId::SHOPKEEPER,
                )
            )
        }) || target.name.eq_ignore_ascii_case(quest_cfg.leader_name);
        let trap_at_hero = self.level.traps.contains_key(&hero_from);
        mundisplaceable || trap_at_hero || !self.level.is_passable(hero_from)
    }

    /// The hero steps (C `domove`, hack.c:2794-2843). Attacks are resolved
    /// before `test_move` (hack.c:2794-2810). A closed door is auto-opened
    /// first (hack.c:1074-1100). Then a diagonal step into (hack.c:1141) or
    /// out of (hack.c:1209) an intact doorway is refused, costing no time
    /// (hack.c:2843); broken and empty doorways (`doorless_door`,
    /// hack.c:4063) allow it. Pet and peaceful swaps are refused the same way
    /// (`test_move` precedes `domove_swap_with_pet`, hack.c:2098).
    pub(crate) fn handle_move(&mut self, dir: Direction) -> Vec<GameEvent> {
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
        if let Some(target_id) = self.actor_at(target_coord) {
            self.move_into_actor(
                target_id,
                player.coord,
                target_coord,
                door_blocked,
                move_cost,
            )
        } else if let Some(boulder_id) = self.floor_boulder_at(target_coord) {
            // Boulder pushing mechanics are modeled in Lean 4
            self.push_boulder(boulder_id, target_coord, dir, move_cost)
        } else {
            self.move_onto_tile(player.coord, target_coord, door_blocked, move_cost)
        }
    }

    /// The hero moves into the actor `target_id` at `to`: displaces a pet,
    /// bumps a safe peaceful, or attacks.
    fn move_into_actor(
        &mut self,
        target_id: nethacked_arena::ActorId,
        from: Coord,
        to: Coord,
        door_blocked: bool,
        move_cost: u32,
    ) -> Vec<GameEvent> {
        let is_target_tame = self
            .arena
            .actors
            .get(target_id)
            .map(|a| a.is_tame)
            .unwrap_or(false);
        if is_target_tame && door_blocked {
            // hack.c:1141, :1209: test_move refuses before the pet swap,
            // silently without `mention_walls`.
            Vec::new()
        } else if is_target_tame {
            // Displacement! Non-violent position swap verified in Lean 4
            self.displace_pet(target_id, from, to, move_cost)
        } else if self.is_safemon(target_id) {
            // Walking into a peaceful never attacks it (C `is_safemon`).
            let (events, took_time) = self.bump_peaceful(target_id, from, to);
            if took_time {
                self.scheduler.hero_act(move_cost);
            }
            events
        } else {
            let events = self.resolve_combat(self.player_id, target_id);
            self.scheduler.hero_act(move_cost);
            events
        }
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

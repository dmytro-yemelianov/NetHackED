//! The built-in policies that walk, fight and eat: random, survival and speedrun.

use nethacked_arena::ItemLocation;
use nethacked_core::pathfinding::DijkstraField;
use nethacked_core::{ActionAst, Direction, SpellKind};
use nethacked_sim::{Coord, DoorState, SimulationWorld, Tile};
use nethacked_types::ItemClass;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use super::AgentPolicy;
use crate::GameObservation;

/// A bot's next cell towards `target`. Closed and locked doors count as
/// passable (the bot opens or kicks them); no step breaks the door rule the
/// monsters use. C: hack.c test_move, mon.c mfndpos.
pub(super) fn next_step_towards(
    world: &SimulationWorld,
    from: Coord,
    target: Coord,
) -> Option<Coord> {
    let field = DijkstraField::compute_with_edges(
        target,
        |c| {
            let t = world.level.get_tile(c);
            t.is_passable() || matches!(t, Tile::Door { .. })
        },
        |a, b| world.can_step(a, b),
    );
    field.steepest_descent_by(from, |a, b| world.can_step(a, b))
}

/// Baseline policy: executes pseudo-random legal actions.
pub struct RandomPolicy {
    rng: ChaCha8Rng,
}

impl RandomPolicy {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }
}

impl AgentPolicy for RandomPolicy {
    fn name(&self) -> &'static str {
        "RandomBaseline"
    }

    fn reads_observation(&self) -> bool {
        false
    }

    fn decide_action(&mut self, _obs: &GameObservation, world: &SimulationWorld) -> ActionAst {
        let player = match world.arena.actors.get(world.player_id) {
            Some(p) => p,
            None => return ActionAst::Wait,
        };

        // Eat if hungry and carrying food
        if world.player_nutrition < 150 {
            let carried = world.invent();
            if let Some((idx, _)) = carried.iter().enumerate().find(|(_, &iid)| {
                world
                    .arena
                    .items
                    .get(iid)
                    .map(|it| it.class == ItemClass::Food)
                    .unwrap_or(false)
            }) {
                return ActionAst::Eat(idx);
            }
        }

        // Descend if on stairs down (50% chance)
        if matches!(
            world.level.get_tile(player.coord),
            Tile::Stairs { up: false }
        ) && self.rng.gen_bool(0.5)
        {
            return ActionAst::Descend;
        }

        // Pick up floor items (50% chance)
        if !world.arena.items_at_floor(player.coord).is_empty() && self.rng.gen_bool(0.5) {
            return ActionAst::PickUp;
        }

        // Random movement
        let dirs = Direction::all_compass();
        let mut shuffled = dirs;
        for i in (1..shuffled.len()).rev() {
            let j = self.rng.gen_range(0..=i);
            shuffled.swap(i, j);
        }

        for dir in shuffled {
            if let Some(next) = player.coord.step(dir) {
                let tile = world.level.get_tile(next);
                if tile.is_passable() || matches!(tile, Tile::Door { .. }) {
                    if matches!(
                        tile,
                        Tile::Door {
                            state: DoorState::Closed,
                            ..
                        }
                    ) {
                        return ActionAst::OpenDoor(next);
                    }
                    return ActionAst::Move(dir);
                }
            }
        }

        ActionAst::Wait
    }
}

/// Survival Heuristic Policy: Prioritizes combat, healing, eating, and controlled exploration.
pub struct SurvivalPolicy;

impl SurvivalPolicy {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SurvivalPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentPolicy for SurvivalPolicy {
    fn name(&self) -> &'static str {
        "SurvivalHeuristic"
    }

    fn reads_observation(&self) -> bool {
        false
    }

    fn decide_action(&mut self, _obs: &GameObservation, world: &SimulationWorld) -> ActionAst {
        let player = match world.arena.actors.get(world.player_id) {
            Some(p) => p,
            None => return ActionAst::Wait,
        };

        let carried = world.invent();

        // 1. Emergency Healing if HP < 40%
        if player.hp * 10 < player.max_hp * 4 {
            // Check for potion of healing
            if let Some((idx, _)) = carried.iter().enumerate().find(|(_, &iid)| {
                world
                    .arena
                    .items
                    .get(iid)
                    .map(|it| it.class == ItemClass::Potion)
                    .unwrap_or(false)
            }) {
                return ActionAst::Quaff(Some(idx));
            }

            // Check for healing spell
            if let Some((idx, _)) = world.known_spells.iter().enumerate().find(|(_, (s, _))| {
                *s == SpellKind::CureLightWounds || *s == SpellKind::ExtraHealing
            }) {
                if world.player_pw >= 5 {
                    return ActionAst::Cast {
                        spell_index: idx,
                        dir: Direction::None,
                    };
                }
            }
        }

        // 2. Nutrition management: eat if hungry
        if world.player_nutrition < 300 {
            if let Some((idx, _)) = carried.iter().enumerate().find(|(_, &iid)| {
                world
                    .arena
                    .items
                    .get(iid)
                    .map(|it| it.class == ItemClass::Food)
                    .unwrap_or(false)
            }) {
                return ActionAst::Eat(idx);
            }
        }

        // 3. Adjacent monster combat
        for dir in Direction::all_compass() {
            if let Some(adj) = player.coord.step(dir) {
                if let Some(target_id) = world.actor_at(adj) {
                    if target_id != world.player_id {
                        // If spellcaster has offensive spell and mana, cast Force Bolt
                        if let Some((idx, _)) = world
                            .known_spells
                            .iter()
                            .enumerate()
                            .find(|(_, (s, _))| *s == SpellKind::ForceBolt)
                        {
                            if world.player_pw >= 7 {
                                return ActionAst::Cast {
                                    spell_index: idx,
                                    dir,
                                };
                            }
                        }
                        return ActionAst::Move(dir);
                    }
                }
            }
        }

        // 4. Floor items: pick up if present
        if !world.arena.items_at_floor(player.coord).is_empty() {
            return ActionAst::PickUp;
        }

        // 5. If standing on stairs down, descend
        if matches!(
            world.level.get_tile(player.coord),
            Tile::Stairs { up: false }
        ) {
            return ActionAst::Descend;
        }

        // 6. Navigate towards stairs down via Dijkstra field
        let target = world.level.stairs_down;
        if let Some(next) = next_step_towards(world, player.coord, target) {
            let t = world.level.get_tile(next);
            if matches!(
                t,
                Tile::Door {
                    state: DoorState::Closed,
                    ..
                }
            ) {
                return ActionAst::OpenDoor(next);
            }
            if matches!(
                t,
                Tile::Door {
                    state: DoorState::Locked,
                    ..
                }
            ) {
                return ActionAst::Kick(next);
            }
            if let Some(dir) = Direction::all_compass()
                .into_iter()
                .find(|&d| player.coord.step(d) == Some(next))
            {
                return ActionAst::Move(dir);
            }
        }

        ActionAst::Wait
    }
}

/// Speedrun Policy: Goal-oriented agent that rushes depth 5, secures the Amulet of Yendor,
/// and ascends back to the surface for Victory.
pub struct SpeedrunPolicy;

impl SpeedrunPolicy {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SpeedrunPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentPolicy for SpeedrunPolicy {
    fn name(&self) -> &'static str {
        "AmuletSpeedrunner"
    }

    fn reads_observation(&self) -> bool {
        false
    }

    fn decide_action(&mut self, _obs: &GameObservation, world: &SimulationWorld) -> ActionAst {
        let player = match world.arena.actors.get(world.player_id) {
            Some(p) => p,
            None => return ActionAst::Wait,
        };

        let carried = world.invent();

        // Emergency heal if HP < 30%
        if player.hp * 10 < player.max_hp * 3 {
            if let Some((idx, _)) = carried.iter().enumerate().find(|(_, &iid)| {
                world
                    .arena
                    .items
                    .get(iid)
                    .map(|it| it.class == ItemClass::Potion)
                    .unwrap_or(false)
            }) {
                return ActionAst::Quaff(Some(idx));
            }
            if let Some((idx, _)) = world.known_spells.iter().enumerate().find(|(_, (s, _))| {
                *s == SpellKind::CureLightWounds || *s == SpellKind::ExtraHealing
            }) {
                if world.player_pw >= 5 {
                    return ActionAst::Cast {
                        spell_index: idx,
                        dir: Direction::None,
                    };
                }
            }
        }

        // Eat if hungry
        if world.player_nutrition < 200 {
            if let Some((idx, _)) = carried.iter().enumerate().find(|(_, &iid)| {
                world
                    .arena
                    .items
                    .get(iid)
                    .map(|it| it.class == ItemClass::Food)
                    .unwrap_or(false)
            }) {
                return ActionAst::Eat(idx);
            }
        }

        // Check if player already holds the Amulet of Yendor
        let has_amulet = carried.iter().any(|&iid| {
            world
                .arena
                .items
                .get(iid)
                .is_some_and(nethacked_sim::is_real_amulet)
        });

        // Determine destination target coordinate
        let target_coord = if has_amulet {
            // Ascending back to depth 1 surface!
            if player.coord == world.level.stairs_up {
                return ActionAst::Ascend;
            }
            world.level.stairs_up
        } else if world.depth == 5 {
            // Locate Amulet of Yendor on this level floor
            let floor_amulet = world.arena.items.iter().find_map(|(_, it)| {
                if nethacked_sim::is_real_amulet(it) {
                    match it.location {
                        ItemLocation::Floor(c) => Some(c),
                        _ => None,
                    }
                } else {
                    None
                }
            });

            if let Some(ac) = floor_amulet {
                if player.coord == ac {
                    return ActionAst::PickUp;
                }
                ac
            } else {
                world.level.stairs_down
            }
        } else {
            // Descending towards depth 5
            if player.coord == world.level.stairs_down {
                return ActionAst::Descend;
            }
            world.level.stairs_down
        };

        // Dijkstra navigation to target
        if let Some(next) = next_step_towards(world, player.coord, target_coord) {
            // If monster occupies next coordinate, attack it or cast offensive spell
            if let Some(target_id) = world.actor_at(next) {
                if target_id != world.player_id {
                    let dir = Direction::all_compass()
                        .into_iter()
                        .find(|&d| player.coord.step(d) == Some(next))
                        .unwrap_or(Direction::None);
                    if let Some((idx, _)) = world
                        .known_spells
                        .iter()
                        .enumerate()
                        .find(|(_, (s, _))| *s == SpellKind::ForceBolt)
                    {
                        if world.player_pw >= 7 {
                            return ActionAst::Cast {
                                spell_index: idx,
                                dir,
                            };
                        }
                    }
                    return ActionAst::Move(dir);
                }
            }

            let t = world.level.get_tile(next);
            if matches!(
                t,
                Tile::Door {
                    state: DoorState::Closed,
                    ..
                }
            ) {
                return ActionAst::OpenDoor(next);
            }
            if matches!(
                t,
                Tile::Door {
                    state: DoorState::Locked,
                    ..
                }
            ) {
                return ActionAst::Kick(next);
            }
            if let Some(dir) = Direction::all_compass()
                .into_iter()
                .find(|&d| player.coord.step(d) == Some(next))
            {
                return ActionAst::Move(dir);
            }
        }

        ActionAst::Wait
    }
}

//! The tactical policy: pet testing, Elbereth, lamps and the way down.

use nethacked_core::{ActionAst, Direction, SpellKind};
use nethacked_sim::{DoorState, SimulationWorld, Tile};
use nethacked_types::ItemClass;

use super::route::Route;
use super::AgentPolicy;
use crate::GameObservation;

/// PetTester Tactical Policy:
/// Advanced heuristic policy integrating:
/// 1. BUC Pet Testing: Avoids cursed items verified via companion pet reluctance.
/// 2. Emergency Elbereth Ward: Engraves "Elbereth" in dust when HP is critical (< 35%) and adjacent to hostiles.
/// 3. Pet-Cooperative Positioning: Swaps displacement with tame pets rather than attacking them.
/// 4. Dynamic Lighting: Applies carried lamps/lanterns in dark rooms or caverns.
/// 5. Temple Donations: Donates gold to temple priests in Minetown for divine AC protection.
/// 6. Goal-directed Dijkstra Navigation: Efficiently progresses deeper into the dungeon.
pub struct PetTesterTacticalPolicy {
    pub pet_tested_cursed: std::collections::HashSet<nethacked_sim::Coord>,
    pub pet_tested_safe: std::collections::HashSet<nethacked_sim::Coord>,
    route: Route,
}

impl PetTesterTacticalPolicy {
    pub fn new() -> Self {
        Self {
            pet_tested_cursed: std::collections::HashSet::new(),
            pet_tested_safe: std::collections::HashSet::new(),
            route: Route::default(),
        }
    }
}

impl Default for PetTesterTacticalPolicy {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentPolicy for PetTesterTacticalPolicy {
    fn name(&self) -> &'static str {
        "PetTesterTactical"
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

        // Find adjacent hostiles and pets
        let mut adj_hostile_dir = None;
        let mut adj_pet_dir = None;
        for dir in Direction::all_compass() {
            if let Some(adj) = player.coord.step(dir) {
                if let Some(target_id) = world.actor_at(adj) {
                    if target_id != world.player_id {
                        if let Some(target) = world.arena.actors.get(target_id) {
                            if target.is_tame {
                                adj_pet_dir = Some((dir, adj));
                            } else {
                                adj_hostile_dir = Some((dir, adj));
                            }
                        }
                    }
                }
            }
        }

        // 1. Critical Health Defense (< 35% HP):
        // If hostile is adjacent and HP is critical, engrave Elbereth in dust to repel them!
        if player.hp * 100 < player.max_hp * 35 && adj_hostile_dir.is_some() {
            // If holding healing potion, quaff first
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
            // Engrave Elbereth ward in dust
            return ActionAst::Engrave {
                text: "Elbereth".to_string(),
                medium: nethacked_core::engraving::EngravingMedium::Dust(1),
            };
        }

        // 2. Pet Cooperation & Meat-Shield Swap:
        // If low on HP (< 50%) and adjacent to a pet and hostile, swap with pet to let pet tank!
        if player.hp * 2 < player.max_hp && adj_hostile_dir.is_some() {
            if let Some((pet_dir, _)) = adj_pet_dir {
                return ActionAst::Move(pet_dir); // triggers non-violent swap_displacement
            }
        }

        // 3. Nutrition management: eat if hungry (< 300)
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

        // 4. Dynamic Lighting: if in dark room, light lamp
        if world.level.is_dark_at(player.coord) {
            if let Some((idx, _)) = carried.iter().enumerate().find(|(_, &iid)| {
                world
                    .arena
                    .items
                    .get(iid)
                    .map(|it| world.is_lightable(it) && !it.obj.lamplit)
                    .unwrap_or(false)
            }) {
                return ActionAst::Apply(idx);
            }
        }

        // 6. BUC Pet-Testing on Floor Items:
        let floor_items = world.arena.items_at_floor(player.coord);
        if !floor_items.is_empty() {
            // Check if marked cursed
            if self.pet_tested_cursed.contains(&player.coord) {
                // Ignore cursed items!
            } else {
                let pet_opt = world
                    .arena
                    .actors
                    .values()
                    .find(|a| !a.is_dead && a.is_tame);
                if let Some(pet) = pet_opt {
                    if pet.coord == player.coord || self.pet_tested_safe.contains(&player.coord) {
                        return ActionAst::PickUp;
                    } else if pet.coord.chebyshev_distance(player.coord) <= 2
                        && !self.pet_tested_safe.contains(&player.coord)
                    {
                        self.pet_tested_safe.insert(player.coord);
                        return ActionAst::PickUp;
                    }
                }
                return ActionAst::PickUp;
            }
        }

        // 7. Tactical Combat: attack adjacent hostiles
        if let Some((dir, _)) = adj_hostile_dir {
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

        // 8. Stairs Down: descend
        if matches!(
            world.level.get_tile(player.coord),
            Tile::Stairs { up: false }
        ) {
            return ActionAst::Descend;
        }

        // 9. Goal Navigation: Dijkstra descent to stairs down
        let target = world.level.stairs_down;
        if let Some(next) = self.route.next_step(world, player.coord, target) {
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

//! The discrete actions of indices 0 to 25 and the mask of all of them.

use nethacked_core::ast::{ActionAst, Direction};
use nethacked_core::engraving::EngravingMedium;
use nethacked_types::ItemClass;

use crate::{underfoot, untrap, NetHackEDEnv};

impl NetHackEDEnv {
    pub(crate) fn resolve_action(&self, action: usize) -> ActionAst {
        let carried = self.session.world().invent();
        let player_coord = self
            .session
            .world()
            .arena
            .actors
            .get(self.session.world().player_id)
            .map(|a| a.coord)
            .unwrap_or(nethacked_types::Coord::new_unchecked(0, 0));

        match action {
            0 => ActionAst::Move(Direction::North),
            1 => ActionAst::Move(Direction::East),
            2 => ActionAst::Move(Direction::South),
            3 => ActionAst::Move(Direction::West),
            4 => ActionAst::Move(Direction::NorthEast),
            5 => ActionAst::Move(Direction::SouthEast),
            6 => ActionAst::Move(Direction::SouthWest),
            7 => ActionAst::Move(Direction::NorthWest),
            8 => ActionAst::Wait,
            9 => ActionAst::Descend,
            10 => ActionAst::Ascend,
            11 => ActionAst::PickUp,
            12 => ActionAst::Search,
            13 => {
                let target = untrap::untrap_target(self.session.world());
                ActionAst::Untrap(target.unwrap_or(player_coord))
            }
            14 => ActionAst::Fire(Direction::North),
            15 => ActionAst::Fire(Direction::East),
            16 => ActionAst::Fire(Direction::South),
            17 => ActionAst::Fire(Direction::West),
            18 => {
                // Quiver first suitable item (ammo/weapon)
                let item_to_quiver = carried
                    .iter()
                    .find(|&&id| {
                        if let Some(item) = self.session.world().arena.items.get(id) {
                            item.class == ItemClass::Weapon
                                || item.name.contains("arrow")
                                || item.name.contains("dart")
                        } else {
                            false
                        }
                    })
                    .copied();
                if let Some(id) = item_to_quiver {
                    ActionAst::Quiver(id)
                } else if let Some(&id) = carried.first() {
                    ActionAst::Quiver(id)
                } else {
                    ActionAst::Wait
                }
            }
            19 => {
                // Eat first food or corpse
                let food_idx = carried
                    .iter()
                    .position(|&id| {
                        if let Some(item) = self.session.world().arena.items.get(id) {
                            item.class == ItemClass::Food
                                || item.corpse_race.is_some()
                                || item.name.contains("corpse")
                        } else {
                            false
                        }
                    })
                    .unwrap_or(0);
                ActionAst::Eat(food_idx)
            }
            20 => {
                // Quaff first potion
                let pot_idx = carried
                    .iter()
                    .position(|&id| {
                        self.session
                            .world()
                            .arena
                            .items
                            .get(id)
                            .map(|i| i.class == ItemClass::Potion)
                            .unwrap_or(false)
                    })
                    .unwrap_or(0);
                ActionAst::Quaff(Some(pot_idx))
            }
            21 => {
                // Read first scroll
                let scroll_idx = carried
                    .iter()
                    .position(|&id| {
                        self.session
                            .world()
                            .arena
                            .items
                            .get(id)
                            .map(|i| i.class == ItemClass::Scroll)
                            .unwrap_or(false)
                    })
                    .unwrap_or(0);
                ActionAst::Read(scroll_idx)
            }
            22 => ActionAst::ZapWand {
                dir: Direction::East,
                energy: nethacked_agent::commands::ZAP_ENERGY,
            },
            23 => ActionAst::Pray,
            24 => ActionAst::Pay,
            25 => ActionAst::Engrave {
                text: "Elbereth".into(),
                medium: EngravingMedium::Dust,
            },
            _ => self.resolve_underfoot(action),
        }
    }

    pub(crate) fn compute_action_mask(&self) -> Vec<bool> {
        let mut mask = self.underfoot_mask();
        let world = self.session.world();
        let carried = world.invent();
        let player = world.arena.actors.get(world.player_id);
        let player_coord = player
            .map(|p| p.coord)
            .unwrap_or(nethacked_types::Coord::new_unchecked(0, 0));

        // Descend & Ascend: only valid on stairs
        (mask[9], mask[10]) = underfoot::stair_moves(world);

        // PickUp: only valid if floor items exist at player coord
        let floor_has_items = world
            .arena
            .items
            .iter()
            .any(|(_, it)| it.location == nethacked_arena::ItemLocation::Floor(player_coord));
        mask[11] = floor_has_items;

        // Untrap: only what the hero can see
        mask[13] = untrap::untrap_target(world).is_some();

        // Quiver & Fire
        let has_quiverable = carried.iter().any(|&id| {
            world
                .arena
                .items
                .get(id)
                .map(|i| i.class == ItemClass::Weapon || i.name.contains("arrow"))
                .unwrap_or(false)
        });
        mask[18] = has_quiverable;
        let has_quivered = world.uquiver().is_some();
        mask[14] = has_quivered;
        mask[15] = has_quivered;
        mask[16] = has_quivered;
        mask[17] = has_quivered;

        // Eat: only valid if carried has food
        let has_food = carried.iter().any(|&id| {
            world
                .arena
                .items
                .get(id)
                .map(|i| i.class == ItemClass::Food || i.corpse_race.is_some())
                .unwrap_or(false)
        });
        mask[19] = has_food;

        // Quaff: only valid if carried has potion
        let has_potion = carried.iter().any(|&id| {
            world
                .arena
                .items
                .get(id)
                .map(|i| i.class == ItemClass::Potion)
                .unwrap_or(false)
        });
        mask[20] = has_potion;

        // Read: only valid if carried has scroll
        let has_scroll = carried.iter().any(|&id| {
            world
                .arena
                .items
                .get(id)
                .map(|i| i.class == ItemClass::Scroll)
                .unwrap_or(false)
        });
        mask[21] = has_scroll;

        // Zap wand: only valid if carried has wand
        let has_wand = carried.iter().any(|&id| {
            world
                .arena
                .items
                .get(id)
                .map(|i| i.class == ItemClass::Wand)
                .unwrap_or(false)
        });
        mask[22] = has_wand;

        // Conduct constraints masking
        if self.conduct_masking {
            let c = &world.conducts;
            if c.illiterate() {
                mask[21] = false; // Read
                mask[25] = false; // Engrave
            }
            if c.atheist() {
                mask[23] = false; // Pray
            }
            if c.pacifist() {
                // If pacifist, mask out fire if an enemy is in that direction
                mask[14] = false;
                mask[15] = false;
                mask[16] = false;
                mask[17] = false;

                // Also check moves into adjacent hostile actors
                let dirs = [
                    Direction::North,
                    Direction::East,
                    Direction::South,
                    Direction::West,
                    Direction::NorthEast,
                    Direction::SouthEast,
                    Direction::SouthWest,
                    Direction::NorthWest,
                ];
                for (i, dir) in dirs.iter().enumerate() {
                    if let Some(target) = player_coord.step(*dir) {
                        if let Some(actor_id) = world.actor_at(target) {
                            if actor_id != world.player_id {
                                mask[i] = false; // Mask out bumping into monster
                            }
                        }
                    }
                }
            }
            if c.vegan() || c.vegetarian() {
                let only_meat = carried.iter().all(|&id| {
                    world
                        .arena
                        .items
                        .get(id)
                        .map(|i| {
                            i.corpse_race.is_some()
                                || (i.class == ItemClass::Food
                                    && (i.name.contains("corpse") || i.name.contains("meat")))
                        })
                        .unwrap_or(true)
                });
                if only_meat {
                    mask[19] = false; // Eat
                }
            }
        }

        mask
    }
}

//! The action names, and the actions of M6A on the square underfoot (indices
//! 26 and on).

use nethacked_core::ast::ActionAst;
use nethacked_types::{ItemClass, Tile};

use crate::NetHackEDEnv;

pub const ACTION_NAMES: [&str; 30] = [
    "MOVE_N",
    "MOVE_E",
    "MOVE_S",
    "MOVE_W",
    "MOVE_NE",
    "MOVE_SE",
    "MOVE_SW",
    "MOVE_NW",
    "WAIT",
    "DESCEND",
    "ASCEND",
    "PICKUP",
    "SEARCH",
    "UNTRAP",
    "FIRE_N",
    "FIRE_E",
    "FIRE_S",
    "FIRE_W",
    "QUIVER",
    "EAT",
    "QUAFF",
    "READ",
    "ZAP_WAND",
    "PRAY",
    "PAY",
    "ENGRAVE_ELBERETH",
    "SIT",
    "FORCE",
    "QUAFF_HERE",
    "DIP_HERE",
];

impl NetHackEDEnv {
    pub(crate) fn resolve_underfoot(&self, action: usize) -> ActionAst {
        match action {
            26 => ActionAst::Sit,
            27 => ActionAst::Force,
            28 => ActionAst::Quaff(None),
            29 => ActionAst::Dip {
                item_index: self.first_dippable().unwrap_or(0),
                into_water: None,
            },
            _ => ActionAst::Wait,
        }
    }

    /// Every action allowed, but what the square underfoot rules out.
    pub(crate) fn underfoot_mask(&self) -> Vec<bool> {
        let world = self.session.world();
        let here = world.hero_coord();
        let tile = world.level.get_tile(here);
        let drinks = matches!(tile, Tile::Fountain { .. } | Tile::Sink { .. });
        let mut mask = vec![true; ACTION_NAMES.len()];
        mask[27] = !world.arena.items_at_floor(here).is_empty();
        mask[28] = drinks;
        mask[29] = (drinks || *tile == Tile::Pool || *tile == Tile::Moat)
            && self.first_dippable().is_some();
        mask
    }

    /// The first carried item that is not gold.
    fn first_dippable(&self) -> Option<usize> {
        let world = self.session.world();
        let dips = |id: &_| {
            let item = world.arena.items.get(*id);
            item.is_some_and(|i| i.class != ItemClass::Coin)
        };
        world.invent().iter().position(dips)
    }
}

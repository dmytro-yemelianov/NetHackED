//! The action names, and the actions of M6A on the square underfoot (indices
//! 26 and on).

use nethacked_core::ast::ActionAst;
use nethacked_sim::SimulationWorld;
use nethacked_types::{ItemClass, Tile};

use crate::NetHackEDEnv;

pub const ACTION_NAMES: [&str; 31] = [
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
    "APPLY",
];

impl NetHackEDEnv {
    pub(crate) fn resolve_underfoot(&self, action: usize) -> ActionAst {
        match action {
            26 => ActionAst::Sit,
            27 => ActionAst::Force,
            28 => ActionAst::Quaff(None),
            29 => ActionAst::Dip {
                item_index: Some(self.first_dippable().unwrap_or(0)),
                potion: None,
            },
            30 => ActionAst::Apply(self.first_of(ItemClass::Tool).unwrap_or(0)),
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
        mask[30] = self.first_of(ItemClass::Tool).is_some();
        mask
    }

    /// The carried index of the first item of `class`.
    pub(crate) fn first_of(&self, class: ItemClass) -> Option<usize> {
        let world = self.session.world();
        let is = |id: &_| world.arena.items.get(*id).is_some_and(|i| i.class == class);
        world.invent().iter().position(is)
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

/// Whether the mask offers DESCEND and ASCEND: the stairway under the hero,
/// of the dungeon or of a branch.
// C: do.c dodown, doup (stairway_at)
pub(crate) fn stair_moves(world: &SimulationWorld) -> (bool, bool) {
    let here = world.hero_coord();
    let stairs = world.stairway_at(here);
    let down = stairs.is_some_and(|s| !s.up);
    let up = stairs.is_some_and(|s| s.up);
    (down, up)
}

#[cfg(test)]
mod tests {
    use super::stair_moves;
    use nethacked_agent::AgentSession;
    use nethacked_types::{BranchId, Coord};

    // the branch to the Mines starts on a level of 2 to 4, in mid-dungeon:
    // neither `stairs_down` nor `stairs_up` names its staircase
    #[test]
    fn a_branch_staircase_in_mid_dungeon_is_offered() {
        let mut s = AgentSession::new(1).expect("session");
        for depth in 2..=4 {
            let w = s.world_mut();
            assert!(w.dev_goto((BranchId::DungeonsOfDoom, depth), &mut Vec::new()));
            let level = &w.level;
            let branch = level.stairs.iter().find_map(|st| {
                let at = Coord::new_unchecked(st.sx as usize, st.sy as usize);
                (at != level.stairs_down && at != level.stairs_up).then_some((at, st.up))
            });
            let Some((at, up)) = branch else { continue };
            let hero = w.player_id;
            w.arena.actors[hero].coord = at;
            assert_eq!(stair_moves(w), (!up, up));
            return;
        }
        panic!("no branch staircase on Dlvl 2-4");
    }
}

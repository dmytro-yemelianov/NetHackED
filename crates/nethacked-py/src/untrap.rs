//! What UNTRAP aims at: only what the hero can see, so that the action mask
//! tells of no trap she has not found.

use nethacked_sim::{ItemKindId, SimulationWorld};
use nethacked_types::{Coord, DoorState, Tile};

/// The square to untrap: a seen trap beside or under her, else her own
/// square with a box on it, else a shut door beside her.
// C: trap.c untrap
pub(crate) fn untrap_target(world: &SimulationWorld) -> Option<Coord> {
    let here = world.hero_coord();
    let seen = |c: &Coord| world.level.traps.get(c).is_some_and(|t| t.tseen);
    let shut = |c: &Coord| {
        let tile = world.level.get_tile(*c);
        matches!(
            tile,
            Tile::Door {
                state: DoorState::Closed | DoorState::Locked,
                ..
            }
        )
    };
    let boxed = world.arena.items_at_floor(here).into_iter().any(|id| {
        matches!(
            world.otyp(id),
            Some(ItemKindId::LARGE_BOX | ItemKindId::CHEST)
        )
    });
    let beside = here.neighbors();
    beside
        .into_iter()
        .find(seen)
        .or_else(|| (seen(&here) || boxed).then_some(here))
        .or_else(|| here.neighbors().into_iter().find(shut))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_agent::AgentSession;
    use serde_json::{json, Value};

    /// The target on a bare floor, with `terrain` laid around the hero.
    fn target(terrain: Value) -> (Option<Coord>, Coord) {
        let mut s = AgentSession::new(42).unwrap();
        s.set_dev(true);
        let w = s.world_mut();
        let here = w.hero_coord();
        w.level.traps.clear();
        for c in here.neighbors().into_iter().chain([here]) {
            w.level.set_tile(c, Tile::Room);
        }
        s.stage(&json!({ "terrain": terrain }).to_string()).unwrap();
        (untrap_target(s.world()), s.world().hero_coord())
    }

    #[test]
    fn an_unseen_trap_is_no_target() {
        assert_eq!(target(json!([])).0, None);
        for dx in [0, 1] {
            let hole = json!([{"kind": "hole", "dx": dx}]);
            assert_eq!(target(hole).0, None, "dx {dx}");
        }
    }

    #[test]
    fn a_seen_trap_a_box_and_a_shut_door_are() {
        for dx in [0, 1] {
            let (at, here) = target(json!([{"kind": "hole", "dx": dx, "seen": true}]));
            assert_eq!(at.map(|c| (c.x, c.y)), Some((here.x + dx, here.y)));
        }
        let (at, here) = target(json!([{"kind": "box"}]));
        assert_eq!(at, Some(here));
        let (at, here) = target(json!([{"kind": "locked_door", "dx": 1}]));
        assert_eq!(at.map(|c| (c.x, c.y)), Some((here.x + 1, here.y)));
        // an unseen trap on the box's square changes nothing
        let (at, here) = target(json!([{"kind": "box"}, {"kind": "hole", "dx": -1}]));
        assert_eq!(at, Some(here));
    }
}

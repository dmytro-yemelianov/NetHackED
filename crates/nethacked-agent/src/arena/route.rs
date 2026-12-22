//! A bot's way to a target. The distance field is kept from step to step: the
//! target seldom moves and the terrain seldom changes.

use nethacked_core::pathfinding::DijkstraField;
use nethacked_dungeon::Squares;
use nethacked_sim::{Coord, SimulationWorld, Tile};
use nethacked_types::{COLNO, ROWNO};

/// What the field is computed from: the target, the squares a bot walks on
/// (closed and locked doors too: it opens or kicks them) and those with an
/// intact door, which are all `SimulationWorld::can_step` asks about.
#[derive(Debug, PartialEq, Eq)]
struct Ground {
    target: Coord,
    passable: Squares,
    doorways: Squares,
}

impl Ground {
    fn of(world: &SimulationWorld, target: Coord) -> Self {
        let (mut passable, mut doorways) = (Squares::default(), Squares::default());
        for x in 0..COLNO {
            for y in 0..ROWNO {
                let c = Coord::new_unchecked(x, y);
                let tile = world.level.get_tile(c);
                if tile.is_passable() || matches!(tile, Tile::Door { .. }) {
                    passable.insert(c);
                }
                if tile.has_intact_door() {
                    doorways.insert(c);
                }
            }
        }
        Self {
            target,
            passable,
            doorways,
        }
    }
}

/// The last distance field of a bot.
#[derive(Debug, Default)]
pub(super) struct Route(Option<(Ground, DijkstraField)>);

impl Route {
    /// The next cell from `from` towards `target`; no step breaks the door
    /// rule the monsters use. C: hack.c test_move, mon.c mfndpos.
    pub(super) fn next_step(
        &mut self,
        world: &SimulationWorld,
        from: Coord,
        target: Coord,
    ) -> Option<Coord> {
        let ground = Ground::of(world, target);
        if self.0.as_ref().is_none_or(|(kept, _)| *kept != ground) {
            let field = DijkstraField::compute_with_edges(
                target,
                |c| ground.passable.contains(c),
                |a, b| world.can_step(a, b),
            );
            self.0 = Some((ground, field));
        }
        let (_, field) = self.0.as_ref()?;
        field.steepest_descent_by(from, |a, b| world.can_step(a, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_types::DoorState;

    /// A kept field gives the step a fresh one gives, after the target or a
    /// door has changed.
    #[test]
    fn a_kept_route_is_the_fresh_one() {
        let mut world = SimulationWorld::new_with_character(5, Default::default());
        let hero = world.arena.actors[world.player_id].coord;
        let mut kept = Route::default();
        let mut check = |world: &SimulationWorld, target| {
            let fresh = Route::default().next_step(world, hero, target);
            assert_eq!(kept.next_step(world, hero, target), fresh);
        };
        let (down, up) = (world.level.stairs_down, world.level.stairs_up);
        check(&world, down);
        check(&world, up);
        check(&world, down);
        for dir in nethacked_core::Direction::all_compass() {
            let Some(next) = hero.step(dir) else { continue };
            for tile in [
                Tile::Wall { horizontal: true },
                Tile::Door {
                    state: DoorState::Closed,
                    trapped: false,
                },
                Tile::Room,
            ] {
                world.level.set_tile(next, tile);
                check(&world, down);
            }
        }
    }
}

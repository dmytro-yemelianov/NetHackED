//! A bot's way to a target. The distance field is kept from step to step: the
//! target seldom moves and the terrain seldom changes. A step the engine
//! refused without taking time (a boulder that does not move, a hole the bot
//! says no to) is not offered again for a while.

use nethacked_core::pathfinding::DijkstraField;
use nethacked_dungeon::Squares;
use nethacked_sim::{Coord, SimulationWorld, Tile};
use nethacked_types::{BranchId, COLNO, ROWNO};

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

/// The turns until a bot tries a refused step again.
const RETRY: u64 = 50;

/// A step offered: when, from where and to where.
#[derive(Debug, Clone, Copy)]
struct Offer {
    /// The turn and the hero's energy: both stand still after a refusal.
    clock: (u64, u32),
    from: Coord,
    to: Coord,
}

/// The last distance field of a bot and what it has been refused.
#[derive(Debug, Default)]
pub(super) struct Route {
    kept: Option<(Ground, DijkstraField)>,
    level: Option<(BranchId, usize)>,
    offer: Option<Offer>,
    /// Squares of this level not to step to, each until a turn.
    barred: Vec<(Coord, u64)>,
}

impl Route {
    /// The next cell from `from` towards `target`; no step breaks the door
    /// rule the monsters use. C: hack.c test_move, mon.c mfndpos.
    pub(super) fn next_step(
        &mut self,
        world: &SimulationWorld,
        from: Coord,
        target: Coord,
    ) -> Option<Coord> {
        let clock = (world.scheduler.turn, world.scheduler.hero_energy);
        self.bar_refused(world, from, clock);
        let mut ground = Ground::of(world, target);
        for &(c, _) in &self.barred {
            ground.passable.remove(c);
        }
        if self.kept.as_ref().is_none_or(|(of, _)| *of != ground) {
            let field = DijkstraField::compute_with_edges(
                target,
                |c| ground.passable.contains(c),
                |a, b| world.can_step(a, b),
            );
            self.kept = Some((ground, field));
        }
        let (_, field) = self.kept.as_ref()?;
        let barred = |c: Coord| self.barred.iter().any(|&(b, _)| b == c);
        // the target may be barred too: the field starts there
        let step = field.steepest_descent_by(from, |a, b| world.can_step(a, b) && !barred(b));
        self.offer = step.map(|to| Offer { clock, from, to });
        step
    }

    /// Bars the square of the last offer if the clock and the hero have not
    /// moved since, and drops the bars that have run out.
    fn bar_refused(&mut self, world: &SimulationWorld, from: Coord, clock: (u64, u32)) {
        let level = Some((world.current_branch, world.depth));
        if self.level != level {
            self.level = level;
            self.offer = None;
            self.barred.clear();
        }
        self.barred.retain(|&(_, until)| until > clock.0);
        let offer = self.offer.take();
        if let Some(offer) = offer.filter(|o| o.clock == clock && o.from == from) {
            self.barred.push((offer.to, clock.0 + RETRY));
        }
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
        let mut check = |world: &mut SimulationWorld, target| {
            world.scheduler.turn += 1; // time passes: nothing was refused
            let fresh = Route::default().next_step(world, hero, target);
            assert_eq!(kept.next_step(world, hero, target), fresh);
        };
        let (down, up) = (world.level.stairs_down, world.level.stairs_up);
        check(&mut world, down);
        check(&mut world, up);
        check(&mut world, down);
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
                check(&mut world, down);
            }
        }
    }

    /// A step that took no time is not offered again until `RETRY` turns on.
    #[test]
    fn a_refused_step_is_not_offered_again() {
        let mut world = SimulationWorld::new_with_character(5, Default::default());
        let hero = world.arena.actors[world.player_id].coord;
        let target = world.level.stairs_down;
        let mut route = Route::default();
        let first = route.next_step(&world, hero, target).expect("a way down");
        assert_ne!(route.next_step(&world, hero, target), Some(first));
        world.scheduler.turn += RETRY;
        assert_eq!(route.next_step(&world, hero, target), Some(first));
    }
}

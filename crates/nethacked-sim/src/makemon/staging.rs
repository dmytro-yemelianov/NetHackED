//! Monsters put on the map by tests and by the staging of the agent's scenes.
//! The game makes its own with [`SimulationWorld::makemon`].

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId;
use nethacked_types::Coord;

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// For tests and staging only: a monster called `name` at or near
    /// `preferred`, on a passable, unoccupied, non-stairs tile (searching
    /// outward up to radius 3 in row-major ring order), without C's number,
    /// disguise, company or belongings. `None` if no spot or genocided.
    pub fn spawn_monster_by_name(&mut self, name: &str, preferred: Coord) -> Option<ActorId> {
        if self.actor_is_genocided(name) {
            return None;
        }
        let rules = Arc::clone(&self.ruleset);
        let def = rules.monster(name)?;
        let free = |c: &Coord| {
            self.level.is_passable(*c)
                && *c != self.level.stairs_up
                && *c != self.level.stairs_down
                && self.actor_at(*c).is_none()
        };
        let at = (0..=3).flat_map(|r| ring(preferred, r)).find(free)?;
        Some(self.stage_monster(def, at))
    }

    /// For tests and staging only: [`Self::spawn_monster_by_name`] of a
    /// species of C.
    pub fn spawn_monster_near(
        &mut self,
        species: MonsterSpeciesId,
        preferred: Coord,
    ) -> Option<ActorId> {
        let rules = Arc::clone(&self.ruleset);
        self.spawn_monster_by_name(&rules.monster_by_id(species)?.name, preferred)
    }

    /// The bare record of `def` at `at`: its hit points, sex and attitude.
    fn stage_monster(&mut self, def: &MonsterDef, at: Coord) -> ActorId {
        let rules = Arc::clone(&self.ruleset);
        let context = self.monster_spawn_context();
        let mut rec = rules.create_monster_record_from_def(def, at, context, &mut self.rng);
        rec.is_peaceful = match def.id {
            Some(_) => self.peace_minded(def),
            None => def.peaceful_by_default,
        };
        self.set_monster_malign(&mut rec, def);
        self.arena.spawn_actor(rec)
    }
}

/// The squares of the map `radius` away from `center`, row by row.
fn ring(center: Coord, radius: isize) -> impl Iterator<Item = Coord> {
    let square = (-radius..=radius).flat_map(move |dy| (-radius..=radius).map(move |dx| (dx, dy)));
    let edge = square.filter(move |(dx, dy)| dx.abs().max(dy.abs()) == radius);
    edge.filter_map(move |(dx, dy)| {
        let x = center.x.checked_add_signed(dx)?;
        Coord::new(x, center.y.checked_add_signed(dy)?)
    })
}

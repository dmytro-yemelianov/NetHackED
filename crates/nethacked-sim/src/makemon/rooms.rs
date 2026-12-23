//! The monsters a new level is made with (C sp_lev.c `create_monster`).

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// The species a quest names (`get_role_quest_config`, C role.c
    /// `urole[]`), also for its nemesis's death in combat.
    pub(crate) fn species_named(&self, name: &str) -> Option<Mndx> {
        let def = self.ruleset.monster(name)?;
        self.ruleset
            .monsters
            .iter()
            .position(|d| d.id == def.id && d.name == def.name)
    }

    /// The engine's own population of a level with no rooms of C: a monster
    /// in the middle of every room but the first, by turns the second and the
    /// first of `by_turns` (the scripts of these levels are M6b).
    pub(crate) fn inhabit_rooms(&mut self, by_turns: [M; 2], events: &mut Vec<GameEvent>) {
        let centers: Vec<Coord> = self.level.rooms.iter().map(|r| r.center()).collect();
        for (i, &center) in centers.iter().enumerate().skip(1) {
            self.create_species(by_turns[i % 2], center, events);
        }
    }

    /// The old makers' part of C `create_monster(m, croom)` (sp_lev.c): a `species` that a level's
    /// script puts at `at`, or next to it when the square is taken. The
    /// engine's layouts name the middle of a room, which may also be rock or
    /// hold the stairs.
    // not modelled: what a script says of it: asleep, its name, its things (M6b)
    // stands in for C's `des.monster` until M6b's levels
    pub(crate) fn place_maker_monster(
        &mut self,
        species: Mndx,
        at: Coord,
        mmflags: MmFlags,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        // not modelled: mk_roamer of a monster whose script gives it an
        // alignment (sp_lev.c:1983-1985), which the engine's layouts do not (M6b)
        let rules = Arc::clone(&self.ruleset);
        let stairs = [self.level.stairs_up, self.level.stairs_down];
        let free = self.level.is_passable(at) && !stairs.contains(&at);
        let at = if free && self.mon_at(at).is_none() {
            at
        } else {
            self.enexto(at, &rules.monsters[species])?
        };
        self.makemon(Some(species), Some(at), mmflags, events)
    }

    /// [`Self::place_maker_monster`] of a species of C.
    pub(crate) fn create_species(
        &mut self,
        species: M,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let species = self.species_index(species)?;
        self.place_maker_monster(species, at, MmFlags::NONE, events)
    }
}

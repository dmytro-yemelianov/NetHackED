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
    /// first of `by_turns` (the scripts of these levels are M6).
    pub(crate) fn inhabit_rooms(&mut self, by_turns: [M; 2], events: &mut Vec<GameEvent>) {
        let centers: Vec<Coord> = self.level.rooms.iter().map(|r| r.center()).collect();
        for (i, &center) in centers.iter().enumerate().skip(1) {
            self.create_species(by_turns[i % 2], center, events);
        }
    }

    /// C `create_monster(m, croom)` (sp_lev.c): a `species` that a level's
    /// script puts at `at`, or next to it when the square is taken. The
    /// engine's layouts name the middle of a room, which may also be rock or
    /// hold the stairs.
    // not modelled: what a script says of it: asleep, its name, its things (M6)
    // C: sp_lev.c create_monster
    pub(crate) fn create_monster(
        &mut self,
        species: Mndx,
        at: Coord,
        mmflags: MmFlags,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        // not modelled: mk_roamer of a monster whose script gives it an
        // alignment (sp_lev.c:1983-1985), which the engine's layouts do not (M6)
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

    /// [`Self::create_monster`] of a species of C.
    pub(crate) fn create_species(
        &mut self,
        species: M,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let species = self.species_index(species)?;
        self.create_monster(species, at, MmFlags::NONE, events)
    }

    /// The peaceful shopkeeper of a shop (C shknam.c `shkinit`).
    // not modelled: C `eshk`, the shopkeeper's name and gold (M5c)
    pub(crate) fn create_shopkeeper(
        &mut self,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let species = self.species_index(M::SHOPKEEPER)?;
        let shk = self.create_monster(species, at, MmFlags::ESHK, events)?;
        let m = &mut self.arena.actors[shk];
        (m.mon.isshk, m.is_peaceful, m.mon.msleeping) = (true, true, false);
        m.mon.eshk = Some(nethacked_arena::Eshk::neweshk(m.mon.m_id)); // C: shknam.c neweshk
        self.set_malign(shk);
        Some(shk)
    }

    /// The peaceful priest of a temple (C priest.c `priestini`).
    // not modelled: C `epri`, the god and the temple of a priest (M5c), and
    // the high priest in the sanctum, whom the engine makes an ordinary one
    pub(crate) fn create_priest(
        &mut self,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let species = self.species_index(M::ALIGNED_CLERIC)?;
        let priest = self.create_monster(species, at, MmFlags::EPRI, events)?;
        let m = &mut self.arena.actors[priest];
        (m.mon.ispriest, m.is_peaceful, m.mon.msleeping) = (true, true, false);
        m.mon.epri = Some(nethacked_arena::Epri::newepri(m.mon.m_id)); // C: priest.c newepri
        self.set_malign(priest);
        Some(priest)
    }
}

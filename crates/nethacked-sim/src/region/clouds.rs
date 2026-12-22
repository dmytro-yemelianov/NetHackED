//! Regions: gas clouds and force fields (region.c), card R1.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_arena::ActorId;
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `any_visible_region`.
    // C: region.c any_visible_region
    // not modelled: all of it (R1)
    pub(crate) fn any_visible_region(&self) -> bool {
        self.entered_stub("any_visible_region");
        false
    }

    /// C `clear_regions`.
    // C: region.c clear_regions
    // not modelled: all of it (R1)
    pub(crate) fn clear_regions(&mut self) {
        self.entered_stub("clear_regions");
    }

    /// C `create_gas_cloud`.
    // C: region.c create_gas_cloud
    // not modelled: all of it (R1)
    pub(crate) fn create_gas_cloud(
        &mut self,
        _at: Coord,
        _cloudsize: i32,
        _damage: i32,
        _events: &mut Vec<GameEvent>,
    ) -> Option<usize> {
        self.entered_stub("create_gas_cloud");
        None
    }

    /// C `in_out_region`.
    // C: region.c in_out_region
    // not modelled: all of it (R1)
    pub(crate) fn in_out_region(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("in_out_region");
        true
    }

    /// C `m_in_out_region`.
    // C: region.c m_in_out_region
    // not modelled: all of it (R1)
    pub(crate) fn m_in_out_region(
        &mut self,
        _mon: ActorId,
        _at: Coord,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("m_in_out_region");
        true
    }

    /// C `phaze_dialogue`.
    // C: timeout.c phaze_dialogue
    // not modelled: all of it (R1)
    pub(crate) fn phaze_dialogue(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("phaze_dialogue");
    }

    /// C `reg_damg`.
    // C: region.c reg_damg
    // not modelled: all of it (R1)
    pub(crate) fn reg_damg(&self, _region: usize) -> i32 {
        self.entered_stub("reg_damg");
        0
    }

    /// C `region_danger`.
    // C: region.c region_danger
    // not modelled: all of it (R1)
    pub(crate) fn region_danger(&self) -> bool {
        self.entered_stub("region_danger");
        false
    }

    /// C `region_dialogue`.
    // C: timeout.c region_dialogue
    // not modelled: all of it (R1)
    pub(crate) fn region_dialogue(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("region_dialogue");
    }

    /// C `run_regions`.
    // C: region.c run_regions
    // not modelled: all of it (R1)
    pub(crate) fn run_regions(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("run_regions");
    }

    /// C `show_region`.
    // C: region.c show_region
    // not modelled: all of it (R1)
    pub(crate) fn show_region(&mut self, _region: usize, _at: Coord) {
        self.entered_stub("show_region");
    }

    /// C `update_monster_region`.
    // C: region.c update_monster_region
    // not modelled: all of it (R1)
    pub(crate) fn update_monster_region(&mut self, _mon: ActorId) {
        self.entered_stub("update_monster_region");
    }

    /// C `update_player_regions`.
    // C: region.c update_player_regions
    // not modelled: all of it (R1)
    pub(crate) fn update_player_regions(&mut self) {
        self.entered_stub("update_player_regions");
    }

    /// C `visible_region_at`.
    // C: region.c visible_region_at
    // not modelled: all of it (R1)
    pub(crate) fn visible_region_at(&self, _at: Coord) -> Option<usize> {
        self.entered_stub("visible_region_at");
        None
    }
}

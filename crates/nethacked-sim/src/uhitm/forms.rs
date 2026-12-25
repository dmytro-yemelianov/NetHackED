//! The blows of a hero who has taken a form, and the blows that need one of them (C uhitm.c).

#![allow(dead_code, clippy::ptr_arg)] // stubs: card H1 removes this as it gives them bodies and callers

use nethacked_arena::ActorId;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `damageum`: a stub for H1.
    // C: uhitm.c damageum
    pub(crate) fn damageum(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("damageum");
        0
    }

    /// C `hitum_cleave`: a stub for H1.
    // C: uhitm.c hitum_cleave
    pub(crate) fn hitum_cleave(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("hitum_cleave");
        false
    }

    /// C `hmon_hitmon_stagger`: a stub for H1.
    // C: uhitm.c hmon_hitmon_stagger
    pub(crate) fn hmon_hitmon_stagger(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("hmon_hitmon_stagger");
    }

    /// C `hmon_hitmon_jousting`: a stub for H1.
    // C: uhitm.c hmon_hitmon_jousting
    pub(crate) fn hmon_hitmon_jousting(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("hmon_hitmon_jousting");
    }

    /// C `hmonas`: a stub for H1.
    // C: uhitm.c hmonas
    pub(crate) fn hmonas(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("hmonas");
        false
    }

    /// C `mon_maybe_unparalyze`: a stub for H1.
    // C: uhitm.c mon_maybe_unparalyze
    pub(crate) fn mon_maybe_unparalyze(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("mon_maybe_unparalyze");
    }

    /// C `shade_miss`: a stub for H1.
    // C: uhitm.c shade_miss
    pub(crate) fn shade_miss(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("shade_miss");
        false
    }

    /// C `steal_it`: a stub for H1.
    // C: uhitm.c steal_it
    pub(crate) fn steal_it(&mut self, _mon: ActorId, _events: &mut Vec<GameEvent>) {
        self.entered_stub("steal_it");
    }
}

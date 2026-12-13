//! The random monster of a turn (C allmain.c).

use nethacked_types::BranchId;

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `maybe_generate_rnd_mon`: one chance in 70 (50 below the Castle)
    /// of a random monster at a random spot out of the hero's sight.
    // not modelled: a demigod's 25 (M7: no `u.uevent.udemigod` yet)
    // C: allmain.c maybe_generate_rnd_mon
    pub(crate) fn maybe_generate_rnd_mon(&mut self, events: &mut Vec<GameEvent>) {
        let deep = matches!(
            self.current_branch,
            BranchId::Gehennom | BranchId::VladsTower | BranchId::WizardsTower
        );
        if self.rn2(if deep { 50 } else { 70 }) == 0 {
            self.makemon(None, None, MmFlags::NOGRP, events);
        }
    }
}

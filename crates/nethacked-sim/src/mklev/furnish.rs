//! Furniture, traps and minerals of a new level, card M1.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `bound_digging`.
    // C: mkmaze.c bound_digging
    // not modelled: all of it (M1)
    pub(crate) fn bound_digging(&mut self) {
        self.entered_stub("bound_digging");
    }

    /// C `feel_location`.
    // C: display.c feel_location
    // not modelled: all of it (M1)
    pub(crate) fn feel_location(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("feel_location");
    }

    /// C `mineralize`.
    // C: mklev.c mineralize
    // not modelled: all of it (M1)
    pub(crate) fn mineralize(
        &mut self,
        _kelp_pool: i32,
        _kelp_moat: i32,
        _goldprob: i32,
        _gemprob: i32,
        _skip_lvl_checks: bool,
    ) {
        self.entered_stub("mineralize");
    }

    /// C `mkaltar`.
    // C: mklev.c mkaltar
    // not modelled: all of it (M1)
    pub(crate) fn mkaltar(&mut self, _croom: usize) {
        self.entered_stub("mkaltar");
    }

    /// C `mkfount`.
    // C: mklev.c mkfount
    // not modelled: all of it (M1)
    pub(crate) fn mkfount(&mut self, _croom: Option<usize>) {
        self.entered_stub("mkfount");
    }

    /// C `mkgrave`.
    // C: mklev.c mkgrave
    // not modelled: all of it (M1)
    pub(crate) fn mkgrave(&mut self, _croom: Option<usize>) {
        self.entered_stub("mkgrave");
    }

    /// C `mksink`.
    // C: mklev.c mksink
    // not modelled: all of it (M1)
    pub(crate) fn mksink(&mut self, _croom: usize) {
        self.entered_stub("mksink");
    }

    /// C `mktrap`.
    // C: mklev.c mktrap
    // not modelled: all of it (M1)
    pub(crate) fn mktrap(
        &mut self,
        _num: i32,
        _mktrapflags: u32,
        _croom: Option<usize>,
        _tm: Option<Coord>,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("mktrap");
    }
}

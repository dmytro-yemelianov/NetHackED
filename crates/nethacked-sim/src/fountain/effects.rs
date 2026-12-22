//! Fountains and sinks (fountain.c), card F1.
#![allow(dead_code)] // no card calls its stubs yet
#![allow(clippy::ptr_arg)] // a stub keeps C's `events` vector for the card that fills it

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_types::Coord;

impl SimulationWorld {
    /// C `breaksink`.
    // C: fountain.c breaksink
    // not modelled: all of it (F1)
    pub(crate) fn breaksink(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("breaksink");
    }

    /// C `dogushforth`.
    // C: fountain.c dogushforth
    // not modelled: all of it (F1)
    pub(crate) fn dogushforth(&mut self, _drinking: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("dogushforth");
    }

    /// C `drinkfountain`.
    // C: fountain.c drinkfountain
    // not modelled: all of it (F1)
    pub(crate) fn drinkfountain(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("drinkfountain");
    }

    /// C `drinksink`.
    // C: fountain.c drinksink
    // not modelled: all of it (F1)
    pub(crate) fn drinksink(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("drinksink");
    }

    /// C `dryup`.
    // C: fountain.c dryup
    // not modelled: all of it (F1)
    pub(crate) fn dryup(&mut self, _at: Coord, _isyou: bool, _events: &mut Vec<GameEvent>) {
        self.entered_stub("dryup");
    }

    /// C `floating_above`.
    // C: fountain.c floating_above
    // not modelled: all of it (F1)
    pub(crate) fn floating_above(&mut self, _what: &str, _events: &mut Vec<GameEvent>) {
        self.entered_stub("floating_above");
    }
}

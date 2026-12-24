//! The hero's change of form (C polyself.c). Ported so far: none; the form's
//! fields are on `Hero`, and the engine's stand-in for reverting is
//! `nethacked_core::polymorph::apply_poly_damage`.

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    /// Back to the hero's own form when the form's hit points run out.
    // C: polyself.c:1367 rehumanize
    // not ported: rehumanize (C1)
    pub(crate) fn rehumanize(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("rehumanize");
    }
}

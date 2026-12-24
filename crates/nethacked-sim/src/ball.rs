//! The hero's ball and chain: C's `u.bc_order` to `u.cglyph`. The things
//! themselves are the worn slots `uball` and `uchain`.

use serde::{Deserialize, Serialize};

use crate::world::SimulationWorld;

/// C `struct you`, the ball and chain of a blind hero (you.h:413-416).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BallChain {
    /// C `u.bc_order`: which lies on top (ball.c bc_order).
    pub bc_order: i32,
    /// C `u.bc_felt`: `BC_BALL` and `BC_CHAIN`, which she feels.
    pub bc_felt: i32,
    /// C `u.bglyph`: the glyph under the ball.
    pub bglyph: i32,
    /// C `u.cglyph`: the glyph under the chain.
    pub cglyph: i32,
}

impl SimulationWorld {
    /// C `Punished`: she wears a ball (youprop.h:77).
    pub fn punished(&self) -> bool {
        self.worn.uball.is_some()
    }
}

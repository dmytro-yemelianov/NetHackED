//! C `nhlsel.c`: the selections of the level files. E1's.

use nethacked_lua::{Error, Lua, Value};

use super::Selection;
use crate::world::SimulationWorld;

/// The selection that is argument `index`, counted from 1.
// C: nhlsel.c l_selection_check
pub fn l_selection_check<'a>(
    _lua: &'a mut Lua<SimulationWorld>,
    _args: &[Value],
    _index: usize,
) -> Result<&'a mut Selection, Error> {
    crate::stubs::entered_stub("l_selection_check");
    Err(Error::msg("selection expected"))
}

/// The value C would push.
// C: nhlsel.c l_selection_push_copy
pub fn l_selection_push_copy(
    _lua: &mut Lua<SimulationWorld>,
    _tmp: &Selection,
) -> Result<Value, Error> {
    crate::stubs::entered_stub("l_selection_push_copy");
    Ok(Value::Nil)
}

// C: nhlsel.c l_selection_register
pub fn l_selection_register(_lua: &mut Lua<SimulationWorld>) -> Result<(), Error> {
    crate::stubs::entered_stub("l_selection_register");
    Ok(())
}

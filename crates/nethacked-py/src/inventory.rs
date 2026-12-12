//! The carried objects of an observation: the rows every client gets, as the
//! hero knows them (`AgentSession::inventory_rows`), never the engine's
//! record of the object (its true name, weight or blessing).

use nethacked_agent::AgentSession;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

/// One dict per carried object: `name` (C `doname`), `letter`, `index` (the
/// pack position an action takes), `class`, `glyph`, and `buc` and
/// `enchantment` only where the hero knows them (else `None`).
pub(crate) fn inventory_list<'py>(
    py: Python<'py>,
    session: &AgentSession,
) -> PyResult<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    for row in session.inventory_rows().iter().filter(|r| !r.heading) {
        let d = PyDict::new(py);
        d.set_item("name", &row.text)?;
        d.set_item("letter", &row.letter)?;
        d.set_item("index", row.index)?;
        d.set_item("class", &row.class)?;
        d.set_item("glyph", &row.glyph)?;
        d.set_item("buc", &row.buc)?;
        d.set_item("enchantment", row.enchantment)?;
        list.append(d)?;
    }
    Ok(list)
}

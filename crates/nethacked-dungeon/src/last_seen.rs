//! What the hero last saw of a square, apart from the monster on it: the part of her memory
//! that a glyph's symbol and colour do not tell. A square out of sight is this, whatever has
//! become of it since.

use nethacked_types::{Alignment, ItemClass, ItemDefinition, TrapType};
use serde::{Deserialize, Serialize};

use crate::SeenState;

/// One square as the hero last saw it (C `levl[x][y].glyph`, `lastseentyp[x][y]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastSeen {
    /// `None` when she only felt or detected what lies there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ground: Option<SeenGround>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trap: Option<TrapType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<SeenObject>,
}

/// The ground and its furniture, or what a mimic there posed as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenGround {
    /// The map symbol (C `cmap::S_*`); a door's tells the way its wall runs.
    pub sym: u32,
    /// The god of an altar, and whether it is a high altar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub altar: Option<(Alignment, bool)>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lit: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub engraving: bool,
}

/// The top object of a square, as far as its look tells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenObject {
    pub definition: Option<ItemDefinition>,
    pub name: String,
    pub class: ItemClass,
    pub shape: SeenShape,
    /// The species of a corpse or a statue: its index in the ruleset's monsters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corpsenm: Option<usize>,
    /// Not seen up close, it looks like any other of its class (C `obj_is_generic`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub generic: bool,
    /// What she knew of its state then.
    #[serde(default, skip_serializing_if = "SeenState::is_plain")]
    pub state: SeenState,
    /// More lies under it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pile: bool,
}

/// The objects that look like a monster, and the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SeenShape {
    Object,
    Corpse,
    Statue { female: bool },
}

//! What light and warning keep of C's globals. The lights themselves are
//! derived from the objects and monsters that shine, not kept in a list.

use nethacked_types::Coord;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Glow {
    /// C `svc.context.warntype.obj`: the `M2_*` kinds a carried artifact
    /// warns of.
    pub warntype_obj: u64,
    /// C `gw.warn_obj_cnt`: the monsters of those kinds last counted.
    pub warn_obj_cnt: i32,
    /// C `gm.mkot_trap_warn_count`: the traps last counted by the Master Key.
    pub mkot_trap_warn_count: i32,
    /// The square a camera flash lights (C's light source with no object).
    pub camera_flash: Option<Coord>,
}

//! C `o_init.c`: the per-game object state at game start and the discovery
//! entry points. The bodies are the `ident` lane's (I1, I2); until then they
//! change nothing.

use nethacked_arena::ItemId;
use nethacked_data::{ItemDef, ItemKindId, WandDir};

use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `objects[otyp].oc_dir == NODIR` of this game (`wand_oc_dir`).
    pub fn wand_is_nodir(&self, def: &ItemDef) -> bool {
        self.wand_oc_dir(def) == Some(WandDir::NoDir)
    }

    /// C `objects[def.otyp].oc_dir` of this game: the wand of nothing's
    /// direction is drawn per game (o_init.c:234, `wan_nothing_dir()`), every
    /// other type has its generated one (`ItemDef.wand_dir`).
    // C: objects.h oc_dir; o_init.c:234
    pub fn wand_oc_dir(&self, def: &ItemDef) -> Option<WandDir> {
        if def.id == Some(ItemKindId::WAN_NOTHING) {
            return Some(match self.wan_nothing_dir() {
                1 => WandDir::NoDir,
                2 => WandDir::Immediate,
                _ => WandDir::Ray,
            });
        }
        def.wand_dir
    }

    /// C `init_objects` (o_init.c:151): the shuffle of looks, the pre-known
    /// names and the gem colors. Not ported yet (I1).
    ///
    /// C runs it before `mklev()` (`newgame`, allmain.c:783 and allmain.c:807);
    /// the engine's first level is made before the world exists, so the call
    /// sits just before the kit, the first point where the world can draw. M6
    /// moves it.
    // C: o_init.c init_objects
    pub(crate) fn init_objects(&mut self) {}

    /// C `observe_object` (objnam.c): the hero sees the object, which may
    /// discover its type. Not ported yet (I2).
    // C: objnam.c observe_object
    pub fn observe_object(&mut self, _id: ItemId) {}

    /// C `discover_object` (o_init.c): the type becomes known and/or
    /// encountered, in the order of discovery. Not ported yet (I2).
    // C: o_init.c discover_object
    pub fn discover_object(
        &mut self,
        _kind: ItemKindId,
        _mark_as_known: bool,
        _mark_as_encountered: bool,
        _credit_hero: bool,
    ) {
    }

    /// C `makeknown(otyp)`: `discover_object(otyp, TRUE, TRUE)`. Not ported yet (I3).
    // C: o_init.c makeknown
    pub fn makeknown(&mut self, _kind: ItemKindId) {}
}

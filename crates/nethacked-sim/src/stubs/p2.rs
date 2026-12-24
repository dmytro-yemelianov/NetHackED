//! The stubs that card P2 of M7 ports (the plan's Stubs table).

use nethacked_arena::ItemId;
use nethacked_types::{Alignment, Coord};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

#[allow(dead_code, clippy::ptr_arg)] // each stub is called by the port of its C caller, and writes lines
impl SimulationWorld {
    // C: pray.c:2652 altar_wrath
    // not ported: altar_wrath (P2)
    pub(crate) fn altar_wrath(&mut self, _at: Coord, _events: &mut Vec<GameEvent>) {
        self.entered_stub("altar_wrath");
    }

    // C: pray.c:704 angrygods
    // not ported: angrygods (P2)
    pub(crate) fn angrygods(&mut self, _resp_god: Alignment, _events: &mut Vec<GameEvent>) {
        self.entered_stub("angrygods");
    }

    // C: artifact.c:478 artifact_origin
    // not ported: artifact_origin (P2)
    pub(crate) fn artifact_origin(
        &mut self,
        _arti: ItemId,
        _aflags: u32,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("artifact_origin");
    }

    // C: pray.c:1501 desecrate_altar
    // not ported: desecrate_altar (P2)
    pub(crate) fn desecrate_altar(
        &mut self,
        _highaltar: bool,
        _altaralign: i8,
        _events: &mut Vec<GameEvent>,
    ) {
        self.entered_stub("desecrate_altar");
    }

    // C: artifact.c:1113 discover_artifact
    // not ported: discover_artifact (P2)
    pub(crate) fn discover_artifact(&mut self, _m: usize, _events: &mut Vec<GameEvent>) {
        self.entered_stub("discover_artifact");
    }

    // C: pray.c:999 give_spell
    // not ported: give_spell (P2)
    pub(crate) fn give_spell(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("give_spell");
    }

    // C: pray.c:1436 gods_upset
    // not ported: gods_upset (P2)
    pub(crate) fn gods_upset(&mut self, _g_align: Alignment, _events: &mut Vec<GameEvent>) {
        self.entered_stub("gods_upset");
    }

    // C: artifact.c:2837 permapoisoned
    // not ported: permapoisoned (P2)
    pub(crate) fn permapoisoned(&self, _obj: ItemId) -> bool {
        self.entered_stub("permapoisoned");
        false
    }

    // C: pickup.c:303 rider_corpse_revival
    // not ported: rider_corpse_revival (P2)
    pub(crate) fn rider_corpse_revival(
        &mut self,
        _obj: ItemId,
        _remotely: bool,
        _events: &mut Vec<GameEvent>,
    ) -> bool {
        self.entered_stub("rider_corpse_revival");
        false
    }

    // C: weapon.c:1414 unrestrict_weapon_skill
    // not ported: unrestrict_weapon_skill (P2)
    pub(crate) fn unrestrict_weapon_skill(&mut self, _skill: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("unrestrict_weapon_skill");
    }
}

//! C trap.c `acid_damage`, which `zhitm` and `zhitu` call for a wielded
//! weapon that a ray of acid strikes.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{DamageType, ItemClass};

use crate::elements::ErodeType;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `EF_GREASE` (obj.h:463): a greased object is checked.
const EF_GREASE: u32 = 0x1;
/// C `EF_VERBOSE` (obj.h:465): extra messages are printed.
const EF_VERBOSE: u32 = 0x4;

impl SimulationWorld {
    /// C `acid_damage(obj)` (trap.c:4618): acid blanks a scroll; anything
    /// else corrodes.
    // C: trap.c acid_damage
    pub(super) fn acid_damage(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let Some(obj) = obj else {
            return;
        };
        let victim = match self.arena.items[obj].location {
            ItemLocation::CarriedBy(a) => Some(a),
            _ => None,
        };
        let hero = victim == Some(self.player_id);
        let vismon = victim.is_some_and(|v| !hero && self.canseemon(&self.arena.actors[v]));
        if hero && self.inventory_resistance_check(DamageType::Acid) != 0 {
            return;
        }
        let item = &self.arena.items[obj];
        if item.obj.greased {
            // not modelled: grease_protect(obj, NULL, victim), trap.c, which
            // no lane ports (reported)
        } else if item.class == ItemClass::Scroll && self.otyp(obj) != Some(K::SCR_BLANK_PAPER) {
            let mail = self.otyp(obj) == Some(K::SCR_MAIL);
            if !mail && !self.blind() && (hero || vismon) {
                let verb = Messages::acid_fade_verb(self.locale);
                let it = self.aobjnam_observe(obj, Some(verb));
                let whose = victim.filter(|_| !hero).map(|v| self.ray_monnam(v));
                say(
                    events,
                    &Messages::acid_fades(whose.as_deref(), &it, self.locale),
                );
            }
            self.set_otyp(obj, K::SCR_BLANK_PAPER);
            self.arena.items[obj].enchantment = 0;
            self.arena.items[obj].obj.dknown = false;
        } else {
            self.erode_obj(
                obj,
                None,
                ErodeType::Corrode,
                EF_GREASE | EF_VERBOSE,
                events,
            );
        }
    }
}

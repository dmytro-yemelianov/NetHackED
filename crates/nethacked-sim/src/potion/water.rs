//! What holy, unholy and plain water do to an object (C `H2Opotion_dip`).

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{DipGlow, Messages};
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::shk::{COST_UNBLSS, COST_UNCURS};
use crate::terrain::damage::ER_NOTHING;
use crate::world::{say, SimulationWorld};

/// What the water does to the object: C's `func`, `glowcolor` and
/// `costchange` (`None` for `COST_alter`, a price that rises).
type Change = (fn(&mut SimulationWorld, ItemId), DipGlow, Option<i32>);

/// How water that is `water` changes an object that is `target`.
fn change_of(water: Buc, target: Buc) -> Option<Change> {
    Some(match (water, target) {
        (Buc::Blessed, Buc::Cursed) => {
            (SimulationWorld::uncurse, DipGlow::Amber, Some(COST_UNCURS))
        }
        (Buc::Blessed, Buc::Uncursed) => (SimulationWorld::bless, DipGlow::LightBlue, None),
        (Buc::Cursed, Buc::Blessed) => {
            (SimulationWorld::unbless, DipGlow::Brown, Some(COST_UNBLSS))
        }
        (Buc::Cursed, Buc::Uncursed) => (SimulationWorld::curse, DipGlow::Black, None),
        _ => return None,
    })
}

impl SimulationWorld {
    /// C `H2Opotion_dip(potion, targobj, useeit, objphrase)`: an object is
    /// dipped into the water `potion`, or a steed's saddle splashed by it.
    /// `useeit`: the hero sees the glow, of which `objphrase` is "Your widget
    /// glows". Whether anything happened.
    // not modelled: hcolor's random color of a hallucinating hero, of the
    // display's draws (M8)
    // C: potion.c H2Opotion_dip
    #[allow(non_snake_case)]
    pub(crate) fn H2Opotion_dip(
        &mut self,
        potion: ItemId,
        targobj: ItemId,
        useeit: bool,
        objphrase: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.otyp(potion) != Some(K::POT_WATER) {
            return false;
        }
        let water = self.arena.items[potion].buc;
        if water == Buc::Uncursed {
            // the carried() check skips a steed's saddle
            return self.is_carried(targobj) && self.dip_into_plain_water(targobj, events);
        }
        let Some((func, glow, costchange)) = change_of(water, self.arena.items[targobj].buc) else {
            return false;
        };
        // feedback before altering the target: the hero has to see the glow
        // for bknown, which distorted perception clears
        if useeit {
            say(
                events,
                &Messages::object_glows(objphrase, glow, self.locale),
            );
            let known = !self.hallucination();
            self.arena.items[targobj].obj.bknown = known;
        } else {
            // didn't see what happened: forget the BUC state unless that of
            // the water is known
            let of = &self.arena.items[potion].obj;
            if !of.bknown || !of.dknown {
                self.arena.items[targobj].obj.bknown = false;
            }
        }
        // potions of water are the only shop goods whose price depends on
        // their curse/bless state
        let unpaid = self.arena.items[targobj].obj.unpaid;
        if unpaid && self.otyp(targobj) == Some(K::POT_WATER) {
            match costchange {
                None => self.alter_cost(targobj, 0),
                Some(cost) => self.costly_alteration(targobj, cost, events),
            }
        }
        self.buc_of_lit(targobj, func, events);
        true
    }

    /// `H2Opotion_dip`'s plain water: C's `gm.mentioned_water` tells whether
    /// the line of a container spoke of water, which makes it known.
    // C: potion.c H2Opotion_dip
    fn dip_into_plain_water(&mut self, targobj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let (er, mentioned) = self.water_damage_dipped(targobj, events);
        if mentioned && !self.hallucination() {
            self.makeknown(K::POT_WATER);
        }
        er != ER_NOTHING
    }
}

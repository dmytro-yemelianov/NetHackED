//! The handler of C's `mhitm_ad_were` (uhitm.c, card W1): a lycanthrope's
//! bite gives the hero lycanthropy.

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mhitm_ad::MhitmData;
use crate::world::{say, SimulationWorld};
use nethacked_arena::ActorId;
use nethacked_i18n::Messages;
use nethacked_types::Attack;

impl SimulationWorld {
    /// C `mhitm_ad_were(magr, mattk, mdef, mhm)`: a plain hit between
    /// monsters or by the hero; on the hero, after the hit message, one bite
    /// in four (C's `rn2(4)` first) infects her unless she has lycanthropy
    /// already, is protected from shape changers, or the attack is negated.
    // C: uhitm.c mhitm_ad_were
    pub fn mhitm_ad_were(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id || mdef != self.player_id {
            // uhitm and mhitm
            self.mhitm_ad_phys(magr, mattk, mdef, mhm, events);
            return;
        }
        // mhitu
        self.handler_hitmsg(magr, mattk, events);
        // not modelled: defends(AD_WERE, uwep), an artifact that wards
        // lycanthropy off (M7)
        if self.rn2(4) == 0
            && self.plight.ulycn.is_none()
            && !self.protection_from_shape_changers()
            && !self.mhitm_mgc_atk_negated(magr, mdef, true, events)
        {
            say(events, Messages::feel_feverish(self.locale)); // C urgent_pline
            self.exercise(Attr::Con, false, events);
            let pa = self.monsndx(magr);
            self.set_ulycn(pa);
            // not modelled: retouch_equipment(2), silver burning a
            // lycanthrope (M7)
        }
    }
}

//! What an artifact confers worn, wielded or carried (C artifact.c
//! `set_artifact_intrinsic`).

use nethacked_arena::ItemId;
use nethacked_data::artifacts::*;
use nethacked_data::{Prop, WornMask};
use nethacked_types::DamageType;

use super::power::Arti;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// The powers that are one extrinsic each.
const PLAIN: [(u64, Prop); 9] = [
    (SPFX_SEARCH, Prop::Searching),
    (SPFX_ESP, Prop::Telepat),
    (SPFX_STLTH, Prop::Stealth),
    (SPFX_REGEN, Prop::Regeneration),
    (SPFX_TCTRL, Prop::TeleportControl),
    (SPFX_EREGEN, Prop::EnergyRegeneration),
    (SPFX_HSPDAM, Prop::HalfSpdam),
    (SPFX_HPHDAM, Prop::HalfPhdam),
    (SPFX_PROTECT, Prop::Protection),
];

/// The resistance an artifact that defends against `dtyp` confers.
fn defn_prop(dtyp: DamageType) -> Option<Prop> {
    Some(match dtyp {
        DamageType::Fire => Prop::FireRes,
        DamageType::Cold => Prop::ColdRes,
        DamageType::Elec => Prop::ShockRes,
        DamageType::MagicMissile => Prop::Antimagic,
        DamageType::Disintegrate => Prop::DisintRes,
        DamageType::DrainStr => Prop::PoisonRes,
        DamageType::DrainLife => Prop::DrainRes,
        _ => return None,
    })
}

impl SimulationWorld {
    /// C `set_artifact_intrinsic(otmp, on, wp_mask)`: a potential artifact
    /// has just been worn, wielded or picked up, or taken off, let go or
    /// dropped. Pickup and drop only set and clear the `W_ART` mask.
    // C: artifact.c set_artifact_intrinsic
    pub(crate) fn set_artifact_intrinsic(
        &mut self,
        otmp: ItemId,
        on: bool,
        wp_mask: WornMask,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(oart) = self.arena.items.get(otmp).and_then(|_| self.arti(otmp)) else {
            return;
        };
        let carried = wp_mask == WornMask::W_ART;
        // what other carried artifacts confer stays
        let others: Vec<Arti> = match carried && !on {
            true => {
                let pack = self.invent().into_iter().filter(|o| *o != otmp);
                pack.filter_map(|o| self.arti(o)).collect()
            }
            false => Vec::new(),
        };
        let (dtyp, mut spfx) = match carried {
            true => (oart.cary, oart.cspfx),
            false => (oart.defn, oart.spfx),
        };
        if let Some(p) = defn_prop(dtyp).filter(|_| !others.iter().any(|a| a.cary == dtyp)) {
            self.set_extrinsic(p, on, wp_mask);
        }
        spfx = others.iter().fold(spfx, |s, a| s & !a.cspfx);
        if spfx & SPFX_HALRES != 0 {
            self.make_hallucinated_worn(!on, wp_mask, events);
        }
        for (_, p) in PLAIN.iter().filter(|(bit, _)| spfx & bit != 0) {
            self.set_extrinsic(*p, on, wp_mask);
        }
        if spfx & SPFX_ESP != 0 {
            self.see_monsters(events);
        }
        if spfx & SPFX_WARN != 0 {
            self.artifact_warns(otmp, on, wp_mask, events);
        }
        if spfx & SPFX_XRAY != 0 {
            // this assumes that no one else is using xray_range
            self.plight.xray_range = if on { 3 } else { -1 };
            self.vision.full_recalc = true;
        }
        let wielded = wp_mask.intersects(WornMask::W_WEP);
        if spfx & SPFX_REFLECT != 0 && wielded {
            self.set_extrinsic(Prop::Reflecting, on, wp_mask);
        }
        if carried && !on {
            self.power_goes_with(otmp, &oart, events);
        }
        if wp_mask == WornMask::W_WEP && self.is_art(Some(otmp), "ART_SUNSWORD") {
            self.set_extrinsic(Prop::BlndRes, on, wp_mask);
        }
    }

    /// `u.uprops[p].extrinsic |= mask`, or `&= ~mask`.
    fn set_extrinsic(&mut self, p: Prop, on: bool, mask: WornMask) {
        let word = &mut self.hero_props.get_mut(p).extrinsic;
        match on {
            true => *word |= mask.bits(),
            false => *word &= !mask.bits(),
        }
    }

    /// The `SPFX_WARN` part: of the kinds it is made against, or of all.
    // C: artifact.c set_artifact_intrinsic
    fn artifact_warns(
        &mut self,
        otmp: ItemId,
        on: bool,
        mask: WornMask,
        events: &mut Vec<GameEvent>,
    ) {
        let m2 = u64::from(self.spec_m2(otmp));
        if m2 == 0 {
            return self.set_extrinsic(Prop::Warning, on, mask);
        }
        self.set_extrinsic(Prop::WarnOfMon, on, mask);
        let word = &mut self.moveloop.glow.warntype_obj;
        match on {
            true => *word |= m2,
            false => *word &= !m2,
        }
        self.see_monsters(events);
    }

    /// An artifact that leaves her pack may have to turn off its invoked
    /// power too.
    // C: artifact.c set_artifact_intrinsic
    fn power_goes_with(&mut self, otmp: ItemId, oart: &Arti, events: &mut Vec<GameEvent>) {
        let prop = self.inv_prop(oart.m);
        let on = |p: Prop| self.uprop(p).extrinsic & WornMask::W_ARTI.bits() != 0;
        if prop.is_some_and(on) {
            self.arti_invoke(otmp, events);
        }
    }

    /// C `inv_prop` of the artifact `m` when it is a property (`<=
    /// LAST_PROP`), which invoking it turns on and off.
    pub(crate) fn inv_prop(&self, m: usize) -> Option<Prop> {
        match self.ruleset.artifacts[m].powers.invoke.as_deref()? {
            "invis" => Some(Prop::Invis),
            "levitation" => Some(Prop::Levitation),
            "conflict" => Some(Prop::Conflict),
            _ => None,
        }
    }
}

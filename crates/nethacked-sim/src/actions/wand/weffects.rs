//! What the hero's wand or spell does (zap.c `weffects`): it flies square by
//! square (`bhit`), goes up or down where she stands (`zap_updown`), needs no
//! direction (`zapnodir`) or is a ray (`ubuzz`).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, WandDir};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::attributes::Attr;
use crate::end::more_experienced;
use crate::events::GameEvent;
use crate::muse::bz_ofs_wan;
use crate::question::{PendingQuestion, ZapRest};
use crate::ray::zt_spell;
use crate::world::{say, SimulationWorld};

/// The magic that a drawbridge answers to, of a wand or of a spell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BridgeMagic {
    /// `WAN_OPENING`, `SPE_KNOCK`
    Opening,
    /// `WAN_LOCKING`, `SPE_WIZARD_LOCK`
    Locking,
    /// `WAN_STRIKING`, `SPE_FORCE_BOLT`
    Striking,
}

impl BridgeMagic {
    pub(crate) fn of(otyp: K) -> Option<Self> {
        match otyp {
            K::WAN_OPENING | K::SPE_KNOCK => Some(Self::Opening),
            K::WAN_LOCKING | K::SPE_WIZARD_LOCK => Some(Self::Locking),
            K::WAN_STRIKING | K::SPE_FORCE_BOLT => Some(Self::Striking),
            _ => None,
        }
    }
}

/// C's `u.dx`, `u.dy` and `u.dz`. The first two can be more than one square
/// after a ball of fire (spell.c spelleffects).
pub(crate) type Way = (i32, i32, i32);

impl SimulationWorld {
    /// C `weffects(obj)`: the wand `obj`, or the fake book of a spell, works
    /// towards `way`.
    // C: zap.c weffects
    pub(crate) fn weffects(&mut self, obj: ItemId, way: Way, events: &mut Vec<GameEvent>) {
        let Some(otyp) = self.otyp(obj) else {
            return;
        };
        let was_unkn = !self.oc_name_known(otyp);
        self.exercise(Attr::Wis, true, events);
        let dir = self.oc_dir(otyp);
        let at_steed = self.usteed().is_some() && dir != Some(WandDir::NoDir);
        let down = (way.0, way.1) == (0, 0) && way.2 > 0;
        let disclose = match dir {
            _ if at_steed && down && self.zap_steed(obj, events) => true,
            Some(WandDir::Immediate) => self.zap_immediate(obj, way, events),
            Some(WandDir::NoDir) => {
                self.zapnodir(obj, events);
                false
            }
            _ => {
                self.zap_ray(otyp, way, events);
                true
            }
        };
        // C does not come back from the hero's death
        if self.ending.game.is_none() && !self.zap_waits_for_payment(obj, disclose) {
            self.zap_discloses(obj, disclose, was_unkn);
        }
    }

    /// The end of `weffects`: she learns the wand that gave itself away.
    // C: part of zap.c weffects
    fn zap_discloses(&mut self, obj: ItemId, disclose: bool, was_unkn: bool) {
        if disclose {
            self.learnwand(obj);
            if was_unkn {
                more_experienced(&mut self.progress, 0, 10);
            }
        }
    }

    /// The shopkeeper asks about the damage of this zap: C runs the rest of `weffects` and
    /// `dozap` after the answer. A spell's fake book has no such rest.
    // C: zap.c weffects, shk.c pay_for_damage
    fn zap_waits_for_payment(&mut self, wand: ItemId, disclose: bool) -> bool {
        let is_wand = self.oclass(wand) == Some(ItemClass::Wand);
        let Some(PendingQuestion::PayDamage(q)) = &mut self.pending else {
            return false;
        };
        if is_wand {
            q.zap = Some(ZapRest { wand, disclose });
        }
        is_wand
    }

    /// The rest of the zap once she has answered the shopkeeper.
    // C: zap.c weffects, dozap
    pub(crate) fn zap_after_payment(&mut self, rest: ZapRest, events: &mut Vec<GameEvent>) {
        let otyp = self.otyp(rest.wand);
        let was_unkn = otyp.is_some_and(|k| !self.oc_name_known(k));
        self.zap_discloses(rest.wand, rest.disclose, was_unkn);
        self.finalize_wand_lifetime(Some(rest.wand), events);
    }

    /// `weffects` of an IMMEDIATE wand: whether it gives itself away.
    // C: part of zap.c weffects
    fn zap_immediate(&mut self, obj: ItemId, way: Way, events: &mut Vec<GameEvent>) -> bool {
        let (dx, dy, dz) = way;
        self.zapsetup();
        let mut disclose = false;
        if let Some(ustuck) = self.engulfer() {
            self.bhitm(ustuck, obj, events);
        } else if dz != 0 {
            disclose = self.zap_updown(obj, dz, events);
        } else {
            let range = self.rn1(8, 6);
            self.bhit_zapped(obj, (dx, dy), range, events);
        }
        self.zapwrapup(events);
        disclose
    }

    /// `weffects` of a RAY wand or spell.
    // C: part of zap.c weffects
    fn zap_ray(&mut self, otyp: K, way: Way, events: &mut Vec<GameEvent>) {
        let c = |k: K| i32::from(k.obj_index().c_otyp());
        let spell = c(K::SPE_MAGIC_MISSILE)..=c(K::SPE_FINGER_OF_DEATH);
        let wand = c(K::WAN_MAGIC_MISSILE)..=c(K::WAN_LIGHTNING);
        if matches!(otyp, K::WAN_DIGGING | K::SPE_DIG) {
            self.zap_dig(way, events);
        } else if spell.contains(&c(otyp)) {
            let nd = self.hero_level() as i32 / 2 + 1;
            // C BZ_U_SPELL(BZ_OFS_SPE(otyp))
            self.ubuzz(
                zt_spell(c(otyp) - c(K::SPE_MAGIC_MISSILE)),
                nd,
                (way.0, way.1),
                events,
            );
        } else if wand.contains(&c(otyp)) {
            let nd = if otyp == K::WAN_MAGIC_MISSILE { 2 } else { 6 };
            self.ubuzz(bz_ofs_wan(otyp), nd, (way.0, way.1), events);
        }
    }

    /// C `zapsetup()`.
    // C: zap.c zapsetup
    pub(crate) fn zapsetup(&mut self) {
        self.zapping.obj_zapped = false;
    }

    /// C `zapwrapup()`: what a pile polymorphed to bits lets her feel.
    // C: zap.c zapwrapup
    pub(crate) fn zapwrapup(&mut self, events: &mut Vec<GameEvent>) {
        if std::mem::take(&mut self.zapping.obj_zapped) {
            let line = Messages::shuddering_vibrations(self.you_feel(), self.locale);
            say(events, &line);
        }
    }
}

//! What the hero's wand or spell does (zap.c `weffects`): it flies square by
//! square (`bhit`), goes up or down where she stands (`zap_updown`), needs no
//! direction (`zapnodir`) or is a ray (`ubuzz`).

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, WandDir};
use nethacked_i18n::Messages;
use nethacked_types::Direction;

use crate::attributes::Attr;
use crate::end::more_experienced;
use crate::events::GameEvent;
use crate::muse::bz_ofs_wan;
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

/// C `u.dz` of a direction.
pub(super) fn dz(dir: Direction) -> i32 {
    match dir {
        Direction::Up => -1,
        Direction::Down => 1,
        _ => 0,
    }
}

impl SimulationWorld {
    /// C `weffects(obj)`: the wand `obj`, or the fake book of a spell, works
    /// towards `dir`, C's `u.dx`, `u.dy` and `u.dz`.
    // not modelled: zap_steed, the zap down at her steed (M7c)
    // C: zap.c weffects
    pub(crate) fn weffects(&mut self, obj: ItemId, dir: Direction, events: &mut Vec<GameEvent>) {
        let Some(otyp) = self.otyp(obj) else {
            return;
        };
        let was_unkn = !self.oc_name_known(otyp);
        self.exercise(Attr::Wis, true, events);
        let disclose = match self.oc_dir(otyp) {
            Some(WandDir::Immediate) => self.zap_immediate(obj, dir, events),
            Some(WandDir::NoDir) => {
                self.zapnodir(obj, events);
                false
            }
            _ => {
                self.zap_ray(otyp, dir, events);
                true
            }
        };
        // C does not come back from the hero's death
        if disclose && self.ending.game.is_none() {
            self.learnwand(obj);
            if was_unkn {
                more_experienced(&mut self.progress, 0, 10);
            }
        }
    }

    /// `weffects` of an IMMEDIATE wand: whether it gives itself away.
    // C: part of zap.c weffects
    fn zap_immediate(&mut self, obj: ItemId, dir: Direction, events: &mut Vec<GameEvent>) -> bool {
        self.zapsetup();
        let mut disclose = false;
        if let Some(ustuck) = self.engulfer() {
            self.bhitm(ustuck, obj, events);
        } else if dz(dir) != 0 {
            disclose = self.zap_updown(obj, dz(dir), events);
        } else {
            let range = self.rn1(8, 6);
            self.bhit_zapped(obj, dir, range, events);
        }
        self.zapwrapup(events);
        disclose
    }

    /// `weffects` of a RAY wand or spell.
    // not modelled: zap_dig outside an engulfer (M7b)
    // C: part of zap.c weffects
    fn zap_ray(&mut self, otyp: K, dir: Direction, events: &mut Vec<GameEvent>) {
        let c = |k: K| i32::from(k.obj_index().c_otyp());
        let spell = c(K::SPE_MAGIC_MISSILE)..=c(K::SPE_FINGER_OF_DEATH);
        let wand = c(K::WAN_MAGIC_MISSILE)..=c(K::WAN_LIGHTNING);
        let (dx, dy) = dir.delta();
        let way = (dx as i32, dy as i32);
        if matches!(otyp, K::WAN_DIGGING | K::SPE_DIG) {
            if let Some(ustuck) = self.engulfer() {
                self.zap_dig_engulfed(ustuck, events);
            }
        } else if spell.contains(&c(otyp)) {
            let nd = self.hero_level() as i32 / 2 + 1;
            // C BZ_U_SPELL(BZ_OFS_SPE(otyp))
            self.ubuzz(zt_spell(c(otyp) - c(K::SPE_MAGIC_MISSILE)), nd, way, events);
        } else if wand.contains(&c(otyp)) {
            let nd = if otyp == K::WAN_MAGIC_MISSILE { 2 } else { 6 };
            self.ubuzz(bz_ofs_wan(otyp), nd, way, events);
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

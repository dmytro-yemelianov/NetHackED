//! How far the hero throws, and how far a throw sends a hero in the air
//! (C dothrow.c `throwit`).

use nethacked_core::ac::ArmorSlot;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{ItemClass, Skill, BOLT_LIM};

use super::Shot;
use crate::events::GameEvent;
use crate::weapon::{ammo_and_launcher, is_ammo, weapon_type, WeaponObj};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Who throws in the air flies `range` squares the other way.
    // C: dothrow.c throwit
    pub(super) fn throw_recoil(&mut self, shot: &Shot, range: i32, events: &mut Vec<GameEvent>) {
        if self.is_airlevel() || self.levitation() {
            self.hurtle(-shot.dx as i32, -shot.dy as i32, range, true, events);
        }
    }

    /// The missile's range (dothrow.c:1614-1672), and how far a hero in the
    /// air flies the other way. Not modelled: the ball she is chained to (M7).
    // C: dothrow.c throwit
    pub(super) fn throw_range(
        &mut self,
        wobj: &WeaponObj,
        tethered: bool,
        events: &mut Vec<GameEvent>,
    ) -> (i32, i32) {
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        let launched = ammo_and_launcher(wobj, uwep.as_ref());
        let crossbowing = launched && weapon_type(uwep.as_ref()) == Some(Skill::Crossbow);
        let mut urange = if crossbowing { 18 } else { self.acurrstr() } / 2;
        let per = if wobj.otyp == Some(K::HEAVY_IRON_BALL) {
            100
        } else {
            40
        };
        let mut range = (urange - (wobj.owt / per) as i32).max(1);
        if is_ammo(wobj.class, wobj.skill) {
            if launched {
                range = if crossbowing { BOLT_LIM } else { range + 1 };
            } else if wobj.class != ItemClass::Gem {
                range /= 2;
                // C skill_name(weapon_type(obj)), weapon_descr(obj)
                let (launcher, descr) = match wobj.skill {
                    Some((Skill::Bow, _)) => ("bow", "arrow"),
                    Some((Skill::Crossbow, _)) => ("crossbow", "bolt"),
                    _ => ("sling", "weapon"),
                };
                let line = Messages::throw_by_hand(launcher, descr, self.locale);
                say(events, &line);
            }
        }
        if self.is_airlevel() || self.levitation() {
            // action, reaction...
            urange = (urange - range).max(1);
            range = (range - urange).max(1);
        }
        if wobj.otyp == Some(K::BOULDER) {
            range = 20; // you must be giant
        } else if self.is_art(Some(wobj.id), "Mjollnir") {
            range = (range + 1) / 2; // it's heavy
        } else if tethered {
            // C isqrt(AKLYS_LIM * AKLYS_LIM)
            range = range.min(BOLT_LIM / 2);
        }
        if self.plight.uinwater {
            range = 1;
        }
        (range, urange)
    }

    /// Gauntlets on a bow hand (dothrow.c:2057-2071).
    pub(super) fn bow_glove_penalty(&self) -> i32 {
        let bow = self
            .uwep()
            .and_then(|w| self.weapon_obj(w))
            .is_some_and(|w| w.skill == Some((Skill::Bow, false)));
        let gloves = self
            .worn_in(ArmorSlot::Gloves)
            .and_then(|g| self.weapon_obj(g));
        match gloves.and_then(|g| g.otyp) {
            Some(K::GAUNTLETS_OF_POWER) if bow => -2,
            Some(K::GAUNTLETS_OF_FUMBLING) if bow => -3,
            _ => 0,
        }
    }
}

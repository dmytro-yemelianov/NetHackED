//! How far the hero throws, and how far a throw sends a hero in the air
//! (C dothrow.c `throwit`).

use nethacked_arena::{ActorId, ActorRecord, ItemId};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{ItemClass, Skill, BOLT_LIM};

use super::Shot;
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::sight::UTrapType;
use crate::weapon::{ammo_and_launcher, is_ammo, weapon_type, Target, WeaponObj};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `throwit` inside the engulfer `mon`: her own ball stays with her.
    // C: dothrow.c throwit
    pub(super) fn thrown_inside(&mut self, obj: ItemId, mon: ActorId, shot: &mut Shot) {
        if self.worn.uball == Some(obj) {
            self.bc_go_with_engulfer(self.player_id);
        }
        shot.bhitpos = self.arena.actors[mon].coord;
    }

    /// `thitmonst`'s heavy iron ball and boulder: whether the object is
    /// already placed, as her own ball is when its hit ends the engulfer.
    // C: dothrow.c thitmonst
    pub(super) fn thrown_heavy(
        &mut self,
        (mon, wobj): (ActorId, &WeaponObj),
        (defender, target): (&ActorRecord, &Target),
        hit: bool,
        shot: &mut Shot,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.exercise(Attr::Str, true, events);
        if !hit {
            self.tmiss(wobj, defender, shot, true, events);
            return false;
        }
        let was_swallowed = self.engulfing_u(mon);
        self.exercise(Attr::Dex, true, events);
        self.hmon_thrown(mon, wobj, target, shot, events);
        let killed = self.arena.actors.get(mon).is_none_or(|m| m.is_dead);
        let own_ball = self.worn.uball == Some(wobj.id);
        killed && was_swallowed && !self.plight.uswallow && own_ball
    }

    /// Who throws in the air flies `range` squares the other way.
    // C: dothrow.c throwit
    pub(super) fn throw_recoil(&mut self, shot: &Shot, range: i32, events: &mut Vec<GameEvent>) {
        if self.is_airlevel() || self.levitation() {
            self.hurtle(-shot.dx as i32, -shot.dy as i32, range, true, events);
        }
    }

    /// The missile's range (dothrow.c:1614-1672), and how far a hero in the
    /// air flies the other way. Her own ball flies five squares at most.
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
        let mut range = urange - (wobj.owt / per) as i32;
        let own_ball = self.worn.uball == Some(wobj.id);
        if own_ball {
            range = match self.plight.ustuck {
                Some(_) => 1,
                None => range.min(5),
            };
        }
        range = range.max(1);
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
        let infloor = self.plight.utraptype == UTrapType::InFloor;
        if wobj.otyp == Some(K::BOULDER) {
            range = 20; // you must be giant
        } else if self.is_art(Some(wobj.id), "Mjollnir") {
            range = (range + 1) / 2; // it's heavy
        } else if tethered {
            // C isqrt(AKLYS_LIM * AKLYS_LIM)
            range = range.min(BOLT_LIM / 2);
        } else if own_ball && self.plight.utrap != 0 && infloor {
            range = 1;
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

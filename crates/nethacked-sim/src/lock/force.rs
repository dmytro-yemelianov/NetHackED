//! C `doforce`: the hero forces the lock of a box with her weapon.

use nethacked_arena::ItemId;
use nethacked_i18n::{Forcing, Messages, NoForce};
use nethacked_types::{ItemClass, Skill};

use crate::events::GameEvent;
use crate::occupation::Occupation;
use crate::question::LockStage;
use crate::trap::web_fight::is_blade;
use crate::weapon::is_weptool;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `u_have_forceable_weapon()`: a weapon from the daggers to the lances,
    /// but no flail, or a rock.
    // C: lock.c u_have_forceable_weapon
    fn u_have_forceable_weapon(&self) -> bool {
        let Some(wep) = self.uwep().and_then(|w| self.weapon_obj(w)) else {
            return false;
        };
        if wep.class == ItemClass::Weapon || is_weptool(wep.class, wep.skill) {
            // C's oc_skill is negative for what is shot or thrown
            wep.skill.is_some_and(|(s, ammo)| {
                let forces = Skill::Dagger as u8..=Skill::Lance as u8;
                !ammo && s != Skill::Flail && forces.contains(&(s as u8))
            })
        } else {
            wep.class == ItemClass::Rock
        }
    }

    /// C `doforce()`, the `#force` command. Whether it took time; the answer
    /// to its question spends its own.
    // C: lock.c doforce
    pub(crate) fn doforce(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        if self.plight.uswallow {
            say(events, Messages::forcing_lock(Forcing::Swallowed, loc));
            return false;
        }
        let wep = self.uwep().and_then(|w| self.weapon_obj(w));
        let Some(wep) = wep.filter(|_| self.u_have_forceable_weapon()) else {
            self.cannot_force_line(events);
            return false;
        };
        if !self.can_reach_floor(true) {
            self.cant_reach_floor_line(events);
            return false;
        }
        let blade = is_blade(&wep) && !self.is_pick(wep.id);
        let x = &self.carry.xlock;
        if x.usedtime != 0 && x.container.is_some() && x.picktyp == i32::from(blade) {
            say(events, Messages::forcing_lock(Forcing::Resume, loc));
            self.moveloop.occupation = Some(Occupation::ForcingLock);
            return true;
        }
        // A lock is made only for the honest man, the thief will break it.
        self.carry.xlock.container = None;
        self.force_next_box(None, events)
    }

    /// `doforce`'s line of a weapon that forces nothing.
    // C: lock.c doforce
    fn cannot_force_line(&mut self, events: &mut Vec<GameEvent>) {
        let wep = self.uwep().and_then(|w| self.weapon_obj(w));
        let plural = wep.as_ref().is_some_and(|w| w.quan > 1);
        let why = match wep {
            None => NoForce::Unarmed,
            Some(w) if w.class != ItemClass::Weapon && !is_weptool(w.class, w.skill) => {
                NoForce::NotWeapon
            }
            Some(_) => NoForce::WrongWeapon,
        };
        say(events, Messages::cannot_force(why, plural, self.locale));
    }

    /// C `cant_reach_floor(u.ux, u.uy, FALSE, TRUE, FALSE)`.
    // not modelled: its wand of digging and an unskilled rider's line (M7)
    // C: engrave.c cant_reach_floor
    pub(crate) fn cant_reach_floor_line(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let what = if self.uteetering_at_seen_pit(here) {
            "bottom of the pit"
        } else {
            self.surface(here)
        };
        say(events, &Messages::cant_reach(what, self.locale));
    }

    /// `doforce`'s loop over the boxes she stands on, from the one after
    /// `after`, which she declined.
    // C: lock.c doforce
    pub(crate) fn force_next_box(
        &mut self,
        mut after: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        while let Some(b) = self.next_box_here(after, None) {
            let item = &mut self.arena.items[b];
            let broken = item.obj.obroken;
            if !broken && item.locked {
                let prompt = self.box_question(b, Messages::force_its_lock(loc));
                self.ask_lock(prompt, LockStage::Force { b });
                return false; // the answer spends the time
            }
            // force doname() to omit known "broken" or "unlocked" prefix
            item.obj.lknown = false;
            let name = self.doname_observe(b);
            say(events, &Messages::lock_already_open(&name, broken, loc));
            self.arena.items[b].obj.lknown = true;
            after = Some(b);
        }
        say(events, Messages::forcing_lock(Forcing::Decline, loc));
        true
    }

    /// `doforce` when she wants this box: the occupation begins.
    // C: lock.c doforce
    pub(crate) fn force_this_box(&mut self, b: ItemId, events: &mut Vec<GameEvent>) {
        let Some(wep) = self.uwep().and_then(|w| self.weapon_obj(w)) else {
            return;
        };
        let blade = is_blade(&wep) && !self.is_pick(wep.id);
        let name = self.yname_observe(wep.id);
        say(events, &Messages::start_forcing(blade, &name, self.locale));
        let x = &mut self.carry.xlock;
        (x.container, x.chance) = (Some(b), wep.ldam as i32 * 2);
        (x.picktyp, x.magic_key, x.usedtime) = (i32::from(blade), false, 0);
        self.moveloop.occupation = Some(Occupation::ForcingLock);
    }
}

//! The traps of the floor that the hero takes apart (trap.c), card T4.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::peace::alignlim;
use nethacked_data::mondata::{mindless, unique_corpstat};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{Disarmed, Messages, UntrapLine, WebCut};
use nethacked_types::{Alignment, Buc, Coord, ItemClass, TrapType};

use super::chance::Disarm;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// What `unsqueak_ok` says of an object (C `GETOBJ_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetobjOk {
    Suggest,
    Downplay,
    /// Chosen by its letter, though it is never offered.
    ExcludeSelectable,
    Exclude,
}

impl SimulationWorld {
    /// C `reward_untrap(ttmp, mtmp)`: what freeing `mtmp` from the trap at
    /// `at` is worth.
    // C: trap.c reward_untrap
    pub(super) fn reward_untrap(&mut self, at: Coord, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        if self.trap_madeby_u(at) {
            return;
        }
        if self.rnl(10) < 8 && self.can_be_grateful(mtmp) {
            self.arena.actors[mtmp].is_peaceful = true;
            self.set_malign(mtmp); // reset alignment
            let who = monnam_cap(&self.augmented_view(mtmp), self.locale);
            say(events, &Messages::is_grateful(&who, self.locale));
        }
        // Helping someone out of a trap is a nice thing to do. A lawful may
        // be rewarded, but not too often.
        if self.rn2(3) == 0 && self.rnl(8) == 0 && self.hero_alignment() == Alignment::Lawful {
            let lim = alignlim(self.scheduler.turn);
            self.alignment_record = nethacked_core::adjalign(self.alignment_record, 1, lim);
            let line = Messages::untrap_line(UntrapLine::DidTheRightThing, self.locale);
            say(events, line);
        }
    }

    /// `reward_untrap`: awake, hostile, and of a kind that can thank her.
    // C: trap.c reward_untrap
    fn can_be_grateful(&self, mtmp: ActorId) -> bool {
        let m = &self.arena.actors[mtmp];
        !m.is_peaceful
            && !self.mon_helpless(mtmp)
            && m.mon.mfrozen == 0
            && (self.mdat(mtmp))
                .is_some_and(|d| !mindless(d) && !unique_corpstat(d) && d.glyph != '@')
    }

    /// C `disarm_holdingtrap(ttmp)`: a monster comes out of a bear trap or a
    /// web, or else the trap goes.
    // C: trap.c disarm_holdingtrap
    pub(super) fn disarm_holdingtrap(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> i32 {
        let fails = self.try_disarm(at, false, events);
        if fails != Disarm::Succeeds {
            return fails.time();
        }
        let (loc, yours) = (self.locale, self.trap_madeby_u(at));
        let web = self.trap_at(at) == Some(TrapType::Web);
        // There's no need for a cockatrice test, only the trap is touched
        if let Some(mtmp) = self.m_at(at) {
            self.arena.actors[mtmp].mon.mtrapped = false;
            let who = self.mon_nam(&self.arena.actors[mtmp]);
            say(events, &Messages::extract_from_trap(&who, yours, web, loc));
            self.reward_untrap(at, mtmp, events);
        } else if web {
            self.cuts_web_away(yours, events);
            self.deltrap(at, events);
        } else {
            say(
                events,
                &Messages::you_disarm(Disarmed::BearTrap, yours, loc),
            );
            self.cnv_trap_obj(i32::from(K::BEARTRAP.0), 1, at, false, events);
        }
        1
    }

    /// `disarm_holdingtrap`: how the web goes.
    // C: trap.c disarm_holdingtrap
    fn cuts_web_away(&mut self, yours: bool, events: &mut Vec<GameEvent>) {
        let wep = self.web_blade();
        let art = wep.as_ref().filter(|w| self.web_artifact(w)).map(|w| w.id);
        let blade = art.map(|id| self.bare_artifactname_observe(id));
        let how = match (&blade, wep) {
            (Some(blade), _) => WebCut::Artifact(blade, self.u_wield_art("ART_STING")),
            (None, Some(_)) => WebCut::Blade,
            (None, None) => WebCut::Hands,
        };
        say(events, &Messages::web_removed(how, yours, self.locale));
    }

    /// C `disarm_landmine(ttmp)`.
    // C: trap.c disarm_landmine
    pub(super) fn disarm_landmine(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> i32 {
        let fails = self.try_disarm(at, false, events);
        if fails != Disarm::Succeeds {
            return fails.time();
        }
        let yours = self.trap_madeby_u(at);
        let line = Messages::you_disarm(Disarmed::LandMine, yours, self.locale);
        say(events, &line);
        self.cnv_trap_obj(i32::from(K::LAND_MINE.0), 1, at, false, events);
        1
    }

    /// C `disarm_shooting_trap(ttmp, otyp)`: a trap that shoots arrows or
    /// darts.
    // C: trap.c disarm_shooting_trap
    pub(super) fn disarm_shooting_trap(
        &mut self,
        at: Coord,
        otyp: K,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let fails = self.try_disarm(at, false, events);
        if fails != Disarm::Succeeds {
            return fails.time();
        }
        let yours = self.trap_madeby_u(at);
        let line = Messages::you_disarm(Disarmed::Trap, yours, self.locale);
        say(events, &line);
        let cnt = 50 - self.rnl(50) as i32;
        self.cnv_trap_obj(i32::from(otyp.0), cnt, at, false, events);
        1
    }

    /// C `unsqueak_ok(obj)`: what quiets a squeaky board.
    // C: trap.c unsqueak_ok
    pub fn unsqueak_ok(&self, obj: ItemId) -> GetobjOk {
        let item = &self.arena.items[obj];
        match self.otyp(obj) {
            Some(K::CAN_OF_GREASE) => GetobjOk::Suggest,
            Some(K::POT_OIL) if item.obj.dknown && self.oc_name_known(K::POT_OIL) => {
                GetobjOk::Suggest
            }
            // downplay all other potions, including unidentified oil
            _ if item.class == ItemClass::Potion => GetobjOk::Downplay,
            _ => GetobjOk::Exclude,
        }
    }

    /// C `disarm_squeaky_board(ttmp)` once its getobj gave `obj`.
    // C: trap.c disarm_squeaky_board
    pub(crate) fn disarm_squeaky_board(
        &mut self,
        at: Coord,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let item = &self.arena.items[obj];
        let otyp = self.otyp(obj);
        let grease = otyp == Some(K::CAN_OF_GREASE);
        let good = match otyp {
            Some(K::POT_OIL) => !item.obj.lamplit,
            _ => grease && item.enchantment != 0,
        };
        let bad_tool = item.buc == Buc::Cursed || !good;
        let fails = self.try_disarm(at, bad_tool, events);
        if fails != Disarm::Succeeds {
            return fails.time();
        }
        // successfully used oil or grease to fix squeaky board
        if grease {
            self.consume_obj_charge(obj, true, events);
        } else {
            self.useup(obj); // oil
            self.makeknown(K::POT_OIL);
        }
        let line = Messages::untrap_line(UntrapLine::RepairTheBoard, self.locale);
        say(events, line); // no madeby_u
        self.deltrap(at, events);
        crate::end::more_experienced(&mut self.progress, 1, 5);
        self.newexplevel(events);
        1
    }

    /// C `consume_obj_charge(obj, maybe_unpaid)`: `maybe_unpaid` is false
    /// when the caller bills it.
    // C: invent.c consume_obj_charge
    pub(crate) fn consume_obj_charge(
        &mut self,
        obj: ItemId,
        maybe_unpaid: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if maybe_unpaid {
            self.check_unpaid(obj, events);
        }
        self.arena.items[obj].enchantment -= 1;
    }
}

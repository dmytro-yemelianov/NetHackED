//! A levitating hero over a sink (hack.c `dosinkfall`).

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::{FROMFORM, FROMOUTSIDE, I_SPECIAL, TIMEOUT};
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::{Messages, SelfTouch, SinkLine as Line};
use nethacked_types::ItemClass;

use crate::end::Killer;
use crate::events::GameEvent;
use crate::weapon::is_weptool;
use crate::world::{maybe_half_phys, say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// Whether the hero wears boots of levitation.
    fn lev_boots(&self) -> Option<ItemId> {
        let boots = self.worn.uarmf;
        boots.filter(|b| self.otyp(*b) == Some(K::LEVITATION_BOOTS))
    }

    /// C `dosinkfall()`: she falls onto the sink unless she levitates by
    /// herself or flies; what she wears to levitate comes off.
    // C: hack.c dosinkfall
    pub(crate) fn dosinkfall(&mut self, events: &mut Vec<GameEvent>) {
        let lev = self.uprop(Prop::Levitation);
        let innate_lev = lev.intrinsic & (FROMOUTSIDE | FROMFORM) != 0;
        // chained to a buried iron ball, trying to levitate but being
        // blocked, then moving onto an adjacent sink
        let blockd_lev = lev.blocked == I_SPECIAL;
        let fly = self.uprop(Prop::Flying);
        let ufall = !innate_lev && !blockd_lev && fly.intrinsic == 0 && fly.extrinsic == 0;
        if ufall {
            if self.falls_onto_sink(events) {
                return; // C: done() does not come back
            }
        } else {
            let line = match innate_lev || blockd_lev {
                true => Line::Wobble,
                false => Line::ControlFlight,
            };
            say(events, line.text(self.locale));
        }
        // Interrupt donning/doffing if she falls, or if the boots come off
        // below without a fall.
        if ufall || self.lev_boots().is_some() {
            self.stop_donning(self.lev_boots(), events);
        }
        // remove worn levitation items; the extra count keeps her afloat
        // until all are off
        let words = self.hero_props.get_mut(Prop::Levitation);
        words.extrinsic &= !WornMask::W_ARTI.bits();
        words.intrinsic &= !(I_SPECIAL | TIMEOUT);
        words.intrinsic += 1;
        for ring in [self.worn.uleft, self.worn.uright] {
            if let Some(obj) = ring.filter(|r| self.otyp(*r) == Some(K::RIN_LEVITATION)) {
                self.ring_off(obj, events);
                self.off_msg(obj, events);
            }
        }
        if let Some(obj) = self.lev_boots() {
            self.boots_off(events);
            self.off_msg(obj, events);
        }
        self.hero_props.get_mut(Prop::Levitation).intrinsic -= 1;
        // probably moot; make sure BFlying is up to date
        self.float_vs_flight();
    }

    /// The fall, on the weapons that lie there too. True when it killed her.
    // C: part of `dosinkfall` (hack.c)
    fn falls_onto_sink(&mut self, events: &mut Vec<GameEvent>) -> bool {
        // fake removal of levitation in advance so that final disclosure will
        // be right in case this turns out to be fatal
        let save = self.uprop(Prop::Levitation);
        let words = self.hero_props.get_mut(Prop::Levitation);
        (words.intrinsic, words.extrinsic) = (0, 0);
        say(events, Line::CrashToFloor.text(self.locale));
        let killer = || Killer::bare("fell onto a sink");
        let half = self.half_physical_damage();
        let dmg = self.rn1(8, 25 - self.acurr(Attr::Con));
        if self.losehp(maybe_half_phys(dmg, half), killer(), events) {
            return true;
        }
        self.exercise(Attr::Dex, false, events);
        self.selftouch(SelfTouch::Falling, events);
        if self.ending.game.is_some() {
            return true;
        }
        for obj in self.arena.items_at_floor(self.hero_coord()) {
            let armed = self
                .weapon_obj(obj)
                .is_some_and(|o| o.class == ItemClass::Weapon || is_weptool(o.class, o.skill));
            if armed {
                let name = self.doname_observe(obj);
                say(events, &Messages::you_fell_on(&name, self.locale));
                let dmg = maybe_half_phys(self.rnd(3) as i32, half);
                if self.losehp(dmg, killer(), events) {
                    return true;
                }
                self.exercise(Attr::Con, false, events);
            }
        }
        let words = self.hero_props.get_mut(Prop::Levitation);
        (words.intrinsic, words.extrinsic) = (save.intrinsic, save.extrinsic);
        false
    }
}

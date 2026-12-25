//! `#invoke`: what an artifact's power costs, and the properties it turns on
//! and off (C artifact.c).

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::{I_SPECIAL, TIMEOUT};
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_i18n::{InvokeLine, Messages};

use crate::events::GameEvent;
use crate::question::charge::CHARGE;
use crate::question::{ItemsAsk, TeleportAfter};
use crate::spell::chance::spell_lev_pw;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `doinvoke()` with the object chosen; whether it takes time.
    // C: artifact.c doinvoke
    pub(crate) fn doinvoke(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let mut objp = Some(obj);
        if !self.retouch_object(&mut objp, false, events) {
            return true;
        }
        objp.is_some_and(|obj| self.arti_invoke(obj, events))
    }

    /// C `arti_invoke(obj)`; whether it takes time. A question about a
    /// direction or an object takes its time when it is answered.
    // C: artifact.c arti_invoke
    pub(crate) fn arti_invoke(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let m = self.arti(obj).map(|a| a.m);
        let power = m.and_then(|m| self.ruleset.artifacts[m].powers.invoke.clone());
        let (Some(m), Some(power)) = (m, power) else {
            match self.otyp(obj) {
                Some(K::CRYSTAL_BALL) => {
                    self.use_crystal_ball(obj, events);
                    return self.pending.is_none(); // else the answer takes the time
                }
                _ => say(events, Messages::nothing_happens(self.locale)),
            }
            return true;
        };
        if let Some(prop) = self.inv_prop(m) {
            self.invoke_property(obj, prop, events);
            return true;
        }
        // it's a special power, not "just" a property
        if !self.arti_invoke_cost(obj, &power, events) {
            return true;
        }
        let ask = Messages::in_what_direction(self.locale);
        match power.as_str() {
            "taming" => self.invoke_taming(events),
            "healing" => self.invoke_healing(obj, events),
            "energy_boost" => self.invoke_energy_boost(obj, events),
            "untrap" => {
                self.ask_items(ItemsAsk::InvokeUntrap { obj }, ask.into(), Vec::new());
                return false;
            }
            "charge_obj" => {
                let prompt = self.getobj_question(&CHARGE);
                self.ask_items(ItemsAsk::InvokeCharge { obj }, prompt, Vec::new());
                return false;
            }
            "lev_tele" => {
                self.level_tele(TeleportAfter::Nothing, events);
            }
            "create_portal" => self.ask_for_portal(obj, events),
            // not modelled: the window of enlightenment() (M8)
            "enlightening" => {}
            "create_ammo" => self.invoke_create_ammo(obj, events),
            "banish" => self.invoke_banish(events),
            "fling_poison" | "blinding_ray" => {
                self.ask_items(ItemsAsk::InvokeDirection { obj }, ask.into(), Vec::new());
                return false;
            }
            "snowstorm" | "firestorm" => {
                let storm = match power.as_str() {
                    "snowstorm" => K::SPE_CONE_OF_COLD,
                    _ => K::SPE_FIREBALL,
                };
                self.invoke_storm_spell(storm, events);
                return self.pending.is_none(); // else `answer_aim` takes the time
            }
            other => debug_assert!(false, "unknown invoke power {other}"),
        }
        true
    }

    /// C `arti_invoke_cost_pw(obj)`: the energy that pays for a tired
    /// artifact; `None`: it takes none.
    // C: artifact.c arti_invoke_cost_pw
    fn arti_invoke_cost_pw(power: &str) -> Option<u32> {
        // pretend it's a level 5 spell
        matches!(power, "fling_poison" | "blinding_ray").then(|| spell_lev_pw(5))
    }

    /// C `arti_invoke_cost(obj)`: pays for the power, if it can be paid.
    // C: artifact.c arti_invoke_cost
    fn arti_invoke_cost(&mut self, obj: ItemId, power: &str, events: &mut Vec<GameEvent>) -> bool {
        let moves = self.scheduler.turn as i64;
        if self.arena.items[obj].obj.age <= moves {
            let wait = i64::from(self.rnz(100));
            self.arena.items[obj].obj.age = moves + wait;
            return true;
        }
        let paid = Self::arti_invoke_cost_pw(power).filter(|cost| self.player_pw >= *cost);
        let Some(cost) = paid else {
            self.artifact_is_tired(obj, events);
            return false;
        };
        // you pay invoke cost with your own magic
        self.invoke_line(InvokeLine::Drained, events);
        self.player_pw -= cost;
        true
    }

    /// The artifact is tired, and just got more so.
    // C: part of artifact.c arti_invoke
    fn artifact_is_tired(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let name = self.the_xname_observe(obj);
        let plural = self.is_plural(obj);
        let line = Messages::artifact_ignores_you(self.you_feel(), &name, plural, self.locale);
        say(events, &line);
        let more = i64::from(self.d(3, 10));
        self.arena.items[obj].obj.age += more;
    }

    pub(super) fn invoke_line(&self, line: InvokeLine, events: &mut Vec<GameEvent>) {
        say(events, &line.text(self.you_feel(), self.locale));
    }

    /// C `nothing_special(obj)`.
    // C: artifact.c nothing_special
    pub(super) fn nothing_special(&self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.invent().contains(&obj) {
            self.invoke_line(InvokeLine::NothingSpecial, events);
        }
    }

    /// `arti_invoke` of a property: it is turned on, unless the artifact is
    /// tired, or off, which tires it.
    // C: part of artifact.c arti_invoke
    fn invoke_property(&mut self, obj: ItemId, prop: Prop, events: &mut Vec<GameEvent>) {
        let arti = WornMask::W_ARTI.bits();
        let moves = self.scheduler.turn as i64;
        let word = self.hero_props.get_mut(prop);
        word.extrinsic ^= arti;
        let (eprop, iprop) = (word.extrinsic, word.intrinsic);
        let on = eprop & arti != 0;
        if on && self.arena.items[obj].obj.age > moves {
            self.hero_props.get_mut(prop).extrinsic ^= arti;
            self.artifact_is_tired(obj, events);
            return;
        }
        if !on {
            // when turning off property, determine downtime
            let wait = i64::from(self.rnz(100));
            self.arena.items[obj].obj.age = moves + wait;
        }
        if eprop & !arti != 0 || iprop != 0 {
            // you had the property from some other source too
            self.nothing_special(obj, events);
            return;
        }
        match prop {
            Prop::Conflict => self.invoke_line(InvokeLine::Conflict(on), events),
            Prop::Levitation if on => {
                self.float_up(events);
                self.spoteffects_here(false, events);
            }
            Prop::Levitation => {
                self.float_down(I_SPECIAL | TIMEOUT, arti, events);
            }
            Prop::Invis if self.uprop(prop).blocked != 0 || self.blind() => {
                self.nothing_special(obj, events);
            }
            Prop::Invis => {
                let halluc = self.hallucination();
                self.invoke_line(InvokeLine::Invisible { on, halluc }, events);
            }
            _ => {}
        }
    }

    /// C `finesse_ahriman(obj)`: whether her levitation ends when `obj`
    /// leaves her pack, because she invoked it.
    // C: artifact.c finesse_ahriman
    pub(crate) fn finesse_ahriman(&mut self, obj: ItemId) -> bool {
        let arti = WornMask::W_ARTI.bits();
        let saved = self.uprop(Prop::Levitation);
        if !self.levitation()
            || !self.artifact_has_invprop(obj, Prop::Levitation)
            || saved.extrinsic & arti == 0
        {
            return false;
        }
        // arti_invoke(off) -> float_down() clears these; probe ahead to see
        // whether that actually results in floating down
        let word = self.hero_props.get_mut(Prop::Levitation);
        word.intrinsic &= !(I_SPECIAL | TIMEOUT);
        word.extrinsic &= !arti;
        let result = !self.levitation();
        *self.hero_props.get_mut(Prop::Levitation) = saved;
        result
    }

    /// C `artifact_has_invprop(otmp, inv_prop)`.
    // C: artifact.c artifact_has_invprop
    pub(crate) fn artifact_has_invprop(&self, otmp: ItemId, inv_prop: Prop) -> bool {
        (self.arti(otmp)).is_some_and(|a| self.inv_prop(a.m) == Some(inv_prop))
    }

    /// She ends the levitation that she invoked: the artifacts that give it
    /// rest again.
    // C: part of do.c dodown
    pub(crate) fn invoked_levitation_tires(&mut self) {
        if self.uprop(Prop::Levitation).extrinsic & WornMask::W_ARTI.bits() == 0 {
            return;
        }
        let moves = self.scheduler.turn as i64;
        for obj in self.invent() {
            if self.artifact_has_invprop(obj, Prop::Levitation) {
                let wait = i64::from(self.rnz(100));
                let age = &mut self.arena.items[obj].obj.age;
                *age = (*age).max(moves) + wait;
            }
        }
    }
}

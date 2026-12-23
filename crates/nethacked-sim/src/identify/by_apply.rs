//! Applying the tools the engine knows (C `apply.c` `use_bell`,
//! `use_candelabrum`, `use_candle`, `use_lamp`; `pickup.c` `in_container`;
//! `zap.c` `dozap`, `backfire`): each line names the tool by its look, and
//! the two of the invocation teach themselves where it works.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_core::{step_ritual, CandelabrumState, InvocationStep, REQUIRED_CANDLES};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `use_bell` of the Bell of Opening; `invoking` at the vibrating square.
    // C: part of `use_bell` (apply.c)
    pub(crate) fn use_bell(&mut self, obj: ItemId, invoking: bool, events: &mut Vec<GameEvent>) {
        let name = self.xname_observe(obj);
        say(events, &Messages::you_ring(&name, self.locale));
        let ordinary = self.spe(obj) <= 0;
        let wakem = if self.plight.uinwater || (self.plight.uswallow && ordinary) {
            say(events, Messages::sound_is_muffled(self.locale));
            false
        } else if invoking && ordinary {
            // needs to be recharged; help player figure out why
            say(events, Messages::makes_no_sound(self.locale));
            self.learns_bell(obj);
            false
        } else if ordinary {
            // not modelled: the nymph that a cursed one lures (M7)
            true
        } else {
            self.charged_bell(obj, invoking, &name, events)
        };
        if wakem {
            self.wake_nearby(true, events);
        }
    }

    /// `use_bell`'s `learno`.
    // C: part of `use_bell` (apply.c)
    fn learns_bell(&mut self, obj: ItemId) {
        self.makeknown(K::BELL_OF_OPENING);
        self.set_known(obj);
    }

    /// `use_bell`'s charged Bell of Opening. Whether it wakes those near her.
    // not modelled: openit, what it opens around her or in her engulfer, with
    // `unpunish` of a hero on a chain; findit of an uncursed one; "Nothing happens" when these find nothing (M7)
    // C: apply.c use_bell
    fn charged_bell(
        &mut self,
        obj: ItemId,
        invoking: bool,
        name: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.consume_obj_charge(obj, true, events);
        let buc = self.arena.items[obj].buc;
        if self.plight.uswallow {
            if buc == Buc::Cursed {
                say(events, Messages::nothing_happens(self.locale));
            }
            return false;
        }
        if buc == Buc::Cursed {
            self.mkundead(self.hero_coord(), false, MmFlags::NO_MINVENT, events);
            return true;
        }
        if invoking {
            say(events, &Messages::issues_shrill_sound(name, self.locale));
            self.arena.items[obj].obj.age = self.scheduler.turn as i64;
            self.ritual_progress = step_ritual(
                self.ritual_progress,
                InvocationStep::RingBell,
                invoking,
                &self.candelabrum_state(),
            );
            self.learns_bell(obj);
        } else if buc == Buc::Blessed
            && self.plight.utrap != 0
            && self.plight.utraptype == UTrapType::BuriedBall
        {
            self.buried_ball_to_freedom(events);
            say(events, Messages::something_opens(self.locale));
            self.learns_bell(obj);
        }
        invoking
    }

    /// `use_candelabrum`. Not modelled: snuffing it, a cursed one, and the
    /// dim light of fewer than seven candles (M7).
    // C: part of `use_candelabrum` (apply.c)
    pub(crate) fn use_candelabrum(
        &mut self,
        obj: ItemId,
        invoking: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let (blind, loc) = (self.blind(), self.locale);
        if self.plight.uinwater && self.spe(obj) > 0 {
            say(events, Messages::no_fire_under_water(loc));
            return;
        }
        let name = self.xname_observe(obj);
        let spe = self.spe(obj).max(0) as u32;
        if spe != REQUIRED_CANDLES {
            if spe > 0 {
                say(events, &Messages::only_so_many_candles(spe, &name, loc));
                return;
            }
            say(events, &Messages::this_has_no_candles(&name, loc));
            let pack = self.invent();
            if pack.into_iter().any(|id| self.is_candle(id)) {
                say(events, &Messages::apply_the_candles_instead(&name, loc));
            }
            return;
        }
        self.arena.items[obj].obj.lamplit = true;
        self.ritual_progress = step_ritual(
            self.ritual_progress,
            InvocationStep::LightCandelabrum,
            invoking,
            &self.candelabrum_state(),
        );
        say(events, &Messages::candelabrum_burns(&name, blind, loc));
        if invoking {
            say(events, &Messages::strange_light(&name, blind, loc));
            self.set_known(obj);
        } else {
            // not modelled: the candles' fuel (M7)
            say(events, Messages::candles_are_consumed(loc));
        }
    }

    /// The Candelabrum of the pack as `step_ritual` reads it, empty if she has
    /// none: its candles are its `spe` and its light its `lamplit`.
    pub(crate) fn candelabrum_state(&self) -> CandelabrumState {
        let Some(obj) = self.carrying(K::CANDELABRUM_OF_INVOCATION) else {
            return CandelabrumState::empty();
        };
        CandelabrumState {
            candle_count: self.spe(obj).max(0) as u32,
            is_lit: self.arena.items[obj].obj.lamplit,
        }
    }

    /// C `Is_candle(obj)`.
    // C: obj.h Is_candle
    fn is_candle(&self, id: ItemId) -> bool {
        matches!(self.otyp(id), Some(K::TALLOW_CANDLE | K::WAX_CANDLE))
    }

    /// `use_candle`: it joins a candelabrum in the pack that has room, or
    /// burns by itself. Whether it took her turn; not while she is asked.
    // C: part of `use_candle` (apply.c)
    pub(crate) fn use_candle(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let holder = self.carrying(K::CANDELABRUM_OF_INVOCATION);
        let Some(otmp) = holder.filter(|&o| self.spe(o) < REQUIRED_CANDLES as i32) else {
            self.use_lamp(obj, events);
            return true;
        };
        let spe = self.spe(otmp);
        self.arena.items[otmp].enchantment += 1;
        // not modelled: the question "Attach it?", a stack of candles, which
        // the engine counts as one, and a lit candelabrum (M7)
        let name = self.xname_observe(otmp);
        let line = Messages::you_attach_candles(1, spe > 0, &name, self.locale);
        say(events, &line);
        if self.spe(otmp) == REQUIRED_CANDLES as i32 {
            let line = Messages::now_has_seven_candles(&name, self.locale);
            say(events, &line);
        }
        self.useup(obj);
        true
    }

    /// C `use_lamp`'s candle that is billed whole when lit: unpaid, lit on a
    /// costly spot, and never burnt (`age == 20 * oc_cost`).
    // C: part of `use_lamp` (apply.c:1687-1688)
    fn unburnt_unpaid_candle(&mut self, obj: ItemId) -> bool {
        let item = &self.arena.items[obj];
        let (unpaid, age) = (item.obj.unpaid, item.obj.age);
        unpaid && self.costly_spot(self.hero_coord()) && age == 20 * self.oc_cost(self.otyp(obj))
    }

    /// `use_lamp`: a lamp, a lantern or a candle goes on or off.
    // C: part of `use_lamp` (apply.c)
    pub(crate) fn use_lamp(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        // not modelled: fuel (`begin_burn`), a magic lamp without its djinni,
        // and a cursed lamp that flickers (M7)
        let (candle, loc) = (self.is_candle(obj), self.locale);
        let lantern = self.otyp(obj) == Some(K::BRASS_LANTERN);
        let on = !self.arena.items[obj].obj.lamplit;
        if on && self.plight.uinwater {
            say(events, Messages::no_lamp_under_water(candle, loc));
            return;
        }
        if on && !candle {
            self.check_unpaid(obj, events);
        } else if on && self.unburnt_unpaid_candle(obj) {
            // not modelled: "You burn %s, you bought %s!" (apply.c:1694) (M7)
            self.bill_dummy_object(obj, events);
        }
        let line = match (candle, on) {
            (false, on) => Messages::your_lamp_is_now(lantern, on, loc).into(),
            (true, false) => Messages::you_snuff_out(&self.yname_observe(obj), loc),
            (true, true) => {
                let who = self.yname2_observe(obj);
                let plural = self.is_plural(obj);
                Messages::candle_flame_burns(&who, plural, self.blind(), loc)
            }
        };
        say(events, &line);
        self.arena.items[obj].obj.lamplit = on;
    }

    /// `dozap`'s line for the wand whose last charge was wrested from it.
    // C: zap.c dozap
    pub(crate) fn turns_to_dust(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let who = self.tobjnam_observe(obj, None);
        let line = Messages::turns_to_dust(&who, self.is_plural(obj), self.locale);
        say(events, &line);
    }

    /// `backfire`'s line for the cursed wand `otmp`.
    // C: zap.c backfire
    pub(crate) fn suddenly_explodes(&mut self, otmp: ItemId) -> String {
        Messages::suddenly_explodes(&self.xname_observe(otmp), self.locale)
    }

    /// The engine's refusal to put a thing into `obj`; C offers containers
    /// only.
    pub(crate) fn not_a_container(&mut self, obj: ItemId) -> String {
        let who = self.tobjnam_observe(obj, None);
        Messages::is_not_a_container(&who, self.is_plural(obj), self.locale)
    }
}

impl SimulationWorld {
    /// Opens what is closed or hidden round the hero, or makes her engulfer let
    /// go (-1). How many things it found.
    // not ported: openit (R1)
    // C: detect.c openit
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn openit(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        self.entered_stub("openit");
        let _ = events;
        0
    }

    /// The answer to `use_candle`'s question whether to attach
    /// ([`crate::question::CandleQuestion`]); nothing asks it yet.
    // not ported: use_candle's answer (R1)
    // C: apply.c use_candle
    pub(crate) fn answer_candle(&mut self, reply: Reply) -> Vec<GameEvent> {
        let _ = reply;
        self.pending = None;
        Vec::new()
    }
}

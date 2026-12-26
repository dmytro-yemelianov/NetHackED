//! Applying the tools the engine knows (C `apply.c` `use_bell`,
//! `use_lamp`; `pickup.c` `in_container`;
//! `zap.c` `dozap`, `backfire`): each line names the tool by its look, and
//! the two of the invocation teach themselves where it works.

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::TIMEOUT;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::monnam::a_monnam;
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::helpless::NoMoveMsg;
use crate::makemon::ClassPick;
use crate::mon_types::MmFlags;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `use_bell(optr)`; `invoking` at the vibrating square.
    // C: apply.c use_bell
    pub(crate) fn use_bell(&mut self, obj: ItemId, invoking: bool, events: &mut Vec<GameEvent>) {
        let name = self.xname_observe(obj);
        say(events, &Messages::you_ring(&name, self.locale));
        let of_opening = self.otyp(obj) == Some(K::BELL_OF_OPENING);
        let ordinary = !of_opening || self.spe(obj) == 0;
        let invoking = of_opening && invoking;
        let wakem = if self.plight.uinwater || (self.plight.uswallow && ordinary) {
            say(events, Messages::sound_is_muffled(self.locale));
            false
        } else if invoking && ordinary {
            // needs to be recharged; help player figure out why
            say(events, Messages::makes_no_sound(self.locale));
            self.learns_bell(obj);
            false
        } else if ordinary {
            self.bell_lures_nymph(obj, events);
            true
        } else {
            self.charged_bell(obj, invoking, &name, events)
        };
        if wakem {
            self.wake_nearby(true, events);
        }
    }

    /// A cursed bell may bring a nymph to her, while all three kinds are
    /// left: the bell breaks, or the nymph is fast, or she cannot move.
    // C: part of `use_bell` (apply.c)
    fn bell_lures_nymph(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.arena.items[obj].buc != Buc::Cursed || self.rn2(4) != 0 {
            return;
        }
        // note: once any of them are gone, we stop all of them
        if [M::WOOD_NYMPH, M::WATER_NYMPH, M::MOUNTAIN_NYMPH]
            .into_iter()
            .any(|m| self.species_gone(m))
        {
            return;
        }
        let species = self.mkclass('n', ClassPick::default());
        let (here, flags) = (self.hero_coord(), MmFlags::NO_MINVENT | MmFlags::NOMSG);
        let Some(mtmp) = self.makemon(species, Some(here), flags, events) else {
            return;
        };
        let who = a_monnam(&self.monster_view(mtmp), self.locale);
        say(events, &Messages::you_summon(&who, self.locale));
        if !self.obj_resists(obj, 93, 100) {
            let has = self.tobjnam_en(obj, "have");
            say(events, &Messages::bell_shattered(&has, self.locale));
            self.useup(obj);
            return;
        }
        match self.rn2(3) {
            1 => self.mon_adjust_speed(mtmp, 2, None, events),
            2 => {
                // no explanation; it just happens...
                let turns = self.rnd(2);
                self.nomul_wake(turns, false);
                self.moveloop.multi_reason = None;
                self.moveloop.nomovemsg = Some(NoMoveMsg::Silent);
            }
            _ => {}
        }
    }

    /// `use_bell`'s `learno`.
    // C: part of `use_bell` (apply.c)
    fn learns_bell(&mut self, obj: ItemId) {
        self.makeknown(K::BELL_OF_OPENING);
        self.set_known(obj);
    }

    /// `use_bell`'s charged Bell of Opening. Whether it wakes those near her.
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
            } else {
                self.openit(events);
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
            self.learns_bell(obj);
        } else if buc == Buc::Blessed {
            self.opens_around_her(obj, events);
        } else if self.findit(events) != 0 {
            self.learns_bell(obj);
        } else {
            say(events, Messages::nothing_happens(self.locale));
        }
        invoking
    }

    /// `use_bell` of a blessed charged one: a buried ball lets the hero go,
    /// and what is near her opens.
    // C: part of `use_bell` (apply.c)
    fn opens_around_her(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let mut res = 0;
        if self.worn.uchain.is_some() {
            self.unpunish(events);
            res = 1;
        } else if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            self.buried_ball_to_freedom(events);
            res = 1;
        }
        res += self.openit(events);
        let line = match res {
            0 => Messages::nothing_happens(self.locale),
            1 => Messages::something_opens(self.locale),
            _ => Messages::things_open_around_you(self.locale),
        };
        say(events, line);
        if res != 0 {
            self.learns_bell(obj);
        }
    }

    /// C `use_lamp`'s candle that is billed whole when lit: unpaid, lit on a
    /// costly spot, and never burnt (`age == 20 * oc_cost`).
    // C: part of `use_lamp` (apply.c:1687-1688)
    fn unburnt_unpaid_candle(&mut self, obj: ItemId) -> bool {
        let item = &self.arena.items[obj];
        let (unpaid, age) = (item.obj.unpaid, item.obj.age);
        unpaid && self.costly_spot(self.hero_coord()) && age == 20 * self.oc_cost(self.otyp(obj))
    }

    /// `use_lamp`'s cursed light, which spills its oil or goes out at once.
    // C: apply.c use_lamp
    fn cursed_lamp_fails(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let oil = matches!(self.otyp(obj), Some(K::OIL_LAMP | K::MAGIC_LAMP));
        if oil && self.rn2(3) == 0 {
            let line = Messages::lamp_spills(&self.fingers_or_gloves(), self.locale);
            say(events, &line);
            let left = (self.uprop(Prop::Glib).intrinsic & TIMEOUT) as i32;
            let more = self.d(2, 10) as i32;
            self.make_glib(left + more, events);
        } else if !self.blind() {
            let it = self.tobjnam_en(obj, "flicker");
            let line = Messages::flickers_and_dies(&it, self.is_plural(obj), self.locale);
            say(events, &line);
        } else {
            say(events, Messages::nothing_seems_to_happen(self.locale));
        }
    }

    /// C `use_lamp(obj)`: a lamp, a lantern or a candle goes on or off.
    // C: apply.c use_lamp
    pub(crate) fn use_lamp(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let (candle, loc) = (self.is_candle(obj), self.locale);
        let otyp = self.otyp(obj);
        let lantern = otyp == Some(K::BRASS_LANTERN);
        let item = &self.arena.items[obj];
        let (lit, cursed) = (item.obj.lamplit, item.buc == Buc::Cursed);
        // a magic lamp with an spe of 0 (wished for) cannot be lit
        let empty = (!candle && item.obj.age == 0)
            || (otyp == Some(K::MAGIC_LAMP) && item.enchantment == 0);
        if lit {
            let line = match candle {
                false => Messages::lamp_is_now(&self.shk_your_cap(obj), lantern, false, loc),
                true => Messages::you_snuff_out(&self.yname_observe(obj), loc),
            };
            say(events, &line);
            self.end_burn(obj, true);
        } else if self.plight.uinwater {
            say(events, Messages::no_lamp_under_water(candle, loc));
        } else if empty && lantern && self.blind() {
            say(events, Messages::nothing_seems_to_happen(loc));
        } else if empty {
            let name = match lantern {
                true => String::new(),
                false => self.xname_observe(obj),
            };
            say(events, &Messages::lamp_is_empty(lantern, &name, loc));
        } else if cursed && self.rn2(2) == 0 {
            self.cursed_lamp_fails(obj, events);
        } else {
            match candle {
                true => self.candle_lights(obj, events),
                false => {
                    self.check_unpaid(obj, events);
                    let whose = self.shk_your_cap(obj);
                    say(events, &Messages::lamp_is_now(&whose, lantern, true, loc));
                }
            }
            self.begin_burn(obj, false, events);
        }
    }

    /// `use_lamp`'s candles that begin to burn; unpaid ones that never did
    /// are the hero's now.
    // C: part of `use_lamp` (apply.c)
    fn candle_lights(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let who = self.yname2_observe(obj);
        let (plural, loc) = (self.is_plural(obj), self.locale);
        let line = Messages::candle_flame_burns(&who, plural, self.blind(), loc);
        say(events, &line);
        if self.unburnt_unpaid_candle(obj) {
            let quan = self.arena.items[obj].quantity;
            // the shopkeeper says it
            say(events, Messages::you_burn_you_bought(true, quan, loc));
            self.bill_dummy_object(obj, events);
        }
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

//! The Candelabrum of Invocation and the candles (C `apply.c`
//! `use_candelabrum`, `use_candle`).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::objnam::{self, ObjView};
use nethacked_i18n::Messages;
use nethacked_types::Buc;

use crate::events::GameEvent;
use crate::question::PendingQuestion;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `Is_candle(obj)`.
    // C: obj.h Is_candle
    pub(super) fn is_candle(&self, id: ItemId) -> bool {
        matches!(self.otyp(id), Some(K::TALLOW_CANDLE | K::WAX_CANDLE))
    }

    /// The Candelabrum is lit or snuffed; `invoking` on the vibrating square.
    // not modelled: the fuel and the timer of begin_burn and end_burn (M7)
    // C: apply.c use_candelabrum
    pub(crate) fn use_candelabrum(
        &mut self,
        obj: ItemId,
        invoking: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let (blind, loc) = (self.blind(), self.locale);
        let spe = self.spe(obj);
        let n = spe.max(0) as u32;
        if self.arena.items[obj].obj.lamplit {
            say(events, Messages::you_snuff_the_candles(n, loc));
            self.arena.items[obj].obj.lamplit = false; // end_burn
            return;
        }
        if spe <= 0 {
            let name = self.xname_observe(obj);
            say(events, &Messages::this_has_no_candles(&name, loc));
            let pack = self.invent();
            if pack.into_iter().any(|id| self.is_candle(id)) {
                say(events, &Messages::apply_the_candles_instead(&name, loc));
            }
            return;
        }
        if self.plight.uinwater {
            say(events, Messages::no_fire_under_water(loc));
            return;
        }
        if self.plight.uswallow || self.arena.items[obj].buc == Buc::Cursed {
            if !blind {
                say(events, Messages::candles_flicker(n, loc));
            }
            return;
        }
        let name = self.xname_observe(obj);
        if spe < 7 {
            say(events, &Messages::only_so_many_candles(n, &name, loc));
            if !blind {
                say(events, &Messages::candles_shine_dimly(n, &name, loc));
            }
        } else {
            say(events, &Messages::candelabrum_burns(&name, blind, loc));
        }
        if !invoking {
            say(events, Messages::candles_are_consumed(n, loc));
            // rounded up, and never 0: the game must not become unwinnable by
            // a broken candelabrum
            let age = &mut self.arena.items[obj].obj.age;
            *age = ((*age + 1) / 2).max(1);
        } else {
            if spe == 7 {
                say(events, &Messages::strange_light(&name, blind, loc));
            }
            self.set_known(obj);
        }
        self.arena.items[obj].obj.lamplit = true; // begin_burn
    }

    /// A candle burns by itself unless a candelabrum in the pack has room,
    /// which she is asked about. Whether it took her turn; not while she is
    /// asked.
    // C: apply.c use_candle
    pub(crate) fn use_candle(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.plight.uswallow {
            say(events, Messages::no_elbow_room(self.locale));
            return true;
        }
        let holder = self.carrying(K::CANDELABRUM_OF_INVOCATION);
        let Some(otmp) = holder.filter(|&o| self.spe(o) != 7) else {
            self.use_lamp(obj, events);
            return true;
        };
        let prompt = self.attach_prompt(obj, otmp);
        self.ask_candle(obj, otmp, prompt);
        false
    }

    /// `use_candle`'s "Attach your candles to your candelabrum?".
    // C: part of `use_candle` (apply.c)
    fn attach_prompt(&mut self, obj: ItemId, otmp: ItemId) -> String {
        let loc = self.locale;
        let quan = self.arena.items[obj].quantity;
        let (prefix, to, it) = Messages::attach_question(quan, loc);
        // first, a minimal candelabrum suffix for formatting the candles
        let mark = format!("{}\u{1b}", to.trim_end());
        let qsfx = format!("{mark}{}?", self.thesimpleoname(otmp));
        let whose = self.whose(obj);
        let yname = |v: &ObjView, l| objnam::yname(v, whose, l);
        let last_r = Messages::candles_word(quan, loc);
        let simple = Some(&objnam::thesimpleoname as objnam::NameFn);
        let mut qbuf = self.safe_qbuf_observe(prefix, &qsfx, obj, &yname, simple, last_r);
        // strip the temporary candelabrum suffix
        if let Some(q) = qbuf.find(&mark) {
            qbuf.replace_range(q.., &to);
        }
        let whose = self.whose(otmp);
        let yname = |v: &ObjView, l| objnam::yname(v, whose, l);
        self.safe_qbuf_observe(&qbuf, "?", otmp, &yname, simple, it)
    }

    /// The answer to `use_candle`'s question whether to attach: anything but
    /// yes burns the candle by itself.
    // not modelled: the fuel and the timers of `end_burn` as a candle joins (M7)
    // C: apply.c use_candle
    pub(crate) fn answer_candle(&mut self, reply: Reply) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(PendingQuestion::Candle(q)) = self.pending.take() else {
            return events;
        };
        if reply == Reply::Yes {
            self.attach_candles(q.candle, q.candelabrum, &mut events);
        } else {
            self.use_lamp(q.candle, &mut events);
        }
        self.scheduler.hero_act(NORMAL_SPEED);
        events
    }

    /// `use_candle` once she agreed: as many candles as there is room for
    /// join the candelabrum `otmp`.
    // not modelled: `obj_merge_light_sources` (M7)
    // C: part of `use_candle` (apply.c)
    fn attach_candles(&mut self, stack: ItemId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let had = self.spe(otmp).max(0) as u32;
        let mut obj = stack;
        if had + self.arena.items[stack].quantity > 7 {
            obj = self.splitobj(stack, 7 - had);
        }
        let candle = &mut self.arena.items[obj];
        let (quan, age, unpaid) = (candle.quantity, candle.obj.age, candle.obj.unpaid);
        let was_lamplit = std::mem::take(&mut candle.obj.lamplit); // end_burn
        let name = self.xname_observe(otmp);
        say(
            events,
            &Messages::you_attach_candles(quan, had > 0, &name, loc),
        );
        let holder = &mut self.arena.items[otmp];
        if had == 0 || holder.obj.age > age {
            holder.obj.age = age;
        }
        holder.enchantment = (had + quan) as i8;
        let lamplit = holder.obj.lamplit;
        if lamplit && !was_lamplit {
            say(events, Messages::new_candles_ignite(quan, loc));
        } else if !lamplit && was_lamplit {
            say(events, Messages::candles_go_out(quan, loc));
        }
        if unpaid {
            // the shopkeeper says it
            say(events, Messages::you_burn_you_bought(lamplit, quan, loc));
        }
        if quan < 7 && had + quan == 7 {
            say(
                events,
                &Messages::now_has_seven_candles(&name, lamplit, loc),
            );
        }
        self.useupall(obj); // candles are now gone
        self.set_own_weight(otmp); // candelabrum's weight is changing
    }
}

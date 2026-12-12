//! Picking up (C `pickup.c`): `,`, what comes out of a container, and the
//! answer to the question that a heavy load asks.

mod lift;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{Messages, WornPhrase};
use nethacked_types::{Buc, ItemClass};

use crate::events::GameEvent;
use crate::question::PendingQuestion;
use crate::world::{say, SimulationWorld};
use lift::Lift;

/// What came of one object: C `pickup_object`'s results, and the question that
/// waits for an answer ([`PendingQuestion::Lift`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pickup {
    /// C -1: the caller's loop ends.
    Stop,
    /// C 0: nothing was picked up.
    Nothing,
    /// C 1: it was, or it crumbled.
    Taken,
    /// [`SimulationWorld::pending_question`] asks whether to lift it.
    Asked,
}

impl SimulationWorld {
    /// `,`: picks up the object [`Self::next_pickup`] chooses.
    // C: hack.c dopickup; pickup.c pickup
    pub(crate) fn dopickup(&mut self, events: &mut Vec<GameEvent>) {
        // C pickup_checks takes no time
        let Some(obj) = self.next_pickup() else {
            say(events, Messages::nothing_to_pickup(self.locale));
            return;
        };
        if let Some(line) = self.cannot_reach_floor_line() {
            say(events, &line);
            return;
        }
        self.pickup_encumbrance = 0; // for pickup_prinv
        self.reset_justpicked();
        let res = self.pickup_object(obj, 0, events);
        self.pickup_done(res, events);
    }

    /// The end of C `pickup` ("pickupdone:"), and the move it takes whether or
    /// not it got anything. A question puts it off until the answer.
    // C: pickup.c pickup
    fn pickup_done(&mut self, res: Pickup, events: &mut Vec<GameEvent>) {
        if res == Pickup::Asked {
            return;
        }
        self.pickup_encumbrance = 0;
        self.encumber_msg(events); // C: allmain.c moveloop_core
        self.scheduler.hero_act(NORMAL_SPEED);
    }

    /// Picks up `count` of `obj` from the floor, 0 for all of it. Not modelled:
    /// `uchain` (M6), an engulfer's belongings (M5), `touch_artifact` (M7),
    /// `rider_corpse_revival` (M7), `fix_ghostly_obj` (M6).
    // C: pickup.c pickup_object
    pub(crate) fn pickup_object(
        &mut self,
        obj: ItemId,
        count: u32,
        events: &mut Vec<GameEvent>,
    ) -> Pickup {
        let quan = self.arena.items[obj].quantity;
        if quan < count {
            return Pickup::Nothing; // C: impossible("pickup_object: count ..")
        }
        let mut count = if count == 0 { quan } else { count };
        let mut obj = obj;
        // do this first: we may not have had a chance to look at it yet
        if !self.blind() {
            self.observe_object(obj);
        }
        if self.fatal_corpse_mistake(obj, events) {
            return Pickup::Stop;
        }
        if self.otyp(obj) == Some(K::SCR_SCARE_MONSTER) {
            // process the count before the scrolls change: what she cannot
            // lift is left as it is
            count = self.carry_count(obj, None, count, events).count;
            if count < 1 {
                return Pickup::Stop;
            }
            if count < quan {
                obj = self.splitobj(obj, count);
            }
            if self.scare_monster_crumbles(obj, events) {
                return Pickup::Taken; // tried and failed; the loop goes on
            }
        }
        let lift = self.lift_object(obj, None, count, events);
        self.lift(obj, lift, events)
    }

    /// The states of a scroll of scare monster: picked up, it loses its
    /// blessing, then its one unspoilt time (`spe`), then turns to dust.
    /// Whether it did.
    // C: pickup.c pickup_object
    fn scare_monster_crumbles(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let scroll = &mut self.arena.items[obj];
        match scroll.buc {
            Buc::Blessed => {
                self.unbless(obj);
                false
            }
            Buc::Uncursed if scroll.enchantment == 0 => {
                scroll.enchantment = 1;
                false
            }
            _ => {
                let quan = scroll.quantity;
                say(events, Messages::scroll_turns_to_dust(quan, self.locale));
                self.trycall(obj);
                // not modelled: useupf's bill in a shop (M5)
                self.useupall(obj);
                true
            }
        }
    }

    /// Whether the hero touched a cockatrice corpse with bare hands, which
    /// ends the pick up, if not the game.
    // C: pickup.c fatal_corpse_mistake
    fn fatal_corpse_mistake(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if self.u_safe_from_fatal_corpse(obj) {
            return false;
        }
        // not modelled: poly_when_stoned, polymon(PM_STONE_GOLEM) (M7)
        let one = Cxn {
            singular: true,
            article: true,
            ..Cxn::default()
        };
        let what = self.corpse_xname(obj, "", one);
        say(events, &Messages::touching_is_fatal(&what, self.locale));
        let killer = self.killer_xname_observe(obj);
        self.instapetrify(&killer, events);
        true
    }

    /// What C does with `lift_object`'s result: on, or not at all. The
    /// question waits in [`Self::pending`].
    fn lift(&mut self, obj: ItemId, lift: Lift, events: &mut Vec<GameEvent>) -> Pickup {
        match lift {
            Lift::Stop => {
                self.not_lifted(obj);
                Pickup::Stop
            }
            Lift::Take(count) => {
                self.pick_obj(obj, count, events);
                Pickup::Taken
            }
            Lift::Ask { count, prompt } => {
                let item = obj;
                self.pending = Some(PendingQuestion::Lift {
                    item,
                    count,
                    prompt,
                });
                Pickup::Asked
            }
        }
    }

    /// A scroll of scare monster that stays on the floor is as good as new.
    // C: pickup.c lift_object
    fn not_lifted(&mut self, obj: ItemId) {
        let item = &self.arena.items[obj];
        let floor = matches!(item.location, ItemLocation::Floor(_));
        if floor && self.otyp(obj) == Some(K::SCR_SCARE_MONSTER) {
            self.arena.items[obj].enchantment = 0;
        }
    }

    /// The answer to [`PendingQuestion::Lift`]: `y` lifts it, `n` leaves it and
    /// `q` ends the command. The move it took passes now.
    // C: pickup.c lift_object, pickup_object
    pub(crate) fn answer_lift(&mut self, reply: Reply, events: &mut Vec<GameEvent>) {
        let Some(PendingQuestion::Lift {
            item,
            count,
            prompt,
        }) = self.pending.take()
        else {
            return;
        };
        let there = self.arena.items.get(item).is_some_and(|i| {
            let hers = i.location == ItemLocation::CarriedBy(self.player_id);
            !hers && (1..=i.quantity).contains(&count)
        });
        let res = match reply {
            _ if !there => Pickup::Stop,
            Reply::Yes => self.lift(item, Lift::Take(count), events),
            Reply::No | Reply::Quit => {
                self.not_lifted(item);
                Pickup::Nothing
            }
            Reply::Text(_) | Reply::Picks(_) => {
                // C yn_function waits for one of its answers
                say(events, &prompt);
                self.pending = Some(PendingQuestion::Lift {
                    item,
                    count,
                    prompt,
                });
                Pickup::Asked
            }
        };
        self.pickup_done(res, events);
    }

    /// `count` of `obj`, split off it when it is not all. A pile of loadstones
    /// comes whole.
    // C: pickup.c pickup_object, out_container
    fn part_of(&mut self, obj: ItemId, count: u32) -> ItemId {
        let whole = self.arena.items[obj].quantity == count;
        if whole || self.otyp(obj) == Some(K::LOADSTONE) {
            return obj;
        }
        self.splitobj(obj, count)
    }

    /// Takes `count` of `obj`, which the hero can and will lift, from the floor
    /// or out of its container into the pack, and says so. Gold goes into her
    /// purse: the engine counts it (`player_gold`).
    // C: pickup.c pick_obj, out_container
    fn pick_obj(&mut self, obj: ItemId, count: u32, events: &mut Vec<GameEvent>) {
        let obj = self.part_of(obj, count);
        let removing = matches!(self.arena.items[obj].location, ItemLocation::InContainer(_));
        if self.arena.items[obj].class == ItemClass::Coin {
            let view = self.observed_view(obj);
            self.take_in(obj, events);
            let total = (self.player_gold > count).then_some(self.player_gold);
            let prefix = self.load_prefix(removing);
            let line = Messages::prinv(prefix.as_deref(), '$', &view, total, self.locale);
            return say(events, &line);
        }
        let obj = self.take_in(obj, events);
        events.push(GameEvent::ItemPickedUp {
            actor: self.player_id,
            item: obj,
        });
        self.pickup_prinv(obj, count, removing, events);
        if let Some(cost) = self.get_unpaid_cost(obj) {
            events.push(GameEvent::LogMessage {
                text: format!("The shopkeeper says: 'That will be {cost} zorkmids.'"),
            });
        }
    }

    /// `obj` leaves the floor or its container for the pack, and the object it
    /// ended up in. Gold goes into the hero's purse: `obj` is gone then.
    // C: pickup.c pick_obj, out_container
    pub(crate) fn take_in(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        if matches!(self.arena.items[obj].location, ItemLocation::InContainer(_)) {
            self.reset_justpicked(); // C gl.loot_reset_justpicked
        }
        // not modelled: addtobill, remote_burglary (M5), pick_pick (M5)
        let frozen = self.corpse_freeze_snapshot(obj);
        self.arena.items[obj].location = ItemLocation::Limbo;
        self.apply_corpse_freeze_transitions(frozen);
        let item = &self.arena.items[obj];
        if item.class == ItemClass::Coin {
            self.player_gold = self.player_gold.saturating_add(item.quantity);
            self.arena.destroy_item(obj);
            return obj;
        }
        self.addinv(obj, events)
    }

    /// The line of what was added to the pack.
    // C: pickup.c pickup_prinv
    fn pickup_prinv(
        &mut self,
        obj: ItemId,
        count: u32,
        removing: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let prefix = self.load_prefix(removing);
        // C gm.mrg_to_wielded: no "(weapon in hand)" for what joined it
        let phrase = (!removing && Some(obj) == self.uwep()).then_some(WornPhrase::None);
        let line = self.prinv(prefix.as_deref(), obj, phrase, count);
        say(events, &line);
    }

    /// `pickup_prinv`'s prefix: feedback about encumbrance, for the first
    /// object that changes it only.
    // C: pickup.c pickup_prinv
    fn load_prefix(&mut self, removing: bool) -> Option<String> {
        let nearload = self.hero_encumbrance() as u8;
        if nearload == self.pickup_encumbrance {
            return None;
        }
        self.pickup_encumbrance = nearload;
        (nearload > 0).then(|| Messages::load_prefix(nearload, removing, self.locale))
    }

    /// Whether `obj` comes out of the hero's `container`, and the part of it
    /// that does. `None`: it stays, or the question waits for its answer, and
    /// the command is over.
    // C: pickup.c out_container
    pub(crate) fn lift_out(
        &mut self,
        obj: ItemId,
        container: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> Option<ItemId> {
        // not modelled: touch_artifact (M7)
        self.pickup_encumbrance = 0; // C: use_container
        let res = if self.fatal_corpse_mistake(obj, events) {
            Pickup::Stop
        } else {
            let quan = self.arena.items[obj].quantity;
            match self.lift_object(obj, Some(container), quan, events) {
                Lift::Take(count) => return Some(self.part_of(obj, count)),
                lift => self.lift(obj, lift, events),
            }
        };
        self.pickup_done(res, events);
        None
    }
}

//! Picking up (C `pickup.c`): `,`, what comes out of a container, and the
//! answer to the question that a heavy load asks.

mod lift;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{Fixture, Messages, WornPhrase};
use nethacked_types::{Buc, DoorState, ItemClass, Tile};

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
    /// `,` without a menu's picks: the object [`Self::next_pickup`] chooses,
    /// until the frontends show C's menu (A2).
    // C: hack.c dopickup
    pub(crate) fn dopickup(&mut self, events: &mut Vec<GameEvent>) {
        let picks = self.next_pickup().map(|obj| (obj, 0));
        self.pickup(picks.into_iter().collect(), events);
    }

    /// `,` with the picks of a menu: each is an index into the pile (the order
    /// of `items_at_floor`: the top object is 0) and a count, 0 for all of it. A menu gives each
    /// object once, and nothing that is not there: an index out of range
    /// refuses the list.
    // C: hack.c dopickup; pickup.c query_objlist
    pub(crate) fn dopickup_some(&mut self, picks: &[(usize, u32)], events: &mut Vec<GameEvent>) {
        let pile = self.arena.items_at_floor(self.hero_coord());
        let mut list: Vec<(ItemId, u32)> = Vec::new();
        for (index, count) in picks {
            let Some(&obj) = pile.get(*index) else {
                return say(events, self.nothing_to_lift());
            };
            if !list.iter().any(|(listed, _)| *listed == obj) {
                list.push((obj, (*count).min(self.arena.items[obj].quantity)));
            }
        }
        if list.is_empty() && !pile.is_empty() {
            return; // C n == 0: nothing was chosen, and no time passes
        }
        self.pickup(list, events);
    }

    /// Picks up the objects of `picks`, in this order. Not modelled: the menu
    /// itself (A2), the class questions of the old style interface (the engine
    /// has no `menustyle`), autopickup and `n_or_more`'s menu, an engulfer's
    /// belongings (M5), `notake` and `hideunder` (M7).
    // C: hack.c dopickup; pickup.c pickup
    fn pickup(&mut self, picks: Vec<(ItemId, u32)>, events: &mut Vec<GameEvent>) {
        // C pickup_checks takes no time
        if picks.is_empty() {
            return say(events, self.nothing_to_lift());
        }
        if let Some(line) = self.cannot_reach_floor_line() {
            return say(events, &line);
        }
        self.pickup_encumbrance = 0; // for pickup_prinv
        self.reset_justpicked();
        self.menu_pickup(picks, events);
    }

    /// What `,` says where no object lies. Not modelled: an engulfer (M5);
    /// water and lava, which the hero cannot stand over yet (M6); a throne, a
    /// sink, a grave and a fountain, which no tile is (M7).
    // C: part of `pickup_checks` (hack.c)
    fn nothing_to_lift(&self) -> &'static str {
        let fixture = match self.level.get_tile(self.hero_coord()) {
            Tile::Door {
                state: DoorState::Open,
                ..
            } => Fixture::OpenDoor,
            Tile::Altar { .. } | Tile::HighAltar { .. } => Fixture::Altar,
            Tile::Stairs { .. } | Tile::BranchStairs { .. } => Fixture::Stairs,
            _ => return Messages::nothing_to_pickup(self.locale),
        };
        Messages::stays_where_it_is(fixture, self.locale)
    }

    /// C's loop over the picks, and the end of the command. A question waits
    /// with the picks behind it, and its answer comes back here.
    // C: pickup.c pickup
    pub(crate) fn menu_pickup(&mut self, picks: Vec<(ItemId, u32)>, events: &mut Vec<GameEvent>) {
        let mut picks = picks.into_iter();
        while let Some((obj, count)) = picks.next() {
            match self.pickup_object(obj, count, events) {
                Pickup::Nothing | Pickup::Taken => {}
                Pickup::Stop => break, // can't continue
                Pickup::Asked => {
                    if let Some(PendingQuestion::Lift { rest, .. }) = &mut self.pending {
                        *rest = picks.collect();
                    }
                    return;
                }
            }
            // the type of what turned to dust is asked about before the next
            if let Some(PendingQuestion::Call { rest, .. }) = &mut self.pending {
                *rest = Some(picks.collect());
                return;
            }
        }
        self.pickup_done(events);
    }

    /// The end of C `pickup` ("pickupdone:"), and the one move that the whole
    /// list takes, whether or not it got anything.
    // C: pickup.c pickup
    fn pickup_done(&mut self, events: &mut Vec<GameEvent>) {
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
                self.pending = Some(PendingQuestion::Lift {
                    item: obj,
                    count,
                    prompt,
                    rest: Vec::new(),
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

    /// The answer to [`PendingQuestion::Lift`]: `y` lifts it, `n` leaves it,
    /// and both go on with the other picks; `q` ends the command.
    // C: pickup.c lift_object, pickup_object
    pub(crate) fn answer_lift(&mut self, reply: Reply, events: &mut Vec<GameEvent>) {
        let Some(PendingQuestion::Lift {
            item,
            count,
            prompt,
            rest,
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
            Reply::No => {
                self.not_lifted(item);
                Pickup::Nothing
            }
            Reply::Quit => self.lift(item, Lift::Stop, events),
            Reply::Text(_) | Reply::Picks(_) => {
                // C yn_function waits for one of its answers
                say(events, &prompt);
                self.pending = Some(PendingQuestion::Lift {
                    item,
                    count,
                    prompt,
                    rest,
                });
                return;
            }
        };
        let rest = if res == Pickup::Stop {
            Vec::new()
        } else {
            rest
        };
        self.menu_pickup(rest, events);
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
    /// or out of its container into the pack, and says so. Gold is in her purse
    /// then (`addinv`), where its line counts it.
    // C: pickup.c pick_obj, out_container
    fn pick_obj(&mut self, obj: ItemId, count: u32, events: &mut Vec<GameEvent>) {
        let obj = self.part_of(obj, count);
        let removing = matches!(self.arena.items[obj].location, ItemLocation::InContainer(_));
        if self.arena.items[obj].class == ItemClass::Coin {
            self.observe_for_name(obj);
            self.take_in(obj, events);
            let prefix = self.load_prefix(removing);
            let line = self.prinv_gold(prefix.as_deref(), count);
            return say(events, &line);
        }
        let obj = self.take_in(obj, events);
        events.push(GameEvent::ItemPickedUp {
            actor: self.player_id,
            item: obj,
        });
        self.pickup_prinv(obj, count, removing, events);
        if let Some(cost) = self.get_unpaid_cost(obj) {
            let zm = nethacked_i18n::currency(cost, nethacked_types::Locale::En);
            events.push(GameEvent::LogMessage {
                text: format!("The shopkeeper says: 'That will be {cost} {zm}.'"),
            });
        }
    }

    /// `obj` leaves the floor or its container for the pack, and the object it
    /// ended up in. Gold goes into the hero's purse (`addinv`).
    // C: pickup.c pick_obj, out_container
    pub(crate) fn take_in(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        // not modelled: addtobill, remote_burglary (M5), pick_pick (M5)
        let frozen = self.corpse_freeze_snapshot(obj);
        self.arena.items[obj].location = ItemLocation::Limbo;
        self.apply_corpse_freeze_transitions(frozen);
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

    /// Takes `obj`, or the part of it that the hero can lift, out of her
    /// `container`. A question that waits for its answer ends the command in no
    /// time; the answer goes on with it.
    // C: pickup.c out_container
    pub(crate) fn lift_out(&mut self, obj: ItemId, container: ItemId, events: &mut Vec<GameEvent>) {
        // not modelled: touch_artifact (M7)
        self.pickup_encumbrance = 0; // C: use_container
        if !self.fatal_corpse_mistake(obj, events) {
            let quan = self.arena.items[obj].quantity;
            let lift = self.lift_object(obj, Some(container), quan, events);
            if self.lift(obj, lift, events) == Pickup::Asked {
                return;
            }
        }
        self.pickup_done(events);
    }
}

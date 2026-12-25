//! Picking up (C `pickup.c`): `,`, what comes out of a container, and the
//! answer to the question that a heavy load asks.

mod cat;
mod here;
mod lift;
mod loot;
mod loot_mon;
mod loot_moves;
mod stash;
mod tip;
mod tip_out;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::{is_clinger, is_floater, likes_lava};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{Fixture, FloorLine, Messages, WornPhrase};
use nethacked_types::{Buc, DoorState, ItemClass, Tile};

use crate::events::GameEvent;
use crate::invent::SortLoot;
use crate::question::{CallQuestion, LiftQuestion, PendingQuestion};
use crate::shk::cstr;
use crate::world::{say, SimulationWorld};
pub(crate) use lift::Lift;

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

    /// The pile `,` picks from: the objects at the hero's feet, top first, or
    /// the belongings of the engulfer she is inside (C `pickup`'s
    /// `objchain_p`).
    // C: pickup.c pickup
    pub fn pickup_pile(&self) -> Vec<ItemId> {
        match self.engulfer() {
            Some(mon) => self.minvent(mon),
            None => {
                let mut pile = self.arena.items_at_floor(self.hero_coord());
                pile.retain(|&o| self.worn.uchain != Some(o)); // all_but_uchain
                pile
            }
        }
    }

    /// `query_objlist`'s menu of `pile`: `sortloot` sorts it, which
    /// observes each object, and a blind hero without gloves feels a
    /// cockatrice corpse in it before she picks (`FEEL_COCKATRICE`): the
    /// look ends the pick up. Whether it did.
    // C: pickup.c query_objlist
    fn felt_in_menu(&mut self, pile: &[ItemId], events: &mut Vec<GameEvent>) -> bool {
        let sorted = self.sortloot(pile, SortLoot::Loot);
        let corpse = |w: &Self, o: ItemId| w.otyp(o) == Some(K::CORPSE);
        let felt = sorted
            .into_iter()
            .find(|&o| corpse(self, o) && self.will_feel_cockatrice(o, false));
        if felt.is_some() {
            let _ = self.look_here(0, false, events);
        }
        felt.is_some()
    }

    /// `,` with the picks of a menu: each is an index into the pile (the order
    /// of [`Self::pickup_pile`]: the top object is 0) and a count, 0 for all of
    /// it. A menu gives each object once, and nothing that is not there: an
    /// index out of range refuses the list. What the engulfer wears stays.
    // C: hack.c dopickup; pickup.c query_objlist
    pub(crate) fn dopickup_some(&mut self, picks: &[(usize, u32)], events: &mut Vec<GameEvent>) {
        let pile = self.pickup_pile();
        if pile.len() > 1 && self.felt_in_menu(&pile, events) {
            return;
        }
        for &obj in &pile {
            let _ = self.doname_with_price(obj); // pickup.c:1137
        }
        let mut list: Vec<(ItemId, u32)> = Vec::new();
        for (index, count) in picks {
            let Some(&obj) = pile.get(*index) else {
                return say(events, self.nothing_to_lift());
            };
            if self.worn_by_engulfer(obj, events) {
                continue;
            }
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
    /// has no `menustyle`), autopickup and `n_or_more`'s menu.
    // C: hack.c dopickup; pickup.c pickup
    fn pickup(&mut self, picks: Vec<(ItemId, u32)>, events: &mut Vec<GameEvent>) {
        if let Some(mon) = self.engulfer() {
            if self.minvent(mon).is_empty() {
                self.nothing_inside_to_pick_up(mon, events);
                return self.scheduler.hero_act(NORMAL_SPEED);
            }
            // C loot_mon: no engulfer bears a saddle, so it asks nothing
        } else if let Some(line) = self.out_of_reach_in_liquid() {
            return say(events, line.text(self.locale));
        } else if picks.is_empty() {
            // C pickup_checks takes no time
            return say(events, self.nothing_to_lift());
        } else if let Some(line) = self.cannot_reach_floor_line() {
            return say(events, &line);
        } else if self.only_looks(events) {
            return;
        }
        self.pickup_encumbrance = 0; // for pickup_prinv
        self.reset_justpicked();
        self.menu_pickup(picks, events);
    }

    /// `pickup_checks`'s water and lava, before it looks for objects: why
    /// the hero cannot reach what lies in them.
    // C: hack.c pickup_checks
    fn out_of_reach_in_liquid(&self) -> Option<FloorLine> {
        let tile = self.level.get_tile(self.hero_coord());
        let form = self.youmonst_data();
        let above = self.wwalking()
            || form.is_some_and(|d| is_floater(d) || is_clinger(d))
            || (self.flying() && !self.breathless());
        if tile.is_pool() {
            return match (above, self.plight.uinwater) {
                (true, _) => Some(FloorLine::CannotDive),
                (_, false) => Some(FloorLine::CannotSeeBottom),
                _ => None,
            };
        }
        if !tile.is_lava() {
            return None;
        }
        match (above, form.is_some_and(likes_lava)) {
            (true, _) => Some(FloorLine::CannotReachBottom),
            (_, false) => Some(FloorLine::WouldBurn),
            _ => None,
        }
    }

    /// What `,` says where no object lies. C has no line of its own for a
    /// ladder.
    // C: part of `pickup_checks` (hack.c)
    fn nothing_to_lift(&self) -> &'static str {
        let fixture = match *self.level.get_tile(self.hero_coord()) {
            Tile::Throne { looted } => Fixture::Throne { looted },
            Tile::Sink { .. } => Fixture::Sink,
            Tile::Grave { .. } => Fixture::Grave,
            Tile::Fountain { .. } => Fixture::Fountain,
            Tile::Door {
                state: DoorState::Open,
                ..
            } => Fixture::OpenDoor,
            Tile::Altar { .. } => Fixture::Altar,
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
            match self.pickup_object(obj, count, false, events) {
                Pickup::Nothing | Pickup::Taken => {}
                Pickup::Stop => break, // can't continue
                Pickup::Asked => {
                    if let Some(PendingQuestion::Lift(LiftQuestion { rest, .. })) =
                        &mut self.pending
                    {
                        *rest = picks.collect();
                    }
                    return;
                }
            }
            // the type of what turned to dust is asked about before the next
            if let Some(PendingQuestion::Call(CallQuestion { rest, .. })) = &mut self.pending {
                *rest = Some(picks.collect());
                return;
            }
        }
        if !self.plight.uswallow {
            self.hides_under_what_is_left(events);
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

    /// Picks up `count` of `obj` from the floor or the engulfer, 0 for all of
    /// it. `telekinesis`: not directly by hand.
    // not modelled: `fix_ghostly_obj` (M8)
    // C: pickup.c pickup_object
    pub(crate) fn pickup_object(
        &mut self,
        obj: ItemId,
        count: u32,
        telekinesis: bool,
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
        if self.worn.uchain == Some(obj) {
            return Pickup::Nothing; // do not pick up attached chain
        }
        if self.worn_by_engulfer(obj, events) || !self.touch_artifact(obj, events) {
            return Pickup::Nothing;
        }
        if self.fatal_corpse_mistake(obj, telekinesis, events)
            || self.rider_corpse_revival(obj, telekinesis, events)
        {
            return Pickup::Stop;
        }
        if self.otyp(obj) == Some(K::SCR_SCARE_MONSTER) {
            // process the count before the scrolls change: what she cannot
            // lift is left as it is
            count = self.carry_count(obj, None, count, false, events).count;
            if count < 1 {
                return Pickup::Stop;
            }
            if count < quan {
                obj = self.splitobj(obj, count);
            }
            if self.scare_monster_crumbles(obj, telekinesis, events) {
                return Pickup::Taken; // tried and failed; the loop goes on
            }
        }
        let lift = self.lift_object(obj, None, count, telekinesis, events);
        self.lift(obj, lift, events)
    }

    /// The states of a scroll of scare monster: picked up, it loses its
    /// blessing, then its one unspoilt time (`spe`), then turns to dust.
    /// Whether it did.
    // C: pickup.c pickup_object
    fn scare_monster_crumbles(
        &mut self,
        obj: ItemId,
        telekinesis: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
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
                say(
                    events,
                    Messages::scroll_turns_to_dust(quan, telekinesis, self.locale),
                );
                self.trycall(obj);
                self.useupf(obj, quan, events);
                true
            }
        }
    }

    /// What C does with `lift_object`'s result: on, or not at all. The
    /// question waits in [`Self::pending`].
    pub(crate) fn lift(&mut self, obj: ItemId, lift: Lift, events: &mut Vec<GameEvent>) -> Pickup {
        match lift {
            Lift::Stop => {
                self.not_lifted(obj);
                Pickup::Stop
            }
            Lift::Leave => {
                self.not_lifted(obj);
                Pickup::Nothing
            }
            Lift::Take(count) => {
                self.take_lifted(obj, count, events);
                Pickup::Taken
            }
            Lift::Ask { count, prompt } => {
                self.pending = Some(PendingQuestion::Lift(LiftQuestion {
                    item: obj,
                    count,
                    prompt,
                    rest: Vec::new(),
                    loot: None,
                    grapple: None,
                }));
                Pickup::Asked
            }
        }
    }

    /// A scroll of scare monster that stays on the floor is as good as new.
    // C: pickup.c lift_object
    pub(crate) fn not_lifted(&mut self, obj: ItemId) {
        let item = &self.arena.items[obj];
        let floor = matches!(item.location, ItemLocation::Floor(_));
        if floor && self.otyp(obj) == Some(K::SCR_SCARE_MONSTER) {
            self.arena.items[obj].enchantment = 0;
        }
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
    /// then (`addinv`), where its line counts it: the end of `pickup_object`
    /// and of `out_container` after `lift_object`.
    // C: pickup.c pickup_object, out_container
    fn take_lifted(&mut self, obj: ItemId, count: u32, events: &mut Vec<GameEvent>) {
        let obj = self.part_of(obj, count);
        let gold = self.arena.items[obj].class == ItemClass::Coin;
        if gold {
            self.observe_for_name(obj);
        }
        let container = match self.arena.items[obj].location {
            ItemLocation::InContainer(container) => Some(container),
            _ => None,
        };
        let obj = match container {
            Some(container) => self.out_container_take(obj, container, events),
            None => self.pick_obj(obj, events),
        };
        if gold {
            let prefix = self.load_prefix(container.is_some());
            let line = self.prinv_gold(prefix.as_deref(), count);
            return say(events, &line);
        }
        events.push(GameEvent::ItemPickedUp {
            actor: self.player_id,
            item: obj,
        });
        self.pickup_prinv(obj, count, container.is_some(), events);
    }

    /// C `pick_obj(otmp)`: `otmp` leaves the floor or the engulfer for the
    /// pack, by way of the bill if it lies in a shop; one taken from outside
    /// its shop is a burglary. The object it ended up in.
    // not modelled: newsym of its square, which the
    // clients draw from the world (M8)
    // C: pickup.c pick_obj
    pub(crate) fn pick_obj(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> ItemId {
        let at = self.get_obj_location(otmp);
        let shop = at.filter(|&c| {
            !self.plight.uswallow && self.worn.uball != Some(otmp) && self.costly_spot(c)
        });
        self.extract_self(otmp);
        // addinv() needs to be after addtobill() (so that object merger can
        // take otmp->unpaid into account) but before remote_burglary()
        // (which calls rob_shop() which calls setpaid())
        let mut robbed = None;
        if let Some(at) = shop {
            // addtobill cares about your location rather than the object's
            let fakeshop = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
            let saveushops = self.hero_rooms.ushops;
            self.hero_rooms.ushops = Default::default();
            self.hero_rooms.ushops[0] = fakeshop;
            self.addtobill(otmp, true, false, false, events);
            self.hero_rooms.ushops = saveushops;
            let unpaid = self.arena.items.get(otmp).is_some_and(|o| o.obj.unpaid);
            robbed = (unpaid && !cstr(&saveushops).contains(&fakeshop)).then_some(at);
        }
        let result = self.addinv(otmp, events);
        // if you're taking a shop item from outside the shop, make shk notice
        if let Some(at) = robbed {
            self.remote_burglary(at, events);
        }
        result
    }

    /// `out_container` after `lift_object` and the split: `obj` leaves
    /// `container` for the pack, billed when the container stands in a shop;
    /// the shopkeeper sees a digging tool. The object it ended up in.
    // C: pickup.c out_container
    fn out_container_take(
        &mut self,
        obj: ItemId,
        container: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> ItemId {
        // Remove the object from the list.
        self.extract_self(obj); // and removed_from_icebox
        let carried =
            self.arena.items[container].location == ItemLocation::CarriedBy(self.player_id);
        let at = self.get_obj_location(container).filter(|_| !carried);
        if !self.arena.items[obj].obj.unpaid && at.is_some_and(|c| self.costly_spot(c)) {
            self.addtobill(obj, false, false, false, events);
        }
        self.pick_pick(obj, events); // shopkeeper feedback
        self.addinv(obj, events)
    }

    /// `obj` leaves its list and is nowhere (`OBJ_FREE`); a corpse out
    /// of an ice box ages again.
    // C: pickup.c removed_from_icebox
    fn extract_self(&mut self, obj: ItemId) {
        let frozen = self.corpse_freeze_snapshot(obj);
        self.arena.items[obj].location = ItemLocation::Limbo;
        self.apply_corpse_freeze_transitions(frozen);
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
    pub fn lift_out(&mut self, obj: ItemId, container: ItemId, events: &mut Vec<GameEvent>) {
        self.pickup_encumbrance = 0; // C: use_container
        if self.touch_artifact(obj, events) && !self.fatal_corpse_mistake(obj, false, events) {
            let quan = self.arena.items[obj].quantity;
            let lift = self.lift_object(obj, Some(container), quan, false, events);
            if self.lift(obj, lift, events) == Pickup::Asked {
                return;
            }
        }
        self.pickup_done(events);
    }
}

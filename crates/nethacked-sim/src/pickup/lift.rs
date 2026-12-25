//! What the hero can and will lift (C `pickup.c`): the weights
//! (`delta_cwt`, `carry_count`) and the refusals and the question
//! (`lift_object`).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::throws_rocks;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::objnam::Cxn;
use nethacked_i18n::{grammar, objnam, LiftFrom, Messages};
use nethacked_types::{ItemClass, Locale};

use crate::events::GameEvent;
use crate::invent::hold::PICKUP_BURDEN;
use crate::invent::letters::INVLET_BASIC;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// What C's `carry_count` gives: how many can be lifted, and C
/// `max_capacity()` before and after.
pub(super) struct Load {
    pub(super) count: u32,
    before: i64,
    after: i64,
}

/// What C's `lift_object` gives: its -1, its 0, its 1 with the count, or the
/// question it asks.
pub(crate) enum Lift {
    Stop,
    Leave,
    Take(u32),
    Ask { count: u32, prompt: String },
}

/// C `GOLD_WT(n)`.
// C: pickup.c GOLD_WT
fn gold_wt(n: i64) -> i64 {
    (n + 50) / 100
}

/// C `GOLD_CAPACITY(w, n)`: how much gold fits the weight `w` beside `n`.
// C: pickup.c GOLD_CAPACITY
fn gold_capacity(w: i64, n: i64) -> i64 {
    w * -100 - (n + 50) - 1
}

impl SimulationWorld {
    /// Whether the hero touched a cockatrice corpse with bare hands, which
    /// ends the pick up, if not the game. `remotely`: it is a whip that does.
    // C: pickup.c fatal_corpse_mistake
    pub(crate) fn fatal_corpse_mistake(
        &mut self,
        obj: ItemId,
        remotely: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.u_safe_from_fatal_corpse(obj) || remotely {
            return false;
        }
        if self.stone_golem_instead(events) {
            return false;
        }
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

    /// C `max_capacity()`: below 0 while the hero can carry more.
    // C: hack.c max_capacity
    fn max_capacity(&self) -> i64 {
        i64::from(self.hero_carried_weight()) - 3 * i64::from(self.hero_weight_capacity())
    }

    /// Whether the load keeps the hero from most commands (C
    /// `near_capacity() >= EXT_ENCUMBER`).
    pub fn loaded_too_much(&self) -> bool {
        self.hero_encumbrance() >= EncumbranceTier::Overtaxed
    }

    /// C `check_capacity((char *) 0)`: whether the load refuses the command,
    /// with C's line.
    // C: hack.c check_capacity
    pub(crate) fn check_capacity(&self, events: &mut Vec<GameEvent>) -> bool {
        self.check_capacity_saying(Messages::too_much_stuff(self.locale), events)
    }

    /// C `check_capacity(str)`: whether the load refuses the command, with
    /// the caller's line.
    // C: hack.c check_capacity
    pub(crate) fn check_capacity_saying(&self, line: &str, events: &mut Vec<GameEvent>) -> bool {
        let refused = self.loaded_too_much();
        if refused {
            say(events, line);
        }
        refused
    }

    /// The weight of `quan` of `obj` (C sets `quan` and calls `weight`).
    fn weight_of(&mut self, obj: ItemId, quan: u32) -> i64 {
        let item = &mut self.arena.items[obj];
        if item.quantity == quan {
            return i64::from(self.arena.calculate_total_weight(obj));
        }
        let savequan = std::mem::replace(&mut item.quantity, quan);
        let owt = self.weight(obj);
        self.arena.items[obj].quantity = savequan;
        i64::from(owt)
    }

    /// How much lighter `container` gets without `obj`, whose weight is `owt`.
    // C: pickup.c delta_cwt
    fn delta_cwt(&mut self, container: ItemId, obj: ItemId, owt: i64) -> i64 {
        if self.otyp(container) != Some(K::BAG_OF_HOLDING) {
            return owt;
        }
        let full = i64::from(self.weight(container));
        // temporarily remove the object and calculate resulting weight
        let item = &mut self.arena.items[obj];
        let place = std::mem::replace(&mut item.location, ItemLocation::Limbo);
        let nwt = i64::from(self.weight(container));
        self.arena.items[obj].location = place;
        full - nwt
    }

    /// How many of `count` of `obj`, from the floor or out of `container`, the
    /// hero could carry. When it is not all of them, the line that says so.
    /// `telekinesis`: not directly by hand.
    // C: pickup.c carry_count
    pub(super) fn carry_count(
        &mut self,
        obj: ItemId,
        container: Option<ItemId>,
        count: u32,
        telekinesis: bool,
        events: &mut Vec<GameEvent>,
    ) -> Load {
        let hers = ItemLocation::CarriedBy(self.player_id);
        // C adjust_wt: what is in a carried bag weighs on her already
        let bag = container.filter(|&c| self.arena.items[c].location == hers);
        let is_gold = self.arena.items[obj].class == ItemClass::Coin;
        let iw = self.max_capacity();
        let owt = self.weight_of(obj, count);
        let mut wt = iw + owt;
        if let Some(bag) = bag {
            wt -= self.delta_cwt(bag, obj, owt);
        }
        if is_gold {
            // merged gold might affect cumulative weight
            let (umoney, count) = (i64::from(self.player_gold), i64::from(count));
            wt -= gold_wt(umoney) + gold_wt(count) - gold_wt(umoney + count);
        }
        if wt < 0 {
            return Load {
                count,
                before: iw,
                after: wt,
            };
        }
        // see how many we can lift
        let (qq, after) = match is_gold {
            true => self.liftable_gold(obj, bag, count, iw),
            false => self.liftable(obj, bag, count, (iw, wt)),
        };
        if qq < count {
            self.say_cannot_lift(obj, container, qq, telekinesis, events);
        }
        Load {
            count: qq,
            before: iw,
            after,
        }
    }

    /// `carry_count`'s loop: the most of `obj` that `iw` leaves room for, and
    /// the capacity with it.
    // C: pickup.c carry_count
    fn liftable(
        &mut self,
        obj: ItemId,
        bag: Option<ItemId>,
        count: u32,
        (iw, mut wt): (i64, i64),
    ) -> (u32, i64) {
        // there's only one, and we can't lift it
        if count <= 1 && count >= self.arena.items[obj].quantity {
            return (0, wt);
        }
        for qq in 1..=count {
            let mut ow = self.weight_of(obj, qq);
            if let Some(bag) = bag {
                ow -= self.delta_cwt(bag, obj, ow);
            }
            if iw + ow >= 0 {
                return (qq - 1, wt);
            }
            wt = iw + ow;
        }
        (count, wt)
    }

    /// `carry_count`'s rule for gold: a hundred weighs 1, rounded with what is
    /// in the purse.
    // C: pickup.c carry_count
    fn liftable_gold(
        &mut self,
        obj: ItemId,
        bag: Option<ItemId>,
        count: u32,
        iw: i64,
    ) -> (u32, i64) {
        let (umoney, count) = (i64::from(self.player_gold), i64::from(count));
        let mut iw = iw - gold_wt(umoney);
        let mut qq = gold_capacity(iw, umoney);
        if let Some(bag) = bag {
            let mut oow = 0;
            qq = 50 - umoney % 100 - 1;
            if qq < 0 {
                qq += 100;
            }
            while qq <= count {
                let ow = gold_wt(umoney + qq) - self.delta_cwt(bag, obj, gold_wt(qq));
                if iw + ow >= 0 {
                    break;
                }
                oow = ow;
                qq += 100;
            }
            iw -= oow;
            qq -= 100;
        }
        let qq = qq.clamp(0, count);
        (qq as u32, iw + gold_wt(umoney + qq))
    }

    /// `carry_count`'s line when she can lift only `qq` of them, or none.
    // C: pickup.c carry_count
    fn say_cannot_lift(
        &mut self,
        obj: ItemId,
        container: Option<ItemId>,
        qq: u32,
        telekinesis: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let what = self.doname_observe(obj);
        let from = container.map(|c| {
            let name = self.xname_observe(c);
            match loc {
                Locale::En => grammar::the(&name),
                Locale::Uk => name,
            }
        });
        let from = match from.as_deref() {
            Some(bag) => LiftFrom::Bag(bag),
            None if telekinesis => LiftFrom::Afar,
            None => LiftFrom::Here,
        };
        let line = if qq > 0 {
            Messages::can_only_lift(qq == 1, &what, from, loc)
        } else {
            let plural = objnam::is_plural(&self.obj_view(obj), self.whose(obj));
            let empty_handed = self.pack_is_empty();
            Messages::cannot_lift(&what, plural, from, empty_handed, loc)
        };
        say(events, &line);
    }

    /// Whether the hero can and will lift `count` of `obj`, from the floor or
    /// out of `container`. What she cannot lift is a stop. C asks here about a
    /// heavier load; the engine gives the question back. With `telekinesis`
    /// she leaves it without one.
    // C: pickup.c lift_object
    pub(super) fn lift_object(
        &mut self,
        obj: ItemId,
        container: Option<ItemId>,
        count: u32,
        telekinesis: bool,
        events: &mut Vec<GameEvent>,
    ) -> Lift {
        let otyp = self.otyp(obj);
        if otyp == Some(K::BOULDER) && self.sokoban_rules() {
            let what = self.xname_observe(obj);
            let hand = self.body_part(self.player_id, Part::Hand);
            let line = Messages::cannot_get_hands_around(hand, &what, self.locale);
            say(events, &line);
            return Lift::Stop;
        }
        // a loadstone is picked up by anybody, and a boulder by a giant,
        // whatever it weighs, and needs a letter only beside another one
        let giant = self.youmonst_data().is_some_and(throws_rocks);
        if otyp == Some(K::LOADSTONE) || (otyp == Some(K::BOULDER) && giant) {
            let has_one = self.invent().iter().any(|&o| self.otyp(o) == otyp);
            if self.inv_cnt(false) < INVLET_BASIC || !has_one || self.merge_choice(obj).is_some() {
                return Lift::Take(count);
            }
            let what = self.xname_observe(obj);
            let one = self.arena.items[obj].quantity == 1;
            say(
                events,
                &Messages::too_much_to_pick_up(&what, one, self.locale),
            );
            return Lift::Stop;
        }
        let load = self.carry_count(obj, container, count, telekinesis, events);
        if load.count < 1 {
            return Lift::Stop; // nothing lifted
        }
        if self.arena.items[obj].class != ItemClass::Coin
            && self.inv_cnt(false) >= INVLET_BASIC
            && self.merge_choice(obj).is_none()
        {
            let gold = self.gold_follows(obj);
            say(events, Messages::knapsack_full(gold, self.locale));
            return Lift::Stop;
        }
        self.ask_to_lift(obj, container.is_some(), load, telekinesis)
    }

    /// `lift_object`'s question, when the load would pass both the hero's
    /// encumbrance and `pickup_burden`.
    // C: pickup.c lift_object
    fn ask_to_lift(&mut self, obj: ItemId, removing: bool, load: Load, telekinesis: bool) -> Lift {
        let count = load.count;
        let prev_encumbr = self.hero_encumbrance().max(PICKUP_BURDEN);
        let next_encumbr = self.calc_capacity(load.after - load.before);
        if next_encumbr <= prev_encumbr {
            return Lift::Take(count);
        }
        if telekinesis {
            return Lift::Leave;
        }
        let prefix = Messages::load_prefix(next_encumbr as u8, removing, self.locale);
        let (suffix, something) = Messages::lift_continue(self.locale);
        let some = |v: &objnam::ObjView| objnam::ObjView {
            quan: count,
            ..v.clone()
        };
        let prompt = self.safe_qbuf_observe(
            &format!("{prefix} "),
            suffix,
            obj,
            &|v, loc| objnam::doname(&some(v), loc),
            Some(&|v, loc| objnam::ansimpleoname(&some(v), loc)),
            something,
        );
        Lift::Ask { count, prompt }
    }

    /// C `nxtobj(obj, GOLD_PIECE, ..)`: whether gold lies below `obj`, or
    /// after it in its container.
    // C: invent.c nxtobj
    fn gold_follows(&self, obj: ItemId) -> bool {
        let pile = match self.arena.items[obj].location {
            ItemLocation::Floor(at) => self.arena.items_at_floor(at),
            ItemLocation::InContainer(bag) => self.arena.items_in_container(bag),
            _ => Vec::new(),
        };
        // the pile runs top first: what follows `obj` lies below it
        let below = pile.into_iter().skip_while(|&o| o != obj).skip(1);
        below
            .into_iter()
            .any(|o| self.otyp(o) == Some(K::GOLD_PIECE))
    }
}

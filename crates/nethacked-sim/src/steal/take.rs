//! C `steal` (steal.c:343-614): the object a thief takes from the hero.

use nethacked_arena::{ActorId, HowLost, ItemId};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{mondata, ItemKindId as K, Prop, WornMask};
use nethacked_i18n::monnam::some_monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

/// The thief through `steal`: C's `mtmp`, `monkey_business`, `seen`,
/// `Monnambuf` and `named`.
pub(super) struct Theft {
    pub(super) mtmp: ActorId,
    pub(super) monkey: bool,
    pub(super) seen: bool,
    pub(super) monnambuf: String,
    pub(super) named: bool,
    pub(super) was_punished: bool,
}

/// What `steal` does with the object it picked (its labels `gotobj`,
/// `cant_take`, `nothing_to_steal`).
enum Target {
    Nothing,
    Keep,
    CantTake(ItemId),
    Take(ItemId),
}

impl SimulationWorld {
    /// C `steal(mtmp, objnambuf)`: the thief next to the hero takes one object
    /// of the pack, taking off a worn one first; `objnambuf` gets its `yname`.
    /// C's result: -1 the thief died, 0 she stays (also while armor comes off
    /// over turns), 1 she flees.
    // C: steal.c steal
    pub fn steal(
        &mut self,
        mtmp: ActorId,
        mut objnambuf: Option<&mut String>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if let Some(buf) = objnambuf.as_deref_mut() {
            buf.clear();
        }
        let monkey = self.mdat(mtmp).is_some_and(mondata::is_animal);
        let seen = self.canspotmon(&self.arena.actors[mtmp]);
        // the following is true if successful on first of two attacks.
        if !self.monnear(mtmp, self.hero_coord()) {
            return 0;
        }
        let monnambuf = some_monnam_cap(&self.augmented_view(mtmp), self.locale);
        let mut t = Theft {
            mtmp,
            monkey,
            seen,
            monnambuf,
            named: false,
            was_punished: self.punished(),
        };
        // food being eaten might already be used up
        if let Some(occ) = self.moveloop.occupation.clone() {
            self.maybe_finished_meal(&occ, events);
        }
        let icnt = self.inv_cnt(false); // don't include gold
        if icnt == 0 || (icnt == 1 && self.worn.uskin.is_some()) {
            return self.nothing_to_steal(&t, events);
        }
        let otmp = match self.steal_target(&t) {
            Target::Nothing => return self.nothing_to_steal(&t, events),
            Target::Keep => return 0,
            Target::CantTake(otmp) => return self.cant_take(&t, otmp, events),
            Target::Take(otmp) => otmp,
        };
        // animals can't overcome curse stickiness nor unlock chains
        if monkey && (self.monkey_stuck(otmp) || self.can_carry(mtmp, otmp) == 0) {
            return self.cant_take(&t, otmp, events);
        }
        // not modelled: a leash's leashmon and o_unleash (M7)
        let was_doffing = self.doffing(otmp);
        // stop_donning, then "you're going to notice the theft..."
        self.notice_theft(otmp, events);
        if let Some(ret) = self.steal_worn(&mut t, otmp, was_doffing, events) {
            return ret;
        }
        self.steal_it_away(t, otmp, objnambuf, events)
    }

    /// steal.c:400-452: a ring the hero shows off, else a weighted pick
    /// (`retry`) and the outer gear that covers it; a boulder that the
    /// thief cannot throw is picked again once.
    fn steal_target(&mut self, t: &Theft) -> Target {
        let mut otmp = self.adorned_ring(t.monkey);
        let mut retrycnt = 0;
        loop {
            let Some(o) = otmp.take().or_else(|| self.steal_pick()) else {
                return Target::Nothing;
            };
            // gotobj:
            // C's o_ids start at 2: a stealoid of 0 (no theft) matches none
            let stealoid = self.attack.stealoid;
            if stealoid != 0 && self.arena.items[o].obj.o_id == stealoid {
                return Target::Keep;
            }
            let rocks = self.mdat(t.mtmp).is_some_and(mondata::throws_rocks);
            if self.otyp(o) == Some(K::BOULDER) && !rocks {
                retrycnt += 1;
                if retrycnt == 1 {
                    continue;
                }
                return Target::CantTake(o);
            }
            return Target::Take(o);
        }
    }

    /// steal.c:400-408: a nymph goes for a ring of adornment on a bare hand.
    fn adorned_ring(&self, monkey: bool) -> Option<ItemId> {
        let adornment = self.uprop(Prop::Adorned).extrinsic;
        if monkey || self.worn_in(ArmorSlot::Gloves).is_some() {
            None // skip ring special cases
        } else if adornment & WornMask::W_RINGL.0 != 0 {
            self.worn.slot(WornMask::W_RINGL)
        } else if adornment & WornMask::W_RINGR.0 != 0 {
            self.worn.slot(WornMask::W_RINGR)
        } else {
            None
        }
    }

    /// steal.c:410-448 (`retry`): worn armor and accessories weigh 5, the rest
    /// 1; a suit under a cloak and gold weigh nothing. Then gloves over a
    /// ring, the weapon over gloves, a cloak over the suit, a cloak or suit
    /// over the shirt are taken instead.
    fn steal_pick(&mut self) -> Option<ItemId> {
        let (uarm, uarmc) = (
            self.worn_in(ArmorSlot::Suit),
            self.worn_in(ArmorSlot::Cloak),
        );
        let worn = WornMask(WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0);
        let weighed: Vec<(ItemId, u32)> = self
            .invent()
            .into_iter()
            .filter(|&o| {
                (uarm.is_none() || Some(o) != uarmc)
                    && self.worn.uskin != Some(o)
                    && self.arena.items[o].class != ItemClass::Coin
            })
            .map(|o| {
                (
                    o,
                    if self.owornmask(o).intersects(worn) {
                        5
                    } else {
                        1
                    },
                )
            })
            .collect();
        let total: u32 = weighed.iter().map(|(_, w)| w).sum();
        if total == 0 {
            return None;
        }
        let mut tmp = self.rn2(total) as i64;
        let (mut otmp, _) = *weighed.iter().find(|(_, w)| {
            tmp -= i64::from(*w);
            tmp < 0
        })?;
        let uarmg = self.worn_in(ArmorSlot::Gloves);
        let uarmu = self.worn_in(ArmorSlot::Shirt);
        // can't steal ring(s) while wearing gloves
        if self.owornmask(otmp).intersects(WornMask::W_RING) && uarmg.is_some() {
            otmp = uarmg?;
        }
        if Some(otmp) == uarmg && self.uwep().is_some() {
            otmp = self.uwep()?;
        } else if (Some(otmp) == uarm || Some(otmp) == uarmu) && uarmc.is_some() {
            otmp = uarmc?; // C's two branches, for the suit and for the shirt
        } else if Some(otmp) == uarmu && uarm.is_some() {
            otmp = uarm?;
        }
        Some(otmp)
    }

    /// steal.c:461-473: whether the hero could not give `otmp` up herself
    /// (an animal cannot overcome a curse).
    // not modelled: u.uhandedness, the hero is right-handed, so
    // RING_ON_PRIMARY is uright (M7)
    fn monkey_stuck(&self, otmp: ItemId) -> bool {
        if self.worn.uball == Some(otmp) {
            return true; // effectively worn; curse is implicit
        }
        if Some(otmp) == self.uquiver() || (Some(otmp) == self.uswapwep() && !self.worn.twoweap()) {
            return false; // not really worn; curse doesn't matter
        }
        let cursed = self.arena.items[otmp].buc == nethacked_types::Buc::Cursed;
        let uwep = self.uwep();
        (cursed && self.owornmask(otmp).bits() != 0)
            || (Some(otmp) == self.worn.slot(WornMask::W_RINGR) && self.welded(uwep))
            || (Some(otmp) == self.worn.slot(WornMask::W_RINGL)
                && self.welded(uwep)
                && self.bimanual(uwep))
    }

    /// steal.c:374-399 (`nothing_to_steal`): the thief finds nothing she wants;
    /// C's 1, she flees.
    pub(super) fn nothing_to_steal(&mut self, t: &Theft, events: &mut Vec<GameEvent>) -> i32 {
        let loc = self.locale;
        // nymphs might target uchain if invent is empty; monkeys won't; hero
        // becomes unpunished but nymph ends up empty handed
        let chain = self.worn.uchain.filter(|_| !t.monkey);
        if let Some(chain) = chain.filter(|_| self.rn2(4) != 0) {
            self.worn_item_removal(t.mtmp, chain, events);
            return 1;
        }
        let buried = self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall;
        if buried && !t.monkey && self.rn2(4) == 0 {
            // a buried ball is not tracked via uball and there is no chain
            say(events, &Messages::takes_off_unseen_chain(&t.monnambuf, loc));
            let mut dummy = false;
            self.openholdingtrap(self.player_id, &mut dummy, events);
            return 1;
        }
        let line = if self.blind() {
            Messages::rob_nothing(None, false, loc)
        } else if self.inv_cnt(true) > self.inv_cnt(false) {
            Messages::rob_nothing(Some(&t.monnambuf), true, loc)
        } else {
            Messages::rob_nothing(Some(&t.monnambuf), false, loc)
        };
        say(events, &line);
        1 // let her flee
    }

    /// steal.c:479-488 (`cant_take`): she gives up; the fewer objects the
    /// hero has, the likelier she runs away (1) rather than tries again (0).
    pub(super) fn cant_take(
        &mut self,
        t: &Theft,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let how = self.rn2(4) as usize; // ROLL_FROM(how)
        let armor = self.owornmask(otmp).intersects(WornMask::W_ARMOR);
        let what = match armor {
            true => self.armor_simple_name(otmp).to_string(),
            false => self.yname_observe(otmp),
        };
        let line = Messages::steal_gives_up(&t.monnambuf, how, armor, &what, self.locale);
        say(events, &line);
        let n = self.inv_cnt(false) as u32 / 5 + 2;
        i32::from(self.rn2(n) == 0)
    }

    /// steal.c:586-613: `otmp` leaves the pack for the thief's: "She stole
    /// ..." after the line of her taking it off, else "<Mon> stole ...".
    fn steal_it_away(
        &mut self,
        mut t: Theft,
        otmp: ItemId,
        objnambuf: Option<&mut String>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        // do this before removing it from inventory
        if let Some(buf) = objnambuf {
            *buf = self.yname_observe(otmp);
        }
        // not when she took off an attached iron ball
        if !self.h_or_e(Prop::Conflict) && (!t.was_punished || self.punished()) {
            self.arena.actors[t.mtmp].mon.mavenge = true;
        }
        if self.is_unpaid(otmp) {
            self.subfrombill_ushops(otmp, events);
        }
        self.freeinv(otmp);
        let nymph = self.mdat(t.mtmp).is_some_and(|d| d.glyph == 'n'); // S_NYMPH
        if self.last_msg(events) == PlnMsg::MonTakesOffItem && nymph {
            t.named = true;
        }
        let name = self.doname_observe(otmp);
        let line = match t.named {
            true => Messages::she_stole(&name, self.locale),
            false => Messages::monster_stole(&t.monnambuf, &name, self.locale),
        };
        events.push(GameEvent::ItemStolen {
            actor: t.mtmp,
            item: otmp,
        });
        say(events, &line);
        self.encumber_msg(events);
        let item = &self.arena.items[otmp];
        let corpse = self.otyp(otmp) == Some(K::CORPSE);
        let could_petrify = corpse && self.corpse_def(item).is_some_and(mondata::touch_petrifies);
        self.arena.items[otmp].obj.how_lost = HowLost::Stolen;
        self.mpickobj(t.mtmp, otmp, events);
        let gloved = self.arena.actors[t.mtmp].mon.misc_worn_check & WornMask::W_ARMG.0 != 0;
        if could_petrify && !gloved {
            self.minstapetrify(t.mtmp, true, events);
            return -1;
        }
        if self.hero_helpless() {
            0
        } else {
            1
        }
    }
}

//! What comes out of a container the hero tips (C pickup.c `tipcontainer`,
//! `tipcontainer_checks`), of a bag of tricks (makemon.c `bagotricks`) and of
//! a horn of plenty (mkobj.c `hornoplenty`).

use nethacked_arena::{ItemId, ItemLocation, MApType};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{capitalize_first, HornGift, Messages};
use nethacked_types::ItemClass;

use crate::actions::equipment::resolve_item_def;
use crate::end::{Killer, MAGICAL_EXPLOSION};
use crate::events::GameEvent;
use crate::helpless::{MultiReason, NoMoveMsg};
use crate::mon_types::MmFlags;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// How the things of one container fall.
#[derive(Clone, Copy)]
struct Spill {
    into: Option<ItemId>,
    /// The hero is not on the floor herself.
    highdrop: bool,
    altarizing: bool,
    /// Their names follow one another on one list.
    terse: bool,
    /// They are a shop's until they are billed.
    shop: bool,
}

/// How many lines the hero has been told.
fn told(events: &[GameEvent]) -> usize {
    let line = |e: &&GameEvent| matches!(e, GameEvent::LogMessage { .. });
    events.iter().filter(line).count()
}

impl SimulationWorld {
    pub(super) fn carries(&self, obj: ItemId) -> bool {
        self.arena.items[obj].location == ItemLocation::CarriedBy(self.player_id)
    }

    /// C `tipcontainer(box)` once she has said where to: `target`, a
    /// container of hers, or the floor.
    // C: pickup.c tipcontainer
    pub(super) fn tipcontainer(
        &mut self,
        bx: ItemId,
        target: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) {
        let here = self.hero_coord();
        let held = self.carries(bx);
        let costly = self.costly_spot(here);
        if !self.tipcontainer_checks(bx, target, false, events)
            || target.is_some_and(|t| !self.tipcontainer_checks(t, None, true, events))
        {
            return;
        }
        let swallowed = self.plight.uswallow;
        let highdrop = !swallowed && !self.can_reach_floor(true);
        let altarizing = !swallowed && self.on_altar();
        let spill = Spill {
            into: target,
            highdrop,
            altarizing,
            terse: !(highdrop || altarizing || costly),
            shop: !held && costly,
        };
        self.arena.items[bx].obj.cknown = true;
        let many = self.arena.items_in_container(bx).len() > 1;
        let into = target.map(|t| self.xname_observe(t));
        let line = Messages::objects_spill(many, into.as_deref(), spill.terse, self.locale);
        say(events, &line);
        let loss = self.tip_things(bx, spill, events);
        if loss != 0 {
            let unit = self.currency(loss);
            say(events, &Messages::owe_for_lost(loss, &unit, self.locale));
        }
        if (held || target.is_some()) && self.ending.game.is_none() {
            self.encumber_msg(events);
        }
    }

    /// The loop of `tipcontainer`; what she owes for what a cursed bag lost.
    // C: pickup.c tipcontainer, is_boh_item_gone
    fn tip_things(&mut self, bx: ItemId, mut spill: Spill, events: &mut Vec<GameEvent>) -> i64 {
        let mut loss = 0;
        let held = self.carries(bx);
        let record = &self.arena.items[bx];
        let cursed_mbag = record.is_bag_of_holding && record.buc.is_cursed();
        // where the box is: at her feet, or in her pack
        let at = self.hero_coord();
        let mut things = self.arena.items_in_container(bx).into_iter().peekable();
        while let Some(otmp) = things.next() {
            if self.ending.game.is_some() {
                break;
            }
            self.extract_self(otmp); // and removed_from_icebox
            self.arena.items[otmp].obj.lay_at(at);
            if cursed_mbag && self.rn2(13) == 0 {
                loss += self.mbag_item_gone(held, otmp, events);
                // the short list is no longer appropriate
                spill.terse = false;
                continue;
            }
            if spill.shop {
                self.tipcontainer_bill(otmp, events);
                self.move_ctx.suppress_price += 1; // doname formatting
            }
            let blown = match spill.into {
                Some(target) => self.tip_into(otmp, target, events),
                None => {
                    self.tip_down(otmp, &mut spill, things.peek().is_some(), events);
                    false
                }
            };
            if spill.shop {
                self.move_ctx.suppress_price -= 1; // reset
            }
            if blown {
                break; // the bag it went into is gone; stop tipping
            }
        }
        loss
    }

    /// One thing falls to the floor, or into the engulfer.
    // C: pickup.c tipcontainer
    fn tip_down(
        &mut self,
        otmp: ItemId,
        spill: &mut Spill,
        more: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if spill.highdrop {
            // might break or fall down stairs; handles altars itself
            return self.hitfloor(otmp, true, events);
        }
        if spill.altarizing {
            self.doaltarobj(otmp, events);
        } else if !spill.terse {
            self.say_tipped_drops(otmp, events);
        } else {
            let end = if more { ',' } else { '.' };
            say(events, &format!("{}{end}", self.doname_observe(otmp)));
        }
        let before = told(events);
        self.dropy(otmp, events);
        if told(events) != before {
            spill.terse = false; // the list has been interrupted
        }
    }

    fn say_tipped_drops(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let surface = self.surface(self.hero_coord());
        let (name, plural) = (self.doname_observe(obj), self.is_plural(obj));
        let line = Messages::tipped_drops(&name, plural, surface, self.locale);
        say(events, &line);
    }

    /// One thing goes into the container `target`; true if that blew up.
    // not modelled: livelog_printf (M8)
    // C: pickup.c tipcontainer
    fn tip_into(&mut self, otmp: ItemId, target: ItemId, events: &mut Vec<GameEvent>) -> bool {
        if !self.arena.items[target].is_bag_of_holding || !self.bag_explodes(otmp) {
            self.put_in_container(target, otmp, events);
            return false;
        }
        // explicitly mention what item is triggering the explosion
        let (name, plural) = (self.doname_observe(otmp), self.is_plural(otmp));
        let line = Messages::tumbles_and_blasts(&name, plural, self.locale);
        say(events, &line);
        if self.otyp(otmp) == Some(K::BAG_OF_HOLDING) {
            self.do_boh_explosion(otmp, events); // one bag of holding into another
        }
        self.obfree(otmp);
        self.do_boh_explosion(target, events);
        self.useup(target);
        let dmg = self.d(6, 6) as i32;
        self.losehp(dmg, Killer::an(MAGICAL_EXPLOSION), events);
        true
    }

    /// C `tipcontainer_checks(box, targetbox, allowempty) == TIPCHECK_OK`.
    // C: pickup.c tipcontainer_checks
    fn tipcontainer_checks(
        &mut self,
        bx: ItemId,
        target: Option<ItemId>,
        allowempty: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // an unknown bag of tricks can be named, but it takes nothing: it is
        // opened, so applied once, before anything is tipped
        if let Some(bag) = target.filter(|t| self.otyp(*t) == Some(K::BAG_OF_TRICKS)) {
            self.bagotricks(bag, false, events);
            return false;
        }
        self.arena.items[bx].obj.lknown = true;
        let loc = self.locale;
        if self.arena.items[bx].locked {
            let name = self.thesimpleoname(bx);
            say(events, &Messages::tipped_locked(&name, loc));
            false
        } else if self.arena.items[bx].trapped {
            // she is not reaching inside but she still handles it
            let _ = self.chest_trap(bx, Part::Hand, false, events);
            // even if the trap fails, you've used up this turn
            if !self.hero_helpless() && self.ending.game.is_none() {
                self.nomul_helpless(1, NoMoveMsg::Silent, MultiReason::TippingAContainer);
            }
            false
        } else if matches!(self.otyp(bx), Some(K::BAG_OF_TRICKS | K::HORN_OF_PLENTY)) {
            if target.is_none_or(|t| self.tipcontainer_checks(t, None, true, events)) {
                self.tip_charges(bx, target, events);
            }
            false // done already
        } else if self.is_schroedingers_box(bx) {
            self.tip_quantum_box(bx, events) || allowempty
        } else if !allowempty && !self.has_contents(bx) {
            self.arena.items[bx].obj.cknown = true;
            let who = capitalize_first(&self.thesimpleoname(bx));
            say(events, &Messages::container_empty(&who, false, loc));
            false
        } else {
            true
        }
    }

    /// The box with Schroedinger's cat is tipped: whether the corpse is in it.
    // C: part of tipcontainer_checks (pickup.c)
    fn tip_quantum_box(&mut self, bx: ItemId, events: &mut Vec<GameEvent>) -> bool {
        self.observe_quantum_cat(bx, true, true, events);
        let dead = self.has_contents(bx);
        if !dead {
            // evidently a live cat came out
            let your = self.shk_your_cap(bx);
            say(events, &Messages::box_now_empty(&your, self.locale));
        }
        self.arena.items[bx].obj.cknown = true;
        dead
    }

    /// A bag of tricks or a horn of plenty is applied until it is empty or
    /// nothing more comes.
    // C: pickup.c tipcontainer_checks
    fn tip_charges(&mut self, bx: ItemId, target: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let bag = self.otyp(bx) == Some(K::BAG_OF_TRICKS);
        let old_spe = self.arena.items[bx].enchantment;
        let here = self.hero_coord();
        let billed = !self.carries(bx) && self.costly_spot(here);
        if billed && !self.arena.items[bx].obj.no_charge {
            self.addtobill(bx, false, false, true, events);
        }
        let mut totseen = 0;
        loop {
            let (came, seen) = match bag {
                true => self.bagotricks(bx, true, events),
                false => (self.hornoplenty(bx, true, target, events), 0),
            };
            totseen += seen;
            if came == 0 || self.arena.items[bx].enchantment <= 0 || self.ending.game.is_some() {
                break;
            }
        }
        if self.arena.items[bx].enchantment < old_spe {
            if bag && totseen == 0 {
                say(events, Messages::nothing_seems_to_happen(self.locale));
            }
            // check_unpaid_usage wants to see a non-zero charge count
            self.arena.items[bx].enchantment = old_spe;
            self.check_unpaid_usage(bx, true, events);
            self.arena.items[bx].enchantment = 0; // empty
            self.arena.items[bx].obj.cknown = true;
        }
        if billed && !self.arena.items[bx].obj.no_charge {
            if let Some(shkp) = self.shop_keeper(self.inside_shop(here)) {
                self.subfrombill(bx, shkp, events);
            }
        }
    }

    /// C `bagotricks(bag, tipping, &seencount)`: how many monsters came, and
    /// how many of them she sees.
    // C: makemon.c bagotricks
    pub(crate) fn bagotricks(
        &mut self,
        bag: ItemId,
        tipping: bool,
        events: &mut Vec<GameEvent>,
    ) -> (u32, u32) {
        let loc = self.locale;
        let kind = K::BAG_OF_TRICKS;
        if self.arena.items[bag].enchantment < 1 {
            // a bag known to be empty gives the line of an empty container
            let obj = &self.arena.items[bag].obj;
            let line = match tipping && obj.cknown {
                true => Messages::its_empty(loc),
                false => Messages::nothing_happens(loc),
            };
            say(events, line);
            // now known to be empty if sufficiently discovered
            if obj.dknown && self.oc_name_known(kind) {
                self.arena.items[bag].obj.cknown = true;
            }
            return (0, 0);
        }
        self.consume_obj_charge(bag, !tipping, events);
        let mut creatcnt = 1;
        if self.rn2(23) == 0 {
            creatcnt += self.rnd(7);
        }
        let (mut moncount, mut seecount) = (0, 0);
        for _ in 0..creatcnt {
            let here = self.hero_coord();
            let Some(mtmp) = self.makemon(None, Some(here), MmFlags::NONE, events) else {
                continue;
            };
            moncount += 1;
            let mon = &self.arena.actors[mtmp];
            let itself = matches!(mon.mon.m_ap_type, MApType::Nothing | MApType::Monster);
            seecount += u32::from((self.canseemon(mon) && itself) || self.sensemon(mon));
        }
        if seecount > 0 {
            if self.arena.items[bag].obj.dknown {
                self.makeknown(kind);
            }
        } else if !tipping {
            say(
                events,
                match moncount {
                    0 => Messages::nothing_happens(loc),
                    _ => Messages::nothing_seems_to_happen(loc),
                },
            );
        }
        (moncount, seecount)
    }

    /// C `hornoplenty(horn, tipping, targetbox)`: how many things came. What
    /// an applied horn gives goes to her pack.
    // C: mkobj.c hornoplenty
    pub(crate) fn hornoplenty(
        &mut self,
        horn: ItemId,
        tipping: bool,
        target: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> u32 {
        let loc = self.locale;
        if self.arena.items[horn].enchantment < 1 {
            say(events, Messages::nothing_happens(loc));
            self.arena.items[horn].obj.cknown = true;
            return 0;
        }
        self.consume_obj_charge(horn, !tipping, events);
        let (obj, what) = self.horn_gift();
        say(events, Messages::horn_spills(what, loc));
        self.arena.items[obj].buc = self.arena.items[horn].buc;
        // the use of a shop's horn makes what comes out the shop's
        if self.arena.items[horn].obj.unpaid {
            self.addtobill(obj, false, false, tipping, events);
        }
        self.move_ctx.suppress_price += 1;
        if !tipping {
            self.hold_horn_gift(obj, events);
        } else if let Some(target) = target {
            self.put_in_container(target, obj, events);
            self.encumber_msg(events);
        } else if !self.can_reach_floor(true) {
            self.hitfloor(obj, true, events); // altar check, message, drop
        } else {
            match self.on_altar() {
                true => self.doaltarobj(obj, events),
                false => self.say_tipped_drops(obj, events),
            }
            self.dropy(obj, events);
        }
        self.move_ctx.suppress_price -= 1;
        if self.arena.items[horn].obj.dknown {
            self.makeknown(K::HORN_OF_PLENTY);
        }
        1
    }

    /// What an applied horn gave goes to her pack, or slips from her.
    // C: part of `hornoplenty` (mkobj.c)
    fn hold_horn_gift(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let away = self.is_airlevel() || self.is_waterlevel() || self.no_floor_here();
        let verb = Messages::wish_falls_verb(away, true, false, loc);
        let it = self.aobjnam_observe(obj, Some(verb));
        let oops = match self.plight.uswallow {
            true => Messages::wish_out_of_reach(&it, loc),
            false => Messages::wish_falls(&it, away, false, loc),
        };
        self.hold_another_object(obj, Some(oops), None, events);
    }

    /// What a horn of plenty makes: food, or one time in thirteen a potion
    /// without magic.
    // C: mkobj.c hornoplenty
    fn horn_gift(&mut self) -> (ItemId, HornGift) {
        if self.rn2(13) != 0 {
            let obj = self.mkobj(Some(ItemClass::Food), false);
            if self.otyp(obj) == Some(K::FOOD_RATION) && self.rn2(7) == 0 {
                self.set_otyp(obj, K::LUMP_OF_ROYAL_JELLY);
            }
            return (obj, HornGift::Food);
        }
        let obj = self.mkobj(Some(ItemClass::Potion), false);
        let magic = resolve_item_def(&self.arena.items[obj], &self.ruleset);
        if magic.is_some_and(|d| d.oc_magic) {
            let otyp = loop {
                let otyp = self.rnd_class(K::POT_BOOZE, K::POT_WATER);
                if otyp != K::POT_SICKNESS {
                    break otyp;
                }
            };
            self.set_otyp(obj, otyp);
            // oil uses the age differently from other potions
            if otyp == K::POT_OIL {
                self.fixup_oil(obj, None);
            }
        }
        let what = match self.arena.items[obj].quantity {
            1 => HornGift::Potion,
            _ => HornGift::Potions,
        };
        (obj, what)
    }
}

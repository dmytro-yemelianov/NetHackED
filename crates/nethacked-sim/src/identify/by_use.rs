//! Identification by use: what wearing a ring (C `do_wear.c learnring`),
//! zapping a wand (`zap.c learnwand`), reading a scroll (`read.c
//! learnscroll`) or drinking a potion (`potion.c dopotion`) teaches.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::props::intrinsic::{FROMOUTSIDE, INTRINSIC};
use nethacked_data::{objclass, ItemKindId as K, Prop};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass};

use crate::actions::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::end::more_experienced;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `obj->dknown`.
    pub(crate) fn dknown(&self, id: ItemId) -> bool {
        self.arena.items.get(id).is_some_and(|i| i.obj.dknown)
    }

    /// C `obj->bknown`.
    pub(crate) fn bknown(&self, id: ItemId) -> bool {
        self.arena.items.get(id).is_some_and(|i| i.obj.bknown)
    }

    /// C `obj->known = 1`: a worn garment's enchantment shows in the status
    /// line's AC. C's `update_inventory` is display only.
    pub(crate) fn set_known(&mut self, id: ItemId) {
        if let Some(item) = self.arena.items.get_mut(id) {
            item.obj.known = true;
        }
    }

    /// C `makeknown(obj->otyp)`.
    // C: hack.h makeknown
    pub(crate) fn makeknown_obj(&mut self, id: ItemId) {
        if let Some(otyp) = self.otyp(id) {
            self.makeknown(otyp);
        }
    }

    /// Handles ring discovery: an observed effect tells the type of a ring
    /// the hero has seen, and then a charged ring's enchantment.
    // C: do_wear.c learnring
    pub(crate) fn learnring(&mut self, ring: ItemId, observed: bool) {
        let Some(ringtype) = self.otyp(ring) else {
            return;
        };
        // if effect was observable then we usually discover the type
        if observed {
            if self.oc_name_known(ringtype) {
                self.observe_object(ring);
            } else if self.dknown(ring) {
                self.makeknown(ringtype);
            }
        }
        // make enchantment of charged ring known (might be +0)
        let charged = objclass(ringtype.obj_index()).charged;
        if self.dknown(ring) && self.oc_name_known(ringtype) && charged {
            self.set_known(ring);
        }
    }

    /// Wand discovery, with special handling of a blinded hero. `obj` is the
    /// wand or wand-like tool whose effect was observable; a spell's fake
    /// book teaches nothing. No caller yet: the engine has none of the C
    /// functions that call it (zap.c M5, doengrave M7, mon_adjust_speed M5).
    // C: zap.c learnwand
    pub fn learnwand(&mut self, obj: ItemId) {
        let Some(otyp) = self.otyp(obj) else {
            return;
        };
        if self.oclass(obj) == Some(ItemClass::Spellbook) {
            return;
        }
        if self.oc_name_known(otyp) {
            // treat this item as having been seen even if hero is blinded
            self.observe_object(obj);
            return;
        }
        // in case it was picked up while blind and then zapped without
        // examining inventory after regaining sight (bypassing xname)
        if !self.blind() {
            self.observe_object(obj);
        }
        // make the discovery iff we know what we're manipulating
        if self.dknown(obj) {
            self.makeknown(otyp);
        }
    }

    /// The scroll type becomes known, with a little experience; false when it
    /// was known.
    // C: read.c learnscrolltyp
    pub(crate) fn learnscrolltyp(&mut self, scrolltyp: K) -> bool {
        if self.oc_name_known(scrolltyp) {
            return false;
        }
        self.makeknown(scrolltyp);
        more_experienced(&mut self.progress, 0, 10);
        true
    }

    /// The hero read `sobj` and saw what it does. It is a copy: the engine
    /// uses the scroll up first. It's implied that its `dknown` is set.
    // C: read.c learnscroll
    pub(crate) fn learnscroll(&mut self, sobj: &ItemRecord) {
        let otyp = resolve_item_def(sobj, &self.ruleset).and_then(|def| def.id);
        if let Some(otyp) = otyp.filter(|_| sobj.class != ItemClass::Spellbook) {
            self.learnscrolltyp(otyp);
        }
    }

    /// `doread` after the scroll's effect: `known` is C's `gk.known`, what
    /// the effect gave away.
    // C: read.c doread
    pub(crate) fn doread_learns(&mut self, scroll: &ItemRecord, known: bool) {
        if known {
            self.learnscroll(scroll);
        }
        // not modelled: else trycall(scroll), naming the scroll (D2); the
        // gk.known of the seffect_* the engine has no effect for (M7)
    }

    /// The pack's curses lift; an object known to be cursed, and now known
    /// not to be, gives the scroll away.
    // C: read.c seffect_remove_curse
    pub(crate) fn scroll_uncurses_pack(&mut self) {
        for id in self.arena.items_carried_by(self.player_id) {
            let Some(obj) = self.arena.items.get_mut(id) else {
                continue;
            };
            let cursed = obj.buc == Buc::Cursed;
            obj.buc = nethacked_core::buc::uncurse(obj.buc);
            if cursed && obj.obj.bknown {
                self.learnscrolltyp(K::SCR_REMOVE_CURSE);
            }
        }
    }

    /// `chwepon`'s discovery: the hero sees a weapon of known enchantment
    /// `oldspe` glow. A scroll that lowers it must be known to be cursed.
    // C: wield.c chwepon
    pub(crate) fn chwepon_learns(&mut self, otmp: &ItemRecord, uwep: ItemId, oldspe: i8) {
        let Some(weapon) = self.arena.items.get(uwep) else {
            return; // it evaporated
        };
        let lowered = weapon.enchantment < oldspe;
        let amount = weapon.enchantment != oldspe;
        if !self.blind() && weapon.obj.known && amount && (!lowered || otmp.obj.bknown) {
            self.makeknown(K::SCR_ENCHANT_WEAPON);
        }
    }

    /// An unknown scroll of charging says what it is.
    // C: read.c seffect_charging
    pub(crate) fn charging_scroll_shown(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) {
        if !self.oc_name_known(K::SCR_CHARGING) {
            say(events, Messages::this_is_a_charging_scroll(self.locale));
            self.learnscroll(sobj);
        }
    }

    /// An unknown scroll of genocide says what it is. Returns C's `gk.known`.
    // C: read.c seffect_genocide
    pub(crate) fn genocide_scroll_shown(&self, events: &mut Vec<GameEvent>) -> bool {
        if !self.oc_name_known(K::SCR_GENOCIDE) {
            say(events, Messages::found_a_scroll_of_genocide(self.locale));
        }
        true
    }

    /// The potions of C `peffects` the engine ports, then what drinking them
    /// teaches; false for any other potion. `otmp` is a copy: the engine uses
    /// the potion up first.
    // C: potion.c dopotion
    pub(crate) fn dopotion(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) -> bool {
        let Some(otyp) = resolve_item_def(otmp, &self.ruleset).and_then(|def| def.id) else {
            return false;
        };
        let cursed = otmp.buc == Buc::Cursed;
        let mut potion_nothing = false;
        // C's gp.potion_unkn of each peffect_*: how many things went unnoticed
        let mut potion_unkn = match otyp {
            K::POT_GAIN_ABILITY => {
                potion_nothing = !cursed && self.fixed_abil();
                cursed
            }
            K::POT_RESTORE_ABILITY => true,
            K::POT_GAIN_LEVEL => cursed,
            _ => false,
        };
        if otyp == K::POT_SPEED {
            self.peffect_speed(otmp.buc, events);
        } else if !potion_nothing && !self.quaff_attribute_potion(otmp, events) {
            return false;
        }
        if potion_nothing {
            potion_unkn = true;
            let text = Messages::peculiar_feeling(self.hallucination(), self.locale);
            say(events, text);
        }
        if otmp.obj.dknown && !self.oc_name_known(otyp) && !potion_unkn {
            self.makeknown(otyp);
            more_experienced(&mut self.progress, 0, 10);
        }
        // not modelled: else trycall(otmp), naming the potion (D2)
        true
    }

    /// A potion of speed: fast for a while, and a little faster for good
    /// unless it is cursed.
    // C: potion.c peffect_speed
    fn peffect_speed(&mut self, buc: Buc, events: &mut Vec<GameEvent>) {
        // not modelled: Wounded_legs, the potion heals them instead (M7)
        let bcsign = match buc {
            Buc::Blessed => 1,
            Buc::Uncursed => 0,
            Buc::Cursed => -1,
        };
        let duration = self.rn1(10, 100 + 60 * bcsign);
        self.speed_up(duration, events);
        let intrinsic = self.uprop(Prop::Fast).intrinsic & INTRINSIC != 0;
        if buc != Buc::Cursed && !intrinsic {
            say(events, Messages::quickness_feels_natural(self.locale));
            self.set_intrinsic(Prop::Fast, FROMOUTSIDE);
        }
    }

    /// The hero becomes very fast temporarily.
    // C: potion.c speed_up
    pub(crate) fn speed_up(&mut self, duration: i32, events: &mut Vec<GameEvent>) {
        let text = if self.very_fast() {
            Messages::legs_get_new_energy(self.locale)
        } else {
            Messages::suddenly_moving_faster(self.fast(), self.locale)
        };
        say(events, text);
        self.exercise(Attr::Dex, true, events);
        self.incr_itimeout(Prop::Fast, duration);
    }
}

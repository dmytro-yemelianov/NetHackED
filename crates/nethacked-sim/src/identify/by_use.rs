//! Identification by use: what wearing a ring (C `do_wear.c learnring`),
//! zapping a wand (`zap.c learnwand`), reading a scroll (`read.c
//! learnscroll`) or drinking a potion (`potion.c dopotion`) teaches.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_data::{objclass, ItemKindId as K, Prop};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use super::by_quaff::Quaffed;
use crate::actions::equipment::resolve_item_def;
use crate::attributes::Attr;
use crate::end::more_experienced;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The C type of a copied object.
    pub(crate) fn kind_of(&self, obj: &ItemRecord) -> Option<K> {
        resolve_item_def(obj, &self.ruleset).and_then(|def| def.id)
    }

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
    /// book teaches nothing. `by_zap` calls it for the zaps. not modelled:
    /// the calls of doengrave (M7) and mon_adjust_speed (M7).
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
        if let Some(otyp) = self
            .kind_of(sobj)
            .filter(|_| sobj.class != ItemClass::Spellbook)
        {
            self.learnscrolltyp(otyp);
        }
    }

    /// `doread` after the scroll's effect: `known` is C's `gk.known`, what
    /// the effect gave away.
    // C: read.c doread
    pub(crate) fn doread_learns(&mut self, scroll: &ItemRecord, known: bool) {
        if known {
            self.learnscroll(scroll);
        } else {
            self.trycall_used(scroll);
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

    /// `peffects`, then what drinking the potion teaches. `otmp` is a copy:
    /// the engine uses the potion up first. `fromsink` is C's
    /// `otmp->fromsink`.
    // C: potion.c dopotion
    pub(crate) fn dopotion(
        &mut self,
        otmp: &ItemRecord,
        fromsink: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let otyp = self.kind_of(otmp);
        // a type of the ruleset's own has no effect
        let quaffed = otyp.map_or(Quaffed::Nothing, |otyp| {
            self.peffects(otyp, otmp, fromsink, events)
        });
        if quaffed == Quaffed::Asked || self.ending.game.is_some() {
            return; // the answer goes on; C: done() does not come back
        }
        if quaffed == Quaffed::Nothing {
            let text = Messages::peculiar_feeling(self.hallucination(), self.locale);
            say(events, text);
        }
        match quaffed {
            Quaffed::Shown => self.potion_shown(otyp.filter(|_| otmp.obj.dknown)),
            _ => self.trycall_used(otmp),
        }
    }

    /// The end of `dopotion` when the effect showed: the type of the potion,
    /// if she saw it, becomes known, with a little experience.
    // C: potion.c dopotion
    pub(crate) fn potion_shown(&mut self, seen: Option<K>) {
        if let Some(otyp) = seen.filter(|otyp| !self.oc_name_known(*otyp)) {
            self.makeknown(otyp);
            more_experienced(&mut self.progress, 0, 10);
        }
    }

    /// `peffects` of the false book of a spell, whose effect is a potion's.
    // C: potion.c peffects
    pub(crate) fn peffects_of_spell(&mut self, otmp: &ItemRecord, events: &mut Vec<GameEvent>) {
        match self.kind_of(otmp) {
            Some(K::SPE_HASTE_SELF) => {
                self.peffect_speed(false, otmp, events);
            }
            Some(K::SPE_RESTORE_ABILITY) => self.peffect_restore_ability(otmp.buc, false, events),
            Some(K::SPE_INVISIBILITY) => {
                self.peffect_invisibility(otmp, events);
            }
            Some(K::SPE_LEVITATION) => {
                self.peffect_levitation(otmp, events);
            }
            Some(K::SPE_DETECT_MONSTERS) => {
                self.peffect_monster_detection(otmp, events);
            }
            Some(K::SPE_DETECT_TREASURE) => {
                self.peffect_object_detection(otmp, events);
            }
            _ => {}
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

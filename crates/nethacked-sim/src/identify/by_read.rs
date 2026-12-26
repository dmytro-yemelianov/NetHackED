//! Reading (C `read.c` `doread`): what the hero is told as she reads and the
//! scroll of remove curse.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_core::conducts::record_read;
use nethacked_data::{
    mondata, objclass, ItemKindId as K, MonsterDef, MonsterSound, Skill, WornMask,
};
use nethacked_i18n::{Messages, SaddleGlow, Unreadable};
use nethacked_types::{Buc, ItemClass};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::question::{PositionPurpose, TeleportAfter};
use crate::sight::UTrapType;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `Confusion`.
    // C: youprop.h Confusion
    pub(crate) fn confusion(&self) -> bool {
        self.hero.afflictions.transient.confused > 0
    }

    /// `doread` refuses a blind hero what she cannot make out: any spellbook
    /// but the Book of the Dead, and a scroll she never saw. It takes no time.
    // C: read.c doread
    pub(crate) fn cannot_read_blind(&self, obj: &ItemRecord, events: &mut Vec<GameEvent>) -> bool {
        if !self.blind() {
            return false;
        }
        let what = match (obj.class, self.kind_of(obj)) {
            (_, Some(K::SPE_BOOK_OF_THE_DEAD)) => return false,
            (_, Some(K::SPE_NOVEL)) => Unreadable::Novel,
            (ItemClass::Spellbook, _) => Unreadable::Spellbook,
            (ItemClass::Scroll, _) if !obj.obj.dknown => Unreadable::Scroll,
            _ => return false,
        };
        say(events, Messages::blind_cannot_read(what, self.locale));
        true
    }

    /// `can_chant` of the hero.
    // C: mondata.c can_chant
    pub(crate) fn can_chant(&self) -> bool {
        let voiceless = |d: &MonsterDef| {
            mondata::is_silent(d)
                || !mondata::has_head(d)
                || matches!(d.msound, MonsterSound::Buzz | MonsterSound::Burble)
        };
        !self.strangled() && !self.youmonst_data().is_some_and(voiceless)
    }

    /// The command `r`: refused under too great a load; what she reads is no
    /// longer just picked up.
    // C: read.c doread
    pub(crate) fn doread(&mut self, idx: usize, events: &mut Vec<GameEvent>) {
        if self.check_capacity(events) {
            return;
        }
        if let Some(&id) = self.invent().get(idx) {
            self.arena.items[id].obj.pickup_prev = false;
        }
        events.extend(self.handle_read(idx));
    }

    /// `doread` up to the effect of the scroll `id`, whose copy is `scroll`:
    /// the hero is literate, the scroll goes, and she is told so. Blank paper
    /// stays, and is all there is to it. Returns C's `gk.known` so far.
    // C: read.c doread, seffect_blank_paper, seffect_charging
    pub(crate) fn doread_scroll(
        &mut self,
        id: ItemId,
        scroll: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let (blind, otyp) = (self.blind(), self.kind_of(scroll));
        if otyp == Some(K::SCR_BLANK_PAPER) {
            say(events, Messages::scroll_is_blank(blind, self.locale));
            return true;
        }
        self.arena.items[id].obj.in_use = true; // now being read
        record_read(&mut self.conducts);
        let silently = !self.can_chant();
        // "a few scroll feedback messages describe something happening to the
        // scroll itself, so avoid "it disappears" for those"
        let cursed = scroll.buc == Buc::Cursed;
        let stays = otyp == Some(K::SCR_FIRE) || (otyp == Some(K::SCR_REMOVE_CURSE) && cursed);
        let line = Messages::scroll_is_read(blind, stays, silently, self.locale);
        say(events, &line);
        if self.confusion() {
            let halluc = self.hallucination();
            let line = Messages::confused_reading(halluc, silently, self.locale);
            say(events, line);
        }
        // the engine uses the scroll up before its effect; C after it, as
        // useup_read does, but for seffect_charging
        if !Self::scroll_goes_last(otyp) {
            self.useup(id);
        }
        false
    }

    /// A scroll of teleportation: to another level if it is cursed or she is
    /// confused. C's `gk.known`; the answer to `level_tele`'s question makes
    /// the type known by itself.
    // C: read.c seffect_teleportation
    pub(crate) fn seffect_teleportation(
        &mut self,
        sobj: &ItemRecord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.exercise(Attr::Wis, true, events); // seffects, just for trying
        if self.confusion() || sobj.buc == Buc::Cursed {
            return !self.level_tele(TeleportAfter::Scroll, events);
        }
        // learnscroll is scrolltele's
        self.scrolltele(Some(sobj), PositionPurpose::Teleport, events);
        false
    }

    /// `seffect_remove_curse`: the curses of what the hero uses lift, or with
    /// a blessed scroll those of the whole pack. An object known to be
    /// cursed, and now known not to be, gives the scroll away.
    // C: read.c seffect_remove_curse
    pub(crate) fn seffect_remove_curse(&mut self, sobj: &ItemRecord, events: &mut Vec<GameEvent>) {
        let confused = self.confusion();
        let halluc = self.hallucination();
        let line = Messages::remove_curse_feels(halluc, confused, self.locale);
        say(events, line);
        if sobj.buc == Buc::Cursed {
            say(events, Messages::scroll_disintegrates(self.locale));
            return;
        }
        for obj in self.invent() {
            let coin = self.oclass(obj) == Some(ItemClass::Coin);
            if coin || !(sobj.buc == Buc::Blessed || self.remove_curse_finds(obj)) {
                continue;
            }
            // water price varies by curse/bless status
            let water = self.otyp(obj) == Some(K::POT_WATER);
            let shop_h2o = water && self.arena.items[obj].obj.unpaid;
            if confused {
                self.buc_of_lit(obj, |w, obj| w.blessorcurse(obj, 2), events);
                if !self.arena.items.contains_key(obj) {
                    continue; // her second weapon, dropped where nothing lasts
                }
                // lose knowledge of this object's curse/bless state
                self.set_bknown(obj, false);
                // blessorcurse() only affects uncursed items so no need to
                // worry about price of water going down
                if shop_h2o && self.arena.items[obj].buc != Buc::Uncursed {
                    self.alter_cost(obj, 0); // price goes up
                }
            } else if self.arena.items[obj].buc == Buc::Cursed {
                if shop_h2o {
                    self.costly_alteration(obj, crate::shk::COST_UNCURS, events);
                }
                self.buc_of_lit(obj, Self::uncurse, events);
                if self.bknown(obj) {
                    self.learnscrolltyp(K::SCR_REMOVE_CURSE);
                }
            }
        }
        self.uncurse_saddle(confused, events);
        if self.punished() && !confused {
            self.unpunish(events);
        }
        if self.plight.utrap != 0 && self.plight.utraptype == UTrapType::BuriedBall {
            self.buried_ball_to_freedom(events);
            let leg = self.body_part(self.player_id, Part::Leg);
            say(events, &Messages::clasp_vanishes(leg, self.locale));
        }
    }

    /// A rider's saddle is treated as part of her pack; its glow shows.
    // C: part of read.c seffect_remove_curse
    fn uncurse_saddle(&mut self, confused: bool, events: &mut Vec<GameEvent>) {
        let steed = self.usteed();
        let Some(saddle) = steed.and_then(|s| self.which_armor(s, WornMask::W_SADDLE)) else {
            return;
        };
        if confused {
            self.blessorcurse(saddle, 2);
            self.arena.items[saddle].obj.bknown = false; // skip set_bknown()
        } else if self.is_cursed(saddle) {
            self.uncurse(saddle);
            self.saddle_glows(saddle, SaddleGlow::Amber, events);
        }
    }

    /// Whether `seffect_remove_curse` counts `obj` as in use: worn or
    /// wielded, the alternate weapon in two-weapon combat, what the quiver
    /// is for, or a loadstone.
    // C: read.c seffect_remove_curse
    fn remove_curse_finds(&self, obj: ItemId) -> bool {
        let Some(otyp) = self.otyp(obj) else {
            return self.owornmask(obj).bits() != 0;
        };
        let aside = WornMask::W_BALL.bits() | WornMask::W_ART.bits() | WornMask::W_ARTI.bits();
        let worn = self.owornmask(obj).bits() & !aside != 0;
        let counts = if self.uswapwep() == Some(obj) {
            self.worn.twoweap()
        } else if self.uquiver() == Some(obj) {
            match self.oclass(obj) {
                // mergeable weapon test covers ammo, missiles, spears,
                // daggers & knives
                Some(ItemClass::Weapon) => objclass(otyp.obj_index()).merge,
                Some(ItemClass::Gem) => self.uslinging(),
                _ => false,
            }
        } else {
            true
        };
        (worn && counts) || otyp == K::LOADSTONE || self.leash_in_use(obj)
    }

    /// C `uslinging()`: a sling is wielded. Gems, flint and rocks have the
    /// negated skill, `-P_SLING`.
    // C: obj.h uslinging
    pub(crate) fn uslinging(&self) -> bool {
        let uwep = self.uwep().and_then(|id| self.weapon_obj(id));
        uwep.is_some_and(|w| w.skill == Some((Skill::Sling, false)))
    }
}

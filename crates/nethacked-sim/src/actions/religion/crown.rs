//! The hero is crowned (pray.c `gcrownu`), and what a god gives lies at her
//! feet (`at_your_feet`).

use nethacked_arena::ItemId;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, Prop, RoleId};
use nethacked_i18n::{makeplural, Messages, PrayerLine, ThroneLine};
use nethacked_types::{Alignment, ItemClass, Skill};
use nethacked_types::{ONAME_GIFT, ONAME_KNOW_ARTI};

use crate::events::GameEvent;
use crate::spell::SpellKnowledge;
use crate::trap::parts::Part;
use crate::weapon::{is_weptool, weapon_type};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `ok_wep(o)`: a weapon or a tool used as one.
    // C: pray.c gcrownu
    pub(super) fn ok_wep(&self, obj: Option<ItemId>) -> bool {
        obj.and_then(|o| self.weapon_obj(o))
            .is_some_and(|o| o.class == ItemClass::Weapon || is_weptool(o.class, o.skill))
    }

    /// C `at_your_feet(str)`: `what` is the caller's `str`.
    // C: pray.c at_your_feet
    pub(super) fn at_your_feet(&self, what: &str, events: &mut Vec<GameEvent>) {
        let what = Some(what).filter(|_| !self.blind());
        let line = match self.engulfer() {
            // barrier between you and the floor
            Some(mon) => {
                let into = self.engulfer_stomach_name(mon);
                Messages::drops_into(what, &into, self.locale)
            }
            None => {
                let feet = makeplural(self.body_part(self.player_id, Part::Foot));
                Messages::at_your_feet(what, self.levitation(), &feet, self.locale)
            }
        };
        say(events, &line);
    }

    /// C `verbalize` of a line of the god's.
    pub(super) fn god_says(&self, line: PrayerLine, events: &mut Vec<GameEvent>) {
        let words = line.text(self.locale);
        say(events, &Messages::verbalize(words, self.locale));
    }

    /// C `gcrownu()`: the god crowns the hero, and arms her.
    // not modelled: the livelog of the title and of the gift (M8)
    // C: pray.c gcrownu
    pub(super) fn gcrownu(&mut self, events: &mut Vec<GameEvent>) {
        self.crowning_intrinsics();
        let align = self.hero_alignment();
        self.godvoice(align, None, events);
        let class_gift = self.crowning_book();
        let uwep = self.uwep();
        let mut obj = uwep.filter(|_| self.ok_wep(uwep));
        // the artifact of the title: is it in her hand, is it in the game
        let art = match align {
            Alignment::Chaotic => "ART_STORMBRINGER",
            _ => "ART_VORPAL_BLADE",
        };
        let in_hand = self.u_wield_art(art);
        let already_exists = self.exist_artifact(art);
        let title = match align {
            Alignment::Lawful => 1,
            Alignment::Neutral => 2,
            _ => 3,
        };
        self.plight.uevent.uhand_of_elbereth = title;
        match align {
            Alignment::Lawful => self.god_says(PrayerLine::HandOfElbereth, events),
            Alignment::Neutral => self.god_says(PrayerLine::EnvoyOfBalance, events),
            _ => {
                let souls = (!already_exists || in_hand) && class_gift.is_none();
                let words = Messages::chosen_for_my_glory(souls, self.locale);
                say(events, &Messages::verbalize(words, self.locale));
            }
        }
        if let Some(book) = class_gift {
            obj = Some(self.crowned_with_book(book, events));
            // when getting a new book for known spell, enhance currently
            // wielded weapon rather than the book
            if self.known_spell(book) != SpellKnowledge::Unknown && self.ok_wep(uwep) {
                obj = uwep; // to be blessed,&c
            }
        }
        let gifted = class_gift.is_some(); // already got bonus above
        match align {
            Alignment::Lawful => self.crown_lawful(obj, gifted, events),
            _ if gifted => {}
            _ if obj.is_some() && in_hand => self.title_sword_sounds(obj, align, events),
            _ if !already_exists => obj = Some(self.gift_of_sword(align, events)),
            _ => {}
        }
        self.crowned_skill(obj, align, events);
        self.crowned_weapon(obj, gifted, events);
        // lastly, confer an extra skill slot/credit beyond the up-to-29 you
        // can get from gaining experience levels
        self.add_weapon_skill(1, events);
    }

    // C: part of `gcrownu` (pray.c)
    fn crowning_intrinsics(&mut self) {
        for prop in [
            Prop::SeeInvis,
            Prop::FireRes,
            Prop::ColdRes,
            Prop::ShockRes,
            Prop::SleepRes,
            Prop::PoisonRes,
        ] {
            self.set_intrinsic(prop, FROMOUTSIDE);
        }
    }

    /// Acquire the sword's skill regardless of weapon or gift.
    // C: part of `gcrownu` (pray.c)
    fn crowned_skill(
        &mut self,
        obj: Option<ItemId>,
        align: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        let (art, skill) = match align {
            Alignment::Lawful => ("ART_EXCALIBUR", Skill::LongSword),
            Alignment::Neutral => ("ART_VORPAL_BLADE", Skill::LongSword),
            _ => ("ART_STORMBRINGER", Skill::BroadSword),
        };
        self.unrestrict_weapon_skill(skill as i32, events);
        if self.is_art(obj, art) {
            self.discover_named(obj, events);
        }
    }

    /// `discover_artifact` of the artifact `obj` is.
    fn discover_named(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        if let Some(m) = obj.and_then(|o| self.get_artifact(o)) {
            self.discover_artifact(m, events);
        }
    }

    /// `gcrownu`'s `class_gift`: the book of a Wizard or a Monk.
    // C: part of `gcrownu` (pray.c)
    fn crowning_book(&self) -> Option<K> {
        let unarmed = self
            .uwep()
            .is_none_or(|o| self.arena.items[o].artifact_id.is_none());
        let (wizard, monk) = (RoleId::Wizard, RoleId::Monk);
        if self.role_is(wizard)
            && !self.u_wield_art("ART_VORPAL_BLADE")
            && !self.u_wield_art("ART_STORMBRINGER")
            && self.carrying(K::SPE_FINGER_OF_DEATH).is_none()
        {
            Some(K::SPE_FINGER_OF_DEATH)
        } else if self.role_is(monk) && unarmed && self.carrying(K::SPE_RESTORE_ABILITY).is_none() {
            // monks rarely wield a weapon
            Some(K::SPE_RESTORE_ABILITY)
        } else {
            None
        }
    }

    // C: part of `gcrownu` (pray.c)
    fn crowned_with_book(&mut self, book: K, events: &mut Vec<GameEvent>) -> ItemId {
        let obj = self.mksobj(book, true, false);
        self.bless(obj);
        self.arena.items[obj].obj.bknown = true; // ok to skip set_bknown()
        self.observe_object(obj);
        let what = self.ansimpleoname(obj); // the line capitalizes it (C upstart)
        self.at_your_feet(&what, events);
        self.dropy(obj, events);
        self.gods.ugifts += 1;
        obj
    }

    /// A long sword in her hand becomes Excalibur.
    // C: part of `gcrownu` (pray.c)
    fn crown_lawful(&mut self, obj: Option<ItemId>, gifted: bool, events: &mut Vec<GameEvent>) {
        let Some(obj) = obj.filter(|&o| {
            let plain = self.arena.items[o].artifact_id.is_none();
            !gifted && plain && self.otyp(o) == Some(K::LONG_SWORD)
        }) else {
            return;
        };
        if !self.blind() {
            self.pray_say(PrayerLine::SwordShines, events);
        }
        self.oname_artifact(obj, "ART_EXCALIBUR", ONAME_GIFT | ONAME_KNOW_ARTI, events);
        if self.is_art(Some(obj), "ART_EXCALIBUR") {
            self.gods.ugifts += 1;
        }
    }

    /// Vorpal Blade or Stormbringer, in her hand already.
    // not modelled: hcolor's random color of a hallucination (display RNG, M8)
    // C: part of `gcrownu` (pray.c)
    fn title_sword_sounds(
        &mut self,
        obj: Option<ItemId>,
        align: Alignment,
        events: &mut Vec<GameEvent>,
    ) {
        let Some(obj) = obj else {
            return;
        };
        if align == Alignment::Neutral {
            let what = self.xname(obj);
            say(events, &Messages::goes_snicker_snack(&what, self.locale));
        } else {
            say(events, Messages::black_sword_hums(self.locale));
        }
        self.observe_object(obj);
    }

    /// Vorpal Blade or Stormbringer, new, at her feet.
    // C: part of `gcrownu` (pray.c)
    fn gift_of_sword(&mut self, align: Alignment, events: &mut Vec<GameEvent>) -> ItemId {
        let (base, art, line) = match align {
            Alignment::Neutral => (K::LONG_SWORD, "ART_VORPAL_BLADE", PrayerLine::VorpalSword),
            _ => (K::RUNESWORD, "ART_STORMBRINGER", PrayerLine::BlackSword),
        };
        let obj = self.mksobj(base, false, false);
        self.oname_artifact(obj, art, ONAME_GIFT | ONAME_KNOW_ARTI, events);
        self.arena.items[obj].enchantment = 1;
        self.at_your_feet(line.text(self.locale), events);
        self.dropy(obj, events);
        self.gods.ugifts += 1;
        obj
    }

    /// Enhance weapon regardless of alignment or artifact status.
    // C: part of `gcrownu` (pray.c)
    fn crowned_weapon(&mut self, obj: Option<ItemId>, gifted: bool, events: &mut Vec<GameEvent>) {
        if let Some(obj) = obj.filter(|_| self.ok_wep(obj)) {
            self.bless(obj);
            let item = &mut self.arena.items[obj];
            (item.erosion, item.obj.oeroded2) = (0, 0);
            item.proofed = true;
            (item.obj.bknown, item.obj.rknown) = (true, true); // ok to skip set_bknown()
            item.enchantment = item.enchantment.max(1);
            // acquire skill in this weapon
            let skill = weapon_type(self.weapon_obj(obj).as_ref());
            self.unrestrict_weapon_skill(skill.map_or(0, |s| s as i32), events);
        } else if !gifted {
            // opportunity knocked, but there was nobody home...
            let unworthy = ThroneLine::Unworthy;
            say(events, unworthy.text(self.locale));
        }
    }
}

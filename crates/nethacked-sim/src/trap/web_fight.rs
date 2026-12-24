//! The hero cuts a web with `F` (C hack.c `domove_fight_web`), and the word
//! for what she cuts it with (C weapon.c `weapon_descr`), card T2.

use nethacked_arena::ItemId;
use nethacked_data::symbols::OBJECT_CLASS_SYMS;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::grammar::{an, makeplural, makesingular};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass, Locale, Skill, SkillLevel, TrapType};

use crate::events::GameEvent;
use crate::mkobj::kinds::is_pudding;
use crate::u_init::is_graystone;
use crate::weapon::{is_ammo, weapon_type, WeaponObj};
use crate::world::{say, SimulationWorld};

/// C `is_blade(obj)` (obj.h): the skills from `P_DAGGER` to `P_SABER`, those
/// of the axe and the pick-axe between them; no polearms.
// C: obj.h is_blade
pub(crate) fn is_blade(obj: &WeaponObj) -> bool {
    let blades = Skill::Dagger as u8..=Skill::Saber as u8;
    let of_blades = |s: Skill| blades.contains(&(s as u8));
    obj.class == ItemClass::Weapon && obj.skill.is_some_and(|(s, ammo)| !ammo && of_blades(s))
}

/// C `def_oc_syms[oclass].name`.
fn class_name(class: ItemClass) -> &'static str {
    let mut syms = OBJECT_CLASS_SYMS.iter();
    syms.find(|s| s.class == class).map_or("", |s| s.name)
}

impl SimulationWorld {
    /// C `weapon_descr(obj)`: the word for the kind of weapon `obj` is, in
    /// English.
    // C: weapon.c weapon_descr
    pub(crate) fn weapon_descr(&self, obj: &WeaponObj) -> String {
        let ammo = is_ammo(obj.class, obj.skill);
        let descr = match (weapon_type(Some(obj)), obj.otyp) {
            // not a weapon or weptool: use item class name; override class
            // name for things where it sounds strange and for things that
            // aren't unexpected to find being wielded
            (None, Some(K::CORPSE)) => "corpse",
            (None, Some(K::TIN)) => "tin",
            (None, Some(K::EGG)) => "egg",
            (None, Some(K::STATUE)) => "statue",
            (None, Some(K::BOULDER)) => "boulder",
            (None, Some(K::TOWEL)) => "towel",
            (None, Some(K::TIN_OPENER)) => "tin opener",
            (None, otyp @ Some(_)) if is_pudding(otyp) => "glob",
            (None, _) => class_name(obj.class),
            (Some(Skill::Sling), Some(K::ROCK)) if ammo => "stone",
            (Some(Skill::Sling), otyp) if ammo && is_graystone(otyp) => "stone",
            // avoid "rock"; what about known glass?
            (Some(Skill::Sling), _) if ammo && obj.class == ItemClass::Gem => "gem",
            (Some(Skill::Sling), _) if ammo => class_name(obj.class),
            (Some(Skill::Bow), _) if ammo => "arrow",
            (Some(Skill::Crossbow), _) if ammo => "bolt",
            (Some(Skill::Flail), Some(K::GRAPPLING_HOOK)) => "hook",
            // even if "dwarvish mattock" hasn't been discovered yet
            (Some(Skill::PickAxe), Some(K::DWARVISH_MATTOCK)) => "mattock",
            (Some(skill), _) => Messages::skill_name(skill, false, Locale::En),
        };
        makesingular(descr)
    }

    /// `domove_fight_web`'s name of what she wields, one of it or more, or
    /// of both weapons: "You can't cut a web with a mace or a club!"
    // C: hack.c domove_fight_web
    fn cant_cut_web(&mut self, uwep: &WeaponObj, second: Option<&WeaponObj>) -> String {
        if self.locale != Locale::En {
            let (one, two) = (self.doname(uwep.id), second.map(|o| self.doname(o.id)));
            return Messages::cant_cut_a_web(&one, two.as_deref(), self.locale);
        }
        let uwepbuf = self.weapon_descr(uwep);
        // when dual wielding, second weapon will only be mentioned if it has
        // a different type description from primary
        let scndbuf = second.map(|o| (o.quan, self.weapon_descr(o)));
        let other = scndbuf.filter(|(_, scndbuf)| *scndbuf != uwepbuf);
        let same_two = second.is_some() && other.is_none();
        let uwepstr = if ["armor", "food", "venom"].contains(&uwepbuf.as_str()) {
            // non-weapon item wielded, of a type where an() would result in
            // weird phrasing; dual wield not possible
            uwepbuf
        } else if uwep.quan == 1 && !same_two {
            an(&uwepbuf)
        } else {
            makeplural(&uwepbuf)
        };
        let scndstr = other.map(|(quan, scndbuf)| match quan {
            1 => an(&scndbuf),
            _ => makeplural(&scndbuf),
        });
        Messages::cant_cut_a_web(&uwepstr, scndstr.as_deref(), self.locale)
    }

    /// C `domove_fight_web(x, y)`: with `F` (C `context.forcefight`, which
    /// the caller knows) the hero cuts the web she has seen at `at`. Whether
    /// she did or tried, which takes the move.
    // C: hack.c domove_fight_web
    pub(crate) fn domove_fight_web(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let trap = self.level.traps.get(&at);
        if !trap.is_some_and(|t| t.trap_type == TrapType::Web && t.tseen) {
            return false;
        }
        let locale = self.locale;
        let wtype = self.uwep_skill_type();
        let level = wtype.map_or(SkillLevel::Restricted, |s| self.hero.skills.level(s));
        // minus_2: restricted or unskilled: -1, basic: 0, skilled: 1,
        // expert: 2, master: 3, grandmaster: 4
        let wskill_minus_2 = (level as i32).max(SkillLevel::Unskilled as i32) - 2;
        let weapon = |w: &Self, id: Option<ItemId>| id.and_then(|id| w.weapon_obj(id));
        let uwep = weapon(self, self.uwep());
        let second = weapon(self, self.uswapwep()).filter(|_| self.worn.twoweap);
        // for weaponless, adjust the chance to succeed rather than maybe
        // make two tries
        let roll = self.rn2(match uwep {
            Some(_) => 20,
            None => (45 - 5 * wskill_minus_2) as u32,
        }) as i32;
        // C attacks(AD_FIRE, uwep): of artilist.h only Fire Brand has FIRE
        // for its attack
        let sting = self.u_wield_art("ART_STING");
        if let Some(uwep) = uwep
            .as_ref()
            .filter(|_| sting || self.u_wield_art("ART_FIRE_BRAND"))
        {
            let name = self.bare_artifactname_observe(uwep.id); // guaranteed success
            say(
                events,
                &Messages::artifact_through_web(&name, sting, locale),
            );
            self.deltrap(at, events);
            return true;
        }
        if let Some(uwep) = uwep.as_ref().filter(|w| !is_blade(w)) {
            if !second.as_ref().is_some_and(is_blade) {
                let line = self.cant_cut_web(uwep, second.as_ref());
                say(events, &line);
                return true;
            }
        }
        // weapon is ok; check whether hit is successful. For weaponless,
        // 'roll' was adjusted above
        let bonus = uwep.as_ref().map_or(0, |w| w.spe + wskill_minus_2);
        if roll > self.acurrstr() - 2 + bonus {
            say(events, Messages::web_ineffectually(uwep.is_some(), locale));
            return true;
        }
        say(
            events,
            Messages::you_cut_through_web(uwep.is_some(), locale),
        );
        // doesn't break "never hit with a wielded weapon" conduct
        self.use_skill(wtype, 1, events);
        self.deltrap(at, events);
        true
    }
}

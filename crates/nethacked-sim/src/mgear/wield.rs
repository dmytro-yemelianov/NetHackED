//! A monster takes a weapon in hand, and lets it go (C weapon.c). What it
//! chooses is in `select.rs`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::{humanoid, is_neuter, type_is_pname};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_i18n::{objnam, Messages, MonGender, MonHand, Welded};
use nethacked_types::AttackType;

use super::species;
use crate::events::GameEvent;
use crate::mon_types::Launcher;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

/// C `enum wpn_chk_flags` (monst.h:28) in `weapon_check`: what weapon the
/// monster wants.
pub const NO_WEAPON_WANTED: u8 = 0;
#[allow(missing_docs)]
pub const NEED_WEAPON: u8 = 1;
#[allow(missing_docs)]
pub const NEED_RANGED_WEAPON: u8 = 2;
#[allow(missing_docs)]
pub const NEED_HTH_WEAPON: u8 = 3;
#[allow(missing_docs)]
pub const NEED_PICK_AXE: u8 = 4;
#[allow(missing_docs)]
pub const NEED_AXE: u8 = 5;
#[allow(missing_docs)]
pub const NEED_PICK_OR_AXE: u8 = 6;

impl SimulationWorld {
    /// C `mwepgone(mon)`: `mon` has lost hold of the weapon it wielded.
    // C: weapon.c mwepgone
    pub fn mwepgone(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if let Some(mwep) = self.arena.actors[mon].mon.mw {
            self.setmnotwielded(mon, mwep, events);
            self.arena.actors[mon].mon.weapon_check = NEED_WEAPON;
        }
    }

    /// C `setmnotwielded(mon, obj)`: `mon` no longer wields `obj`; an
    /// artifact's light goes out.
    // C: weapon.c setmnotwielded
    pub fn setmnotwielded(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.artifact_light(obj) && self.arena.items[obj].obj.lamplit {
            self.end_burn(obj, false);
            if self.canseemon(&self.arena.actors[mon]) {
                let name = self.xname_observe(obj);
                let plural = self.is_plural(obj);
                let (view, hand) = (self.monster_view(mon), self.mon_hand(mon));
                let line =
                    Messages::mon_weapon_stops_shining(&name, plural, &view, hand, self.locale);
                say(events, &line);
            }
        }
        let m = &mut self.arena.actors[mon].mon;
        if m.mw == Some(obj) {
            m.mw = None;
        }
        self.arena.items[obj].obj.owornmask &= !WornMask::W_WEP.bits();
    }

    /// C `mbodypart(mon, HAND)`.
    // C: polyself.c mbodypart
    pub fn mon_hand(&self, mon: ActorId) -> MonHand {
        let data = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        data.map_or(MonHand::Hand, species::mon_hand)
    }

    /// C `mwelded(obj)`: the monster's weapon is welded to its hand.
    // C: wield.c mwelded
    pub fn mwelded(&self, obj: Option<ItemId>) -> bool {
        obj.is_some_and(|id| {
            self.arena.items[id].obj.owornmask & WornMask::W_WEP.bits() != 0 && self.will_weld(id)
        })
    }

    /// C `pronoun_gender(mtmp, PRONOUN_HALLU)`, which picks `mhis`.
    // C: mondata.c pronoun_gender
    pub(crate) fn mon_gender(&mut self, mon: ActorId) -> MonGender {
        if self.hallucination() {
            return match self.rn2(4) {
                0 => MonGender::Male,
                1 => MonGender::Female,
                2 => MonGender::Neuter,
                _ => MonGender::Group,
            };
        }
        let m = &self.arena.actors[mon];
        let data = self.ruleset.monster_for_actor(m);
        let person = data.is_some_and(|d| {
            !is_neuter(d) && (humanoid(d) || d.is_unique || type_is_pname(d)) // G_UNIQ
        });
        if !self.canspotmon(m) || !person {
            MonGender::Neuter
        } else if m.sex == Some(nethacked_arena::ActorSex::Female) {
            MonGender::Female
        } else {
            MonGender::Male
        }
    }

    /// C `possibly_unwield(mon, polyspot)`: after the monster was polymorphed
    /// or robbed, it may have lost its weapon, or have no use for one now.
    // C: weapon.c possibly_unwield
    pub fn possibly_unwield(&mut self, mon: ActorId, polyspot: bool, events: &mut Vec<GameEvent>) {
        let Some(mw_tmp) = self.arena.actors[mon].mon.mw else {
            return;
        };
        if !self.minvent(mon).contains(&mw_tmp) {
            // The weapon was stolen or destroyed
            let m = &mut self.arena.actors[mon].mon;
            (m.mw, m.weapon_check) = (None, NEED_WEAPON);
            return;
        }
        let data = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        if !data.is_some_and(|d| species::attacktype(d, AttackType::Weapon)) {
            self.setmnotwielded(mon, mw_tmp, events);
            self.arena.actors[mon].mon.weapon_check = NO_WEAPON_WANTED;
            let at = self.arena.actors[mon].coord;
            // if we're going to call distant_name(), do so before extract_self
            if self.cansee(at) {
                let view = self.monster_view(mon);
                let name = self.distant_name(mw_tmp, objnam::doname);
                say(events, &Messages::mon_drops(&view, &name, self.locale));
            }
            self.arena.set_location(mw_tmp, ItemLocation::Limbo);
            if polyspot {
                self.bypass_obj(mw_tmp, events);
            }
            if !self.flooreffects(mw_tmp, at, "drop", events) {
                self.place_object_with(mw_tmp, at, events);
                self.stackobj(mw_tmp, events);
            }
            return;
        }
        // The remaining case where there is a change is where a monster is
        // polymorphed into a stronger/weaker monster with a different choice of
        // weapons. It is handled by waiting until mon_wield_item is called.
        let wanted = self.arena.actors[mon].mon.weapon_check;
        if !(self.mwelded(Some(mw_tmp)) && wanted == NO_WEAPON_WANTED) {
            self.arena.actors[mon].mon.weapon_check = NEED_WEAPON;
        }
    }

    /// The switch of C `mon_wield_item` over `weapon_check`: the object, and
    /// whether the monster is planning to attack with it.
    // C: part of mon_wield_item (weapon.c)
    fn weapon_wanted(&mut self, mon: ActorId, check: u8) -> Option<(Option<ItemId>, bool)> {
        let shield = self.which_armor(mon, WornMask::W_ARMS).is_some();
        let carried = |kind| self.first_carried(mon, kind);
        Some(match check {
            NEED_HTH_WEAPON => (self.select_hwep(mon), true),
            NEED_RANGED_WEAPON => match self.select_rwep(mon).1 {
                Launcher::Item(propellor) => (Some(propellor), true),
                Launcher::NoneNeeded | Launcher::Missing => (None, true),
            },
            NEED_PICK_AXE => {
                // KMH -- allow other picks
                let mattock = || carried(K::DWARVISH_MATTOCK).filter(|_| !shield);
                (carried(K::PICK_AXE).or_else(mattock), false)
            }
            NEED_AXE => {
                // currently, only 2 types of axe
                let two_handed = carried(K::BATTLE_AXE).filter(|_| !shield);
                (two_handed.or_else(|| carried(K::AXE)), false)
            }
            NEED_PICK_OR_AXE => {
                // prefer pick for fewer switches on most levels
                let two_handed = carried(K::DWARVISH_MATTOCK)
                    .or_else(|| carried(K::BATTLE_AXE))
                    .filter(|_| !shield);
                let obj = two_handed
                    .or_else(|| carried(K::PICK_AXE))
                    .or_else(|| carried(K::AXE));
                (obj, false)
            }
            // C: impossible("weapon_check %d for %s?")
            _ => return None,
        })
    }

    /// C `mon_wield_item(mon)`: the monster tries to wield the weapon its
    /// `weapon_check` asks for. True if it took time to do it.
    // C: weapon.c mon_wield_item
    pub fn mon_wield_item(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        // This case actually should never happen
        let check = self.arena.actors[mon].mon.weapon_check;
        if check == NO_WEAPON_WANTED {
            return false;
        }
        let Some((obj, exclaim)) = self.weapon_wanted(mon, check) else {
            return false;
        };
        let mw_tmp = self.arena.actors[mon].mon.mw;
        self.arena.actors[mon].mon.weapon_check = NEED_WEAPON;
        let Some(obj) = obj else {
            return false;
        };
        if mw_tmp.is_some_and(|mw| self.otyp(mw) == self.otyp(obj)) {
            return false; // already wielding it
        }
        // Actually, this isn't necessary--as soon as the monster wields the
        // weapon, the weapon welds itself, so the monster can know it's cursed
        // and needn't even bother trying. Still....
        if let Some(mw) = mw_tmp.filter(|_| self.mwelded(mw_tmp)) {
            if self.canseemon(&self.arena.actors[mon]) {
                self.mon_weapon_is_welded(mon, mw, obj, events);
                self.arena.items[mw].obj.bknown = true;
            }
            self.arena.actors[mon].mon.weapon_check = NO_WEAPON_WANTED;
            return true;
        }
        self.arena.actors[mon].mon.mw = Some(obj); // wield obj
        if let Some(mw) = mw_tmp {
            self.setmnotwielded(mon, mw, events);
        }
        if self.canseemon(&self.arena.actors[mon]) {
            self.mon_wields(mon, obj, exclaim, events);
        }
        if self.artifact_light(obj) && !self.arena.items[obj].obj.lamplit {
            self.begin_burn(obj, false, events);
            self.mon_weapon_shines(mon, obj, events);
        }
        self.arena.items[obj].obj.owornmask = WornMask::W_WEP.bits();
        true
    }

    /// The lines of a monster that cannot take `obj`, because `mw` is welded
    /// to its hand.
    // C: part of mon_wield_item (weapon.c)
    fn mon_weapon_is_welded(
        &mut self,
        mon: ActorId,
        mw: ItemId,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let locale = self.locale;
        let welded = Welded {
            plural: self.is_plural(mw),
            his: self.mon_gender(mon),
            hand: self.mon_hand(mon),
            both: self.bimanual(Some(mw)),
        };
        let view = self.monster_view(mon);
        let lines = if self.otyp(obj) == Some(K::PICK_AXE) {
            let pick = self.xname_observe(obj);
            let several = self.arena.items[mw].quantity != 1;
            Messages::mon_cannot_wield_pick(&view, several, welded, &pick, locale)
        } else {
            let name = self.doname_observe(obj);
            let held = self.mon_yname2(mon, mw);
            Messages::mon_tries_to_wield(&view, &name, &held, welded, locale)
        };
        lines.iter().for_each(|line| say(events, line));
    }

    /// The lines of a monster that the hero sees take `obj` in hand. Its
    /// `W_WEP` is not set yet, or it would read "(weapon in hand)".
    // C: part of mon_wield_item (weapon.c)
    fn mon_wields(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        exclaim: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let locale = self.locale;
        let view = self.monster_view(mon);
        let name = self.doname_observe(obj);
        say(events, &Messages::mon_wields(&view, &name, exclaim, locale));
        if self.autoreturn_weapon(obj).is_some_and(|arw| arw.tethered) {
            let name = self.xname_observe(obj);
            say(events, &Messages::mon_secures_tether(&view, &name, locale));
        }
        if self.will_weld(obj) {
            let name = self.tobjnam_observe(obj, None);
            let welded = Welded {
                plural: self.is_plural(obj),
                his: MonGender::Neuter, // C names the monster here
                hand: self.mon_hand(mon),
                both: self.bimanual(Some(obj)),
            };
            say(
                events,
                &Messages::mon_weapon_welds(&view, &name, welded, locale),
            );
            self.arena.items[obj].obj.bknown = true;
        }
    }

    /// The line of an artifact that lights up in the monster's hand.
    // C: part of mon_wield_item (weapon.c)
    fn mon_weapon_shines(&mut self, mon: ActorId, obj: ItemId, events: &mut Vec<GameEvent>) {
        let locale = self.locale;
        let at = self.arena.actors[mon].coord;
        if self.canseemon(&self.arena.actors[mon]) {
            let name = self.tobjnam_observe(obj, None);
            let plural = self.is_plural(obj);
            let light = self.arti_light_description(obj);
            let (view, hand) = (self.monster_view(mon), self.mon_hand(mon));
            let line = Messages::mon_weapon_shines(&view, &name, plural, light, hand, locale);
            say(events, &line);
        } else if self.cansee(at) {
            // artifact might be getting wielded by invisible monst
            let nearby = dist2(at, self.hero_coord()) <= 5 * 5;
            say(events, Messages::light_begins_shining(nearby, locale));
        }
    }
}

//! Wielding and readying (C `wield.c`): `w`, `w -` and a count, the
//! weapon's checks and welding in `ready_weapon`, and the cockatrice
//! corpse. The alternate weapon and two-weapon combat are in `swap`, the
//! quiver in `quiver`.

use nethacked_arena::ItemId;
use nethacked_core::{ac::ArmorSlot, energy::NORMAL_SPEED};
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSize, MonsterSpeciesId, WornMask};
use nethacked_i18n::Messages;
use nethacked_types::{Buc, ItemClass, SlotId};

use crate::events::GameEvent;
use crate::weapon::{is_weptool, WeaponObj};
use crate::world::{say, SimulationWorld};

mod names;
mod quiver;
mod split;
mod swap;
mod tool;
mod unweapon;

/// The worn masks that `dowield` and `doquiver_core` refuse (C
/// `W_ARMOR | W_ACCESSORY | W_SADDLE`; the saddle is not a hero slot).
const WORN_NOT_WEAPON: u32 = WornMask::W_ARMOR.0 | WornMask::W_ACCESSORY.0;

impl SimulationWorld {
    /// `w`: wield the carried item at `idx`. Wielding the quivered stack
    /// is C's yes to "Wield all of them instead?" (A2 asks).
    // C: wield.c dowield
    pub(crate) fn wield(&mut self, idx: usize) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(wep) = self.carried_at(idx) else {
            say(&mut events, "You don't have that item to wield.");
            return events;
        };
        let time = self.dowield(Some(wep), &mut events);
        self.end_wield(time);
        events
    }

    /// `w -`: empty the hands.
    // C: wield.c dowield
    pub(crate) fn wield_hands(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let time = self.dowield(None, &mut events);
        self.end_wield(time);
        events
    }

    /// `w` with a count: getobj splits `count` off the stack at `item`
    /// (invent.c:2075-2084), then `dowield` wields the split-off part.
    // C: wield.c dowield
    pub(crate) fn wield_count(&mut self, item: usize, count: u32) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(obj) = self.carried_at(item) else {
            say(&mut events, "You don't have that item to wield.");
            return events;
        };
        let quan = self.arena.items.get(obj).map_or(0, |i| i.quantity);
        // getobj: a count of 0 cancels; the whole stack is not split
        if count == 0 || self.cantwield() || count >= quan || Some(obj) == self.uwep() {
            // the wielded stack's own split-off part is C's unsplitobj and
            // "already wielding"
            if count > 0 {
                let time = self.dowield(Some(obj), &mut events);
                self.end_wield(time);
            }
            return events;
        }
        if self.welded_learn(self.uwep()) {
            self.weldmsg(self.uwep(), &mut events);
            return events;
        }
        let wep = self.splitobj(obj, count);
        self.finish_splitting(wep, &mut events);
        let time = self.wielding(Some(wep), &mut events);
        self.end_wield(time);
        events
    }

    /// C `finish_splitting(obj)`: an object split off a stack gets its own
    /// letter.
    // C: wield.c finish_splitting
    fn finish_splitting(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        self.freeinv(obj, events);
        self.addinv_nomerge(obj, events);
    }

    fn end_wield(&mut self, time: bool) {
        if time {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// `dowield` after getobj: `wep` is `None` for `-` (C `hands_obj`).
    /// Returns whether time passes. Not modelled: getobj's split of a
    /// counted stack (see `wield_count`) and `reset_remarm` (the `A`
    /// command's list, A1).
    // C: wield.c dowield
    fn dowield(&mut self, wep: Option<ItemId>, events: &mut Vec<GameEvent>) -> bool {
        // not modelled: gm.multi = 0, the count prefix's repeat (none: no repeat)
        // not modelled: getobj's counted split, its `unsplitobj`, and the
        // quivered stack's prompts by `simpleonames`, with their `Shk_Your` line (M8); the
        // option `pushweapon`, off, and its `setuswapwep` (M8)
        if self.cantwield() {
            say(events, Messages::dont_be_ridiculous(self.locale));
            return false;
        }
        if wep.is_some() && wep == self.uwep() {
            say(events, Messages::already_wielding_that(self.locale));
            let w = wep.expect("checked above");
            let tool = (self.weapon_obj(w)).is_some_and(|o| is_weptool(o.class, o.skill));
            if tool || self.is_wet_towel(w) {
                self.marks.unweapon = false;
            }
            return false;
        } else if self.welded_learn(self.uwep()) {
            self.weldmsg(self.uwep(), events);
            return false;
        }
        if let Some(w) = wep {
            if Some(w) == self.uswapwep() {
                return self.doswapweapon(events);
            } else if Some(w) == self.uquiver() {
                // C's "Wield all of them instead?" was answered yes (A2)
                self.set_uquiver(None);
            } else if self.owornmask(w).bits() & WORN_NOT_WEAPON != 0 {
                say(events, &Messages::cannot_wield_that("wield", self.locale));
                return false;
            }
        }
        self.wielding(wep, events)
    }

    /// `dowield`'s `wielding:` label.
    fn wielding(&mut self, wep: Option<ItemId>, events: &mut Vec<GameEvent>) -> bool {
        let result = self.ready_weapon(wep, events);
        self.untwoweapon(events);
        result
    }

    /// Wield `wep` (`None`: empty the hands), with C's checks and lines.
    /// Returns whether time passes.
    // C: wield.c ready_weapon
    fn ready_weapon(&mut self, wep: Option<ItemId>, events: &mut Vec<GameEvent>) -> bool {
        let was_twoweap = self.worn().twoweap();
        let gloves = self.worn_in(ArmorSlot::Gloves).is_some();
        let Some(wep) = wep else {
            if self.uwep().is_some() {
                say(
                    events,
                    &Messages::now_empty_handed(false, gloves, self.locale),
                );
                self.setuwep(None, events);
                return true;
            }
            say(events, Messages::already_empty_handed(gloves, self.locale));
            return false;
        };
        let Some(obj) = self.weapon_obj(wep) else {
            return false;
        };
        if obj.otyp == Some(K::CORPSE) && self.cant_wield_corpse(wep, events) {
            return true;
        } else if self.shield_bars(&obj, events) {
            return false;
        } else if !self.retouch_object(&mut Some(wep), false, events) {
            return true; // takes a turn even though it doesn't get wielded
        }
        self.says_wielded(wep, &obj, events);
        self.setuwep(Some(wep), events);
        events.push(GameEvent::ItemWielded {
            actor: self.player_id,
            item: wep,
        });
        if was_twoweap && !self.worn().twoweap() {
            if let Some(uwep) = self.uwep().and_then(|id| self.weapon_obj(id)) {
                let can = !twoweapok(&uwep) || uwep.bimanual;
                say(events, Messages::no_longer_twoweap(can, self.locale));
            }
        }
        self.arti_speak(wep, events);
        self.start_shining(wep, events);
        self.keeper_minds_weapon(wep, events);
        // not modelled: disp.botl, the status line is drawn every step
        true
    }

    /// The line of `ready_weapon`: `wep` welds itself to her hand, or she has it in hand now.
    // C: wield.c ready_weapon
    fn says_wielded(&mut self, wep: ItemId, obj: &WeaponObj, events: &mut Vec<GameEvent>) {
        if self.will_weld(wep) {
            let name = self.obj_name_observe(wep);
            let line = Messages::welds_itself(
                name.obj(),
                name.whose(),
                obj.bimanual,
                self.lefty(),
                self.locale,
            );
            say(events, &line);
            self.set_bknown(wep, true);
        } else {
            if obj.otyp == Some(K::AKLYS) {
                say(events, Messages::secure_the_tether(self.locale));
            }
            let line = self.prinv(None, wep, Some(self.wep_phrase(obj)), 0);
            say(events, &line);
        }
    }

    /// `ready_weapon`'s two-hander that a shield keeps her from wielding.
    // C: wield.c ready_weapon
    fn shield_bars(&self, obj: &WeaponObj, events: &mut Vec<GameEvent>) -> bool {
        if self.worn_in(ArmorSlot::Shield).is_none() || !obj.bimanual {
            return false;
        }
        let kind = if is_sword(obj) {
            "sword"
        } else if obj.otyp == Some(K::BATTLE_AXE) {
            "axe"
        } else {
            "weapon"
        };
        say(events, &Messages::two_hander_with_shield(kind, self.locale));
        true
    }

    /// `ready_weapon`'s artifact light, which shines when it is wielded.
    // C: wield.c ready_weapon
    fn start_shining(&mut self, wep: ItemId, events: &mut Vec<GameEvent>) {
        if !self.artifact_light(wep) || self.arena.items[wep].obj.lamplit {
            return;
        }
        self.begin_burn(wep, false, events);
        if !self.blind() {
            let who = self.tobjnam_observe(wep, None);
            let (plural, how) = (self.is_plural(wep), self.arti_light_description(wep));
            let line = Messages::begins_to_shine(&who, plural, how, self.locale);
            say(events, &line);
        }
    }

    /// The end of `ready_weapon` (wield.c:260): the keeper of the shop the
    /// hero stands in minds his unpaid `wep`.
    // C: wield.c ready_weapon
    fn keeper_minds_weapon(&mut self, wep: ItemId, events: &mut Vec<GameEvent>) {
        if !self.is_unpaid(wep) {
            return;
        }
        let Some(shkp) = self.shop_keeper(self.inside_shop(self.hero_coord())) else {
            return;
        };
        let (who, name) = (self.shkname(shkp), self.obj_name_observe(wep));
        // C reads msound: it has no access to muteshk() here
        let mute = self.mdat(shkp).is_some_and(|d| d.msound.is_animal_noise());
        let line = if !self.deaf() && !mute {
            Messages::be_careful_with_my(&who, name.obj(), self.locale)
        } else {
            let view = self.monster_view(shkp);
            Messages::apprehensive_about_wielding(&who, &view, name.obj(), self.locale)
        };
        say(events, &line);
    }

    /// C `setuwep(obj)`: an artifact light let go stops shining. Not
    /// modelled: Ogresmasher's status line, drawn every step.
    // C: wield.c setuwep
    pub(crate) fn setuwep(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let olduwep = self.uwep();
        if obj == olduwep {
            return;
        }
        self.setworn_said(obj, WornMask::W_WEP, events);
        if let Some(old) = olduwep {
            self.stop_shining(old, events);
        }
        self.remember_unweapon(obj);
    }

    /// An artifact light that is lit goes out: C `end_burn(obj, FALSE)`
    /// and, unless blind, "<The obj> stops shining.".
    // C: wield.c setuwep, uwepgone
    fn stop_shining(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if !(self.artifact_light(obj) && self.arena.items[obj].obj.lamplit) {
            return;
        }
        self.end_burn(obj, false);
        if !self.blind() {
            let tobj = self.tobjnam_observe(obj, Some("stop"));
            say(events, &Messages::stops_shining(&tobj, self.locale));
        }
    }

    /// C `will_weld(obj)` (wield.c:68): cursed and an erodeable weapon or
    /// a tin opener.
    pub(crate) fn will_weld(&self, id: ItemId) -> bool {
        let Some(obj) = self.weapon_obj(id) else {
            return false;
        };
        // C erodeable_wep (wield.c:63)
        let erodeable = obj.class == ItemClass::Weapon
            || is_weptool(obj.class, obj.skill)
            || matches!(obj.otyp, Some(K::HEAVY_IRON_BALL | K::IRON_CHAIN));
        let cursed = self
            .arena
            .items
            .get(id)
            .is_some_and(|i| i.buc == Buc::Cursed);
        cursed && (erodeable || obj.otyp == Some(K::TIN_OPENER))
    }

    /// C `weldmsg(obj)`: "Your long sword is welded to your hand!".
    // C: wield.c weldmsg
    pub(crate) fn weldmsg(&mut self, obj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let Some(id) = obj else {
            return;
        };
        let bimanual = self.bimanual(obj);
        let name = self.obj_name_observe(id);
        let line = Messages::welded_to_hand(name.obj(), name.whose(), bimanual, self.locale);
        say(events, &line);
    }

    /// C `cant_wield_corpse(obj)`: a cockatrice corpse in bare hands stones
    /// the hero. Returns whether it did.
    // C: wield.c cant_wield_corpse
    fn cant_wield_corpse(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let Some(item) = self.arena.items.get(id).cloned() else {
            return false;
        };
        let species = self.corpse_def(&item).cloned();
        let petrifies = species.as_ref().is_some_and(|m| {
            matches!(
                m.id,
                Some(MonsterSpeciesId::COCKATRICE | MonsterSpeciesId::CHICKATRICE)
            )
        });
        let gloves = self.worn_in(ArmorSlot::Gloves).is_some();
        if gloves || !item.is_corpse() || !petrifies || self.stone_resistance() {
            return false;
        }
        let name = species.map_or(String::new(), |m| m.name);
        say(
            events,
            &Messages::wield_corpse_bare_handed(&name, self.locale),
        );
        let killer = format!("wielding {} bare-handed", self.killer_xname_observe(id));
        self.instapetrify(&killer, events);
        true
    }

    /// C `gy.youmonst.data`: the polymorphed form, else the role's monster.
    pub(crate) fn youmonst_data(&self) -> Option<&MonsterDef> {
        if self.hero.upolyd() {
            let mnum = self.hero.umonnum;
            let mut defs = self.ruleset.monsters.iter();
            return defs.find(|d| d.id.is_some_and(|i| usize::from(i.0) == mnum));
        }
        self.ruleset.original_monster_for_role(self.role_id?)
    }

    /// C `cantwield(gy.youmonst.data)`: no hands, or very small.
    pub(crate) fn cantwield(&self) -> bool {
        self.youmonst_data()
            .is_some_and(|d| nethacked_data::mondata::nohands(d) || d.size < MonsterSize::Small)
    }

    /// `uwepgone()`: the wielded weapon is gone (destroyed, stolen).
    // C: wield.c uwepgone
    pub fn uwepgone(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(uwep) = self.uwep() {
            self.stop_shining(uwep, events);
            self.setworn_said(None, WornMask::W_WEP, events);
            self.marks.unweapon = true;
        }
    }

    /// `uswapwepgone()`.
    // C: wield.c uswapwepgone
    pub fn uswapwepgone(&mut self) {
        if self.uswapwep().is_some() {
            self.setworn(None, WornMask::W_SWAPWEP);
        }
    }

    /// `uqwepgone()`.
    // C: wield.c uqwepgone
    pub fn uqwepgone(&mut self) {
        if self.uquiver().is_some() {
            self.setworn(None, WornMask::W_QUIVER);
        }
    }

    /// The slot id of the carried item `idx`, if any.
    pub(crate) fn carried_at(&self, idx: usize) -> Option<SlotId> {
        self.invent().get(idx).copied()
    }
}

/// C `is_sword(otmp)`.
fn is_sword(obj: &WeaponObj) -> bool {
    use nethacked_types::Skill;
    obj.class == ItemClass::Weapon
        && obj
            .skill
            .is_some_and(|(s, neg)| !neg && (Skill::ShortSword..=Skill::Saber).contains(&s))
}

/// C `TWOWEAPOK(obj)` (wield.c:75).
pub(crate) fn twoweapok(obj: &WeaponObj) -> bool {
    use crate::weapon::{is_ammo, is_launcher, is_missile};
    if obj.class == ItemClass::Weapon {
        !(is_launcher(obj.class, obj.skill)
            || is_ammo(obj.class, obj.skill)
            || is_missile(obj.class, obj.skill))
    } else {
        is_weptool(obj.class, obj.skill)
    }
}

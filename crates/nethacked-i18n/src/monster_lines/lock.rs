//! The lines of locks (lock.c; M6a L1). A line that names an object takes the
//! name `objnam` built, in the hero's language.

use nethacked_data::Material;
use nethacked_types::Locale;
use serde::{Deserialize, Serialize};

use crate::capitalize_first;
use crate::grammar::an;
use crate::Messages;

/// C `lock_action()`: what the hero does to the lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LockAct {
    LockDoor,
    LockChest,
    LockBox,
    UnlockDoor,
    UnlockChest,
    UnlockBox,
    PickLock,
}

impl LockAct {
    /// C's `occtxt`.
    pub fn text(self, locale: Locale) -> &'static str {
        match (locale, self) {
            (Locale::En, LockAct::LockDoor) => "locking the door",
            (Locale::En, LockAct::LockChest) => "locking the chest",
            (Locale::En, LockAct::LockBox) => "locking the box",
            (Locale::En, LockAct::UnlockDoor) => "unlocking the door",
            (Locale::En, LockAct::UnlockChest) => "unlocking the chest",
            (Locale::En, LockAct::UnlockBox) => "unlocking the box",
            (Locale::En, LockAct::PickLock) => "picking the lock",
            (Locale::Uk, LockAct::LockDoor) => "замкнути двері",
            (Locale::Uk, LockAct::LockChest) => "замкнути скриню",
            (Locale::Uk, LockAct::LockBox) => "замкнути ящик",
            (Locale::Uk, LockAct::UnlockDoor) => "відімкнути двері",
            (Locale::Uk, LockAct::UnlockChest) => "відімкнути скриню",
            (Locale::Uk, LockAct::UnlockBox) => "відімкнути ящик",
            (Locale::Uk, LockAct::PickLock) => "відкрити замок відмичкою",
        }
    }
}

/// What a line says of the hero's work on a lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockWork {
    /// C `picklock`: `You("give up your attempt at %s.")`.
    GiveUp,
    /// C `picklock`, `stop_occupation`: `You("stop %s.")`.
    Stop,
    /// C `picklock`: `You("succeed in %s.")`.
    Succeed,
    /// C `pick_lock`: `You("resume your attempt at %s.")`.
    Resume,
}

/// What `pick_lock` says where there is no lock to pick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoLock {
    /// Up: `Levitation` puts it "here".
    Above { levitating: bool },
    /// The water has none.
    Water,
    /// No box, or none she wants.
    Here,
    /// The drawbridge: felt or seen.
    Drawbridge { blind: bool },
    /// An open door.
    OpenDoor,
}

/// The tool of C's `no_longer` lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoLonger {
    HoldPick,
    HoldKey,
    HoldCard,
    ReachLock,
}

/// Why C `doforce` finds no weapon to force a lock with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoForce {
    Unarmed,
    NotWeapon,
    WrongWeapon,
}

/// C `forcelock` and `doforce`: lines without a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forcing {
    Stop,
    GiveUp,
    Succeed,
    Resume,
    Decline,
    Swallowed,
}

/// The verb of C `pick_lock`'s question over a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxVerb {
    Fix,
    Lock,
    Unlock,
    Pick,
}

impl Messages {
    /// C `picklock`, `pick_lock`, `stop_occupation`: a line about the work.
    pub fn lock_work(work: LockWork, act: LockAct, locale: Locale) -> String {
        let act = act.text(locale);
        match (locale, work) {
            (Locale::En, LockWork::GiveUp) => format!("You give up your attempt at {act}."),
            (Locale::En, LockWork::Stop) => format!("You stop {act}."),
            (Locale::En, LockWork::Succeed) => format!("You succeed in {act}."),
            (Locale::En, LockWork::Resume) => format!("You resume your attempt at {act}."),
            (Locale::Uk, LockWork::GiveUp) => format!("Ви полишаєте спробу {act}."),
            (Locale::Uk, LockWork::Stop) => format!("Ви припиняєте спробу {act}."),
            (Locale::Uk, LockWork::Succeed) => format!("Вам вдається {act}."),
            (Locale::Uk, LockWork::Resume) => format!("Ви поновлюєте спробу {act}."),
        }
    }

    /// C `picklock` with the Master Key: the trap it finds.
    pub fn find_a_trap(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You find a trap!",
            Locale::Uk => "Ви знаходите пастку!",
        }
    }

    /// C `picklock`'s question after a found trap.
    pub fn try_to_disarm_it(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Do you want to try to disarm it?",
            Locale::Uk => "Спробувати її знешкодити?",
        }
    }

    /// C `picklock`: the Master Key disarms the trap of `what` ("door",
    /// "chest" or "box").
    pub fn disarmed_by_key(what: &str, locked: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let un = if locked { "" } else { "un" };
                format!("You succeed in disarming the trap.  The {what} is still {un}locked.")
            }
            Locale::Uk => {
                let still = match (what, locked) {
                    ("door", true) => "Двері досі замкнені",
                    ("door", false) => "Двері досі не замкнені",
                    ("chest", true) => "Скриня досі замкнена",
                    ("chest", false) => "Скриня досі не замкнена",
                    (_, true) => "Ящик досі замкнений",
                    (_, false) => "Ящик досі не замкнений",
                };
                format!("Вам вдається знешкодити пастку.  {still}.")
            }
        }
    }

    /// C `breakchestlock`: `#force` destroys the box, named with its article.
    pub fn box_destroyed(the_box: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("In fact, you've totally destroyed {the_box}."),
            Locale::Uk => format!("Насправді ви вщент розтрощили: {the_box}."),
        }
    }

    /// C `breakchestlock`: the shopkeeper's price of what broke.
    pub fn owe_for_destroyed(loss: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You owe {loss} {unit} for objects destroyed."),
            Locale::Uk => format!("Ви винні {loss} {unit} за знищені речі."),
        }
    }

    /// C `chest_shatter_msg`: `pline("%s %s!", An(thing), disposition)`.
    pub fn box_content_breaks(thing: &str, of: Material, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let how = match of {
                    Material::Paper => "is torn to shreds",
                    Material::Wax => "is crushed",
                    Material::Veggy => "is pulped",
                    Material::Flesh => "is mashed",
                    Material::Glass => "shatters",
                    Material::Wood => "splinters to fragments",
                    _ => "is destroyed",
                };
                format!("{} {how}!", capitalize_first(&an(thing)))
            }
            Locale::Uk => {
                let how = match of {
                    Material::Paper => "роздерто на клапті",
                    Material::Wax => "розчавлено",
                    Material::Veggy => "розтерто на кашу",
                    Material::Flesh => "розквашено",
                    Material::Glass => "розбито на друзки",
                    Material::Wood => "розтрощено на тріски",
                    _ => "знищено",
                };
                format!("{}: {how}!", capitalize_first(thing))
            }
        }
    }

    /// C `forcelock`, `doforce` and `stop_occupation` of `forcelock`.
    pub fn forcing_lock(what: Forcing, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, Forcing::Stop) => "You stop forcing the lock.",
            (Locale::En, Forcing::GiveUp) => "You give up your attempt to force the lock.",
            (Locale::En, Forcing::Succeed) => "You succeed in forcing the lock.",
            (Locale::En, Forcing::Resume) => "You resume your attempt to force the lock.",
            (Locale::En, Forcing::Decline) => "You decide not to force the issue.",
            (Locale::En, Forcing::Swallowed) => "You can't force anything from inside here.",
            (Locale::Uk, Forcing::Stop) => "Ви припиняєте зламувати замок.",
            (Locale::Uk, Forcing::GiveUp) => "Ви полишаєте спробу зламати замок.",
            (Locale::Uk, Forcing::Succeed) => "Вам вдається зламати замок.",
            (Locale::Uk, Forcing::Resume) => "Ви поновлюєте спробу зламати замок.",
            (Locale::Uk, Forcing::Decline) => "Ви вирішуєте нічого не зламувати.",
            (Locale::Uk, Forcing::Swallowed) => "Звідси, зсередини, ви нічого не зламаєте.",
        }
    }

    /// C `forcelock`: `"%sour %s broke!"`, one of a stack.
    pub fn force_weapon_broke(weapon: &str, one_of: bool, locale: Locale) -> String {
        match (locale, one_of) {
            (Locale::En, true) => format!("One of your {weapon} broke!"),
            (Locale::En, false) => format!("Your {weapon} broke!"),
            (Locale::Uk, true) => format!("Одне з вашого зламалося: {weapon}!"),
            (Locale::Uk, false) => format!("У вас зламалося: {weapon}!"),
        }
    }

    /// C `pick_lock`: `no_longer`.
    pub fn no_longer(what: NoLonger, locale: Locale) -> &'static str {
        match (locale, what) {
            (Locale::En, NoLonger::HoldPick) => "Unfortunately, you can no longer hold the pick.",
            (Locale::En, NoLonger::HoldKey) => "Unfortunately, you can no longer hold the key.",
            (Locale::En, NoLonger::HoldCard) => "Unfortunately, you can no longer hold the card.",
            (Locale::En, NoLonger::ReachLock) => "Unfortunately, you can no longer reach the lock.",
            (Locale::Uk, NoLonger::HoldPick) => "На жаль, ви більше не можете втримати відмичку.",
            (Locale::Uk, NoLonger::HoldKey) => "На жаль, ви більше не можете втримати ключ.",
            (Locale::Uk, NoLonger::HoldCard) => "На жаль, ви більше не можете втримати картку.",
            (Locale::Uk, NoLonger::ReachLock) => "На жаль, ви більше не дістаєте до замка.",
        }
    }

    /// C `pick_lock`: `You_cant("hold %s -- you have no hands!")`.
    pub fn no_hands_to_hold(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't hold {tool} -- you have no hands!"),
            Locale::Uk => format!("Ви не можете тримати {tool}: у вас немає рук!"),
        }
    }

    /// C `pick_lock`: `You_cant("%sunlock %s.")` of the monster around her.
    pub fn cannot_unlock_engulfer(card: bool, mon: &str, locale: Locale) -> String {
        match (locale, card) {
            (Locale::En, true) => format!("You can't unlock {mon}."),
            (Locale::En, false) => format!("You can't lock or unlock {mon}."),
            (Locale::Uk, true) => format!("Ви не можете відімкнути: {mon}."),
            (Locale::Uk, false) => format!("Ви не можете ні замкнути, ні відімкнути: {mon}."),
        }
    }

    /// C `pick_lock`: the direction it was given is off the map.
    pub fn invalid_location(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Invalid location!",
            Locale::Uk => "Неможливе місце!",
        }
    }

    /// C `pick_lock`: where there is no lock.
    pub fn no_lock(why: NoLock, locale: Locale) -> &'static str {
        let blind = matches!(why, NoLock::Drawbridge { blind: true });
        let levitating = matches!(why, NoLock::Above { levitating: true });
        match (locale, why) {
            (Locale::En, NoLock::Above { .. }) if levitating => {
                "There isn't any sort of lock up here."
            }
            (Locale::En, NoLock::Above { .. }) => "There isn't any sort of lock up there.",
            (Locale::En, NoLock::Water) => "The water has no lock.",
            (Locale::En, NoLock::Here) => "There doesn't seem to be any sort of lock here.",
            (Locale::En, NoLock::Drawbridge { .. }) if blind => {
                "You feel no lock on the drawbridge."
            }
            (Locale::En, NoLock::Drawbridge { .. }) => "You see no lock on the drawbridge.",
            (Locale::En, NoLock::OpenDoor) => "You cannot lock an open door.",
            (Locale::Uk, NoLock::Above { .. }) if levitating => "Тут, угорі, немає жодного замка.",
            (Locale::Uk, NoLock::Above { .. }) => "Там, угорі, немає жодного замка.",
            (Locale::Uk, NoLock::Water) => "Вода не має замка.",
            (Locale::Uk, NoLock::Here) => "Схоже, тут немає жодного замка.",
            (Locale::Uk, NoLock::Drawbridge { .. }) if blind => {
                "Ви не намацуєте замка на звідному мосту."
            }
            (Locale::Uk, NoLock::Drawbridge { .. }) => "Ви не бачите замка на звідному мосту.",
            (Locale::Uk, NoLock::OpenDoor) => "Відчинені двері замкнути неможливо.",
        }
    }

    /// C `pick_lock` on lava: `"Doing that would probably melt %s."`.
    pub fn would_melt(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Doing that would probably melt {tool}."),
            Locale::Uk => format!("Це, певно, розплавило б: {tool}."),
        }
    }

    /// C `pick_lock`: `You_cant("reach %s from up here.")`.
    pub fn cannot_reach_from_up_here(the_box: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't reach {the_box} from up here."),
            Locale::Uk => format!("Згори вам не дістати: {the_box}."),
        }
    }

    /// C `pick_lock`: `"Unlock it with %s?"`.
    pub fn unlock_it_with(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Unlock it with {tool}?"),
            Locale::Uk => format!("Відімкнути ({tool})?"),
        }
    }

    /// C `pick_lock`: `"%s it%s%s?"` without a tool's name.
    pub fn lock_or_unlock_it(unlock: bool, locale: Locale) -> &'static str {
        match (locale, unlock) {
            (Locale::En, true) => "Unlock it?",
            (Locale::En, false) => "Lock it?",
            (Locale::Uk, true) => "Відімкнути?",
            (Locale::Uk, false) => "Замкнути?",
        }
    }

    /// C `pick_lock`'s question over a box: its prefix, suffix and last resort
    /// for `safe_qbuf`.
    pub fn box_here_question(
        verb: BoxVerb,
        locale: Locale,
    ) -> (&'static str, &'static str, &'static str) {
        match locale {
            Locale::En => {
                let suffix = match verb {
                    BoxVerb::Fix => " here; fix its lock?",
                    BoxVerb::Lock => " here; lock it?",
                    BoxVerb::Unlock => " here; unlock it?",
                    BoxVerb::Pick => " here; pick its lock?",
                };
                ("There is ", suffix, "a box")
            }
            Locale::Uk => {
                let suffix = match verb {
                    BoxVerb::Fix => "; полагодити замок?",
                    BoxVerb::Lock => "; замкнути?",
                    BoxVerb::Unlock => "; відімкнути?",
                    BoxVerb::Pick => "; відкрити замок?",
                };
                ("Тут є ", suffix, "ящик")
            }
        }
    }

    /// C `doforce`'s question over a box, as [`Self::box_here_question`].
    pub fn force_its_lock(locale: Locale) -> (&'static str, &'static str, &'static str) {
        match locale {
            Locale::En => ("There is ", " here; force its lock?", "a box"),
            Locale::Uk => ("Тут є ", "; зламати замок?", "ящик"),
        }
    }

    /// C `pick_lock`: `You_cant("fix its broken lock with %s.")`.
    pub fn cannot_fix_lock(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't fix its broken lock with {tool}."),
            Locale::Uk => format!("Цим зламаного замка не полагодити: {tool}."),
        }
    }

    /// C `pick_lock`: `You_cant("do that with %s.", an(..))`; `tool` is the
    /// type's name.
    pub fn cannot_do_that_with(tool: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't do that with {}.", an(tool)),
            Locale::Uk => format!("Цим так не зробити: {tool}."),
        }
    }

    /// C `pick_lock`: a credit card closes no lock.
    pub fn cannot_lock_with_card(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't lock a door with a credit card.",
            Locale::Uk => "Ви не можете замкнути двері кредитною карткою.",
        }
    }

    /// C `pick_lock`: what a shopkeeper or the Oracle says to a credit card.
    pub fn no_checks_no_credit(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"No checks, no credit, no problem.\"",
            Locale::Uk => "«Ні чеків, ні кредиту, ні проблем.»",
        }
    }

    /// C `pick_lock`: `"I don't think %s would appreciate that."`.
    pub fn would_not_appreciate_that(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("I don't think {mon} would appreciate that."),
            Locale::Uk => format!("Навряд чи це сподобається: {mon}."),
        }
    }

    /// C `doforce`: `You_cant("force anything %s weapon%s.")`.
    pub fn cannot_force(why: NoForce, plural: bool, locale: Locale) -> &'static str {
        match (locale, why, plural) {
            (Locale::En, NoForce::Unarmed, _) => {
                "You can't force anything when not wielding a weapon."
            }
            (Locale::En, NoForce::NotWeapon, false) => {
                "You can't force anything without a proper weapon."
            }
            (Locale::En, NoForce::NotWeapon, true) => {
                "You can't force anything without proper weapons."
            }
            (Locale::En, NoForce::WrongWeapon, false) => {
                "You can't force anything with that weapon."
            }
            (Locale::En, NoForce::WrongWeapon, true) => {
                "You can't force anything with those weapons."
            }
            (Locale::Uk, NoForce::Unarmed, _) => "Без зброї в руках ви нічого не зламаєте.",
            (Locale::Uk, NoForce::NotWeapon, _) => "Без належної зброї ви нічого не зламаєте.",
            (Locale::Uk, NoForce::WrongWeapon, _) => "Такою зброєю ви нічого не зламаєте.",
        }
    }

    /// C `doforce`: `There("is %s here, but its lock is already %s.")`.
    pub fn lock_already_open(a_box: &str, broken: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let how = if broken { "broken" } else { "unlocked" };
                format!("There is {a_box} here, but its lock is already {how}.")
            }
            Locale::Uk => {
                let how = if broken {
                    "зламаний"
                } else {
                    "відімкнений"
                };
                format!("Тут є {a_box}, але замок уже {how}.")
            }
        }
    }

    /// C `doforce`: how she starts, with a blade or a blunt weapon.
    pub fn start_forcing(blade: bool, weapon: &str, locale: Locale) -> String {
        match (locale, blade) {
            (Locale::En, true) => format!("You force {weapon} into a crack and pry."),
            (Locale::En, false) => format!("You start bashing it with {weapon}."),
            (Locale::Uk, true) => format!("Ви вганяєте в щілину {weapon} й підважуєте."),
            (Locale::Uk, false) => format!("Ви починаєте гатити по ньому ({weapon})."),
        }
    }
}

//! What C pickup.c says and asks when the hero loots a container (`doloot`,
//! `do_loot_cont`, `use_container`, `in_or_out_menu`, `menu_loot`) and end.c
//! `container_contents`.

use nethacked_types::Locale;

use crate::grammar::{cap_the, the};
use crate::hero::ceiling_uk;
use crate::{capitalize_first, Messages};

/// Why the hero cannot loot what lies here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CannotLoot {
    /// `You("cannot loot things that are deep in the water.")`, or lava.
    Deep { lava: bool },
    /// `pline("Without limbs, you cannot loot anything.")`.
    NoLimbs,
    /// `pline("Without a free %s, you cannot loot anything.")`.
    NoFreeHand,
    /// `You("have no hands!")`.
    NoHands,
    /// `You("have no free %s.")`.
    HandsFull,
    /// `pline("Being confused, you find nothing to loot.")`.
    Confused,
    /// `You("need to dig up the grave to effectively loot it...")`.
    Grave,
    /// `You("don't find anything here to loot.")`.
    NothingHere,
}

/// A row of `in_or_out_menu`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootRow {
    Look,
    Out,
    In,
    /// Out, then in; `other`: the hero could also put something in.
    Both {
        other: bool,
    },
    /// In, then out; `other`: she could also take something out.
    Reversed {
        other: bool,
    },
    Stash,
    Next,
    Quit {
        used: bool,
    },
}

impl Messages {
    /// C `doloot_core`, `able_to_loot`, `u_handsy`; `hand` is `body_part(HAND)`.
    pub fn cannot_loot(why: CannotLoot, hand: &str, locale: Locale) -> String {
        use CannotLoot::*;
        let en = locale == Locale::En;
        match why {
            NoFreeHand if en => return format!("Without a free {hand}, you cannot loot anything."),
            HandsFull if en => return format!("You have no free {hand}."),
            _ => {}
        }
        let (english, ukrainian) = match why {
            Deep { lava: false } => (
                "You cannot loot things that are deep in the water.",
                "Ви не дістанете того, що глибоко у воді.",
            ),
            Deep { lava: true } => (
                "You cannot loot things that are deep in the lava.",
                "Ви не дістанете того, що глибоко в лаві.",
            ),
            NoLimbs => (
                "Without limbs, you cannot loot anything.",
                "Без кінцівок ви нічого не дістанете.",
            ),
            NoFreeHand => ("", "Без вільної руки ви нічого не дістанете."),
            HandsFull => ("", "У вас немає вільної руки."),
            NoHands => ("You have no hands!", "У вас немає рук!"),
            Confused => (
                "Being confused, you find nothing to loot.",
                "У сум'ятті ви не знаходите, що тут взяти.",
            ),
            Grave => (
                "You need to dig up the grave to effectively loot it...",
                "Щоб пограбувати могилу, її треба розкопати...",
            ),
            NothingHere => (
                "You don't find anything here to loot.",
                "Тут немає нічого, що можна відкрити.",
            ),
        };
        if en { english } else { ukrainian }.into()
    }

    /// C `doloot_core`: `getdir`'s question, and what it says off the map.
    pub fn loot_direction(locale: Locale) -> (&'static str, &'static str) {
        match locale {
            Locale::En => ("Loot in what direction?", "Invalid loot location"),
            Locale::Uk => ("У якому напрямку шукати поживу?", "Там нічого не взяти."),
        }
    }

    /// C `doloot_core`: `You("%s to loot on the %s.", dont_find_anything,
    /// ceiling(x, y))`.
    pub fn no_loot_above(ceiling: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You don't find anything to loot on the {ceiling}."),
            Locale::Uk => format!("Ви оглядаєте {}: там нічого взяти.", ceiling_uk(ceiling)),
        }
    }

    /// C `doloot_core`: `You("%s %s%shere to loot.")`; `other`: a saddle was
    /// asked about.
    pub fn no_loot_there(other: bool, here: bool, locale: Locale) -> &'static str {
        match (locale, other, here) {
            (Locale::En, false, true) => "You don't find anything here to loot.",
            (Locale::En, false, false) => "You don't find anything there to loot.",
            (Locale::En, true, true) => "You don't find anything else here to loot.",
            (Locale::En, true, false) => "You don't find anything else there to loot.",
            (Locale::Uk, false, true) => "Тут нічого взяти.",
            (Locale::Uk, false, false) => "Там нічого взяти.",
            (Locale::Uk, true, true) => "Більше тут нічого взяти.",
            (Locale::Uk, true, false) => "Більше там нічого взяти.",
        }
    }

    /// C `doloot_core`: a container lies under the monster `mon_nam`, or, for
    /// `None`, one square off.
    pub fn loot_out_of_reach(mon_nam: Option<&str>, other: bool, locale: Locale) -> String {
        match (locale, mon_nam, other) {
            (Locale::En, Some(mon), false) => {
                format!("You can't loot anything there with {mon} in the way.")
            }
            (Locale::En, Some(mon), true) => {
                format!("You can't loot anything else there with {mon} in the way.")
            }
            (Locale::En, None, _) => "You have to be at a container to loot it.".into(),
            (Locale::Uk, Some(mon), _) => format!("Там не дістатися: заважає {mon}."),
            (Locale::Uk, None, _) => "Щоб щось дістати, треба стояти над скринею чи мішком.".into(),
        }
    }

    /// C `loot_mon`: `Do you want to remove the saddle from %s?`.
    pub fn remove_saddle(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Do you want to remove the saddle from {mon}?"),
            Locale::Uk => format!("Зняти сідло ({mon})?"),
        }
    }

    /// C `loot_mon`: `You_cant("do that without limbs.")`.
    pub fn no_limbs_for_saddle(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't do that without limbs.",
            Locale::Uk => "Без кінцівок цього не зробити.",
        }
    }

    /// C `loot_mon`: `You("can't.  The saddle seems to be stuck to %s.")`.
    pub fn saddle_is_stuck(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't.  The saddle seems to be stuck to {mon}."),
            Locale::Uk => format!("Не виходить. Сідло наче прилипло ({mon})."),
        }
    }

    /// C `loot_mon`: `You("take %s off of %s.")`.
    pub fn takes_saddle(saddle: &str, mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You take {saddle} off of {mon}."),
            Locale::Uk => format!("Ви знімаєте: {saddle} ({mon})."),
        }
    }

    /// C `doloot_core`: the title of the menu of containers.
    pub fn loot_which(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Loot which containers?",
            Locale::Uk => "Що відкрити?",
        }
    }

    /// C `do_loot_cont`: a locked container, `xname`; `known`: she knew it.
    pub fn container_locked(xname: &str, known: bool, locale: Locale) -> String {
        match (locale, known) {
            (Locale::En, true) => format!("{} is locked.", cap_the(xname)),
            (Locale::En, false) => format!("Hmmm, {} turns out to be locked.", the(xname)),
            (Locale::Uk, true) => format!("{}: замкнено.", capitalize_first(xname)),
            (Locale::Uk, false) => format!("Гм, {xname}: виявляється, замкнено."),
        }
    }

    /// C `use_container`: a locked one in the pack; `who` is `Tobjnam(obj, "are")`.
    pub fn held_container_locked(who: &str, locale: Locale) -> [String; 2] {
        match locale {
            Locale::En => [
                format!("{who} locked."),
                "You must put it down to unlock.".into(),
            ],
            Locale::Uk => [
                format!("{who}: замкнено."),
                "Щоб відімкнути, треба покласти на підлогу.".into(),
            ],
        }
    }

    /// C `use_container`: a trapped one in the pack; `do_loot_cont`: a bag of
    /// tricks, `carefully`.
    pub fn you_open_container(xname: &str, carefully: bool, locale: Locale) -> String {
        match (locale, carefully) {
            (Locale::En, false) => format!("You open {}...", the(xname)),
            (Locale::En, true) => format!("You carefully open {}...", the(xname)),
            (Locale::Uk, false) => format!("Ви відкриваєте {xname}..."),
            (Locale::Uk, true) => format!("Ви обережно відкриваєте {xname}..."),
        }
    }

    /// C `do_loot_cont`: the bag of tricks.
    pub fn bag_bites(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It develops a huge set of teeth and bites you!",
            Locale::Uk => "Вона відрощує величезні зуби й кусає вас!",
        }
    }

    /// C `mbag_item_gone`: `doname` was in a cursed bag of holding. `seen`:
    /// she had seen it (`Doname2`, `otense(item, "have")`); else she sees, or
    /// blind notices, it go.
    pub fn bag_item_gone(
        doname: &str,
        plural: bool,
        seen: bool,
        blind: bool,
        locale: Locale,
    ) -> String {
        match (locale, seen) {
            (Locale::En, true) => {
                let have = if plural { "have" } else { "has" };
                format!("{} {have} vanished!", capitalize_first(doname))
            }
            (Locale::En, false) => {
                let see = if blind { "notice" } else { "see" };
                format!("You {see} {doname} disappear!")
            }
            (Locale::Uk, true) => format!("{}: зникло!", capitalize_first(doname)),
            (Locale::Uk, false) => format!("На ваших очах зникає {doname}!"),
        }
    }

    /// C `use_container`: what a cursed bag of holding lost of a shop's.
    pub fn owe_for_lost(loss: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You owe {loss} {unit} for lost merchandise."),
            Locale::Uk => format!("Ви винні {loss} {unit} за втрачений товар."),
        }
    }

    /// C `use_container`: `emptymsg`; `who` is `Ysimple_name2`.
    pub fn container_empty(who: &str, now: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{who} is {}empty.", if now { "now " } else { "" }),
            Locale::Uk => format!("{who}: {}порожньо.", if now { "тепер " } else { "" }),
        }
    }

    /// C `use_container`: the prompt; `name` is `yname`, or `Yname2` of one
    /// known to be `empty`.
    pub fn do_what_with(name: &str, empty: bool, locale: Locale) -> String {
        match (locale, empty) {
            (Locale::En, false) => format!("Do what with {name}?"),
            (Locale::En, true) => format!("{name} is empty.  Do what with it?"),
            (Locale::Uk, false) => format!("{}: що зробити?", capitalize_first(name)),
            (Locale::Uk, true) => format!("{name}: порожньо.  Що зробити?"),
        }
    }

    /// C `in_or_out_menu`; `the_box` is `thesimpleoname`.
    pub fn loot_row(row: LootRow, the_box: &str, locale: Locale) -> String {
        let en = locale == Locale::En;
        let (english, ukrainian) = match row {
            LootRow::Look if en => return format!("Look inside {the_box}"),
            LootRow::Stash if en => return format!("stash one item into {the_box}"),
            LootRow::Look => ("", "Зазирнути всередину"),
            LootRow::Stash => ("", "сховати одну річ"),
            LootRow::Out => ("take something out", "узяти щось"),
            LootRow::In => ("put something in", "покласти щось"),
            LootRow::Both { other: true } => (
                "both; take out, then put in",
                "і те, і те: узяти, тоді покласти",
            ),
            LootRow::Both { other: false } => ("take out, then put in", "узяти, тоді покласти"),
            LootRow::Reversed { other: true } => (
                "both reversed; put in, then take out",
                "навпаки: покласти, тоді взяти",
            ),
            LootRow::Reversed { other: false } => ("put in, then take out", "покласти, тоді взяти"),
            LootRow::Next => ("loot next container", "до наступного"),
            LootRow::Quit { used: true } => ("done", "готово"),
            LootRow::Quit { used: false } => ("do nothing", "нічого не робити"),
        };
        if en { english } else { ukrainian }.into()
    }

    /// C `use_container`: nothing to put in, or to `stash`; `other`: she has
    /// something, the container itself.
    pub fn nothing_to_put_in(other: bool, stash: bool, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "You don't have anything{} to {}.",
                if other { " else" } else { "" },
                if stash { "stash" } else { "put in" }
            ),
            Locale::Uk => match other {
                true => "Вам більше нічого покласти.".into(),
                false => "Вам нічого покласти.".into(),
            },
        }
    }

    /// C `menu_loot`: "Take out what type of objects?", then "Take out what?".
    pub fn loot_what(put_in: bool, kinds: bool, locale: Locale) -> &'static str {
        match (locale, put_in, kinds) {
            (Locale::En, false, true) => "Take out what type of objects?",
            (Locale::En, true, true) => "Put in what type of objects?",
            (Locale::En, false, false) => "Take out what?",
            (Locale::En, true, false) => "Put in what?",
            (Locale::Uk, false, true) => "Речі якого виду взяти?",
            (Locale::Uk, true, true) => "Речі якого виду покласти?",
            (Locale::Uk, false, false) => "Що взяти?",
            (Locale::Uk, true, false) => "Що покласти?",
        }
    }

    /// C `query_category`'s row `A` (`CHOOSE_ALL`) and the hint under it.
    pub fn auto_select_all(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => [
                "Auto-select every relevant item",
                "    (ignored unless some other choices are also picked)",
            ],
            Locale::Uk => [
                "Одразу все, що підходить",
                "    (діє лише разом з іншим вибором)",
            ],
        }
    }

    /// end.c `container_contents`: the title of the window; `xname`.
    pub fn container_holds(xname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Contents of {}:", the(xname)),
            Locale::Uk => format!("{}, усередині:", capitalize_first(xname)),
        }
    }
}

//! The texts of the scroll of identify and its menu (C `read.c`
//! `seffect_identify`, `invent.c` `menu_identify`), of an object on an altar
//! (`do.c` `doaltarobj`) and of a gift to a unicorn (`dothrow.c` `thitmonst`,
//! `gem_accept`; `teleport.c` `tele_restrict`; D3). How the unicorn is seen to
//! leave is a part of `rloc_to_core` (teleport.c).

use nethacked_types::Locale;

use crate::grammar::{an, otense};
use crate::{capitalize_first, Messages};

/// What a unicorn thinks of the gem it caught (dothrow.c:2313-2317).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemGift {
    /// C `nogood`: identified or called glass; the gem is not accepted.
    Junk,
    /// C `maybeluck`: a gem for a unicorn of another alignment.
    Hesitatingly,
    /// C `noluck`: glass the hero knows nothing about.
    Graciously,
    /// C `addluck`: a gem for a unicorn of the hero's alignment.
    Gratefully,
}

/// Where a monster that teleports comes back (part of `rloc_to_core`, teleport.c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reappears {
    NextToYou,
    CloseBy,
    SameDistance,
    CloserToYou,
    FartherAway,
}

impl Messages {
    /// `seffect_identify` (read.c:2075, 2077): the scroll says what it is.
    /// `only_itself`: that is all it identifies.
    pub fn scroll_of_identify(only_itself: bool, locale: Locale) -> &'static str {
        match (locale, only_itself) {
            (Locale::En, true) => "You identify this as an identify scroll.",
            (Locale::En, false) => "This is an identify scroll.",
            (Locale::Uk, true) => "Ви розпізнаєте, що це сувій розпізнання.",
            (Locale::Uk, false) => "Це сувій розпізнання.",
        }
    }

    /// `seffect_identify` (read.c:2096): the scroll was all the hero had.
    // not modelled: the spell's line, without " else" (M7)
    pub fn nothing_else_to_identify(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You're not carrying anything else to be identified.",
            Locale::Uk => "У вас більше немає нічого, що можна розпізнати.",
        }
    }

    /// `menu_identify`'s question (invent.c:2670): `next` after the first
    /// objects are identified.
    pub fn what_to_identify(next: bool, locale: Locale) -> &'static str {
        match (locale, next) {
            (Locale::En, false) => "What would you like to identify first?",
            (Locale::En, true) => "What would you like to identify next?",
            (Locale::Uk, false) => "Що ви хочете розпізнати спершу?",
            (Locale::Uk, true) => "Що ви хочете розпізнати далі?",
        }
    }

    /// `menu_identify` (invent.c:2686): nothing is left to choose from.
    pub fn that_was_all(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That was all.",
            Locale::Uk => "Це було все.",
        }
    }

    /// `menu_identify` (invent.c:2692): the hero chose nothing.
    pub fn choose_or_decline(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Choose an item; use ESC to decline.",
            Locale::Uk => "Оберіть річ; ESC – відмовитися.",
        }
    }

    /// `menu_identify` (invent.c:2689, decl.c:42): the hero chose nothing
    /// five times.
    pub fn no_more_choosing(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That's enough tries!",
            Locale::Uk => "Досить спроб!",
        }
    }

    /// `doaltarobj` (do.c:380): "There is an amber flash as a dagger hits the
    /// altar." `what` is the `doname`.
    // not modelled: hcolor, another color for a hallucinating hero (M7)
    pub fn altar_flash(blessed: bool, what: &str, plural: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let color = an(if blessed { "amber" } else { "black" });
                let hits = otense(plural, "hit");
                format!("There is {color} flash as {what} {hits} the altar.")
            }
            Locale::Uk => {
                let color = if blessed {
                    "бурштиновий"
                } else {
                    "чорний"
                };
                format!("{what}: спалахує {color} відблиск від дотику до вівтаря.")
            }
        }
    }

    /// `doaltarobj` (do.c:386): "A spear lands on the altar." `what` is the
    /// `doname`.
    pub fn lands_on_altar(what: &str, plural: bool, locale: Locale) -> String {
        let what = capitalize_first(what);
        match locale {
            Locale::En => format!("{what} {} on the altar.", otense(plural, "land")),
            Locale::Uk if plural => format!("{what} падають на вівтар."),
            Locale::Uk => format!("{what} падає на вівтар."),
        }
    }

    /// `thitmonst` (dothrow.c:2094, 2097): a unicorn and the gem `what`
    /// (`the(xname(obj))`); a tame one drops it.
    pub fn unicorn_catches(mon: &str, what: &str, drops: bool, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        match (locale, drops) {
            (Locale::En, true) => format!("{mon} catches and drops {what}."),
            (Locale::En, false) => format!("{mon} catches {what}."),
            (Locale::Uk, true) => format!("{mon} ловить і впускає: {what}."),
            (Locale::Uk, false) => format!("{mon} ловить: {what}."),
        }
    }

    /// `gem_accept` (dothrow.c:2313): what the unicorn does with the gem.
    pub fn unicorn_gift(mon: &str, gift: GemGift, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        let how = match (locale, gift) {
            (Locale::En, GemGift::Junk) => "is not interested in your junk",
            (Locale::En, GemGift::Hesitatingly) => "hesitatingly accepts your gift",
            (Locale::En, GemGift::Graciously) => "graciously accepts your gift",
            (Locale::En, GemGift::Gratefully) => "gratefully accepts your gift",
            (Locale::Uk, GemGift::Junk) => "не цікавиться вашим мотлохом",
            (Locale::Uk, GemGift::Hesitatingly) => "вагаючись, приймає ваш дарунок",
            (Locale::Uk, GemGift::Graciously) => "ласкаво приймає ваш дарунок",
            (Locale::Uk, GemGift::Gratefully) => "вдячно приймає ваш дарунок",
        };
        format!("{mon} {how}.")
    }

    /// `tele_restrict` (teleport.c:1954): no one teleports on this level.
    pub fn cannot_teleport_here(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("A mysterious force prevents {mon} from teleporting!"),
            Locale::Uk => format!("Таємнича сила не дає телепортуватися: {mon}!"),
        }
    }

    /// Part of `rloc_to_core` (teleport.c): the monster went out of sight.
    pub fn teleports_away(mon: &str, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        match locale {
            Locale::En => format!("{mon} vanishes!"),
            Locale::Uk => format!("{mon} зникає!"),
        }
    }

    /// Part of `rloc_to_core` (teleport.c): the hero saw it go and come.
    pub fn teleports_in_sight(mon: &str, to: Reappears, locale: Locale) -> String {
        let mon = capitalize_first(mon);
        match locale {
            Locale::En => {
                let place = match to {
                    Reappears::NextToYou => " next to you",
                    Reappears::CloseBy => " close by",
                    Reappears::SameDistance => "",
                    Reappears::CloserToYou => " closer to you",
                    Reappears::FartherAway => " farther away",
                };
                format!("{mon} vanishes and reappears{place}.")
            }
            Locale::Uk => {
                let place = match to {
                    Reappears::NextToYou => " поруч із вами",
                    Reappears::CloseBy => " неподалік",
                    Reappears::SameDistance => "",
                    Reappears::CloserToYou => " ближче до вас",
                    Reappears::FartherAway => " далі від вас",
                };
                format!("{mon} зникає та з'являється{place}.")
            }
        }
    }

    /// Part of `rloc_to_core` (teleport.c:1721): the hero did not see it go.
    /// `suddenly`: one whose arrival is told (`STRAT_APPEARMSG`), named with
    /// "a".
    pub fn teleports_into_sight(
        mon: &str,
        to: Reappears,
        suddenly: bool,
        blind: bool,
        locale: Locale,
    ) -> String {
        let mon = capitalize_first(mon);
        match locale {
            Locale::En => {
                let suddenly = if suddenly { "suddenly " } else { "" };
                let comes = if blind { "arrives" } else { "appears" };
                let place = match to {
                    Reappears::NextToYou => " next to you",
                    Reappears::CloseBy => " close by",
                    _ => "",
                };
                format!("{mon} {suddenly}{comes}{place}!")
            }
            Locale::Uk => {
                let suddenly = if suddenly { "раптом " } else { "" };
                let comes = if blind {
                    "прибуває"
                } else {
                    "з'являється"
                };
                let place = match to {
                    Reappears::NextToYou => " поруч із вами",
                    Reappears::CloseBy => " неподалік",
                    _ => "",
                };
                format!("{mon} {suddenly}{comes}{place}!")
            }
        }
    }
}

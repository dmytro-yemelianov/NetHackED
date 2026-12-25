//! Lines of a wish (C `zap.c makewish`, `wishcmdassist`) and of the djinni
//! that grants it (C `potion.c djinni_from_bottle`).

use nethacked_types::Locale;

use crate::grammar::cap_the;
use crate::{capitalize_first, Messages};

/// The numbers `wishcmdassist` spells out.
const CARDINALS: [&str; 6] = ["zero", "one", "two", "three", "four", "five"];
const CARDINALS_UK: [&str; 6] = ["нуль", "один", "два", "три", "чотири", "п'ять"];

/// "раз" for one, "рази" for two to four, "разів" for five.
fn times_uk(n: u8) -> &'static str {
    match n {
        1 => "раз",
        2..=4 => "рази",
        _ => "разів",
    }
}

impl Messages {
    /// C `makewish`: You("may wish for an object.").
    pub fn may_wish(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You may wish for an object.",
            Locale::Uk => "Ви можете загадати предмет.",
        }
    }

    /// C `makewish`'s question; with `hint` after a first failure.
    pub fn what_wish(hint: bool, locale: Locale) -> &'static str {
        match (locale, hint) {
            (Locale::En, false) => "For what do you wish?",
            (Locale::En, true) => "For what do you wish (enter 'help' for assistance)?",
            (Locale::Uk, false) => "Чого ви бажаєте?",
            (Locale::Uk, true) => "Чого ви бажаєте (введіть 'help', щоб отримати пораду)?",
        }
    }

    /// C `makewish`, when `readobjnam` finds nothing.
    pub fn nothing_fits(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Nothing fitting that description exists in the game.",
            Locale::Uk => "У грі немає нічого, що відповідає цьому опису.",
        }
    }

    /// C `wish_history_menu`: the title of the earlier wishes.
    pub fn wish_what(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Wish what?",
            Locale::Uk => "Яке бажання?",
        }
    }

    /// C `thats_enough_tries`.
    pub fn enough_tries(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "That's enough tries!",
            Locale::Uk => "Досить спроб!",
        }
    }

    /// C `makewish`'s `verb` for a wished object the hero cannot hold:
    /// `away` from her over water, lava or ice, `deadly` for a corpse that
    /// kills at a touch.
    pub fn wish_falls_verb(away: bool, slips: bool, deadly: bool, locale: Locale) -> &'static str {
        match locale {
            Locale::En if slips => "slip",
            Locale::En if deadly => "materialize",
            Locale::En => "drop",
            Locale::Uk if away => "відлітає",
            Locale::Uk if deadly => "з'являється",
            Locale::Uk => "падає",
        }
    }

    /// C `makewish`'s `oops_msg` with `The(aobjnam(otmp, verb))`; `it` is
    /// `aobjnam`'s. The double space after "Oops!" is C's.
    pub fn wish_falls(it: &str, away: bool, deadly: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let it = cap_the(it);
                match (away, deadly) {
                    (true, _) => format!("Oops!  {it} away from you!"),
                    (false, false) => format!("Oops!  {it} to the floor!"),
                    (false, true) => format!("Careful! {it} on the floor!"),
                }
            }
            Locale::Uk => {
                let it = capitalize_first(it);
                match (away, deadly) {
                    (true, _) => format!("Ой!  {it} від вас!"),
                    (false, false) => format!("Ой!  {it} на підлогу!"),
                    (false, true) => format!("Обережно! {it} на підлозі!"),
                }
            }
        }
    }

    /// The `wish` text action without a wand of wishing.
    pub fn no_means_of_wishing(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have no means of wishing.",
            Locale::Uk => "Вам нічим загадати бажання.",
        }
    }

    /// C `zapnodir`, an unlucky zap of the wand of wishing.
    pub fn unfortunately_nothing(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Unfortunately, nothing happens.",
            Locale::Uk => "На жаль, нічого не відбувається.",
        }
    }

    /// C `wishcmdassist(triesleft)`: the help window, line by line, with its
    /// empty lines. `wishless`: no wish was made yet.
    // C: zap.c wishcmdassist
    pub fn wish_help(triesleft: u8, wishless: bool, locale: Locale) -> Vec<String> {
        let (info, preserve, retry_too, suppress) = match locale {
            Locale::En => (
                WISHINFO,
                "Doing so will preserve 'wishless' conduct.",
                "a randomly chosen item will be granted.",
                "(Suppress this assistance with !cmdassist in your config file.)",
            ),
            Locale::Uk => (
                WISHINFO_UK,
                "Так ви збережете обітницю 'без бажань'.",
                "ви отримаєте випадковий предмет.",
                "(Щоб вимкнути цю пораду, додайте !cmdassist у файл налаштувань.)",
            ),
        };
        let mut lines: Vec<String> = info.iter().map(|&line| line.into()).collect();
        if wishless {
            lines.push(preserve.into());
        }
        lines.push(String::new());
        lines.push(wish_retry(triesleft, locale));
        lines.push(retry_too.into());
        lines.push(String::new());
        lines.push(suppress.into());
        lines
    }

    /// C `djinni_from_bottle`, when no djinni can come.
    pub fn bottle_is_empty(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "It turns out to be empty.",
            Locale::Uk => "Усередині порожньо.",
        }
    }

    /// C `djinni_from_bottle`: the djinni comes out and speaks, as the hero
    /// sees or smells it; out of her sight he is "it".
    pub fn djinni_emerges(blind: bool, seen: bool, locale: Locale) -> [&'static str; 2] {
        match (locale, blind, seen) {
            (Locale::En, true, _) => ["You smell acrid fumes.", "Something speaks."],
            (Locale::En, false, true) => [
                "In a cloud of smoke, a djinni emerges!",
                "The djinni speaks.",
            ],
            (Locale::En, false, false) => ["In a cloud of smoke, it emerges!", "It speaks."],
            (Locale::Uk, true, _) => ["Ви відчуваєте їдкий дим.", "Щось промовляє."],
            (Locale::Uk, false, true) => ["У хмарі диму з'являється джин!", "Джин промовляє."],
            (Locale::Uk, false, false) => ["У хмарі диму щось з'являється!", "Щось промовляє."],
        }
    }

    /// C `djinni_from_bottle`, what the djinni says (`verbalize` adds the
    /// quotes) for its `chance`: 0 a wish, 1 tame, 2 peaceful, 3 gone, else
    /// hostile.
    pub fn djinni_says(chance: u32, locale: Locale) -> &'static str {
        match (locale, chance) {
            (Locale::En, 0) => "\"I am in your debt.  I will grant one wish!\"",
            (Locale::En, 1) => "\"Thank you for freeing me!\"",
            (Locale::En, 2) => "\"You freed me!\"",
            (Locale::En, 3) => "\"It is about time!\"",
            (Locale::En, _) => "\"You disturbed me, fool!\"",
            (Locale::Uk, 0) => "\"Я ваш боржник.  Я виконаю одне бажання!\"",
            (Locale::Uk, 1) => "\"Дякую, що звільнили мене!\"",
            (Locale::Uk, 2) => "\"Ви звільнили мене!\"",
            (Locale::Uk, 3) => "\"Давно пора!\"",
            (Locale::Uk, _) => "\"Ти потривожив мене, дурню!\"",
        }
    }

    /// C `djinni_from_bottle`: pline("%s vanishes.", Monnam(mtmp)).
    pub fn djinni_vanishes(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "The djinni vanishes.",
            Locale::Uk => "Джин зникає.",
        }
    }

    /// C `dorub`, a magic lamp that does nothing.
    pub fn rub_nothing_happens(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Nothing happens.",
            Locale::Uk => "Нічого не відбувається.",
        }
    }

    /// C `dorub`, a magic lamp that lets no djinni out.
    pub fn puff_of_smoke(blind: bool, locale: Locale) -> &'static str {
        match (locale, blind) {
            (Locale::En, false) => "You see a puff of smoke.",
            (Locale::En, true) => "You smell smoke.",
            (Locale::Uk, false) => "Ви бачите клубок диму.",
            (Locale::Uk, true) => "Ви відчуваєте запах диму.",
        }
    }
}

/// C `wishcmdassist`'s `retry_info`.
fn wish_retry(triesleft: u8, locale: Locale) -> String {
    let words = match locale {
        Locale::En => CARDINALS,
        Locale::Uk => CARDINALS_UK,
    };
    let many = match locale {
        Locale::En => "too many",
        Locale::Uk => "забагато",
    };
    let n = words.get(usize::from(triesleft)).copied().unwrap_or(many);
    // C MAXWISHTRY: "more" only after a failure
    let failed = triesleft < 5;
    match locale {
        Locale::En => format!(
            "If you specify an unrecognized object name {n}{} time{},",
            if failed { " more" } else { "" },
            if triesleft == 1 { "" } else { "s" }
        ),
        Locale::Uk => format!(
            "Якщо назвати невідомий предмет {}{n} {},",
            if failed { "ще " } else { "" },
            times_uk(triesleft)
        ),
    }
}

/// C `wishcmdassist`'s `wishinfo[]`.
const WISHINFO: &[&str] = &[
    "Wish details:",
    "",
    "Enter the name of an object, such as \"potion of monster detection\",",
    "\"scroll labeled README\", \"elven mithril-coat\", or \"Grimtooth\"",
    "(without the quotes).",
    "",
    "For object types which come in stacks, you may specify a plural name",
    "such as \"potions of healing\", or specify a count, such as \"1000 gold",
    "pieces\", although that aspect of your wish might not be granted.",
    "",
    "You may also specify various prefix values which might be used to",
    "modify the item, such as \"uncursed\" or \"rustproof\" or \"+1\".",
    "Most modifiers shown when viewing your inventory can be specified.",
    "",
    "You may specify 'nothing' to explicitly decline this wish.",
];

/// The wish itself is read in English, so the examples stay as they are.
const WISHINFO_UK: &[&str] = &[
    "Про бажання:",
    "",
    "Введіть назву предмета англійською, наприклад \"potion of monster",
    "detection\", \"scroll labeled README\", \"elven mithril-coat\" або",
    "\"Grimtooth\" (без лапок).",
    "",
    "Для предметів, що складаються в стоси, можна вказати множину, як-от",
    "\"potions of healing\", або кількість, як-от \"1000 gold pieces\", хоча",
    "цю частину бажання можуть і не виконати.",
    "",
    "Можна також додати слова, що змінюють предмет, як-от \"uncursed\",",
    "\"rustproof\" або \"+1\".",
    "Годиться більшість уточнень, які видно у вашому спорядженні.",
    "",
    "Введіть 'nothing', щоб відмовитися від бажання.",
];

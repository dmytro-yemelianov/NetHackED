//! The lines of lycanthropes (card W1): C were.c `were_change`, `new_were`,
//! uhitm.c `mhitm_ad_were` and what the hero smells, mon.c `usmellmon`.

use nethacked_types::Locale;

use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;

/// English and Ukrainian.
fn en_uk(locale: Locale, en: &'static str, uk: &'static str) -> &'static str {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

impl Messages {
    /// C `were_change` (were.c:36): "You hear a jackal howling at the moon."
    /// `opening` is `You_hear`'s, `wolf` the werewolf's howl.
    pub fn howling_at_the_moon(opening: &str, wolf: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let howler = if wolf { "wolf" } else { "jackal" };
                format!("{opening} a {howler} howling at the moon.")
            }
            Locale::Uk => {
                let howler = if wolf { "вовк" } else { "шакал" };
                format!("{opening}, як {howler} виє на місяць.")
            }
        }
    }

    /// C `domonnoise` (sounds.c:825): "The werewolf throws back his head and lets out a
    /// blood curdling howl!", or a wererat's shriek.
    pub fn blood_curdling(mon: &MonsterView, his: &str, shriek: bool, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => {
                let cry = if shriek { "shriek" } else { "howl" };
                format!("{who} throws back {his} head and lets out a blood curdling {cry}!")
            }
            Locale::Uk => {
                let cry = if shriek { "вереск" } else { "виття" };
                format!("{who} закидає голову й видає {cry}, від якого холоне кров!")
            }
        }
    }

    /// C `new_were` (were.c:114): "The werejackal changes into a jackal."
    /// `form` is "human" or the beast's name without its "were".
    pub fn changes_into(mon: &MonsterView, form: &str, locale: Locale) -> String {
        let who = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{who} changes into a {form}."),
            Locale::Uk => {
                let form = match form {
                    "human" => "людину",
                    "jackal" => "шакала",
                    "rat" => "щура",
                    "wolf" => "вовка",
                    other => other,
                };
                format!("{who} перетворюється на {form}.")
            }
        }
    }

    /// C `mhitm_ad_were` (uhitm.c:4282): a lycanthrope's bite infects her.
    pub fn feel_feverish(locale: Locale) -> &'static str {
        en_uk(locale, "You feel feverish.", "Вас охоплює гарячка.")
    }

    /// C `usmellmon` (mon.c:5809).
    pub fn bovine_smell(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "You notice a bovine smell.",
            "Ви відчуваєте запах худоби.",
        )
    }

    /// C `usmellmon` (mon.c:5815).
    pub fn body_odor(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "You smell body odor.",
            "Ви відчуваєте запах немитого тіла.",
        )
    }

    /// C `usmellmon` (mon.c:5838).
    pub fn animal_den_odor(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "You detect an odor reminiscent of an animal's den.",
            "Ви відчуваєте запах, що нагадує звірине лігво.",
        )
    }

    /// C `usmellmon` (mon.c:5846).
    pub fn steam_smell(locale: Locale) -> &'static str {
        en_uk(locale, "You smell steam.", "Ви відчуваєте запах пари.")
    }

    /// C `usmellmon` (mon.c:5850): `Something` is C's "Something".
    pub fn something_stinks(locale: Locale) -> &'static str {
        en_uk(locale, "Something stinks.", "Щось смердить.")
    }

    /// C `usmellmon` (mon.c:5855).
    pub fn mushroom_smell(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "You smell mushrooms.",
            "Ви відчуваєте запах грибів.",
        )
    }

    /// C `usmellmon` (mon.c:5873).
    pub fn dog_smell(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "You notice a dog smell.",
            "Ви відчуваєте запах собаки.",
        )
    }

    /// C `usmellmon` (mon.c:5877).
    pub fn dragon_smell(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "You smell a dragon!",
            "Ви відчуваєте запах дракона!",
        )
    }

    /// C `usmellmon` (mon.c:5881).
    pub fn something_moldy(locale: Locale) -> &'static str {
        en_uk(locale, "Something smells moldy.", "Щось пахне цвіллю.")
    }

    /// C `usmellmon` (mon.c:5885): "an odor" for a pony, else "a strong odor".
    pub fn stable_odor(pony: bool, locale: Locale) -> &'static str {
        match (locale, pony) {
            (Locale::En, true) => "You detect an odor reminiscent of a stable.",
            (Locale::En, false) => "You detect a strong odor reminiscent of a stable.",
            (Locale::Uk, true) => "Ви відчуваєте запах, що нагадує стайню.",
            (Locale::Uk, false) => "Ви відчуваєте сильний запах, що нагадує стайню.",
        }
    }

    /// C `usmellmon` (mon.c:5890).
    pub fn rotting_flesh_smell(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "You smell rotting flesh.",
            "Ви відчуваєте запах гнилого м'яса.",
        )
    }

    /// C `usmellmon` (mon.c:5894).
    pub fn fish_smell(locale: Locale) -> &'static str {
        en_uk(locale, "You smell fish.", "Ви відчуваєте запах риби.")
    }

    /// C `usmellmon` (mon.c:5899): an orc, to an orcish hero.
    pub fn attractive_smell(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "You notice an attractive smell.",
            "Ви відчуваєте приємний запах.",
        )
    }

    /// C `usmellmon` (mon.c:5901): an orc, to any other hero.
    pub fn foul_stench(locale: Locale) -> &'static str {
        en_uk(
            locale,
            "A foul stench makes you feel a little nauseated.",
            "Від смороду вас трохи нудить.",
        )
    }
}

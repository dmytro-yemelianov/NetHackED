//! The lines of demons and minions (card C2): C minion.c `msummon`,
//! `summon_minion`, `demon_talk` and `bribe`; monmove.c `dochug`'s
//! blackmail; mhitu.c `summonmu`; eat.c `reset_faint`.

use nethacked_types::Locale;

use crate::grammar::s_suffix;
use crate::{capitalize_first, Messages};

/// The English or the Ukrainian line.
fn tr(locale: Locale, en: String, uk: String) -> String {
    match locale {
        Locale::En => en,
        Locale::Uk => uk,
    }
}

/// What a summoned monster appears in (C mondata.c `msummon_environ`):
/// "a cloud of vapor", "a shower of sparks", "a ball of flame", ...
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environ {
    Vapor,
    Steam,
    Sparks,
    Dust,
    Flame,
    Light,
    Smoke,
}

impl Environ {
    /// C's `cloud` and `what`, and the Ukrainian phrase.
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Environ::Vapor => ("cloud", "vapor", "у хмарі пари"),
            Environ::Steam => ("cloud", "steam", "у хмарі пари"),
            Environ::Sparks => ("shower", "sparks", "у зливі іскор"),
            Environ::Dust => ("cloud", "dust", "у хмарі пилу"),
            Environ::Flame => ("ball", "flame", "у кулі полум'я"),
            Environ::Light => ("flash", "light", "у спалаху світла"),
            Environ::Smoke => ("cloud", "smoke", "у хмарі диму"),
        }
    }
}

impl Messages {
    /// C `msummon` (minion.c:72): "%s looks puzzled for a moment."
    pub fn looks_puzzled(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} looks puzzled for a moment."),
            format!("{who} на мить спантеличений."),
        )
    }

    /// C `msummon` (minion.c:176): "%s appears in a %s of %s!"
    pub fn appears_in_a(who: &str, env: Environ, locale: Locale) -> String {
        let (cloud, what, uk) = env.words();
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} appears in a {cloud} of {what}!"),
            format!("{who} з'являється {uk}!"),
        )
    }

    /// C `summon_minion` (minion.c:244, :246): "The voice of %s booms:", or
    /// for a deaf hero "You feel %s booming voice:".
    pub fn voice_booms(god: &str, deaf: bool, locale: Locale) -> String {
        match deaf {
            false => tr(
                locale,
                format!("The voice of {god} booms:"),
                format!("Гримить голос {god}:"),
            ),
            true => tr(
                locale,
                format!("You feel {} booming voice:", s_suffix(god)),
                format!("Ви відчуваєте гуркітливий голос {god}:"),
            ),
        }
    }

    /// C `summon_minion` (minion.c:249), spoken: "Thou shalt pay for thine
    /// indiscretion!"
    pub fn thine_indiscretion(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Thou shalt pay for thine indiscretion!\"",
            Locale::Uk => "\"Ти заплатиш за свою необачність!\"",
        }
    }

    /// C `summon_minion` (minion.c:251) and `demon_talk` (minion.c:294):
    /// "%s appears before you."
    pub fn appears_before_you(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} appears before you."),
            format!("{who} з'являється перед вами."),
        )
    }

    /// C `demon_talk` (minion.c:269, :271): "%s looks very angry.", or
    /// "You feel tension building." when it is not spotted.
    pub fn looks_very_angry(who: Option<&str>, locale: Locale) -> String {
        match who.map(capitalize_first) {
            Some(who) => tr(
                locale,
                format!("{who} looks very angry."),
                format!("{who} виглядає дуже розлюченим."),
            ),
            None => tr(
                locale,
                "You feel tension building.".into(),
                "Ви відчуваєте, як наростає напруга.".into(),
            ),
        }
    }

    /// C `demon_talk` (minion.c:301): "%s says, \"Good hunting, %s.\"" with
    /// "Sister" or "Brother".
    pub fn good_hunting(who: &str, female: bool, locale: Locale) -> String {
        let who = capitalize_first(who);
        let (en, uk) = if female {
            ("Sister", "сестро")
        } else {
            ("Brother", "брате")
        };
        tr(
            locale,
            format!("{who} says, \"Good hunting, {en}.\""),
            format!("{who} каже: \"Вдалого полювання, {uk}.\""),
        )
    }

    /// C `demon_talk` (minion.c:304): "%s says something."
    pub fn says_something(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} says something."),
            format!("{who} щось каже."),
        )
    }

    /// C `demon_talk` (minion.c:330): "%s demands %ld %s for safe passage."
    pub fn demands_for_passage(who: &str, demand: i64, cur: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} demands {demand} {cur} for safe passage."),
            format!("{who} вимагає {demand} {cur} за безпечний прохід."),
        )
    }

    /// C `demon_talk` (minion.c:333): "%s seems to be demanding something."
    pub fn seems_demanding(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} seems to be demanding something."),
            format!("{who}, схоже, чогось вимагає."),
        )
    }

    /// C `demon_talk` (minion.c:337): "%s vanishes, laughing about cowardly
    /// mortals."
    pub fn vanishes_laughing(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} vanishes, laughing about cowardly mortals."),
            format!("{who} зникає, сміючись із боягузливих смертних."),
        )
    }

    /// C `demon_talk` (minion.c:341): "%s scowls at you menacingly, then
    /// vanishes."
    pub fn scowls_and_vanishes(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} scowls at you menacingly, then vanishes."),
            format!("{who} загрозливо зиркає на вас і зникає."),
        )
    }

    /// C `demon_talk` (minion.c:344): "%s gets angry..."
    pub fn gets_angry_dots(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} gets angry..."),
            format!("{who} сердиться..."),
        )
    }

    /// C `demon_talk`'s prompt of `bribe` (minion.c:336): "How much will
    /// you offer?"
    pub fn bribe_prompt(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "How much will you offer?",
            Locale::Uk => "Скільки ви запропонуєте?",
        }
    }

    /// C `bribe` (minion.c:374): "You try to shortchange %s, but fumble."
    pub fn shortchange(who: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("You try to shortchange {who}, but fumble."),
            format!("Ви намагаєтеся обдурити {who}, але схибили."),
        )
    }

    /// C `bribe` (minion.c:377): "You refuse."
    pub fn you_refuse(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You refuse.",
            Locale::Uk => "Ви відмовляєтеся.",
        }
    }

    /// C `bribe` (minion.c:380, :383): "You give %s all your gold.", or
    /// "You give %s %ld %s.", the amount with its `currency()`.
    pub fn give_gold(who: &str, offer: Option<(i64, &str)>, locale: Locale) -> String {
        match offer {
            None => tr(
                locale,
                format!("You give {who} all your gold."),
                format!("Ви віддаєте {who} усе своє золото."),
            ),
            Some((n, cur)) => tr(
                locale,
                format!("You give {who} {n} {cur}."),
                format!("Ви даєте {who} {n} {cur}."),
            ),
        }
    }

    /// C `reset_faint` (eat.c:3354): "You revive."
    pub fn you_revive(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You revive.",
            Locale::Uk => "Ви приходите до тями.",
        }
    }

    /// C `dochug` (monmove.c:806): "%s whispers at thin air."; `who` is
    /// `None` when the square it talks to is out of sight ("It").
    pub fn whispers_at_thin_air(who: Option<&str>, locale: Locale) -> String {
        let who = capitalize_first(who.unwrap_or(match locale {
            Locale::En => "It",
            Locale::Uk => "Щось",
        }));
        tr(
            locale,
            format!("{who} whispers at thin air."),
            format!("{who} шепоче в порожнечу."),
        )
    }

    /// C `summonmu` (mhitu.c:995): "%s summons help!"
    pub fn summons_help(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        tr(
            locale,
            format!("{who} summons help!"),
            format!("{who} кличе на допомогу!"),
        )
    }

    /// C `nh_timeout` (timeout.c): she stands in rock and walls are solid again.
    pub fn hemmed_in_again(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel hemmed in again.",
            Locale::Uk => "Вас знову затиснуло зусібіч.",
        }
    }

    /// C `nh_timeout` (timeout.c): she passes through walls no longer.
    pub fn back_to_your_self(unusual: bool, locale: Locale) -> &'static str {
        match (locale, unusual) {
            (Locale::En, false) => "You're back to your normal self again.",
            (Locale::En, true) => "You're back to your unusual self again.",
            (Locale::Uk, false) => "Ви знову такі, як звичайно.",
            (Locale::Uk, true) => "Ви знову такі незвичайні, як були.",
        }
    }

    /// C `summonmu` (mhitu.c:1000, :1016): "You feel hemmed in."
    pub fn hemmed_in(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel hemmed in.",
            Locale::Uk => "Ви відчуваєте, що вас оточили.",
        }
    }

    /// C `summonmu` (mhitu.c:1002): "But none comes."
    pub fn none_comes(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "But none comes.",
            Locale::Uk => "Але ніхто не приходить.",
        }
    }

    /// C `summonmu` (mhitu.c:1008): "%s %s!" with "Something" and the
    /// plural of its growl.
    pub fn something_growls(growls: &str, locale: Locale) -> String {
        tr(
            locale,
            format!("Something {growls}!"),
            format!("Щось видає звук ({growls})!"),
        )
    }

    /// C `summonmu` (mhitu.c:1023): "%s%s!", "A jackal appears" or "Jackals
    /// appear", and " from nowhere" for a deaf hero.
    pub fn helpers_appear(kind: &str, seen: i32, deaf: bool, locale: Locale) -> String {
        let (one, many) = (crate::grammar::an(kind), crate::grammar::makeplural(kind));
        let buf = if seen == 1 {
            format!("{one} appears")
        } else {
            format!("{many} appear")
        };
        let nowhere = if deaf { " from nowhere" } else { "" };
        let uk_nowhere = if deaf { " нізвідки" } else { "" };
        let uk = if seen == 1 {
            format!("З'являється {one}{uk_nowhere}!")
        } else {
            format!("З'являються {many}{uk_nowhere}!")
        };
        tr(locale, format!("{}{nowhere}!", capitalize_first(&buf)), uk)
    }
}

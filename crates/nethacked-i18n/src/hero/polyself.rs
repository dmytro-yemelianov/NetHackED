//! The lines of the hero's change of form (C polyself.c).
use crate::monnam::{monnam_cap, MonsterView};
use crate::Messages;
use nethacked_types::Locale;

/// C `urace.adj` in Ukrainian, of a form ("подобу").
fn race_uk(adj: &str) -> &'static str {
    match adj {
        "elven" => "ельфійську",
        "dwarven" => "дворфську",
        "gnomish" => "гномську",
        "orcish" => "орчу",
        _ => "людську",
    }
}

/// The killer of `rehumanize`, "reverting to unhealthy %s form".
// C: part of polyself.c rehumanize
pub(super) fn unhealthy_form_uk(name: &str) -> Option<String> {
    let race = name.strip_prefix("reverting to unhealthy ")?;
    let race = race_uk(race.strip_suffix(" form")?);
    Some(format!("повернення у {race} подобу, надто кволу"))
}

impl Messages {
    /// C `rehumanize`'s `polyman("You return to %s form!", urace.adj)`.
    // C: polyself.c rehumanize
    pub fn return_to_form(race_adj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You return to {race_adj} form!"),
            Locale::Uk => format!("Ви повертаєте собі {} подобу!", race_uk(race_adj)),
        }
    }

    /// C `rehumanize`: `u.uhp` was below 1.
    // C: polyself.c rehumanize
    pub fn old_form_unhealthy(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your old form was not healthy enough to survive.",
            Locale::Uk => "Ваша стара подоба була заслабка, щоб вижити.",
        }
    }

    /// C `rehumanize`: the amulet of unchanging, by what it is called, fails.
    // C: polyself.c rehumanize
    pub fn amulet_fails(amulet: &str, verb: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your {amulet} {verb}!"),
            Locale::Uk => format!("{} більше не діє!", crate::capitalize_first(amulet)),
        }
    }

    /// C `uunstick`.
    // C: polyself.c uunstick
    pub fn no_longer_in_clutches(mon: &MonsterView, locale: Locale) -> String {
        let monster = monnam_cap(mon, locale);
        match locale {
            Locale::En => format!("{monster} is no longer in your clutches."),
            Locale::Uk => format!("{monster} більше не у ваших лабетах."),
        }
    }

    /// C `skinback`.
    // C: polyself.c skinback
    pub fn skin_returns(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your skin returns to its original form.",
            Locale::Uk => "Ваша шкіра знову стає такою, як була.",
        }
    }

    /// C `check_strangling(TRUE)`: the amulet, by what it is called, and the
    /// throat of the form.
    // C: polyself.c check_strangling
    pub fn amulet_constricts(amulet: &str, still: bool, neck: &str, locale: Locale) -> String {
        match (locale, still) {
            (Locale::En, true) => format!("Your {amulet} still constricts your {neck}!"),
            (Locale::En, false) => format!("Your {amulet} begins constricting your {neck}!"),
            (Locale::Uk, true) => format!("{} і далі душить вас!", crate::capitalize_first(amulet)),
            (Locale::Uk, false) => {
                format!("{} починає душити вас!", crate::capitalize_first(amulet))
            }
        }
    }

    /// C `maybe_adjust_light` of what "glows" in the line before.
    // C: mkobj.c maybe_adjust_light
    pub fn it_or_they(one: bool, locale: Locale) -> &'static str {
        match (locale, one) {
            (Locale::En, true) => "It",
            (Locale::En, false) => "They",
            (Locale::Uk, true) => "Предмет",
            (Locale::Uk, false) => "Предмети",
        }
    }

    /// C `maybe_adjust_light`: the light of `what` changes by `delta`.
    // C: mkobj.c maybe_adjust_light
    pub fn shines_differently(what: &str, plural: bool, delta: i32, locale: Locale) -> String {
        let much = delta.abs() > 1;
        match locale {
            Locale::En => format!(
                "{what} {} {}{}.",
                crate::grammar::otense(plural, "shine"),
                if much { "much " } else { "" },
                if delta > 0 {
                    "brighter"
                } else {
                    "less brightly"
                }
            ),
            Locale::Uk => format!(
                "{what}: світло {}{}.",
                if much { "значно " } else { "" },
                if delta > 0 {
                    "яскравішає"
                } else {
                    "тьмянішає"
                }
            ),
        }
    }

    /// C `check_strangling(FALSE)`.
    // C: polyself.c check_strangling
    pub fn no_longer_strangled(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are no longer being strangled.",
            Locale::Uk => "Вас більше нічого не душить.",
        }
    }
}

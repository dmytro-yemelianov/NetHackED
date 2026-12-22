//! Wear batch (M3 S3, S4) texts: wearing and taking off, C do_wear.c
//! (the commands, their refusals and the on and off lines).

use crate::{Locale, Messages};

/// C's simple garment and body-part words as the Ukrainian line needs them
/// (nominative); an unknown word stays as it is.
pub(crate) fn wear_word_uk(en: &str) -> &str {
    match en {
        "armor" => "обладунок",
        "suit" | "mail" => "обладунок",
        "jacket" => "куртка",
        "dragon mail" => "драконячий обладунок",
        "dragon scales" => "драконяча луска",
        "shirt" => "сорочка",
        "cloak" => "плащ",
        "robe" => "ряса",
        "wrapping" => "обмотка",
        "apron" => "фартух",
        "smock" => "халат",
        "gloves" => "рукавиці",
        "gauntlets" => "латні рукавиці",
        "boots" => "чоботи",
        "shoes" => "черевики",
        "helmet" | "helm" => "шолом",
        "hat" => "капелюх",
        "shield" => "щит",
        "silver shield" => "срібний щит",
        "smooth shield" => "гладенький щит",
        "weapon" => "зброя",
        "sword" => "меч",
        "axe" => "сокира",
        "fingers" => "пальці",
        "hand" => "рука",
        "hands" => "руки",
        "amulet" => "амулет",
        "blindfold" => "пов'язку",
        "lenses" => "лінзи",
        "towel" => "рушник",
        "something" => "щось",
        _ => en,
    }
}

/// C's phrase without its article ("a helm" to "helm").
fn strip_article(s: &str) -> &str {
    ["a ", "an ", "some "]
        .iter()
        .find_map(|a| s.strip_prefix(a))
        .unwrap_or(s)
}

impl Messages {
    /// C `dowear`: `You("are already wearing a full complement of armor.")`.
    pub fn full_complement(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are already wearing a full complement of armor.",
            Locale::Uk => "Ви вже носите повний комплект обладунків.",
        }
    }

    /// C `doddoremarm`: `You("are not wearing anything.")`.
    pub fn not_wearing_anything(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are not wearing anything.",
            Locale::Uk => "Ви нічого не носите.",
        }
    }

    /// C `svc.context.takeoff.disrobing`: "disrobing", or "disarming" when
    /// only weapons are left to take off; `occ` is C's `You("%s %s.")` verb:
    /// "continue" (`doddoremarm`), "finish" (`take_off`) or "stop"
    /// (`stop_occupation`).
    pub fn taking_off_all(occ: &str, disarming: bool, locale: Locale) -> String {
        let what = if disarming { "disarming" } else { "disrobing" };
        match locale {
            Locale::En => format!("You {occ} {what}."),
            Locale::Uk => {
                let verb = match occ {
                    "continue" => "продовжуєте",
                    "finish" => "закінчуєте",
                    _ => "припиняєте",
                };
                let what = if disarming {
                    "роззброюватися"
                } else {
                    "роздягатися"
                };
                format!("Ви {verb} {what}.")
            }
        }
    }

    /// C `accessory_or_armor_on`: `You_cant("wear that!")`.
    pub fn cant_wear_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can't wear that!",
            Locale::Uk => "Ви не можете це вдягнути!",
        }
    }

    /// C `already_wearing(cc)`: "You are already wearing %s%c", with '!'
    /// for C's `c_that_` (`what` is `None`) and '.' otherwise; `what` is
    /// C's phrase ("an amulet", "boots").
    pub fn already_wearing(what: Option<&str>, locale: Locale) -> String {
        match (locale, what) {
            (_, None) => Self::already_wearing_that(locale).into(),
            (Locale::En, Some(w)) => format!("You are already wearing {w}."),
            (Locale::Uk, Some(w)) => format!("Ви вже носите: {}.", wear_word_uk(strip_article(w))),
        }
    }

    /// C `already_wearing2(cc1, cc2)`: "You can't wear %s because you're
    /// wearing %s there already."
    pub fn already_wearing2(cc1: &str, cc2: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("You can't wear {cc1} because you're wearing {cc2} there already.")
            }
            Locale::Uk => format!("Ви не можете вдягнути {cc1}, бо там уже {cc2}."),
        }
    }

    /// C `canwearobj`: "You cannot do that while holding your %s." (a
    /// welded two-hander: "sword" or "weapon").
    pub fn cannot_while_holding(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot do that while holding your {what}."),
            Locale::Uk => format!(
                "Ви не можете цього зробити, тримаючи {}.",
                wear_word_uk(what)
            ),
        }
    }

    /// C `canwearobj`: "You cannot wear a shield while wielding a
    /// two-handed %s." ("sword", "axe" or "weapon").
    pub fn shield_while_two_handed(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot wear a shield while wielding a two-handed {what}."),
            Locale::Uk => format!(
                "Ви не можете носити щит, тримаючи дворучну зброю ({}).",
                wear_word_uk(what)
            ),
        }
    }

    /// C `canwearobj`: "You cannot wear a shield while wielding two weapons."
    pub fn shield_while_two_weapons(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot wear a shield while wielding two weapons.",
            Locale::Uk => "Ви не можете носити щит, тримаючи дві зброї.",
        }
    }

    /// C `canwearobj`: "You cannot wear gloves over your %s."
    pub fn gloves_over_weapon(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot wear gloves over your {what}."),
            Locale::Uk => format!(
                "Ви не можете вдягнути рукавиці поверх {}.",
                wear_word_uk(what)
            ),
        }
    }

    /// C `canwearobj`: "Your %s are too slippery to pull on %s." (Glib).
    pub fn too_slippery_to_pull_on(gloves: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your fingers are too slippery to pull on {gloves}."),
            Locale::Uk => format!(
                "Ваші пальці надто слизькі, щоб натягнути {}.",
                wear_word_uk(gloves)
            ),
        }
    }

    /// C `canwearobj`: "You can't wear that over your %s." (a shirt over a
    /// suit or a cloak).
    pub fn cant_wear_over(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't wear that over your {what}."),
            Locale::Uk => format!("Ви не можете вдягнути це поверх {}.", wear_word_uk(what)),
        }
    }

    /// C `canwearobj`: "You cannot wear armor over a %s."
    pub fn armor_over_cloak(cloak: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot wear armor over a {cloak}."),
            Locale::Uk => format!(
                "Ви не можете вдягнути обладунок поверх: {}.",
                wear_word_uk(cloak)
            ),
        }
    }

    /// C `armor_or_accessory_off`: "You can't take that off without taking
    /// off your %s first." (`what` is "cloak", "suit" or "cloak and mail").
    pub fn cant_take_that_off(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You can't take that off without taking off your {what} first."),
            Locale::Uk => {
                let what = what
                    .split(" and ")
                    .map(wear_word_uk)
                    .collect::<Vec<_>>()
                    .join(" і ");
                format!("Ви не можете зняти це, не знявши спершу {what}.")
            }
        }
    }

    /// C `cursed`: "You can't.  It is cursed." or "They are" (boots,
    /// gloves, lenses, a stack); C has two spaces.
    pub fn cant_it_is_cursed(plural: bool, locale: Locale) -> &'static str {
        match (locale, plural) {
            (Locale::En, false) => "You can't.  It is cursed.",
            (Locale::En, true) => "You can't.  They are cursed.",
            (Locale::Uk, false) => "Ви не можете.  Воно прокляте.",
            (Locale::Uk, true) => "Ви не можете.  Вони прокляті.",
        }
    }

    /// C `cursed` (do_wear.c:1909) of an item known to be cursed, with
    /// slippery hands; `gloves`: the worn gloves' simple name.
    pub fn cant_despite_slippery(gloves: Option<&str>, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let what = gloves.unwrap_or("fingers");
                format!("Despite your slippery {what}, you can't.")
            }
            Locale::Uk => {
                let what = gloves.map_or("пальці", wear_word_uk);
                format!("Попри ваші слизькі {what}, ви не можете.")
            }
        }
    }

    /// C `select_off`: "You cannot %s to take off %s." — `why` is C's buf
    /// ("remove your cloak", "remove your suit", "release your sword").
    pub fn cannot_to_take_off(why: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You cannot {why} to take off {what}."),
            Locale::Uk => {
                let (verb, noun) = why.split_once(" your ").unwrap_or((why, ""));
                let verb = if verb == "release" {
                    "відпустити"
                } else {
                    "зняти"
                };
                format!(
                    "Ви не можете {verb} {}, щоб зняти: {what}.",
                    wear_word_uk(noun)
                )
            }
        }
    }

    /// C `select_off`: "You are unable to take off your gloves while
    /// wielding that %s." (`gloves` is C's `c_gloves`).
    pub fn gloves_while_wielding(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("You are unable to take off your gloves while wielding that {what}.")
            }
            Locale::Uk => format!(
                "Ви не можете зняти рукавиці, тримаючи цю зброю ({}).",
                wear_word_uk(what)
            ),
        }
    }

    /// C `select_off`: "%s %s are too slippery to take off." ("Your" or,
    /// unpaid, "The").
    pub fn gloves_too_slippery(gloves: &str, unpaid: bool, locale: Locale) -> String {
        let whose = if unpaid { "The" } else { "Your" };
        match locale {
            Locale::En => format!("{whose} {gloves} are too slippery to take off."),
            Locale::Uk if unpaid => {
                format!("Ці {} надто слизькі, щоб їх зняти.", wear_word_uk(gloves))
            }
            Locale::Uk => format!("Ваші {} надто слизькі, щоб їх зняти.", wear_word_uk(gloves)),
        }
    }

    /// C `off_msg`: "You were wearing %s." (`doname`).
    pub fn were_wearing(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You were wearing {what}."),
            Locale::Uk => format!("Ви носили: {what}."),
        }
    }

    /// C `on_msg`: "You are now wearing %s%s." (`how` is " around your
    /// head" for a towel).
    pub fn now_wearing(what: &str, towel: bool, locale: Locale) -> String {
        match (locale, towel) {
            (Locale::En, false) => format!("You are now wearing {what}."),
            (Locale::En, true) => format!("You are now wearing {what} around your head."),
            (Locale::Uk, false) => format!("Тепер ви носите: {what}."),
            (Locale::Uk, true) => format!("Тепер ви носите на голові: {what}."),
        }
    }

    /// C `doname`'s suffix of a worn ring: " (on left hand)".
    pub fn on_hand(left: bool, locale: Locale) -> &'static str {
        match (locale, left) {
            (Locale::En, true) => " (on left hand)",
            (Locale::En, false) => " (on right hand)",
            (Locale::Uk, true) => " (на лівій руці)",
            (Locale::Uk, false) => " (на правій руці)",
        }
    }

    /// C `doname`'s suffix of armor being taken off: " (being doffed)".
    pub fn being_doffed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => " (being doffed)",
            Locale::Uk => " (знімається)",
        }
    }

    /// C `doname`'s suffix of armor being put on: " (being donned)".
    pub fn being_donned(locale: Locale) -> &'static str {
        match locale {
            Locale::En => " (being donned)",
            Locale::Uk => " (вдягається)",
        }
    }

    /// The `nomovemsg` of armor put on with a delay (C `accessory_or_armor_on`).
    pub fn finish_dressing(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You finish your dressing maneuver.",
            Locale::Uk => "Ви закінчуєте вдягатися.",
        }
    }

    /// The `nomovemsg` of armor taken off with a delay (C `armoroff`):
    /// "You finish taking off your %s."
    pub fn finish_taking_off(what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You finish taking off your {what}."),
            Locale::Uk => format!("Ви закінчуєте знімати: {}.", wear_word_uk(what)),
        }
    }

    /// C `stop_donning`: "You stop %s %s." ("putting on" or "taking off",
    /// `thesimpleoname`).
    pub fn stop_donning(putting_on: bool, what: &str, locale: Locale) -> String {
        match (locale, putting_on) {
            (Locale::En, true) => format!("You stop putting on {what}."),
            (Locale::En, false) => format!("You stop taking off {what}."),
            (Locale::Uk, true) => format!("Ви припиняєте вдягати {what}."),
            (Locale::Uk, false) => format!("Ви припиняєте знімати {what}."),
        }
    }
}

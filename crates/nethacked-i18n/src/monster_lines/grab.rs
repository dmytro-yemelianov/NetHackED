//! The lines of a thief (card G1): C steal.c `steal`, `stealgold`,
//! `stealarm`, `stealamulet`, `maybe_absorb_item`, and uhitm.c
//! `mhitm_ad_sgld` and `mhitm_ad_sedu`.

use nethacked_types::Locale;

use crate::{capitalize_first, Messages};

mod touch;

/// C `steal`'s `curssv`, `slowly` and `was_doffing` (steal.c:534-537).
pub type Disrobe = (bool, bool, bool);

enum How {
    LetHerTake,
    HandOver,
    Continue,
    Start,
}

fn disrobe((cursed, slowly, doffing): Disrobe) -> How {
    if cursed {
        How::LetHerTake
    } else if !slowly {
        How::HandOver
    } else if doffing {
        How::Continue
    } else {
        How::Start
    }
}

/// C `steal`'s `how[]` (steal.c:476-478), by `ROLL_FROM`'s draw.
const HOW: [&str; 4] = ["steal", "snatch", "grab", "take"];
const HOW_UK: [&str; 4] = ["вкрасти", "вихопити", "схопити", "забрати"];

impl Messages {
    /// C `steal` (steal.c:391-397): the thief finds nothing to take;
    /// `monnam` is C's `Monnambuf`, `None` when `Blind` ("Somebody"); `gold`
    /// when she carries only gold.
    pub fn rob_nothing(monnam: Option<&str>, gold: bool, locale: Locale) -> String {
        match (locale, monnam, gold) {
            (Locale::En, None, _) => {
                "Somebody tries to rob you, but finds nothing to steal.".into()
            }
            (Locale::En, Some(m), true) => {
                format!("{m} tries to rob you, but isn't interested in gold.")
            }
            (Locale::En, Some(m), false) => {
                format!("{m} tries to rob you, but there is nothing to steal!")
            }
            (Locale::Uk, None, _) => {
                "Хтось намагається вас пограбувати, але не знаходить нічого.".into()
            }
            (Locale::Uk, Some(m), true) => {
                format!("{m} намагається вас пограбувати, але золото не цікавить.")
            }
            (Locale::Uk, Some(m), false) => {
                format!("{m} намагається вас пограбувати, але красти нічого!")
            }
        }
    }

    /// C `steal` (steal.c:480): "%s tries to %s %s%s but gives up."; `how`
    /// is the draw of `ROLL_FROM(how)`, `your` for worn armor, whose `what`
    /// is then its simple name, else `yname`.
    pub fn steal_gives_up(
        monnam: &str,
        how: usize,
        your: bool,
        what: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let your = if your { "your " } else { "" };
                format!("{monnam} tries to {} {your}{what} but gives up.", HOW[how])
            }
            Locale::Uk => format!(
                "{monnam} намагається {}: {what}, але відступає.",
                HOW_UK[how]
            ),
        }
    }

    /// C `steal` (steal.c:532): "%s charms you.  You gladly %s your %s." to a
    /// female hero; `who` is `None` for C's "She"; `how` is C's `curssv`,
    /// `slowly` and `was_doffing`.
    pub fn charms_you(who: Option<&str>, how: Disrobe, armor: &str, locale: Locale) -> String {
        let how = disrobe(how);
        match locale {
            Locale::En => {
                let verb = match how {
                    How::LetHerTake => "let her take",
                    How::HandOver => "hand over",
                    How::Continue => "continue removing",
                    How::Start => "start removing",
                };
                let who = who.unwrap_or("She");
                format!("{who} charms you.  You gladly {verb} your {armor}.")
            }
            Locale::Uk => {
                let verb = match how {
                    How::LetHerTake => "дозволяєте їй забрати",
                    How::HandOver => "віддаєте",
                    How::Continue => "продовжуєте знімати",
                    How::Start => "починаєте знімати",
                };
                let who = who.unwrap_or("Вона");
                format!("{who} вас чарує.  Ви охоче {verb}: {armor}.")
            }
        }
    }

    /// C `steal` (steal.c:540): "%s seduces you and %s off your %s." to a
    /// male hero; `who` is `None` for C's "She", else `Adjmonnam(mtmp,
    /// "beautiful")`; `how` as for [`Messages::charms_you`].
    pub fn seduces_you(who: Option<&str>, how: Disrobe, armor: &str, locale: Locale) -> String {
        let how = disrobe(how);
        match locale {
            Locale::En => {
                let verb = match how {
                    How::LetHerTake => "helps you to take",
                    How::HandOver => "you take",
                    How::Continue => "you continue taking",
                    How::Start => "you start taking",
                };
                let who = who.unwrap_or("She");
                format!("{who} seduces you and {verb} off your {armor}.")
            }
            Locale::Uk => {
                let verb = match how {
                    How::LetHerTake => "допомагає вам зняти",
                    How::HandOver => "ви знімаєте",
                    How::Continue => "ви продовжуєте знімати",
                    How::Start => "ви починаєте знімати",
                };
                let who = who.unwrap_or("Вона");
                format!("{who} вас спокушає, і {verb}: {armor}.")
            }
        }
    }

    /// C `stealarm` (steal.c:192) and `stealamulet` (steal.c:762): "%s
    /// steals %s!".
    pub fn steals_obj(monnam: &str, doname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{monnam} steals {doname}!"),
            Locale::Uk => format!("{monnam} краде: {doname}!"),
        }
    }

    /// C `relobj` (steal.c:886): "%s gold %s.", the vault guard's, which
    /// "vanishes" or, unseen but sensed, "seems to vanish".
    pub fn guard_gold_vanishes(monnam: &str, seen: bool, locale: Locale) -> String {
        let whose = crate::grammar::s_suffix(&capitalize_first(monnam));
        match (locale, seen) {
            (Locale::En, true) => format!("{whose} gold vanishes."),
            (Locale::En, false) => format!("{whose} gold seems to vanish."),
            (Locale::Uk, true) => format!("Золото {monnam} зникає."),
            (Locale::Uk, false) => format!("Золото {monnam}, здається, зникає."),
        }
    }

    /// C `stealgold` (steal.c:92): "%s quickly snatches some gold from %s %s
    /// %s!"; `beneath` for `Levitation || Flying`, `coils` for a slithy
    /// hero, whose feet they are.
    pub fn snatches_gold(monnam: &str, beneath: bool, coils: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let place = if beneath { "beneath" } else { "between" };
                let what = if coils { "coils" } else { "feet" };
                format!("{monnam} quickly snatches some gold from {place} your {what}!")
            }
            Locale::Uk => {
                let place = if beneath {
                    "з-під"
                } else {
                    "з-поміж"
                };
                let what = if coils {
                    "ваших кілець"
                } else {
                    "ваших ніг"
                };
                format!("{monnam} спритно вихоплює трохи золота {place} {what}!")
            }
        }
    }

    /// C `stealgold` (steal.c:110): "Your purse feels lighter.".
    pub fn purse_lighter(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your purse feels lighter.",
            Locale::Uk => "Ваш гаманець полегшав.",
        }
    }

    /// C `mhitm_ad_sgld` (uhitm.c:2806): "Your purse feels heavier.".
    pub fn purse_heavier(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your purse feels heavier.",
            Locale::Uk => "Ваш гаманець поважчав.",
        }
    }

    /// C `mhitm_ad_sgld` (uhitm.c:2808): "You grab %s's gold, but find no
    /// room in your knapsack." (`mon_nam`).
    pub fn no_room_for_gold(mon_nam: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You grab {mon_nam}'s gold, but find no room in your knapsack."),
            Locale::Uk => format!("Ви хапаєте золото ({mon_nam}), але в наплічнику немає місця."),
        }
    }

    /// C `mhitm_ad_sgld` (uhitm.c:2843): "%s steals some gold from %s.".
    pub fn steals_some_gold(monnam: &str, mon_nam: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{monnam} steals some gold from {mon_nam}."),
            Locale::Uk => format!("{monnam} краде трохи золота в {mon_nam}."),
        }
    }

    /// C `mhitm_ad_sgld` (uhitm.c:2852) and `mhitm_ad_sedu` (uhitm.c:4743):
    /// "%s suddenly disappears!".
    pub fn suddenly_disappears(monnam: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{monnam} suddenly disappears!"),
            Locale::Uk => format!("{monnam} раптово зникає!"),
        }
    }

    /// C `mhitm_ad_sedu` (uhitm.c:4647): a seducer that meets a hero who
    /// seduces too: `Deaf`, else whether it carries something.
    pub fn theft_remark(monnam: &str, deaf: bool, goods: bool, locale: Locale) -> String {
        let remark = match (deaf, goods) {
            (true, _) => 0,
            (false, true) => 1,
            (false, false) => 2,
        };
        let what = match (locale, remark) {
            (Locale::En, 0) => "says something but you can't hear it",
            (Locale::En, 1) => "brags about the goods some dungeon explorer provided",
            (Locale::En, 2) => "makes some remarks about how difficult theft is lately",
            (Locale::Uk, 0) => "щось каже, але ви не чуєте",
            (Locale::Uk, 1) => "хизується крамом, який дав якийсь дослідник підземель",
            (_, _) => "скаржиться, як важко останнім часом красти",
        };
        format!("{monnam} {what}.")
    }

    /// C `mhitm_ad_sedu` (uhitm.c:4659): "%s tries to %s you, but you seem
    /// %s." (`Adjmonnam(magr, "plain")`; "charm"/"unaffected" for a female
    /// hero, else "seduce"/"uninterested").
    pub fn plain_seducer(adjmonnam: &str, female: bool, locale: Locale) -> String {
        match (locale, female) {
            (Locale::En, true) => {
                format!("{adjmonnam} tries to charm you, but you seem unaffected.")
            }
            (Locale::En, false) => {
                format!("{adjmonnam} tries to seduce you, but you seem uninterested.")
            }
            (Locale::Uk, true) => {
                format!("{adjmonnam} намагається вас зачарувати, але вам байдуже.")
            }
            (Locale::Uk, false) => {
                format!("{adjmonnam} намагається вас спокусити, але вам нецікаво.")
            }
        }
    }

    /// C `mhitm_ad_sedu` (uhitm.c:4685): "%s tries to %s away with %s."
    /// (`locomotion(magr->data, "run")`, `yname` of the stolen object).
    pub fn runs_away_with(monnam: &str, verb: &str, what: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{monnam} tries to {verb} away with {what}."),
            Locale::Uk => format!("{monnam} намагається втекти з: {what}."),
        }
    }

    /// C `mhitm_ad_sedu` (uhitm.c:4724): "%s steals %s from %s!".
    pub fn steals_from(monnam: &str, doname: &str, mdef: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{monnam} steals {doname} from {mdef}!"),
            Locale::Uk => format!("{monnam} краде в {mdef}: {doname}!"),
        }
    }

    /// C `maybe_absorb_item` (steal.c:790): "%s pulls %s away from you and
    /// absorbs %s!" ("them" for a stack).
    pub fn absorbs_from_you(
        some_monnam: &str,
        yname: &str,
        plural: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let it = if plural { "them" } else { "it" };
                format!("{some_monnam} pulls {yname} away from you and absorbs {it}!")
            }
            Locale::Uk => format!("{some_monnam} вириває у вас {yname} і поглинає!"),
        }
    }

    /// C `maybe_absorb_item` (steal.c:798): "%s %s pulled from your %s!"
    /// (`upstart(yname)`, `otense(obj, "are")`, "hand" or "hands").
    pub fn pulled_from_your(yname: &str, are: &str, hands: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let hand = if hands { "hands" } else { "hand" };
                format!("{} {are} pulled from your {hand}!", capitalize_first(yname))
            }
            Locale::Uk => {
                let hand = if hands { "рук" } else { "руки" };
                format!("{} вириває з ваших {hand}!", capitalize_first(yname))
            }
        }
    }

    /// C `maybe_absorb_item` (steal.c:806): "%s absorbs %s!".
    pub fn absorbs(monnam: &str, yname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{monnam} absorbs {yname}!"),
            Locale::Uk => format!("{monnam} поглинає {yname}!"),
        }
    }
}

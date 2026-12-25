//! What the damage to a shop costs the hero (card S2): the lines of C shk.c `shopdig` and
//! `pay_for_damage` and of dokick.c `impact_drop`.

use nethacked_types::Locale;

use crate::{capitalize_first, makeplural, Gait, GateStr, Messages, MonHand};

impl Messages {
    /// C `shopdig` (shk.c:5029, 5058).
    pub fn like_a_common_thief(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You feel like a common thief.",
            Locale::Uk => "Ви почуваєтеся звичайним злодієм.",
        }
    }

    /// C `shopdig` (shk.c:5048) to a hero in a pit, else (shk.c:5052).
    pub fn shk_mind_the_floor(pit: bool, female: bool, locale: Locale) -> String {
        let sir = match (locale, female, pit) {
            (Locale::En, true, true) => "madam",
            (Locale::En, true, false) => "Madam",
            (Locale::En, false, true) => "sir",
            (Locale::En, false, false) => "Sir",
            (Locale::Uk, true, true) => "пані",
            (Locale::Uk, true, false) => "Пані",
            (Locale::Uk, false, true) => "пане",
            (Locale::Uk, false, false) => "Пане",
        };
        match (locale, pit) {
            (Locale::En, true) => {
                format!("\"Be careful, {sir}, or you might fall through the floor.\"")
            }
            (Locale::En, false) => format!("\"{sir}, do not damage the floor here!\""),
            (Locale::Uk, true) => format!("«Обережно, {sir}, бо провалитеся крізь підлогу.»"),
            (Locale::Uk, false) => format!("«{sir}, не псуйте тут підлогу!»"),
        }
    }

    /// C `shopdig` (shk.c:5084).
    pub fn shk_curses_you(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} curses you in anger and frustration!"),
            Locale::Uk => format!("{shk} проклинає вас від гніву й розпачу!"),
        }
    }

    /// C `shopdig` (shk.c:5091): "%s %s, and %s your backpack!", or (shk.c:5094) "%s %s your
    /// backpack!" of one who is next to the hero. `knocks`: he has no limbs to grab it.
    pub fn shk_grabs_backpack(
        shk: &str,
        leaps: Option<Gait>,
        knocks: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let grabs = if knocks { "knocks off" } else { "grabs" };
                let leaps = leaps.map(|g| makeplural(&Messages::locomotion(g, "leap", locale)));
                let leaps = leaps.map_or(String::new(), |l| format!("{l}, and "));
                format!("{shk} {leaps}{grabs} your backpack!")
            }
            Locale::Uk => {
                let grabs = if knocks { "збиває" } else { "хапає" };
                let leaps = leaps.map(|g| Messages::locomotion(g, "стрибає", locale));
                let leaps = leaps.map_or(String::new(), |l| format!("{l} і "));
                format!("{shk} {leaps}{grabs} ваш рюкзак!")
            }
        }
    }

    /// C `pay_for_damage` (shk.c:5258).
    pub fn shk_leaps_towards_you(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} leaps towards you!"),
            Locale::Uk => format!("{shk} стрибає до вас!"),
        }
    }

    /// C `pay_for_damage` (shk.c:5277): "You hear an angry voice:" `you` is
    /// [`Messages::you_sense`].
    pub fn shk_angry_voice(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} an angry voice:"),
            Locale::Uk => format!("{you} сердитий голос:"),
        }
    }

    /// C `pay_for_damage` (shk.c:5279), with the quotes of `verbalize`.
    pub fn shk_out_of_my_way(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Out of my way, scum!\"",
            Locale::Uk => "«З дороги, покидьку!»",
        }
    }

    /// C `pay_for_damage` (shk.c:5303).
    pub fn shk_sees_invisible(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your invisibility does not fool {shk}!"),
            Locale::Uk => format!("Ваша невидимість не обманює {shk}!"),
        }
    }

    /// C `pay_for_damage` (shk.c:5304): the question, "%sYou did %ld %s worth of damage!%s
    /// Pay?". `cad` is [`Messages::shk_cad`]'s cry, which opens the quote, or empty.
    pub fn shk_pay_for_damage(cad: &str, cost: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let end = if cad.is_empty() { "" } else { "\"" };
                format!("{cad}You did {cost} {unit} worth of damage!{end}  Pay?")
            }
            Locale::Uk => {
                let end = if cad.is_empty() { "" } else { "»" };
                format!("{cad}Ви завдали шкоди на {cost} {unit}!{end}  Заплатити?")
            }
        }
    }

    /// C `pay_for_damage` (shk.c:5317).
    pub fn shk_mollified(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Mollified, {shk} accepts your restitution."),
            Locale::Uk => format!("Задобрений, {shk} приймає ваше відшкодування."),
        }
    }

    /// C `pay_for_damage` (shk.c:5327): "%s %s.": "appears", "shifts location" or
    /// "disappears".
    pub fn shk_shifts(shk: &str, was_seen: bool, is_seen: bool, locale: Locale) -> String {
        let how = match (locale, was_seen, is_seen) {
            (Locale::En, false, _) => "appears",
            (Locale::En, true, true) => "shifts location",
            (Locale::En, true, false) => "disappears",
            (Locale::Uk, false, _) => "з'являється",
            (Locale::Uk, true, true) => "змінює місце",
            (Locale::Uk, true, false) => "зникає",
        };
        format!("{shk} {how}.")
    }

    /// C `pay_for_damage` (shk.c:5335), with the quotes of `verbalize`.
    pub fn shk_youll_pay(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"Oh, yes!  You'll pay!\"",
            Locale::Uk => "«О, так! Ви заплатите!»",
        }
    }

    /// C `pay_for_damage` (shk.c:5337): "%s lunges %s %s toward your %s!"
    pub fn shk_lunges(shk: &str, his: &str, hand: MonHand, neck: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} lunges {his} {} toward your {neck}!", hand.en()),
            Locale::Uk => format!("{shk} тягнеться {} до вашої шиї!", hand.with_uk()),
        }
    }

    /// C `impact_drop` (dokick.c:1598-1608): how many of the objects of a pile fall down the
    /// stairs, `dct` of `oct`, from the impact of a missile or of the hero.
    pub fn impact_objects_fall(
        missile: bool,
        dct: i64,
        oct: i64,
        gate: GateStr,
        locale: Locale,
    ) -> String {
        let gate = gate.text(locale);
        let (one, all) = (dct == 1, dct == oct);
        match locale {
            Locale::En => {
                let what = if one { "object falls" } else { "objects fall" };
                if missile {
                    let the = match (all, one) {
                        (true, _) => "the ",
                        (false, true) => "an",
                        (false, false) => "",
                    };
                    return format!("From the impact, {the}other {what}.");
                }
                let which = match (all, one) {
                    (true, true) => "The",
                    (true, false) => "All the",
                    (false, true) => "One of the",
                    (false, false) => "Some of the",
                };
                let what = if one && !all { "objects falls" } else { what };
                format!("{which} adjacent {what} {gate}.")
            }
            Locale::Uk => {
                if missile {
                    let what = match (all, one) {
                        (true, true) => "інший предмет падає",
                        (true, false) => "усі інші предмети падають",
                        (false, true) => "один з інших предметів падає",
                        (false, false) => "деякі інші предмети падають",
                    };
                    return format!("Від удару {what}.");
                }
                let what = match (all, one) {
                    (true, true) => "предмет поруч падає",
                    (true, false) => "усі предмети поруч падають",
                    (false, true) => "один із предметів поруч падає",
                    (false, false) => "деякі з предметів поруч падають",
                };
                format!("{}: {what}.", capitalize_first(gate))
            }
        }
    }

    /// C `impact_drop` (dokick.c:1612).
    pub fn you_removed_goods(price: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You removed {price} {unit} worth of goods!"),
            Locale::Uk => format!("Ви винесли товару на {price} {unit}!"),
        }
    }

    /// C `impact_drop` (dokick.c:1617).
    pub fn shk_infuriated(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} is infuriated!"),
            Locale::Uk => format!("{shk} розлючений!"),
        }
    }

    /// C `impact_drop` (dokick.c:1619).
    pub fn shk_you_are_a_thief(plname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"{plname}, you are a thief!\""),
            Locale::Uk => format!("«{plname}, ви злодій!»"),
        }
    }

    /// C `impact_drop` (dokick.c:1621): "You hear a scream, \"Thief!\"" `you` is
    /// [`Messages::you_sense`].
    pub fn hears_thief(you: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{you} a scream, \"Thief!\""),
            Locale::Uk => format!("{you} крик: «Злодій!»"),
        }
    }

    /// C `impact_drop` (dokick.c:1628): "You owe %s %ld %s for goods lost."
    pub fn you_owe_for_goods(shk: &str, amt: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You owe {shk} {amt} {unit} for goods lost."),
            Locale::Uk => format!("Ви винні {shk} {amt} {unit} за втрачений товар."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // C: shk.c pay_for_damage; dokick.c impact_drop
    #[test]
    fn the_ukrainian_lines_say_what_the_english_ones_do() {
        let lunges = |hand, loc| Messages::shk_lunges("Izchak", "his", hand, "neck", loc);
        let en = "Izchak lunges his paw toward your neck!";
        assert_eq!(lunges(MonHand::Paw, Locale::En), en);
        for (hand, word) in [(MonHand::Hand, "рукою"), (MonHand::Paw, "лапою")] {
            assert!(lunges(hand, Locale::Uk).contains(word));
        }
        for (dct, oct) in [(1, 1), (2, 2), (1, 3), (2, 3)] {
            let falls = |missile, loc| {
                Messages::impact_objects_fall(missile, dct, oct, GateStr::Stairs, loc)
            };
            assert!(falls(true, Locale::En).contains("other "));
            // "other" of a missile, "adjacent" of the hero
            let (other, adjacent) = (falls(true, Locale::Uk), falls(false, Locale::Uk));
            assert!(other.contains("інш") && !other.contains("поруч"), "{other}");
            assert!(adjacent.contains("поруч") && !adjacent.contains("інш"));
        }
    }
}

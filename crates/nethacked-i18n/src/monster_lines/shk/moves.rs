//! The lines of the shopkeeper's moves: C shk.c `shk_move`, `pick_pick`, `block_door` and
//! `block_entry`; `shk_chat` says two of them too.

use nethacked_types::Locale;

use crate::{Messages, MonHand};

impl Messages {
    /// C `shk_move` (shk.c:4899): "Your displaced image doesn't fool %s!"
    pub fn shk_displaced_image(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your displaced image doesn't fool {shk}!"),
            Locale::Uk => format!("Ваш зміщений образ не обманює {shk}!"),
        }
    }

    /// C `shk_move` (shk.c:4907) "%s, %s!  I was looking for %s." and `shk_chat`
    /// (shk.c:5549) "%s %s!  I was looking for %s." (`comma` false).
    pub fn shk_looking_for(
        hello: &str,
        plname: &str,
        customer: &str,
        comma: bool,
        locale: Locale,
    ) -> String {
        let comma = if comma { "," } else { "" };
        match locale {
            Locale::En => format!("\"{hello}{comma} {plname}!  I was looking for {customer}.\""),
            Locale::Uk => format!("«{hello}{comma} {plname}! Я шукав {customer}.»"),
        }
    }

    /// C `shk_move` (shk.c:4916) "%s, %s!  Didn't you forget to pay?" and `shk_chat`
    /// (shk.c:5556) "%s %s!  Didn't you forget to pay?" (`comma` false).
    pub fn shk_forgot_to_pay(hello: &str, plname: &str, comma: bool, locale: Locale) -> String {
        let comma = if comma { "," } else { "" };
        match locale {
            Locale::En => format!("\"{hello}{comma} {plname}!  Didn't you forget to pay?\""),
            Locale::Uk => format!("«{hello}{comma} {plname}! Ви не забули заплатити?»"),
        }
    }

    /// C `shk_move` (shk.c:4919): "%s holds out %s upturned %s."
    pub fn shk_holds_out_hand(shk: &str, his: &str, hand: MonHand, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} holds out {his} upturned {}.", hand.en()),
            Locale::Uk => format!("{shk} простягає розкриту долоню."),
        }
    }

    /// C `shk_move` (shk.c:4925): "%s doesn't like customers who don't pay."
    pub fn shk_dislikes_nonpayers(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} doesn't like customers who don't pay."),
            Locale::Uk => format!("{shk} не любить покупців, які не платять."),
        }
    }

    /// C `pick_pick` (shk.c:936): "You sneaky %s!  Get out of here with that pick!"
    pub fn shk_sneaky_pick(cad: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("\"You sneaky {cad}!  Get out of here with that pick!\""),
            Locale::Uk => format!("«Ти, підступний {cad}! Геть звідси з цим кайлом!»"),
        }
    }

    /// C `pick_pick` (shk.c:939): "%s glares at your pick!" or, without eyes, "%s is
    /// dismayed because of your pick!"
    pub fn shk_glares_at_pick(shk: &str, haseyes: bool, locale: Locale) -> String {
        match (locale, haseyes) {
            (Locale::En, true) => format!("{shk} glares at your pick!"),
            (Locale::En, false) => format!("{shk} is dismayed because of your pick!"),
            (Locale::Uk, true) => format!("{shk} сердито дивиться на ваше кайло!"),
            (Locale::Uk, false) => format!("{shk} збентежений вашим кайлом!"),
        }
    }

    /// C `block_door` (shk.c:5816) and `block_entry` (shk.c:5853): "%s%s blocks your
    /// way!", " senses your motion and" of an invisible hero.
    pub fn shk_blocks_way(shk: &str, invisible: bool, locale: Locale) -> String {
        match (locale, invisible) {
            (Locale::En, true) => format!("{shk} senses your motion and blocks your way!"),
            (Locale::En, false) => format!("{shk} blocks your way!"),
            (Locale::Uk, true) => format!("{shk} відчуває ваш рух і заступає вам дорогу!"),
            (Locale::Uk, false) => format!("{shk} заступає вам дорогу!"),
        }
    }
}

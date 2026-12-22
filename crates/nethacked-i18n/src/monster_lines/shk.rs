//! The lines of the shopkeeper (card S1): C shk.c `call_kops`, `kops_gone`, `u_left_shop`,
//! `rob_shop`, `deserted_shop` and the shopkeeper's moods; the other lines are in the
//! submodules.

mod damage; // shk_fixes_damage, repair_damage and watch_dig
mod enter; // u_entered_shop and hack.c's check_special_room
mod moves; // shk_move, pick_pick, block_door and block_entry
mod pay_damage; // pay_for_damage, shopdig and impact_drop
mod talk; // shk_chat, price_quote, shk_embellish, getcad and cad

use nethacked_types::Locale;

use crate::Messages;

/// C `plur(n)`.
pub(super) fn plur(n: i64) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

impl Messages {
    /// C `call_kops` (shk.c:520): "An alarm sounds!"
    pub fn shk_alarm_sounds(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "An alarm sounds!",
            Locale::Uk => "Лунає тривога!",
        }
    }

    /// C `call_kops` (shk.c:529): "But no one seems to respond to it."
    pub fn shk_no_one_responds(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "But no one seems to respond to it.",
            Locale::Uk => "Але, здається, ніхто на неї не відгукується.",
        }
    }

    /// C `call_kops` (shk.c:545, 552): "The Keystone Kops appear!" when the hero is near
    /// the shop, else "The Keystone Kops are after you!"
    pub fn shk_kops_come(nearshop: bool, locale: Locale) -> &'static str {
        match (locale, nearshop) {
            (Locale::En, true) => "The Keystone Kops appear!",
            (Locale::En, false) => "The Keystone Kops are after you!",
            (Locale::Uk, true) => "З'являються Кістоунські копи!",
            (Locale::Uk, false) => "Кістоунські копи женуться за вами!",
        }
    }

    /// C `kops_gone` (shk.c:5622): "The Kop%s (disappointed) vanish%s into thin air."
    pub fn shk_kops_vanish(cnt: i64, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let es = if cnt == 1 { "es" } else { "" };
                format!(
                    "The Kop{} (disappointed) vanish{es} into thin air.",
                    plur(cnt)
                )
            }
            Locale::Uk if cnt == 1 => "Коп (розчарований) зникає без сліду.".into(),
            Locale::Uk => "Копи (розчаровані) зникають без сліду.".into(),
        }
    }

    /// C `u_left_shop` (shk.c:610), with the quotes of `verbalize`: "%s!  Please pay before
    /// leaving." or, to a hero with a surcharge, "%s!  Don't you leave without paying!"
    pub fn shk_pay_before_leaving(plname: &str, not_upset: bool, locale: Locale) -> String {
        match (locale, not_upset) {
            (Locale::En, true) => format!("\"{plname}!  Please pay before leaving.\""),
            (Locale::En, false) => format!("\"{plname}!  Don't you leave without paying!\""),
            (Locale::Uk, true) => format!("«{plname}! Будь ласка, заплатіть перед виходом.»"),
            (Locale::Uk, false) => format!("«{plname}! Не смійте піти, не заплативши!»"),
        }
    }

    /// C `u_left_shop` (shk.c:614): "%s points out that you need to pay before leaving." or
    /// "%s makes it clear that you need to pay before leaving!"
    pub fn shk_need_to_pay(shk: &str, not_upset: bool, locale: Locale) -> String {
        match (locale, not_upset) {
            (Locale::En, true) => {
                format!("{shk} points out that you need to pay before leaving.")
            }
            (Locale::En, false) => {
                format!("{shk} makes it clear that you need to pay before leaving!")
            }
            (Locale::Uk, true) => format!("{shk} нагадує, що перед виходом треба заплатити."),
            (Locale::Uk, false) => {
                format!("{shk} ясно дає зрозуміти, що перед виходом треба заплатити!")
            }
        }
    }

    /// C `rob_shop` (shk.c:696): "Your credit of %ld %s is used to cover your shopping
    /// bill."
    pub fn shk_credit_covers_bill(credit: i64, cur: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("Your credit of {credit} {cur} is used to cover your shopping bill.")
            }
            Locale::Uk => format!("Ваш кредит у {credit} {cur} покриває ваш рахунок."),
        }
    }

    /// C `rob_shop` (shk.c:700): "You escaped the shop without paying!"
    pub fn shk_escaped_without_paying(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You escaped the shop without paying!",
            Locale::Uk => "Ви втекли з крамниці, не заплативши!",
        }
    }

    /// C `rob_shop` (shk.c:709): "You stole %ld %s worth of merchandise."
    pub fn shk_stole_merchandise(total: i64, cur: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You stole {total} {cur} worth of merchandise."),
            Locale::Uk => format!("Ви вкрали товару на {total} {cur}."),
        }
    }

    /// C `deserted_shop` (shk.c:745): "This shop %s %s.", "seems to be" when the hero
    /// does not see everyone there, "deserted" when no one is.
    pub fn shk_shop_deserted(seems: bool, deserted: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = if seems { "seems to be" } else { "is" };
                let what = if deserted { "deserted" } else { "untended" };
                format!("This shop {verb} {what}.")
            }
            Locale::Uk => {
                let verb = if seems { "здається " } else { "" };
                let what = if deserted {
                    "покинутою"
                } else {
                    "без нагляду"
                };
                format!("Ця крамниця {verb}{what}.")
            }
        }
    }

    /// C `rouse_shk` (shk.c:1386): "%s wakes up." or "%s can move again."
    pub fn shk_rouses(shk: &str, asleep: bool, locale: Locale) -> String {
        match (locale, asleep) {
            (Locale::En, true) => format!("{shk} wakes up."),
            (Locale::En, false) => format!("{shk} can move again."),
            (Locale::Uk, true) => format!("{shk} прокидається."),
            (Locale::Uk, false) => format!("{shk} знову може рухатися."),
        }
    }

    /// C `make_happy_shk` (shk.c:1413): "%s returns to %s shop."
    pub fn shk_returns_to_shop(shk: &str, his: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} returns to {his} shop."),
            Locale::Uk => format!("{shk} повертається до своєї крамниці."),
        }
    }

    /// C `make_happy_shk` (shk.c:1431): "Satisfied, %s suddenly disappears!"
    pub fn shk_satisfied_disappears(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Satisfied, {shk} suddenly disappears!"),
            Locale::Uk => format!("Задоволений, {shk} раптом зникає!"),
        }
    }

    /// C `make_happy_shk` (shk.c:1433): "%s calms down."
    pub fn shk_calms_down(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} calms down."),
            Locale::Uk => format!("{shk} заспокоюється."),
        }
    }

    /// C `make_angry_shk` (shk.c:1487): "%s gets angry!" or, already angry, "%s is
    /// furious!"
    pub fn shk_gets_angry(shk: &str, was_angry: bool, locale: Locale) -> String {
        match (locale, was_angry) {
            (Locale::En, false) => format!("{shk} gets angry!"),
            (Locale::En, true) => format!("{shk} is furious!"),
            (Locale::Uk, false) => format!("{shk} сердиться!"),
            (Locale::Uk, true) => format!("{shk} у люті!"),
        }
    }

    /// C `Hello(shkp)` (role.c:2120): [`Messages::hello`], but a Samurai greets a
    /// shopkeeper with "Irasshaimase".
    pub fn shk_hello(role: &str, shopkeeper: bool, locale: Locale) -> &'static str {
        match (role, shopkeeper) {
            ("Samurai", true) => "Irasshaimase",
            _ => Messages::hello(role, locale),
        }
    }

    /// C `SIZE(angrytexts)`: the words [`Self::shk_angrytext`] picks from.
    pub const SHK_ANGRYTEXTS: u32 = 3;

    /// C `angrytexts[]` (shk.c:139): how upset a shopkeeper is, by `rn2(3)`.
    pub fn shk_angrytext(roll: u32, locale: Locale) -> &'static str {
        match (locale, roll) {
            (Locale::En, 0) => "quite upset",
            (Locale::En, 1) => "ticked off",
            (Locale::En, _) => "furious",
            (Locale::Uk, 0) => "дуже засмучений",
            (Locale::Uk, 1) => "роздратований",
            (Locale::Uk, _) => "у люті",
        }
    }
}

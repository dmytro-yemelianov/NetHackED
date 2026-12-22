//! The lines of the shopkeeper's talk: C shk.c `shk_chat`, `price_quote`, `shk_embellish`,
//! `getcad` and `cad`.

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `SIZE(Izchak_speaks)`: the lines [`Self::izchak_speaks`] picks from.
    pub const IZCHAK_SPEAKS: u32 = 9;

    /// C `shk_chat` (shk.c:5531): "%s asks whether you've seen any untended shops
    /// recently." of a shopkeeper who is not one.
    pub fn shk_untended_shops(mon: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{mon} asks whether you've seen any untended shops recently."),
            Locale::Uk => format!("{mon} питає, чи не бачили ви нещодавно покинутих крамниць."),
        }
    }

    /// C `shk_chat` (shk.c:5541): "%s mentions how much %s dislikes %s customers."; `speaks`
    /// false gives "indicates", `robbed` "non-paying" for "rude".
    pub fn shk_dislikes_customers(
        shk: &str,
        speaks: bool,
        he: &str,
        robbed: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let verb = if speaks { "mentions" } else { "indicates" };
                let kind = if robbed { "non-paying" } else { "rude" };
                format!("{shk} {verb} how much {he} dislikes {kind} customers.")
            }
            Locale::Uk => {
                let kind = if robbed {
                    "неплатоспроможних"
                } else {
                    "грубих"
                };
                format!("{shk} дає зрозуміти, як не любить {kind} покупців.")
            }
        }
    }

    /// C `shk_chat` (shk.c:5559): "%s taps you on the %s."
    pub fn shk_taps_you(shk: &str, arm: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} taps you on the {arm}."),
            Locale::Uk => format!("{shk} плескає вас по руці."),
        }
    }

    /// C `shk_chat` (shk.c:5566): "%s says that your bill comes to %ld %s."
    pub fn shk_bill_comes_to(
        shk: &str,
        speaks: bool,
        total: i64,
        cur: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let verb = if speaks { "says" } else { "indicates" };
                format!("{shk} {verb} that your bill comes to {total} {cur}.")
            }
            Locale::Uk => format!("{shk} повідомляє, що ваш рахунок становить {total} {cur}."),
        }
    }

    /// C `shk_chat` (shk.c:5571): "%s reminds you that you owe %s %ld %s."
    pub fn shk_you_owe(
        shk: &str,
        speaks: bool,
        him: &str,
        debit: i64,
        cur: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let verb = if speaks { "reminds you" } else { "indicates" };
                format!("{shk} {verb} that you owe {him} {debit} {cur}.")
            }
            Locale::Uk => format!("{shk} нагадує, що ви винні {debit} {cur}."),
        }
    }

    /// C `shk_chat` (shk.c:5576): "%s encourages you to use your %ld %s of credit."
    pub fn shk_use_credit(shk: &str, credit: i64, cur: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} encourages you to use your {credit} {cur} of credit."),
            Locale::Uk => format!("{shk} заохочує вас використати ваш кредит у {credit} {cur}."),
        }
    }

    /// C `shk_chat` (shk.c:5579): "%s complains about a recent robbery."
    pub fn shk_recent_robbery(shk: &str, speaks: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = if speaks {
                    "complains"
                } else {
                    "indicates concern"
                };
                format!("{shk} {verb} about a recent robbery.")
            }
            Locale::Uk => format!("{shk} скаржиться на нещодавнє пограбування."),
        }
    }

    /// C `shk_chat` (shk.c:5583): "%s warns you that %s is watching you carefully."
    pub fn shk_watching_you(shk: &str, speaks: bool, he: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let verb = if speaks { "warns you" } else { "indicates" };
                format!("{shk} {verb} that {he} is watching you carefully.")
            }
            Locale::Uk => format!("{shk} попереджає, що уважно стежить за вами."),
        }
    }

    /// C `shk_chat` (shk.c:5587, 5591): "%s complains that business is bad." or "%s says
    /// that business is good."
    pub fn shk_business(shk: &str, speaks: bool, good: bool, locale: Locale) -> String {
        match (locale, good) {
            (Locale::En, false) => {
                let verb = if speaks { "complains" } else { "indicates" };
                format!("{shk} {verb} that business is bad.")
            }
            (Locale::En, true) => {
                let verb = if speaks { "says" } else { "indicates" };
                format!("{shk} {verb} that business is good.")
            }
            (Locale::Uk, false) => format!("{shk} скаржиться, що торгівля йде погано."),
            (Locale::Uk, true) => format!("{shk} каже, що торгівля йде добре."),
        }
    }

    /// C `Izchak_speaks[]` (shk.c:5508-5517), the line `rn2(9)` picks.
    pub fn izchak_speaks(roll: u32, shk: &str, locale: Locale) -> String {
        let en = match roll {
            0 => "%s says: 'These shopping malls give me a headache.'",
            1 => "%s says: 'Slow down.  Think clearly.'",
            2 => "%s says: 'You need to take things one at a time.'",
            3 => "%s says: 'I don't like poofy coffee... give me Colombian Supremo.'",
            4 => "%s says that getting the devteam's agreement on anything is difficult.",
            5 => "%s says that he has noticed those who serve their deity will prosper.",
            6 => "%s says: 'Don't try to steal from me - I have friends in high places!'",
            7 => "%s says: 'You may well need something from this shop in the future.'",
            _ => "%s comments about the Valley of the Dead as being a gateway.",
        };
        match locale {
            Locale::En => en.replacen("%s", shk, 1),
            Locale::Uk => format!("{shk} розмірковує про торгівлю й життя."),
        }
    }

    /// C `shk_chat` (shk.c:5599): "%s talks about the problem of shoplifters."
    pub fn shk_shoplifters(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} talks about the problem of shoplifters."),
            Locale::Uk => format!("{shk} розповідає про проблему крадіжок у крамницях."),
        }
    }

    /// C `price_quote` (shk.c:5423): the head of the list of more than one.
    pub fn shk_fine_goods(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Fine goods for sale:",
            Locale::Uk => "Чудовий товар на продаж:",
        }
    }

    /// C `price_quote` (shk.c:5437-5444): a row of that list; `price` is the sum, its
    /// currency and whether it is for each of a stack.
    pub fn shk_quote_row(
        name: &str,
        contents: bool,
        price: Option<(i64, &str, bool)>,
        locale: Locale,
    ) -> String {
        let (of, each, free) = match locale {
            Locale::En => ("the contents of ", " each", "no charge"),
            Locale::Uk => ("вміст: ", " за штуку", "безкоштовно"),
        };
        let of = if contents { of } else { "" };
        match price {
            None => format!("{of}{name}, {free}"),
            Some((cost, cur, many)) => {
                let each = if many { each } else { "" };
                format!("{of}{name}, {cost} {cur}{each}")
            }
        }
    }

    /// C `price_quote` (shk.c:5452): "%s!" of `upstart(buf)`, `"<doname>, no charge"`.
    pub fn shk_quote_no_charge(name: &str, locale: Locale) -> String {
        let name = crate::capitalize_first(name);
        match locale {
            Locale::En => format!("\"{name}, no charge!\""),
            Locale::Uk => format!("«{name}, безкоштовно!»"),
        }
    }

    /// C `price_quote` (shk.c:5459): "%s, price %ld %s%s%s", " each" of a stack, and
    /// `tail` the embellishment ("." for the contents only).
    pub fn shk_quote_price(
        name: &str,
        contents: bool,
        cost: i64,
        cur: &str,
        each: bool,
        tail: &str,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let of = if contents { "the contents of " } else { "" };
                let each = if each { " each" } else { "" };
                let buf = crate::capitalize_first(&format!("{of}{name}"));
                format!("\"{buf}, price {cost} {cur}{each}{tail}\"")
            }
            Locale::Uk => {
                let of = if contents { "вміст: " } else { "" };
                let each = if each { " за штуку" } else { "" };
                let buf = crate::capitalize_first(&format!("{of}{name}"));
                format!("«{buf}, ціна {cost} {cur}{each}{tail}»")
            }
        }
    }

    /// C `shk_embellish` (shk.c:5469-5502): the end of a price, by its C choice: 1 to 4 the
    /// cases of C's switch (4 split in `food`, `magic` and the rest), 0 "." and 5 the
    /// artifact's.
    pub fn shk_embellish(choice: u32, food: bool, magic: bool, locale: Locale) -> &'static str {
        let en = locale == Locale::En;
        match (choice, food, magic) {
            (4, true, _) if en => ", gourmets' delight!",
            (4, _, true) if en => ", painstakingly developed!",
            (4, ..) if en => ", superb craftsmanship!",
            (3, ..) if en => ", finest quality.",
            (2, ..) if en => ", an excellent choice.",
            (1, ..) if en => ", a real bargain.",
            (5, ..) if en => ", one of a kind!",
            (4, true, _) => ", насолода для гурманів!",
            (4, _, true) => ", плід копіткої праці!",
            (4, ..) => ", чудова робота!",
            (3, ..) => ", найвищої якості.",
            (2, ..) => ", чудовий вибір.",
            (1, ..) => ", справжня знахідка.",
            (5, ..) => ", єдиний у своєму роді!",
            _ => ".",
        }
    }

    /// C `cad(FALSE)` (shk.c:5909): what a shopkeeper calls the hero, by C's gender (0
    /// male, 1 female, 2 neuter, 3 a demon); `altusage` gives C's `"\"Cad!  "` form.
    pub fn shk_cad(gender: i32, altusage: bool, locale: Locale) -> &'static str {
        match (locale, gender, altusage) {
            (Locale::En, 0, false) => "cad",
            (Locale::En, 1, false) => "minx",
            (Locale::En, 2, false) => "beast",
            (Locale::En, 3, false) => "fiend",
            (Locale::En, _, false) => "thing",
            (Locale::En, 0, true) => "\"Cad!  ",
            (Locale::En, 1, true) => "\"Minx!  ",
            (Locale::En, 2, true) => "\"Beast!  ",
            (Locale::En, 3, true) => "\"Fiend!  ",
            (Locale::En, _, true) => "\"Thing!  ",
            (Locale::Uk, 0, false) => "негіднику",
            (Locale::Uk, 1, false) => "шельмо",
            (Locale::Uk, 2, false) => "звірюко",
            (Locale::Uk, 3, false) => "виродку",
            (Locale::Uk, _, false) => "істото",
            (Locale::Uk, 0, true) => "«Негідник!  ",
            (Locale::Uk, 1, true) => "«Шельма!  ",
            (Locale::Uk, 2, true) => "«Звірюка!  ",
            (Locale::Uk, 3, true) => "«Виродок!  ",
            (Locale::Uk, _, true) => "«Істота!  ",
        }
    }

    /// C `getcad` (shk.c:5151, 5162): "How dare you %s my %s?" or, when the hero is away,
    /// "Who dared %s my %s?" (`who`), "shop" for a wall dug and else "door".
    pub fn shk_how_dare(who: bool, dmgstr: &str, dugwall: bool, locale: Locale) -> String {
        let what = if dugwall { "shop" } else { "door" };
        let uk = if dugwall {
            "мою крамницю"
        } else {
            "мої двері"
        };
        match (locale, who) {
            (Locale::En, false) => format!("\"How dare you {dmgstr} my {what}?\""),
            (Locale::En, true) => format!("\"Who dared {dmgstr} my {what}?\""),
            (Locale::Uk, false) => format!("«Як ви смієте {dmgstr} {uk}?»"),
            (Locale::Uk, true) => format!("«Хто посмів {dmgstr} {uk}?»"),
        }
    }

    /// C `getcad` (shk.c:5154, 5165): "%s is %s that you decided to %s %s %s!", "someone"
    /// for "you" when the hero is away (`someone`).
    pub fn shk_angry_that(
        shk: &str,
        angry: &str,
        someone: bool,
        dmgstr: &str,
        his: &str,
        dugwall: bool,
        locale: Locale,
    ) -> String {
        let what = if dugwall { "shop" } else { "door" };
        match locale {
            Locale::En => {
                let who = if someone { "someone" } else { "you" };
                format!("{shk} is {angry} that {who} decided to {dmgstr} {his} {what}!")
            }
            Locale::Uk => {
                let who = if someone {
                    "хтось вирішив"
                } else {
                    "ви вирішили"
                };
                format!("{shk} {angry}, що {who} {dmgstr} {what}!")
            }
        }
    }

    /// C `getcad` (shk.c:5160): "%s shouts:"
    pub fn shk_shouts(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} shouts:"),
            Locale::Uk => format!("{shk} кричить:"),
        }
    }
}

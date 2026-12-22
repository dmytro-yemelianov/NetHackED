//! The lines of the shop bill and its prices (card B1): C shk.c `addtobill`,
//! `stolen_value`, `costly_gold`, `check_credit`, `check_unpaid_usage`,
//! `special_stock`, `use_unpaid_trapobj`; mkobj.c `costly_alteration`;
//! objnam.c `doname_base`'s price.

use nethacked_types::Locale;

use crate::Messages;

mod credit;
pub(super) mod pay;

/// How `append_honorific` addresses the hero (shk.c:3615-3623).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Honorific {
    DarkLady,
    DarkLord,
    Hiril,
    Hir,
    Creature,
    Lady,
    Sir,
}

/// The greeting of `addtobill`'s "For you," (shk.c:3566-3572).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForYou {
    /// `ANGRY(shkp)`: " scum;".
    Scum,
    /// A surcharge: nothing.
    Plain,
    /// `honored[rank]` and the address, then "; only".
    Honored(usize, Honorific),
}

/// What `addtobill`'s price is for (shk.c:3578): "per", "for the contents
/// of this" or "for this".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceFor {
    Per,
    ContentsOfThis,
    This,
}

/// `check_unpaid_usage`'s line (shk.c:5706-5725).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageFee<'a> {
    /// A spellbook: `"This is no free library, <cad>!  "` if shown, and
    /// " an additional" with a debt.
    Library {
        cad: Option<&'a str>,
        additional: bool,
    },
    /// Oil: the Yendorian Fuel Tax.
    FuelTax,
    /// A bag of tricks or a horn of plenty emptied: "Whoa!  " (false) or
    /// "Watch it!  " (true).
    Emptying(Option<bool>),
    /// Any other use: "Hey!  " and "Ahem.  ".
    Usage { hey: bool, ahem: bool },
}

/// C `honored[]` (shk.c:3607): "good" .. "most renowned and sacred".
fn honored(rank: usize, feminine: bool, locale: Locale) -> &'static str {
    match (locale, rank, feminine) {
        (Locale::En, 0, _) => "good",
        (Locale::En, 1, _) => "honored",
        (Locale::En, 2, _) => "most gracious",
        (Locale::En, 3, _) => "esteemed",
        (Locale::En, _, _) => "most renowned and sacred",
        (Locale::Uk, 0, true) => "добра",
        (Locale::Uk, 0, false) => "добрий",
        (Locale::Uk, 1, true) => "шановна",
        (Locale::Uk, 1, false) => "шановний",
        (Locale::Uk, 2, true) => "наймилостивіша",
        (Locale::Uk, 2, false) => "наймилостивіший",
        (Locale::Uk, 3, true) => "поважна",
        (Locale::Uk, 3, false) => "поважний",
        (Locale::Uk, _, true) => "найславетніша і священна",
        (Locale::Uk, _, false) => "найславетніший і священний",
    }
}

/// `append_honorific`'s address, with whether Ukrainian makes it feminine.
fn address(h: Honorific, locale: Locale) -> (&'static str, bool) {
    use Honorific::*;
    match (locale, h) {
        (Locale::En, DarkLady) => (" dark lady", true),
        (Locale::En, DarkLord) => (" dark lord", false),
        (Locale::En, Hiril) => (" hiril", true),
        (Locale::En, Hir) => (" hir", false),
        (Locale::En, Creature) => (" creature", true),
        (Locale::En, Lady) => (" lady", true),
        (Locale::En, Sir) => (" sir", false),
        (Locale::Uk, DarkLady) => (" темна пані", true),
        (Locale::Uk, DarkLord) => (" темний пане", false),
        (Locale::Uk, Hiril) => (" хіріль", true),
        (Locale::Uk, Hir) => (" хір", false),
        (Locale::Uk, Creature) => (" істото", true),
        (Locale::Uk, Lady) => (" пані", true),
        (Locale::Uk, Sir) => (" пане", false),
    }
}

/// C `alteration_verbs[]` (mkobj.c:744): "cancel" .. "crack".
fn alteration_verb(alter_type: usize, locale: Locale) -> &'static str {
    const EN: [&str; 20] = [
        "cancel",
        "drain",
        "uncharge",
        "unbless",
        "uncurse",
        "disenchant",
        "degrade",
        "dilute",
        "erase",
        "burn",
        "neutralize",
        "destroy",
        "splatter",
        "bite",
        "open",
        "break the lock on",
        "rust",
        "rot",
        "tarnish",
        "crack",
    ];
    const UK: [&str; 20] = [
        "скасовуєте",
        "виснажуєте",
        "розряджаєте",
        "знімаєте благословення з",
        "знімаєте прокляття з",
        "розчаровуєте",
        "псуєте",
        "розбавляєте",
        "стираєте",
        "палите",
        "нейтралізуєте",
        "знищуєте",
        "розбризкуєте",
        "кусаєте",
        "відкриваєте",
        "ламаєте замок на",
        "іржавите",
        "гноїте",
        "тьмарите",
        "тріскаєте",
    ];
    let table = if locale == Locale::En { &EN } else { &UK };
    table.get(alter_type).copied().unwrap_or("")
}

impl Messages {
    /// C `add_one_tobill` (shk.c:3331) and `addtobill` (:3509): "You got
    /// that for free!"
    pub fn got_that_for_free(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You got that for free!",
            Locale::Uk => "Ви отримали це задарма!",
        }
    }

    /// C `addtobill` (shk.c:3559): "Asidonhopo has no interest in the
    /// rock."
    pub fn has_no_interest(shk: &str, the_obj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} has no interest in {the_obj}."),
            Locale::Uk => format!("{shk} не цікавиться: {the_obj}."),
        }
    }

    /// C `addtobill` (shk.c:3563): "The dagger will cost you 4 zorkmids."
    pub fn will_cost_you(
        the_obj: &str,
        ltmp: i64,
        unit: &str,
        each: bool,
        locale: Locale,
    ) -> String {
        let the_obj = crate::capitalize_first(the_obj);
        match (locale, each) {
            (Locale::En, _) => {
                let each = if each { " each" } else { "" };
                format!("{the_obj} will cost you {ltmp} {unit}{each}.")
            }
            (Locale::Uk, false) => format!("{the_obj} коштуватиме вам {ltmp} {unit}."),
            (Locale::Uk, true) => format!("{the_obj} коштуватиме вам {ltmp} {unit} за штуку."),
        }
    }

    /// C `addtobill` (shk.c:3565-3578) with `append_honorific`: "\"For you,
    /// most gracious lady; only 24 zorkmids for this pair of leather
    /// gloves.\""
    pub fn for_you(
        greet: ForYou,
        (ltmp, unit): (i64, &str),
        what: PriceFor,
        xname: &str,
        and_contents: bool,
        locale: Locale,
    ) -> String {
        let buf = match greet {
            ForYou::Scum if locale == Locale::En => " scum;".to_string(),
            ForYou::Scum => " покидьку;".to_string(),
            ForYou::Plain => String::new(),
            ForYou::Honored(rank, h) => {
                let (addr, feminine) = address(h, locale);
                let only = if locale == Locale::En {
                    "; only"
                } else {
                    "; лише"
                };
                format!(" {}{addr}{only}", honored(rank, feminine, locale))
            }
        };
        let contents = Messages::and_its_contents(and_contents, locale);
        match locale {
            Locale::En => {
                let what = match what {
                    PriceFor::Per => "per",
                    PriceFor::ContentsOfThis => "for the contents of this",
                    PriceFor::This => "for this",
                };
                format!("\"For you,{buf} {ltmp} {unit} {what} {xname}{contents}.\"")
            }
            Locale::Uk => {
                let what = match what {
                    PriceFor::Per => "за кожен предмет:",
                    PriceFor::ContentsOfThis => "за вміст цього:",
                    PriceFor::This => "за це:",
                };
                format!("\"Для вас,{buf} {ltmp} {unit} {what} {xname}{contents}.\"")
            }
        }
    }

    /// C's `and_its_contents` (shk.c:62), or nothing.
    fn and_its_contents(on: bool, locale: Locale) -> &'static str {
        match (on, locale) {
            (false, _) => "",
            (true, Locale::En) => " and its contents",
            (true, Locale::Uk) => " і його вміст",
        }
    }

    /// C `addtobill` (shk.c:3590): "The list price of the contents of the
    /// sack is 10 zorkmids."
    pub fn list_price(
        (contents_of, the_obj, and_contents): (bool, &str, bool),
        ltmp: i64,
        unit: &str,
        each: bool,
        locale: Locale,
    ) -> String {
        let contents = Messages::and_its_contents(and_contents, locale);
        match locale {
            Locale::En => {
                let of = if contents_of { "the contents of " } else { "" };
                let each = if each { " each" } else { "" };
                format!("The list price of {of}{the_obj}{contents} is {ltmp} {unit}{each}.")
            }
            Locale::Uk => {
                let of = if contents_of { "вмісту: " } else { "" };
                let each = if each { " за штуку" } else { "" };
                format!("Ціна за прейскурантом {of}{the_obj}{contents}: {ltmp} {unit}{each}.")
            }
        }
    }

    /// C `check_unpaid_usage` (shk.c:5729), verbalized: "\"Hey!  Usage fee,
    /// 25 zorkmids.\""
    pub fn usage_fee(line: UsageFee<'_>, tmp: i64, unit: &str, locale: Locale) -> String {
        let en = locale == Locale::En;
        let text = match line {
            UsageFee::Library { cad, additional } => {
                let arg1 = cad.map_or(String::new(), |cad| match en {
                    true => format!("This is no free library, {cad}!  "),
                    false => format!("Це вам не безкоштовна бібліотека, {cad}!  "),
                });
                match (en, additional) {
                    (true, a) => {
                        let a = if a { " an additional" } else { "" };
                        format!("{arg1}You owe{a} {tmp} {unit}.")
                    }
                    (false, true) => format!("{arg1}Ви винні ще {tmp} {unit}."),
                    (false, false) => format!("{arg1}Ви винні {tmp} {unit}."),
                }
            }
            UsageFee::FuelTax if en => {
                format!("That will cost you {tmp} {unit} (Yendorian Fuel Tax).")
            }
            UsageFee::FuelTax => {
                format!("Це коштуватиме вам {tmp} {unit} (єндорський паливний податок).")
            }
            UsageFee::Emptying(exclaim) => {
                let arg1 = match (exclaim, en) {
                    (None, _) => "",
                    (Some(false), true) => "Whoa!  ",
                    (Some(true), true) => "Watch it!  ",
                    (Some(false), false) => "Ого!  ",
                    (Some(true), false) => "Обережно!  ",
                };
                match en {
                    true => format!("{arg1}Emptying that will cost you {tmp} {unit}."),
                    false => format!("{arg1}Спорожнення коштуватиме вам {tmp} {unit}."),
                }
            }
            UsageFee::Usage { hey, ahem } => {
                let (h, a, fee) = match en {
                    true => ("Hey!  ", "Ahem.  ", "Usage fee"),
                    false => ("Гей!  ", "Кхм.  ", "Плата за користування"),
                };
                let (h, a) = (if hey { h } else { "" }, if ahem { a } else { "" });
                format!("{h}{a}{fee}, {tmp} {unit}.")
            }
        };
        format!("\"{text}\"")
    }

    /// C `special_stock` (shk.c:3114): "Izchak seems horrified that you
    /// want to sell that." (`concerned` with seven candles).
    pub fn seems_horrified_to_sell(shk: &str, concerned: bool, locale: Locale) -> String {
        match (locale, concerned) {
            (Locale::En, c) => {
                let how = if c { "concerned" } else { "horrified" };
                format!("{shk} seems {how} that you want to sell that.")
            }
            (Locale::Uk, false) => format!("{shk}, здається, нажаханий, що ви хочете це продати."),
            (Locale::Uk, true) => format!("{shk}, здається, стурбований, що ви хочете це продати."),
        }
    }

    /// C `special_stock` (shk.c:3119), verbalized.
    pub fn hang_onto_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"No thanks, I'd hang onto that if I were you.\"",
            Locale::Uk => "\"Ні, дякую, на вашому місці я б це притримав.\"",
        }
    }

    /// C `special_stock` (shk.c:3122), verbalized: "You'll need 3 more
    /// candles to go along with it."
    pub fn need_candles(n: i32, more: bool, locale: Locale) -> String {
        match locale {
            Locale::En => {
                let more = if more { " more" } else { "" };
                let s = if n == 1 { "" } else { "s" };
                format!("\"You'll need {n}{more} candle{s} to go along with it.\"")
            }
            Locale::Uk => {
                let more = if more { " ще" } else { "" };
                format!("\"Вам знадобиться{more} свічок: {n}, щоб до нього пасували.\"")
            }
        }
    }

    /// C `special_stock` (shk.c:3133), verbalized.
    pub fn wont_stock_that(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"I won't stock that.  Take it out of here!\"",
            Locale::Uk => "\"Я цього не триматиму.  Заберіть це звідси!\"",
        }
    }

    /// C `special_stock` (shk.c:3135): "Izchak shakes his head in refusal."
    pub fn shakes_in_refusal(shk: &str, his: &str, head: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} shakes {his} {head} in refusal."),
            Locale::Uk => format!("{shk} хитає головою на знак відмови."),
        }
    }

    /// C `globby_bill_fixup` (shk.c:6048): the donated `glob` pays the debt,
    /// or a part of it.
    pub fn glob_pays_debt(glob: &str, partly: bool, locale: Locale) -> String {
        match (locale, partly) {
            (Locale::En, true) => format!("The donated {glob} partially pays off your debt."),
            (Locale::En, false) => format!("The donated {glob} pays off your debt."),
            (Locale::Uk, true) => {
                format!("Пожертва ({glob}) частково покриває ваш борг.")
            }
            (Locale::Uk, false) => format!("Пожертва ({glob}) покриває ваш борг."),
        }
    }

    /// C `globby_bill_fixup` (shk.c:6058).
    pub fn glob_debt_paid(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your debt is paid off.",
            Locale::Uk => "Ваш борг сплачено.",
        }
    }

    /// C `globby_bill_fixup` (shk.c:6061, 6065): the worth of the donated
    /// `glob` is credit; `total` with its unit when there was some before.
    pub fn glob_credit(
        glob: &str,
        delta: i64,
        unit: &str,
        total: Option<(i64, &str)>,
        locale: Locale,
    ) -> String {
        match (locale, total) {
            (Locale::En, None) => format!("The {glob} established {delta} {unit} credit."),
            (Locale::En, Some((sum, of))) => {
                let to = "to your credit; total is now";
                format!("The {glob} added {delta} {unit} {to} {sum} {of}.")
            }
            (Locale::Uk, None) => format!("Вам відкрито кредит ({glob}): {delta} {unit}."),
            (Locale::Uk, Some((sum, of))) => {
                format!(
                    "До вашого кредиту додано ({glob}): {delta} {unit}; тепер усього {sum} {of}."
                )
            }
        }
    }

    /// C `globby_bill_fixup` (shk.c:6086), verbalized: the hero's glob took
    /// in the shop's.
    pub fn owe_for_glob(
        amount: i64,
        unit: &str,
        glob: &str,
        angry: bool,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let (did, with) = if angry {
                    ("had the audacity to mix", " stinking batch!")
                } else {
                    ("just mixed", "s.")
                };
                format!(
                    "\"You owe me {amount} {unit} for my {glob} that you {did} with your{with}\""
                )
            }
            Locale::Uk => {
                let did = if angry {
                    "ви мали нахабство змішати зі своїм смердючим варивом!"
                } else {
                    "ви щойно змішали зі своїм."
                };
                format!("\"Ви винні мені {amount} {unit} за моє ({glob}), що {did}\"")
            }
        }
    }

    /// C `use_unpaid_trapobj` (shk.c:6109), verbalized.
    pub fn set_it_buy_it(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "\"You set it, you buy it!\"",
            Locale::Uk => "\"Ви це встановили, ви це й купуєте!\"",
        }
    }

    /// C `costly_alteration` (mkobj.c:806), verbalized: "You drain my wand,
    /// you pay for it!"; `those` and `them` by the quantity.
    pub fn alter_carried_pay(alter_type: usize, many: bool, name: &str, locale: Locale) -> String {
        let verb = alteration_verb(alter_type, locale);
        match (locale, many) {
            (Locale::En, false) => format!("\"You {verb} that {name}, you pay for it!\""),
            (Locale::En, true) => format!("\"You {verb} those {name}, you pay for them!\""),
            (Locale::Uk, _) => format!("\"Ви {verb} {name}, ви й платите!\""),
        }
    }

    /// C `costly_alteration` (mkobj.c:818), verbalized: "You drain that,
    /// you pay for it!"
    pub fn alter_floor_pay(alter_type: usize, many: bool, locale: Locale) -> String {
        let verb = alteration_verb(alter_type, locale);
        match (locale, many) {
            (Locale::En, false) => format!("\"You {verb} that, you pay for it!\""),
            (Locale::En, true) => format!("\"You {verb} those, you pay for them!\""),
            (Locale::Uk, _) => format!("\"Ви {verb} це, ви й платите!\""),
        }
    }

    /// C `doname_base` (objnam.c:1670): " (for sale, 5 zorkmids)" or, for a
    /// container's contents, " (contents, 5 zorkmids)".
    pub fn for_sale_suffix(contents: bool, price: i64, unit: &str, locale: Locale) -> String {
        let what = match (locale, contents) {
            (Locale::En, false) => "for sale",
            (Locale::En, true) => "contents",
            (Locale::Uk, false) => "на продаж",
            (Locale::Uk, true) => "вміст",
        };
        format!(" ({what}, {price} {unit})")
    }

    /// C `doname_base` (objnam.c:1674): " (no charge)".
    pub fn no_charge_suffix(locale: Locale) -> &'static str {
        match locale {
            Locale::En => " (no charge)",
            Locale::Uk => " (безкоштовно)",
        }
    }
}

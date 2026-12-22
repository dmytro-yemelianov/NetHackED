//! The bill's lines of credit, debt and theft (card B1): C shk.c
//! `addtobill`'s unnoticed object, `check_credit`, `stolen_value` and
//! `costly_gold`.

use nethacked_types::Locale;

use crate::Messages;

impl Messages {
    /// C `addtobill` (shk.c:3596): "Asidonhopo does not notice."
    pub fn does_not_notice(shk: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} does not notice."),
            Locale::Uk => format!("{shk} не помічає."),
        }
    }

    /// C `check_credit` (shk.c:1285, 1289): "The price is deducted from
    /// your credit." or "partially covered by" it.
    pub fn price_from_credit(partly: bool, locale: Locale) -> &'static str {
        match (locale, partly) {
            (Locale::En, false) => "The price is deducted from your credit.",
            (Locale::En, true) => "The price is partially covered by your credit.",
            (Locale::Uk, false) => "Ціну вираховано з вашого кредиту.",
            (Locale::Uk, true) => "Ціну частково покрито вашим кредитом.",
        }
    }

    /// C `stolen_value` (shk.c:3836): "You have 10 zorkmids credit
    /// remaining."
    pub fn credit_remaining(credit: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You have {credit} {unit} credit remaining."),
            Locale::Uk => format!("У вас лишилося {credit} {unit} кредиту."),
        }
    }

    /// C `stolen_value` (shk.c:3840): "You have no credit remaining."
    pub fn no_credit_remaining(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You have no credit remaining.",
            Locale::Uk => "У вас не лишилося кредиту.",
        }
    }

    /// C `stolen_value` (shk.c:3843-3855): "You owe Asidonhopo 10 zorkmids
    /// for it!" `still` after a credit; `whole` (`was_unpaid`) and `some`
    /// (`c_count > u_count`) for unpaid contents; `them` for more than one.
    pub fn you_owe_for(
        (still, shk, value, unit): (bool, &str, i64, &str),
        contents: Option<(bool, bool)>,
        coin: bool,
        them: bool,
        locale: Locale,
    ) -> String {
        let en = locale == Locale::En;
        let still = match (still, en) {
            (false, _) => "",
            (true, true) => "still ",
            (true, false) => "досі ",
        };
        let what = match (contents, coin, them, en) {
            (Some((whole, some)), _, _, true) => format!(
                " for {}{}its contents",
                if whole { "it and " } else { "" },
                if some { "some of " } else { "" }
            ),
            (Some((whole, some)), _, _, false) => format!(
                " за {}{}його вміст",
                if whole { "нього і " } else { "" },
                if some { "частину " } else { "" }
            ),
            (None, true, _, _) => String::new(),
            (None, false, true, true) => " for them".into(),
            (None, false, false, true) => " for it".into(),
            (None, false, true, false) => " за них".into(),
            (None, false, false, false) => " за нього".into(),
        };
        match locale {
            Locale::En => format!("You {still}owe {shk} {value} {unit}{what}!"),
            Locale::Uk => format!("Ви {still}винні {shk} {value} {unit}{what}!"),
        }
    }

    /// C `stolen_value` (shk.c:3862): "Asidonhopo booms: \"Agnes, you are a
    /// thief!\""
    pub fn shk_booms_thief(shk: &str, plname: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{shk} booms: \"{plname}, you are a thief!\""),
            Locale::Uk => format!("{shk} гримить: \"{plname}, ви злодій!\""),
        }
    }

    /// C `stolen_value` (shk.c:3865), `Norep` under `!Deaf`: "You hear a
    /// scream, \"Thief!\""
    pub fn thief_scream(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You hear a scream, \"Thief!\"",
            Locale::Uk => "Ви чуєте крик: \"Злодій!\"",
        }
    }

    /// C `costly_gold` (shk.c:5767): "Your credit is reduced by 10
    /// zorkmids."
    pub fn credit_reduced(amount: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your credit is reduced by {amount} {unit}."),
            Locale::Uk => format!("Ваш кредит зменшено на {amount} {unit}."),
        }
    }

    /// C `costly_gold` (shk.c:5769, 5776): "Your credit is erased."
    pub fn credit_erased(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Your credit is erased.",
            Locale::Uk => "Ваш кредит вичерпано.",
        }
    }

    /// C `costly_gold` (shk.c:5778): "Your debt increases by 10 zorkmids."
    pub fn debt_increases(delta: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Your debt increases by {delta} {unit}."),
            Locale::Uk => format!("Ваш борг зростає на {delta} {unit}."),
        }
    }

    /// C `costly_gold` (shk.c:5780): "You owe Asidonhopo 10 zorkmids."
    pub fn you_owe(shk: &str, delta: i64, unit: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You owe {shk} {delta} {unit}."),
            Locale::Uk => format!("Ви винні {shk} {delta} {unit}."),
        }
    }
}

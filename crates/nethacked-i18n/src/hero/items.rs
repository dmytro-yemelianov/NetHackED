//! The words of the questions of M7b's commands and items (artifact.c, read.c,
//! eat.c, detect.c, cmd.c).

use crate::Messages;
use nethacked_types::Locale;

/// What C `edibility_prompts` smells, most harmful first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MealRisk {
    /// Tainted meat.
    Tainted,
    /// Stone or slime.
    Dangerous,
    /// Tainted meat for one who resists sickness.
    TaintedHarmless,
    Rotten,
    Poisonous,
    /// A cursed apple.
    Drugged,
    /// Meat for a monk.
    Unhealthy,
    Acidic,
    /// Metal for a rust monster.
    Disgusting,
    /// Breaks the vegan conduct.
    Foul,
    /// Breaks the vegetarian conduct.
    Unfamiliar,
}

impl Messages {
    /// C `invoke_create_portal`: the menu's title.
    pub fn portal_to_which(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Open a portal to which dungeon?",
            Locale::Uk => "У яке підземелля відкрити портал?",
        }
    }

    /// C `do_genocide`'s prompt; `again` after a try that failed.
    pub fn genocide_which_type(again: bool, locale: Locale) -> String {
        match (locale, again) {
            (Locale::En, false) => "What type of monster do you want to genocide?".into(),
            (Locale::En, true) => "What type of monster do you want to genocide? \
                 [enter the name of a type of monster, or '?']"
                .into(),
            (Locale::Uk, false) => "Який вид монстрів ви хочете винищити?".into(),
            (Locale::Uk, true) => "Який вид монстрів ви хочете винищити? \
                 [введіть назву виду монстрів або '?']"
                .into(),
        }
    }

    /// C `do_class_genocide`'s prompt.
    pub fn genocide_which_class(again: bool, locale: Locale) -> String {
        match (locale, again) {
            (Locale::En, false) => "What class of monsters do you want to genocide?".into(),
            (Locale::En, true) => "What class of monsters do you want to genocide? \
                 [enter the symbol or name representing a class, or '?']"
                .into(),
            (Locale::Uk, false) => "Який клас монстрів ви хочете винищити?".into(),
            (Locale::Uk, true) => "Який клас монстрів ви хочете винищити? \
                 [введіть символ чи назву класу або '?']"
                .into(),
        }
    }

    /// C `lesshungry`.
    pub fn continue_eating(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Continue eating?",
            Locale::Uk => "Їсти далі?",
        }
    }

    /// C `consume_tin`.
    pub fn eat_it(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Eat it?",
            Locale::Uk => "Їсти це?",
        }
    }

    /// C `edibility_prompts`; `smells` is `Tobjnam(otmp, "smell")`.
    pub fn meal_warning(risk: MealRisk, smells: &str, one: bool, locale: Locale) -> String {
        use MealRisk as R;
        match locale {
            Locale::En => {
                let like = if one { "like it" } else { "like they" };
                let said = match risk {
                    R::Tainted => format!("{like} could be tainted!"),
                    R::Dangerous => format!("{like} could be something very dangerous!"),
                    R::TaintedHarmless => format!("{like} could be tainted."),
                    R::Rotten => format!("{like} could be rotten!"),
                    R::Poisonous => format!("{like} might be poisonous!"),
                    R::Drugged => format!("{like} might have been poisoned."),
                    R::Unhealthy => "unhealthy.".into(),
                    R::Acidic => "rather acidic.".into(),
                    R::Disgusting => "disgusting to you right now.".into(),
                    R::Foul => "foul and unfamiliar to you.".into(),
                    R::Unfamiliar => "unfamiliar to you.".into(),
                };
                let it = if one { "it" } else { "one" };
                format!("{smells} {said}  Eat {it} anyway?")
            }
            Locale::Uk => {
                let said = match risk {
                    R::Tainted => "так, наче це зіпсуте!",
                    R::Dangerous => "так, наче це щось дуже небезпечне!",
                    R::TaintedHarmless => "так, наче це зіпсуте.",
                    R::Rotten => "так, наче це гниле!",
                    R::Poisonous => "так, наче це отруйне!",
                    R::Drugged => "так, наче це отруєне.",
                    R::Unhealthy => "нездорово.",
                    R::Acidic => "доволі кисло.",
                    R::Disgusting => "зараз вам огидно.",
                    R::Foul => "гидко й незвично для вас.",
                    R::Unfamiliar => "незвично для вас.",
                };
                format!("{smells} {said} Все одно з'їсти?")
            }
        }
    }

    /// C `floorfood` of a bear trap.
    pub fn eat_bear_trap(holding: bool, locale: Locale) -> &'static str {
        match (locale, holding) {
            (Locale::En, true) => "There is a bear trap here (holding you); eat it?",
            (Locale::En, false) => "There is a bear trap here (armed); eat it?",
            (Locale::Uk, true) => "Тут ведмежий капкан (він вас тримає); з'їсти його?",
            (Locale::Uk, false) => "Тут ведмежий капкан (насторожений); з'їсти його?",
        }
    }

    /// C `floorfood` of iron bars; `resume`: she has chewed at them already.
    pub fn eat_iron_bars(resume: bool, locale: Locale) -> &'static str {
        match (locale, resume) {
            (Locale::En, false) => "There are iron bars here; eat them?",
            (Locale::En, true) => "There are iron bars here; resume eating them?",
            (Locale::Uk, false) => "Тут залізні ґрати; з'їсти їх?",
            (Locale::Uk, true) => "Тут залізні ґрати; гризти їх далі?",
        }
    }

    /// C `floorfood` of the gold underfoot.
    pub fn eat_gold(pieces: u32, locale: Locale) -> String {
        match (locale, pieces) {
            (Locale::En, 1) => "There is 1 gold piece here; eat it?".into(),
            (Locale::En, n) => format!("There are {n} gold pieces here; eat them?"),
            (Locale::Uk, n) => format!("Тут золотих монет: {n}; з'їсти?"),
        }
    }

    /// C `floorfood` of an object, to eat or to tin: before and after its name.
    pub fn eat_or_tin_it(tin: bool, one: bool, locale: Locale) -> [&'static str; 2] {
        match (locale, tin, one) {
            (Locale::En, false, true) => ["There is ", " here; eat it?"],
            (Locale::En, false, false) => ["There are ", " here; eat one?"],
            (Locale::En, true, true) => ["There is ", " here; tin it?"],
            (Locale::En, true, false) => ["There are ", " here; tin one?"],
            (Locale::Uk, false, _) => ["Тут ", "; з'їсти?"],
            (Locale::Uk, true, _) => ["Тут ", "; законсервувати?"],
        }
    }

    /// C `seffect_fire` of the blessed scroll, before `getpos`.
    pub fn explosion_where(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Where do you want to center the explosion?",
            Locale::Uk => "Де має бути центр вибуху?",
        }
    }

    /// C `use_crystal_ball`.
    pub fn look_for_what(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "What do you look for?",
            Locale::Uk => "Що ви шукаєте?",
        }
    }

    /// C `doterrain`: the menu's title.
    pub fn view_which(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "View which?",
            Locale::Uk => "Що переглянути?",
        }
    }

    /// C `doterrain`'s rows of normal play.
    pub fn terrain_choices(locale: Locale) -> [&'static str; 3] {
        match locale {
            Locale::En => [
                "known map without monsters, objects, and traps",
                "known map without monsters and objects",
                "known map without monsters",
            ],
            Locale::Uk => [
                "відома мапа без монстрів, речей і пасток",
                "відома мапа без монстрів і речей",
                "відома мапа без монстрів",
            ],
        }
    }
}

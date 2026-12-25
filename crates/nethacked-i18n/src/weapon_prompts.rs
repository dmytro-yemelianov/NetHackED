//! Texts of the agent's weapon prompts: getobj's count rules (C `invent.c
//! getobj`), the stack questions of `w` and `Q` (C `wield.c dowield`,
//! `doquiver_core`), and the `#enhance` menu and the dumplog's skills (C
//! `weapon.c enhance_weapon_skill`, `add_skills_to_menu`, `show_skills`,
//! `skill_level_name`).

use nethacked_types::{Locale, SkillLevel};

use crate::{t_item, Messages};

/// `name` is C's `simpleonames(obj)` already: plural for more than one.
fn simple(name: &str, locale: Locale) -> String {
    match locale {
        Locale::En => name.to_string(),
        Locale::Uk => t_item(name, locale),
    }
}

/// Which stack the question is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stack {
    /// `w` on the quivered stack.
    Readied,
    /// `Q` on the wielded stack.
    Wielded,
    /// `Q` on the alternate weapon; `true` while two-weaponing.
    Alternate(bool),
}

impl Messages {
    /// C `getobj` (invent.c:1941).
    pub fn no_count_allowed(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "No count allowed with this command.",
            Locale::Uk => "Ця команда не приймає кількості.",
        }
    }

    /// C `getobj` for `throw` (invent.c:2045): You("%s.", only_one).
    pub fn only_throw_one(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You can only throw one at a time.",
            Locale::Uk => "Ви можете кидати лише по одному.",
        }
    }

    /// C `getobj` for `throw` (invent.c:2041): "You only have %ld%s%s.",
    /// with " and can only throw one at a time" when `and_one`.
    pub fn only_have(quan: u32, and_one: bool, locale: Locale) -> String {
        match (locale, and_one) {
            (Locale::En, true) => {
                format!("You only have {quan} and can only throw one at a time.")
            }
            (Locale::En, false) => format!("You only have {quan}."),
            (Locale::Uk, true) => format!("У вас лише {quan}, і кидати можна лише по одному."),
            (Locale::Uk, false) => format!("У вас лише {quan}."),
        }
    }

    /// C `getobj` (invent.c:2064): "You don't have that many!  You have
    /// only %ld." (two spaces, as C).
    pub fn not_that_many(quan: u32, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You don't have that many!  You have only {quan}."),
            Locale::Uk => format!("У вас стільки немає!  У вас лише {quan}."),
        }
    }

    /// The first stack question (wield.c:413, 579, 614): "You have %ld %s
    /// readied.  Wield one?", "You are wielding %ld %s.  Ready %ld of
    /// them?", "%s %ld %s.  Ready %ld of them?".
    pub fn split_question(stack: Stack, name: &str, quan: u32, locale: Locale) -> String {
        let names = simple(name, locale);
        let rest = quan.saturating_sub(1);
        match (locale, stack) {
            (Locale::En, Stack::Readied) => format!("You have {quan} {names} readied.  Wield one?"),
            (Locale::En, Stack::Wielded) => {
                format!("You are wielding {quan} {names}.  Ready {rest} of them?")
            }
            (Locale::En, Stack::Alternate(two)) => {
                let who = if two {
                    "You are dual wielding"
                } else {
                    "Your alternate weapon is"
                };
                format!("{who} {quan} {names}.  Ready {rest} of them?")
            }
            (Locale::Uk, Stack::Readied) => {
                format!("У вас напоготові {names}: {quan}.  Взяти в руки один?")
            }
            (Locale::Uk, Stack::Wielded) => {
                format!("У вас у руках {names}: {quan}.  Підготувати {rest} з них?")
            }
            (Locale::Uk, Stack::Alternate(two)) => {
                let who = if two {
                    "У другій руці"
                } else {
                    "Ваша запасна зброя —"
                };
                format!("{who} {names}: {quan}.  Підготувати {rest} з них?")
            }
        }
    }

    /// The question after `n` to the first (wield.c:426, 592, 630).
    pub fn all_instead(stack: Stack, locale: Locale) -> &'static str {
        match (locale, stack) {
            (Locale::En, Stack::Readied) => "Wield all of them instead?",
            (Locale::En, _) => "Ready all of them instead?",
            (Locale::Uk, Stack::Readied) => "Тоді взяти в руки всі?",
            (Locale::Uk, _) => "Тоді підготувати всі?",
        }
    }

    /// The question for a single object or an unsplittable stack
    /// (wield.c:430, 596, 634): "You have %s readied.  Wield %s instead?",
    /// "You are wielding %s.  Ready %s instead?", "%s your %s weapon.
    /// Ready %s instead?"; `plural` is C's `is_plural || pair_of`.
    pub fn instead_question(stack: Stack, plural: bool, locale: Locale) -> String {
        let (that, it) = if plural {
            ("those", "them")
        } else {
            ("that", "it")
        };
        match (locale, stack) {
            (Locale::En, Stack::Readied) => {
                format!("You have {that} readied.  Wield {it} instead?")
            }
            (Locale::En, Stack::Wielded) => {
                format!("You are wielding {that}.  Ready {it} instead?")
            }
            (Locale::En, Stack::Alternate(two)) => {
                let is = if plural { "Those are" } else { "That is" };
                let which = if two { "second" } else { "alternate" };
                format!("{is} your {which} weapon.  Ready {it} instead?")
            }
            (Locale::Uk, Stack::Readied) => "Це у вас напоготові.  Взяти це в руки?".into(),
            (Locale::Uk, Stack::Wielded) => "Це у вас у руках.  Підготувати це?".into(),
            (Locale::Uk, Stack::Alternate(two)) => {
                let which = if two { "друга" } else { "запасна" };
                format!("Це ваша {which} зброя.  Підготувати це?")
            }
        }
    }

    /// The line when the stack stays (wield.c:437, 603, 642): "Your %s %s
    /// readied.", "... wielded.", "... wielded." or "... as secondary
    /// weapon." (C `Shk_Your`, `simpleonames`, `otense(obj, "remain")`).
    /// `owner` is C's `Shk_Your` for a thing that is not the hero's ("Izchak's ").
    pub fn stack_stays(
        stack: Stack,
        owner: Option<&str>,
        name: &str,
        quan: u32,
        locale: Locale,
    ) -> String {
        let names = simple(name, locale);
        let your = owner.unwrap_or("Your ");
        let remain = if quan == 1 { "remains" } else { "remain" };
        match (locale, stack) {
            (Locale::En, Stack::Readied) => format!("{your}{names} {remain} readied."),
            (Locale::En, Stack::Wielded | Stack::Alternate(true)) => {
                format!("{your}{names} {remain} wielded.")
            }
            (Locale::En, Stack::Alternate(false)) => {
                format!("{your}{names} {remain} as secondary weapon.")
            }
            (Locale::Uk, Stack::Readied) => format!("{names} лишається напоготові."),
            (Locale::Uk, Stack::Wielded | Stack::Alternate(true)) => {
                format!("{names} лишається у ваших руках.")
            }
            (Locale::Uk, Stack::Alternate(false)) => format!("{names} лишається запасною зброєю."),
        }
    }

    /// C `enhance_weapon_skill`'s legend line for skills flagged "*"
    /// (weapon.c:1364): `experienced` is `u.ulevel < MAXULEV`.
    pub fn enhance_may(count: usize, experienced: bool, locale: Locale) -> String {
        let s = if count == 1 { "" } else { "s" };
        match (locale, experienced) {
            (Locale::En, true) => {
                format!("(Skill{s} flagged by \"*\" may be enhanced when you're more experienced.)")
            }
            (Locale::En, false) => format!(
                "(Skill{s} flagged by \"*\" may be enhanced if skill slots become available.)"
            ),
            (Locale::Uk, true) => {
                "(Навички з «*» можна покращити, коли наберетеся досвіду.)".into()
            }
            (Locale::Uk, false) => {
                "(Навички з «*» можна покращити, коли звільняться слоти навичок.)".into()
            }
        }
    }

    /// The legend line for skills flagged "#" (weapon.c:1373).
    pub fn enhance_peaked(count: usize, locale: Locale) -> String {
        let s = if count == 1 { "" } else { "s" };
        match locale {
            Locale::En => format!("(Skill{s} flagged by \"#\" cannot be enhanced any further.)"),
            Locale::Uk => "(Навички з «#» далі покращити неможливо.)".into(),
        }
    }

    /// The menu's title (weapon.c:1383).
    pub fn enhance_menu_title(to_advance: bool, locale: Locale) -> &'static str {
        match (locale, to_advance) {
            (Locale::En, true) => "Pick a skill to advance:",
            (Locale::En, false) => "Current skills:",
            (Locale::Uk, true) => "Оберіть навичку, яку покращити:",
            (Locale::Uk, false) => "Поточні навички:",
        }
    }

    /// C `skill_ranges[pass].name` (weapon.c:1218): 0 fighting, 1 weapon,
    /// 2 spellcasting.
    pub fn skill_range(pass: usize, locale: Locale) -> &'static str {
        let (en, uk) = match pass {
            0 => ("Fighting Skills", "Бойові навички"),
            1 => ("Weapon Skills", "Навички зброї"),
            _ => ("Spellcasting Skills", "Навички чаклування"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `skill_level_name` (weapon.c:1092).
    pub fn skill_level_name(level: SkillLevel, locale: Locale) -> &'static str {
        let (en, uk) = match level {
            SkillLevel::Unskilled => ("Unskilled", "Невміла"),
            SkillLevel::Basic => ("Basic", "Базова"),
            SkillLevel::Skilled => ("Skilled", "Вправна"),
            SkillLevel::Expert => ("Expert", "Експертна"),
            SkillLevel::Master => ("Master", "Майстерна"),
            SkillLevel::GrandMaster => ("Grand Master", "Великий майстер"),
            SkillLevel::Restricted => ("Unknown", "Невідома"),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// A row of C `add_skills_to_menu`, non-wizard (weapon.c:1290): " %s
    /// %-*s [%s]" with the prefix ("", "  * ", "  # ", "    "), the name
    /// padded to `width` and the level's name.
    pub fn skill_row(prefix: &str, name: &str, width: usize, level: &str) -> String {
        format!(" {prefix} {name:<width$} [{level}]")
    }

    /// C `show_skills`' first line (weapon.c:1311).
    pub fn skills_heading(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Skills:",
            Locale::Uk => "Навички:",
        }
    }

    /// C `setuwep`, `uwepgone` (wield.c:118, :879): `tobj` is
    /// `Tobjnam(obj, "stop")`.
    pub fn stops_shining(tobj: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{tobj} shining."),
            Locale::Uk => format!("{tobj} світитися."),
        }
    }

    /// C `nh_timeout` (timeout.c:666).
    pub fn stops_galloping(steed: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{steed} stops galloping."),
            Locale::Uk => format!("{steed} припиняє галоп."),
        }
    }
}

//! Texts of the status lines (C `botl.c do_statusline1`, `do_statusline2`):
//! the field labels, the condition words and the rank titles
//! (`data/ranks.uk.tsv`); and C's answers to a direction prompt answered
//! with the hero's own spot. Owned by the agent lane.

use crate::{uk_from_table, Locale, Messages};

/// Ukrainian rank titles of C `roles[].rank[]` (`data/ranks.uk.tsv`).
static RANKS_UK_TSV: &str = include_str!("../data/ranks.uk.tsv");

impl Messages {
    /// A C rank title (`roles[].rank[]`, `rank_of`) in the locale; an
    /// unknown one keeps C's text.
    pub fn rank_title(en: &str, locale: Locale) -> String {
        match locale {
            Locale::En => en.into(),
            Locale::Uk => uk_from_table(RANKS_UK_TSV, en).unwrap_or(en).into(),
        }
    }

    /// C `do_statusline1`: "%s the %s", the name and the rank title.
    pub fn status_title(name: &str, rank: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{name} the {rank}"),
            Locale::Uk => format!("{name} — {rank}"),
        }
    }

    /// A label of C's status lines by its C text: `St`, `Dx`, `Co`, `In`,
    /// `Wi`, `Ch`, `Dlvl`, `HP`, `Pw`, `AC`, `Xp`, `HD`, `T`. An unknown one
    /// keeps C's text.
    pub fn status_label(c: &'static str, locale: Locale) -> &'static str {
        if locale == Locale::En {
            return c;
        }
        match c {
            "St" => "Сил",
            "Dx" => "Спр",
            "Co" => "Вит",
            "In" => "Інт",
            "Wi" => "Мдр",
            "Ch" => "Хар",
            "Dlvl" => "Рів",
            "HP" => "ОЗ",
            "Pw" => "Ен",
            "AC" => "КБ",
            "Xp" => "Дос",
            "HD" => "КЗ",
            "T" => "Хід",
            _ => c,
        }
    }

    /// A condition word of C's second status line by its C text: hunger
    /// (`eat.c hu_stat[]`), burden (`botl.c enc_stat[]`) and the
    /// conditions (`Stone`, `Blind`, `Conf`, ...). An unknown one keeps C's
    /// text.
    pub fn status_condition(c: &'static str, locale: Locale) -> &'static str {
        if locale == Locale::En {
            return c;
        }
        match c {
            "Stone" => "Камінь",
            "Slime" => "Слиз",
            "Strngl" => "Душиться",
            "FoodPois" => "Отруєний",
            "TermIll" => "Хворий",
            "Grab" => "Схоплений",
            "Satiated" => "Ситий",
            "Hungry" => "Голодний",
            "Weak" => "Слабкий",
            "Fainting" => "Млість",
            "Fainted" => "Непритомний",
            "Starved" => "Виголоджений",
            "Burdened" => "Обтяжений",
            "Stressed" => "Напружений",
            "Strained" => "Перетяжений",
            "Overtaxed" => "Виснажений",
            "Overloaded" => "Перевантажений",
            "Blind" => "Сліпий",
            "Stun" => "Оглушений",
            "Conf" => "Сплутаний",
            "Hallu" => "Галюцинує",
            "Lev" => "Левітує",
            "Fly" => "Летить",
            "Ride" => "Верхи",
            _ => c,
        }
    }

    /// C `def_warnsyms[level].explanation` (drawing.c:39), what `lookat`
    /// names a warning digit.
    pub fn warning_explain(level: u32, locale: Locale) -> &'static str {
        let (en, uk) = match level {
            0 => (
                "unknown creature causing you worry",
                "невідома істота, що вас турбує",
            ),
            1 => (
                "unknown creature causing you concern",
                "невідома істота, що вас непокоїть",
            ),
            2 => (
                "unknown creature causing you anxiety",
                "невідома істота, що вас тривожить",
            ),
            3 => (
                "unknown creature causing you disquiet",
                "невідома істота, що вас бентежить",
            ),
            4 => (
                "unknown creature causing you alarm",
                "невідома істота, що вас лякає",
            ),
            _ => (
                "unknown creature causing you dread",
                "невідома істота, що наганяє на вас жах",
            ),
        };
        match locale {
            Locale::En => en,
            Locale::Uk => uk,
        }
    }

    /// C `dothrow.c throw_obj` toward the hero's own spot.
    pub fn throw_at_yourself(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You cannot throw an object at yourself.",
            Locale::Uk => "Ви не можете кинути річ у самих себе.",
        }
    }

    /// C `lock.c doclose` toward the hero's own spot.
    pub fn you_are_in_the_way(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You are in the way!",
            Locale::Uk => "Ви самі заважаєте!",
        }
    }

    /// The `F` prefix before a direction that is no step; `vertical` is up or
    /// down. C: cmd.c rhack.
    pub fn fight_prefix_needs_move(vertical: bool, locale: Locale) -> &'static str {
        match (locale, vertical) {
            (Locale::En, false) => "The 'F' prefix should be followed by a movement command.",
            (Locale::En, true) => {
                "The 'F' prefix should be followed by a movement command other than up or down."
            }
            (Locale::Uk, false) => "Після префікса 'F' має йти команда руху.",
            (Locale::Uk, true) => "Після префікса 'F' має йти команда руху, але не вгору чи вниз.",
        }
    }
}

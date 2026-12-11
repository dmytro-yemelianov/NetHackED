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
    /// `Wi`, `Ch`, `Dlvl`, `HP`, `Pw`, `AC`, `Xp`, `T`. An unknown one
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
            "Ride" => "Верхи",
            _ => c,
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
}

//! Texts of the end-of-game pages: final enlightenment (C `insight.c
//! enlightenment`), the dungeon overview (`dungeon.c show_overview`), the
//! score list (`topten.c`) and the dumplog (`end.c dump_everything`).
//! Owned by the agent lane.

use crate::{Locale, Messages};

/// `n` and the Ukrainian noun form for it (1, 2-4, 5+).
fn uk_n(n: i64, one: &str, few: &str, many: &str) -> String {
    let (m10, m100) = (n.abs() % 10, n.abs() % 100);
    let word = if m10 == 1 && m100 != 11 {
        one
    } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
        few
    } else {
        many
    };
    format!("{n} {word}")
}

impl Messages {
    /// C `enlightenment`: "%s the %s's attributes:" (name capitalized).
    pub fn attributes_title(name: &str, role: &str, locale: Locale) -> String {
        let mut chars = name.chars();
        let name: String = chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
        match locale {
            Locale::En => format!("{name} the {role}'s attributes:"),
            Locale::Uk => format!("Характеристики {name}, {role}:"),
        }
    }

    /// C `enlightenment` section titles by key (final mode).
    pub fn enl_section(key: &str, locale: Locale) -> &'static str {
        match (key, locale) {
            ("background", Locale::En) => "Background:",
            ("background", Locale::Uk) => "Походження:",
            ("basics", Locale::En) => "Basics:",
            ("basics", Locale::Uk) => "Основне:",
            (_, Locale::En) => "Final Characteristics:",
            (_, Locale::Uk) => "Остаточні характеристики:",
        }
    }

    /// C `background_enlightenment`, without the rank title.
    pub fn enl_hero(level: u32, race: &str, role: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(" You were a level {level} {race} {role}."),
            Locale::Uk => format!(" Ви були {role} ({race}) рівня {level}."),
        }
    }

    /// C `background_enlightenment`: the alignment and the god.
    pub fn enl_mission(align: &str, god: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!(" You were {align}, on a mission for {god}"),
            Locale::Uk => format!(" Ви були {align}, на службі в {god},"),
        }
    }

    /// C `background_enlightenment`: the other two gods, `(god, align)`.
    pub fn enl_opposed(a: (&str, &str), b: (&str, &str), locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                " who was opposed by {} ({}) and {} ({}).",
                a.0, a.1, b.0, b.1
            ),
            Locale::Uk => format!(" якому протистояли {} ({}) і {} ({}).", a.0, a.1, b.0, b.1),
        }
    }

    /// C `background_enlightenment`: where the hero was.
    pub fn enl_location(dungeon: &str, level: i32, locale: Locale) -> String {
        let lower = |s: &str| {
            s.strip_prefix("The ")
                .map_or(s.to_string(), |r| format!("the {r}"))
        };
        match locale {
            Locale::En => format!(" You were in {}, on level {level}.", lower(dungeon)),
            Locale::Uk => format!(" Ви були в {dungeon}, на рівні {level}."),
        }
    }

    /// C `background_enlightenment`: the game's age in turns.
    pub fn enl_turns(turns: u64, locale: Locale) -> String {
        let n = i64::try_from(turns).unwrap_or(i64::MAX);
        match (turns <= 1, locale) {
            (true, Locale::En) => " You had just started your adventure.".into(),
            (true, Locale::Uk) => " Ви щойно розпочали свою пригоду.".into(),
            (false, Locale::En) => format!(" You entered the dungeon {n} turns ago."),
            (false, Locale::Uk) => format!(
                " Ви увійшли в підземелля {} тому.",
                uk_n(n, "хід", "ходи", "ходів")
            ),
        }
    }

    /// C `background_enlightenment`: experience and the next level's need.
    pub fn enl_experience(exp: u64, need: u64, next: u32, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                " You had {exp} experience point{}, {need} were needed to attain level {next}.",
                if exp == 1 { "" } else { "s" }
            ),
            Locale::Uk => format!(" Ви мали {exp} досвіду; для рівня {next} потрібно було {need}."),
        }
    }

    /// C `basics_enlightenment`: hit points (`pw` false) or energy.
    pub fn enl_points(have: u32, max: u32, pw: bool, locale: Locale) -> String {
        let all = match (have == max, max == 2, locale) {
            (true, true, Locale::En) => Some("both".to_string()),
            (true, _, Locale::En) => Some(format!("all {max}")),
            (true, _, Locale::Uk) => Some(format!("усі {max}")),
            _ => None,
        };
        let amount = all.unwrap_or_else(|| match locale {
            Locale::En => format!("{have} out of {max}"),
            Locale::Uk => format!("{have} з {max}"),
        });
        match (pw, locale) {
            (false, Locale::En) => format!(" You had {amount} hit points."),
            (true, Locale::En) => format!(" You had {amount} energy points (spell power)."),
            (false, Locale::Uk) => format!(" Ви мали {amount} очок здоров'я."),
            (true, Locale::Uk) => format!(" Ви мали {amount} очок енергії (сили заклять)."),
        }
    }

    /// C `basics_enlightenment`: armor class and gold.
    pub fn enl_ac_gold(ac: i32, gold: u32, locale: Locale) -> [String; 2] {
        let wallet = match (gold, locale) {
            (0, Locale::En) => " Your wallet was empty.".to_string(),
            (0, Locale::Uk) => " Ваш гаманець був порожній.".to_string(),
            (_, Locale::En) => format!(
                " Your wallet contained {gold} zorkmid{}.",
                if gold == 1 { "" } else { "s" }
            ),
            (_, Locale::Uk) => format!(" У вашому гаманці було {gold} зоркмідів."),
        };
        let ac = match locale {
            Locale::En => format!(" Your armor class was {ac}."),
            Locale::Uk => format!(" Ваш клас броні був {ac}."),
        };
        [ac, wallet]
    }

    /// C `characteristics_enlightenment` without the limits, attributes in
    /// C's order (Str, Dex, Con, Int, Wis, Cha).
    pub fn enl_attribute(index: usize, value: &str, locale: Locale) -> String {
        const EN: [&str; 6] = [
            "strength",
            "dexterity",
            "constitution",
            "intelligence",
            "wisdom",
            "charisma",
        ];
        const UK: [&str; 6] = [
            "сила",
            "спритність",
            "статура",
            "інтелект",
            "мудрість",
            "харизма",
        ];
        match locale {
            Locale::En => format!(" Your {} was {value}.", EN[index.min(5)]),
            Locale::Uk => {
                let mut name = UK[index.min(5)].chars();
                let head: String = name
                    .next()
                    .into_iter()
                    .flat_map(char::to_uppercase)
                    .collect();
                format!(" {head}{}: {value}.", name.as_str())
            }
        }
    }

    /// C `dungeon.c print_mapseen`: the dungeon line.
    pub fn overview_dungeon(dungeon: &str, lo: i32, hi: i32, locale: Locale) -> String {
        match (lo == hi, locale) {
            (true, Locale::En) => format!("{dungeon}: level {lo}"),
            (false, Locale::En) => format!("{dungeon}: levels {lo} to {hi}"),
            (true, Locale::Uk) => format!("{dungeon}: рівень {lo}"),
            (false, Locale::Uk) => format!("{dungeon}: рівні від {lo} до {hi}"),
        }
    }

    /// C `print_mapseen`: a level line; `here` marks the final level with
    /// C's "<- You were here." (`left` for an escape: "You left from").
    pub fn overview_level(level: i32, here: Option<bool>, locale: Locale) -> String {
        let mark = match (here, locale) {
            (None, _) => "",
            (Some(false), Locale::En) => " <- You were here.",
            (Some(true), Locale::En) => " <- You left from here.",
            (Some(false), Locale::Uk) => " <- Тут ви були.",
            (Some(true), Locale::Uk) => " <- Звідси ви пішли.",
        };
        match locale {
            Locale::En => format!("   Level {level}:{mark}"),
            Locale::Uk => format!("   Рівень {level}:{mark}"),
        }
    }

    /// C `topten`: the line above the list. `rank` is the new entry's
    /// place; `None` with `previous` is "didn't beat".
    pub fn topten_place(rank: i64, entrymax: i64, locale: Locale) -> String {
        match (rank <= 10, locale) {
            (true, Locale::En) => "You made the top ten list!".into(),
            (true, Locale::Uk) => "Ви потрапили в першу десятку!".into(),
            (false, Locale::En) => format!(
                "You reached the {rank}{} place on the top {entrymax} list.",
                crate::ending::ordin(rank)
            ),
            (false, Locale::Uk) => {
                format!("Ви посіли {rank}-е місце в списку з {entrymax} найкращих.")
            }
        }
    }

    /// C `topten`: "You didn't beat your previous score of %ld points.".
    pub fn topten_not_beaten(points: i64, locale: Locale) -> String {
        match locale {
            Locale::En => format!("You didn't beat your previous score of {points} points."),
            Locale::Uk => format!(
                "Ви не перевершили свій попередній результат у {}.",
                uk_n(points, "очко", "очки", "очок")
            ),
        }
    }

    /// C `topten.c outheader`: the left and right column titles.
    pub fn topten_header(locale: Locale) -> (&'static str, &'static str) {
        match locale {
            Locale::En => (" No  Points     Name", "Hp [max]"),
            Locale::Uk => (" №   Очки       Ім'я", "Зд [макс]"),
        }
    }

    /// C `topten.c outentry`: the fate words by key; `female` picks C's
    /// "her"/"demigoddess".
    pub fn topten_fate(key: &str, female: bool, locale: Locale) -> String {
        let en = match (key, female) {
            ("escaped", _) => "escaped the dungeon",
            ("ascended", true) => "ascended to demigoddess-hood",
            ("ascended", false) => "ascended to demigod-hood",
            ("quit", _) => "quit",
            ("starved", _) => "starved to death",
            ("choked", true) => "choked on her food",
            ("choked", false) => "choked on his food",
            ("poisoned", _) => "was poisoned",
            ("crushed", _) => "was crushed to death",
            ("petrified", _) => "turned to stone",
            _ => "died",
        };
        if locale == Locale::En {
            return en.into();
        }
        match key {
            "escaped" => "втік з підземелля",
            "ascended" => "вознісся",
            "quit" => "вийшов з гри",
            "starved" => "помер з голоду",
            "choked" => "вдавився їжею",
            "poisoned" => "отруївся",
            "crushed" => "був розчавлений",
            "petrified" => "скам'янів",
            _ => "помер",
        }
        .into()
    }

    /// C `outentry`: " in %s", " on level %d", " [max %d]", "[max level %d]".
    pub fn topten_where(
        dungeon: &str,
        level: Option<i32>,
        max: Option<i32>,
        locale: Locale,
    ) -> String {
        let (on, mx) = match locale {
            Locale::En => (" on level", " [max"),
            Locale::Uk => (" на рівні", " [макс"),
        };
        let mut s = match locale {
            Locale::En => format!(" in {dungeon}"),
            Locale::Uk => format!(" в {dungeon}"),
        };
        if let Some(l) = level {
            s.push_str(&format!("{on} {l}"));
        }
        if let Some(m) = max {
            s.push_str(&format!("{mx} {m}]"));
        }
        s
    }

    /// C `outentry`: "[max level %d]" after an escape.
    pub fn topten_max_level(max: i32, locale: Locale) -> String {
        match locale {
            Locale::En => format!("[max level {max}]"),
            Locale::Uk => format!("[макс. рівень {max}]"),
        }
    }

    /// C `dump_everything` and `genl_outrip(0, ...)`: headings by key.
    pub fn dump_heading(key: &str, locale: Locale) -> &'static str {
        match (key, locale) {
            ("inventory", Locale::En) => "Inventory:",
            ("inventory", Locale::Uk) => "Інвентар:",
            ("game_over", Locale::En) => "Game over:",
            ("game_over", Locale::Uk) => "Гру завершено:",
            ("no_vanquished", Locale::En) => "No creatures were vanquished.",
            ("no_vanquished", Locale::Uk) => "Жодної істоти не переможено.",
            (_, Locale::En) => "No species were genocided or became extinct.",
            (_, Locale::Uk) => "Жоден вид не винищено і жоден не вимер.",
        }
    }

    /// C `dump_everything`: the game's dates (yyyy-mm-dd).
    pub fn dump_dates(began: &str, ended: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("Game began {began}, ended {ended}."),
            Locale::Uk => format!("Гру розпочато {began}, завершено {ended}."),
        }
    }
}

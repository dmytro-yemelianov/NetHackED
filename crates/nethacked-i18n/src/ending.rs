//! Texts of the end of the game: the DYWYPI questions and pages (C `end.c
//! disclose`, `insight.c`), the tombstone and summary (`rip.c`, `end.c
//! really_done`) and the score list (`topten.c`). Owned by the agent lane.

use crate::{makeplural, t_item, Locale, Messages};

/// C `plur(n)`.
fn plur(n: i64) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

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

/// C `hacklib.c ordin`: "st", "nd", "rd" or "th".
pub(crate) fn ordin(n: i64) -> &'static str {
    let d = n % 10;
    if d == 0 || d > 3 || n % 100 / 10 == 1 {
        "th"
    } else if d == 1 {
        "st"
    } else if d == 2 {
        "nd"
    } else {
        "rd"
    }
}

/// C `end.c ends[]` ("when you %s") by `game_end_types` index.
fn ends(how: usize, locale: Locale) -> &'static str {
    const EN: [&str; 16] = [
        "died",
        "choked",
        "were poisoned",
        "starved",
        "drowned",
        "burned",
        "dissolved in the lava",
        "were crushed",
        "turned to stone",
        "turned into slime",
        "were genocided",
        "panicked",
        "were tricked",
        "quit",
        "escaped",
        "ascended",
    ];
    const UK: [&str; 16] = [
        "померли",
        "вдавилися",
        "отруїлися",
        "померли з голоду",
        "потонули",
        "згоріли",
        "розчинилися в лаві",
        "були розчавлені",
        "скам'яніли",
        "перетворилися на слиз",
        "були винищені",
        "запанікували",
        "були обдурені",
        "вийшли з гри",
        "втекли",
        "вознеслися",
    ];
    let table = if locale == Locale::Uk { UK } else { EN };
    table.get(how).copied().unwrap_or(table[0])
}

impl Messages {
    /// C `end.c disclose` and `insight.c list_vanquished`, `list_genocided`:
    /// the questions by `disclose` option letter (`i a v g c o`).
    pub fn disclose_question(key: char, locale: Locale) -> &'static str {
        match (key, locale) {
            ('i', Locale::En) => "Do you want your possessions identified?",
            ('i', Locale::Uk) => "Бажаєте розпізнати свої речі?",
            ('a', Locale::En) => "Do you want to see your attributes?",
            ('a', Locale::Uk) => "Бажаєте переглянути свої характеристики?",
            ('v', Locale::En) => "Do you want an account of creatures vanquished?",
            ('v', Locale::Uk) => "Бажаєте переглянути перелік переможених істот?",
            ('g', Locale::En) => "Do you want a list of species genocided?",
            ('g', Locale::Uk) => "Бажаєте переглянути перелік винищених видів?",
            ('c', Locale::En) => "Do you want to see your conduct?",
            ('c', Locale::Uk) => "Бажаєте переглянути свої обітниці?",
            (_, Locale::En) => "Do you want to see the dungeon overview?",
            (_, Locale::Uk) => "Бажаєте переглянути огляд підземелля?",
        }
    }

    /// C `end.c done2`.
    pub fn really_quit(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Really quit without saving?",
            Locale::Uk => "Справді вийти без збереження?",
        }
    }

    /// C `do.c doup` on the first level.
    pub fn no_return(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Beware, there will be no return!  Still climb?",
            Locale::Uk => "Обережно, повернення не буде!  Все одно піднятися?",
        }
    }

    /// The three words carved at the top of C's tombstone (`rip.c rip_txt`).
    pub fn rip_words(locale: Locale) -> [&'static str; 3] {
        match locale {
            Locale::En => ["REST", "IN", "PEACE"],
            Locale::Uk => ["СПОЧИВАЙ", "З", "МИРОМ"],
        }
    }

    /// C `role.c Goodbye`.
    pub fn goodbye(role: &str, locale: Locale) -> &'static str {
        match (role, locale) {
            ("Knight", Locale::En) => "Fare thee well",
            ("Knight", Locale::Uk) => "Бувай здоров",
            ("Samurai", _) => "Sayonara",
            ("Tourist", _) => "Aloha",
            ("Valkyrie", _) => "Farvel",
            (_, Locale::En) => "Goodbye",
            (_, Locale::Uk) => "Прощавай",
        }
    }

    /// C `really_done`: the title after an ascension.
    pub fn demigod(female: bool, locale: Locale) -> &'static str {
        match (female, locale) {
            (true, Locale::En) => "Demigoddess",
            (false, Locale::En) => "Demigod",
            (true, Locale::Uk) => "Напівбогиня",
            (false, Locale::Uk) => "Напівбог",
        }
    }

    /// C `really_done`: "%s %s the %s...".
    pub fn farewell(bye: &str, name: &str, role: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{bye} {name} the {role}..."),
            Locale::Uk => format!("{bye}, {name}, {role}..."),
        }
    }

    /// C `really_done` for an end that is neither an escape nor an
    /// ascension: "You died in X on dungeon level N with P points,".
    /// `level` is `None` where C names no level.
    pub fn ended_in(
        how: usize,
        dungeon: &str,
        level: Option<i32>,
        points: i64,
        locale: Locale,
    ) -> String {
        let verb = ends(how, locale);
        match locale {
            Locale::En => {
                let on = level.map_or(String::new(), |l| format!(" on dungeon level {l}"));
                format!(
                    "You {verb} in {dungeon}{on} with {points} point{},",
                    plur(points)
                )
            }
            Locale::Uk => {
                let on = level.map_or(String::new(), |l| format!(" на рівні {l}"));
                let pts = uk_n(points, "очком", "очками", "очками");
                format!("Ви {verb} в {dungeon}{on} з {pts},")
            }
        }
    }

    /// C `really_done` for an escape or an ascension.
    pub fn escaped_with(ascended: bool, points: i64, locale: Locale) -> String {
        match (ascended, locale) {
            (true, Locale::En) => {
                format!(
                    "You went to your reward with {points} point{},",
                    plur(points)
                )
            }
            (false, Locale::En) => {
                format!(
                    "You escaped from the dungeon with {points} point{},",
                    plur(points)
                )
            }
            (true, Locale::Uk) => format!(
                "Ви отримали свою нагороду з {},",
                uk_n(points, "очком", "очками", "очками")
            ),
            (false, Locale::Uk) => format!(
                "Ви втекли з підземелля з {},",
                uk_n(points, "очком", "очками", "очками")
            ),
        }
    }

    /// C `really_done`: "and %ld piece%s of gold, after %ld move%s.".
    pub fn gold_and_moves(gold: i64, moves: i64, locale: Locale) -> String {
        match locale {
            Locale::En => format!(
                "and {gold} piece{} of gold, after {moves} move{}.",
                plur(gold),
                plur(moves)
            ),
            Locale::Uk => format!(
                "і {} золота, після {}.",
                uk_n(gold, "монетою", "монетами", "монетами"),
                uk_n(moves, "ходу", "ходів", "ходів")
            ),
        }
    }

    /// C `really_done`: "You were level %d with a maximum of %d hit
    /// point%s when you %s.".
    pub fn level_and_hp(level: u32, maxhp: u32, how: usize, locale: Locale) -> String {
        let verb = ends(how, locale);
        let hp = i64::from(maxhp);
        match locale {
            Locale::En => format!(
                "You were level {level} with a maximum of {maxhp} hit point{} when you {verb}.",
                plur(hp)
            ),
            Locale::Uk => format!(
                "Ви мали рівень {level} і максимум {}, коли {verb}.",
                uk_n(hp, "очко здоров'я", "очки здоров'я", "очок здоров'я")
            ),
        }
    }

    /// C `dungeon.lua` names by dungeon number (`svd.dungeons[].dname`).
    pub fn dungeon_name(dnum: i32, locale: Locale) -> &'static str {
        const EN: [&str; 9] = [
            "The Dungeons of Doom",
            "Gehennom",
            "The Gnomish Mines",
            "The Quest",
            "Sokoban",
            "Fort Ludios",
            "Vlad's Tower",
            "The Elemental Planes",
            "The Tutorial",
        ];
        const UK: [&str; 9] = [
            "Підземелля Загибелі",
            "Геєнна",
            "Гном'ячі Копальні",
            "Завдання Героя",
            "Сокобан",
            "Форт Лудіос",
            "Вежа Влада",
            "Стихійні Плани",
            "Навчання",
        ];
        let table = if locale == Locale::Uk { UK } else { EN };
        usize::try_from(dnum)
            .ok()
            .and_then(|i| table.get(i))
            .copied()
            .unwrap_or(table[0])
    }

    /// C `insight.c list_vanquished`: the title and the total.
    pub fn vanquished_title(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Vanquished creatures:",
            Locale::Uk => "Переможені істоти:",
        }
    }

    pub fn vanquished_total(n: i64, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{n} creatures vanquished."),
            Locale::Uk => format!("Переможено {}.", uk_n(n, "істоту", "істоти", "істот")),
        }
    }

    /// C `hacklib.c N_times`: "once", "twice", "thrice" or "N times".
    pub fn n_times(n: i64, locale: Locale) -> String {
        match (n, locale) {
            (1, Locale::En) => "once".into(),
            (2, Locale::En) => "twice".into(),
            (3, Locale::En) => "thrice".into(),
            (_, Locale::En) => format!("{n} times"),
            (_, Locale::Uk) => uk_n(n, "раз", "рази", "разів"),
        }
    }

    /// C `insight.c list_genocided`: the title and the total.
    pub fn genocided_title(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Genocided species:",
            Locale::Uk => "Винищені види:",
        }
    }

    pub fn genocided_total(n: i64, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{n} species genocided."),
            Locale::Uk => format!("Винищено {}.", uk_n(n, "вид", "види", "видів")),
        }
    }

    /// C `insight.c show_conduct` (final, past tense): the title, then the
    /// lines by key.
    pub fn conduct_line(key: &str, locale: Locale) -> &'static str {
        match (key, locale) {
            ("title", Locale::En) => "Voluntary challenges:",
            ("title", Locale::Uk) => "Добровільні обітниці:",
            ("reroll", Locale::En) => " Character rerolling was not enabled.",
            ("reroll", Locale::Uk) => " Повторне створення персонажа було вимкнене.",
            ("food", Locale::En) => " You went without food.",
            ("food", Locale::Uk) => " Ви обходилися без їжі.",
            ("atheist", Locale::En) => " You were an atheist.",
            ("atheist", Locale::Uk) => " Ви були атеїстом.",
            ("pacifist", Locale::En) => " You were a pacifist.",
            ("pacifist", Locale::Uk) => " Ви були пацифістом.",
            ("illiterate", Locale::En) => " You were illiterate.",
            ("illiterate", Locale::Uk) => " Ви були неписьменним.",
            ("genocideless", Locale::En) => " You never genocided any monsters.",
            ("genocideless", Locale::Uk) => " Ви ніколи не винищували чудовиськ.",
            ("polypileless", Locale::En) => " You never polymorphed an object.",
            ("polypileless", Locale::Uk) => " Ви ніколи не перетворювали предметів.",
            ("wishless", Locale::En) => " You used no wishes.",
            ("wishless", Locale::Uk) => " Ви не використали жодного бажання.",
            (_, Locale::En) => " You used at least one wish.",
            (_, Locale::Uk) => " Ви використали щонайменше одне бажання.",
        }
    }

    /// C `show_conduct`: "You genocided %d type%s of monster%s.".
    pub fn genocided_types(n: i64, locale: Locale) -> String {
        match locale {
            Locale::En => format!(" You genocided {n} type{0} of monster{0}.", plur(n)),
            Locale::Uk => format!(" Ви винищили {}.", uk_n(n, "вид", "види", "видів")),
        }
    }

    /// C `really_done`: "%8ld %s (worth %ld %s)," for a valuable carried out
    /// of the dungeon: C `xname` of `count` of it, fully known, its value
    /// and `currency(2L)`. `name` is C's `actualn`; `stone` is C `GemStone`
    /// (" stone" after the name).
    pub fn valuable_worth(
        count: i64,
        name: &str,
        stone: bool,
        worth: i64,
        locale: Locale,
    ) -> String {
        match locale {
            Locale::En => {
                let mut name = name.to_string();
                if stone {
                    name.push_str(" stone");
                }
                if count != 1 {
                    name = makeplural(&name);
                }
                format!("{count:8} {name} (worth {worth} zorkmids),")
            }
            Locale::Uk => format!(
                "{count:8} шт. {} (вартістю {worth} золотих),",
                t_item(name, locale)
            ),
        }
    }

    /// C `really_done`: "%8ld worthless piece%s of colored glass,".
    pub fn glass_pieces(count: i64, locale: Locale) -> String {
        match locale {
            Locale::En => format!("{count:8} worthless piece{} of colored glass,", plur(count)),
            Locale::Uk => format!("{count:8} шт. нікчемного кольорового скла,"),
        }
    }
}

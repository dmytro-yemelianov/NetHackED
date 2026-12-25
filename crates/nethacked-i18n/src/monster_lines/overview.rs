//! The dungeon overview (M6b V1): what the hero knows of each level, the
//! names she gives them, and what `print_dungeon` lists for a wizard.

use nethacked_types::Locale;

use crate::grammar::just_an;
use crate::{an, capitalize_first, Messages};

mod list;
mod names;

pub use list::{BranchWay, DungeonSpan, EntranceAt};
pub use names::{AskName, LevelPlace};

/// C `PREFIX` of `print_mapseen`: two tabs of three spaces.
const PREFIX: &str = "      ";

/// What C's `mapseen.feat` counts, 0 to 3 each, for the overview's line of
/// features.
#[derive(Debug, Clone, Copy, Default)]
pub struct OverviewFeatures<'a> {
    pub nshop: u8,
    /// C `shop_string`: the kind of the only shop, by C's English name.
    pub shop: &'a str,
    pub ntemple: u8,
    pub naltar: u8,
    /// The hero's god if all the altars are his.
    pub god: Option<&'a str>,
    pub nthrone: u8,
    pub nfount: u8,
    pub nsink: u8,
    pub ngrave: u8,
    pub ntree: u8,
}

/// How C's "<- You %s here." tells of the hero's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HereMark {
    Are,
    LeftFrom,
    Were,
}

/// The note C adds to a special level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverviewNote<'a> {
    Oracle,
    Sokoban {
        solved: bool,
    },
    BigRoom,
    Rogue,
    QuestHome {
        no_way_back: bool,
    },
    QuestCompleted(&'a str),
    QuestGiven(&'a str),
    Ludios,
    /// With the tune of its drawbridge, if she has heard it: its notes when
    /// she knows them.
    Castle(Option<Option<&'a str>>),
    Valley,
    Gateway,
    Sanctum,
    /// The quest's entrance, once the leader has called.
    Summoned(&'a str),
}

/// What joins the level to another dungeon (C `br_string2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverviewWay {
    Portal { sealed: bool },
    Connection,
    OneWay { up: bool },
    Stairs { up: bool },
}

/// C `seen_string` and `plur`: "a fountain", "some fountains", "many fountains".
fn seen(n: u8, en: &str, uk: (&str, &str), locale: Locale) -> String {
    match (locale, n) {
        (Locale::En, 1) => format!("{} {en}", just_an(en).trim_end()),
        (Locale::En, 2) => format!("some {en}s"),
        (Locale::En, _) => format!("many {en}s"),
        (Locale::Uk, 1) => uk.0.to_owned(),
        (Locale::Uk, 2) => format!("кілька {}", uk.1),
        (Locale::Uk, _) => format!("багато {}", uk.1),
    }
}

/// A shop by the name of C's `shtypes[]` (`annotation`, or `name`).
fn shop_uk(shop: &str) -> &str {
    match shop {
        "untended shop" => "крамниця без нагляду",
        "general store" => "крамниця всякої всячини",
        "armor shop" => "крамниця обладунків",
        "scroll shop" => "крамниця сувоїв",
        "potion shop" => "крамниця зілля",
        "weapon shop" => "крамниця зброї",
        "food shop" => "крамниця їжі",
        "ring shop" => "крамниця перснів",
        "wand shop" => "крамниця жезлів",
        "tool shop" => "крамниця знарядь",
        "bookstore" => "книгарня",
        "vegetarian food shop" => "крамниця вегетаріанської їжі",
        "lighting shop" => "крамниця світильників",
        _ => "крамниця?",
    }
}

impl Messages {
    /// C `print_mapseen`: the heading of a dungeon, "%s:" alone (`levels`
    /// `None`), "%s: levels %d to %d", or "%d up to %d" in one that builds up.
    pub fn overview_dungeon(
        dungeon: &str,
        levels: Option<(i32, i32)>,
        up: bool,
        locale: Locale,
    ) -> String {
        match (levels, up, locale) {
            (None, ..) => format!("{dungeon}:"),
            (Some((from, to)), false, Locale::En) => format!("{dungeon}: levels {from} to {to}"),
            (Some((from, to)), true, Locale::En) => format!("{dungeon}: levels {from} up to {to}"),
            (Some((from, to)), false, Locale::Uk) => {
                format!("{dungeon}: рівні від {from} до {to}")
            }
            (Some((from, to)), true, Locale::Uk) => {
                format!("{dungeon}: рівні від {from} вгору до {to}")
            }
        }
    }

    /// C `print_mapseen`: "Level %d:", or the endgame level's own name.
    pub fn overview_level(level: i32, plane: bool, locale: Locale) -> String {
        match (plane, locale) {
            (true, _) => format!("{}:", Messages::endgame_level_name(level, locale)),
            (false, Locale::En) => format!("Level {level}:"),
            (false, Locale::Uk) => format!("Рівень {level}:"),
        }
    }

    /// C `print_mapseen`: " <- You %s here."
    pub fn overview_here(mark: HereMark, locale: Locale) -> &'static str {
        match (mark, locale) {
            (HereMark::Are, Locale::En) => " <- You are here.",
            (HereMark::LeftFrom, Locale::En) => " <- You left from here.",
            (HereMark::Were, Locale::En) => " <- You were here.",
            (HereMark::Are, Locale::Uk) => " <- Ви тут.",
            (HereMark::LeftFrom, Locale::Uk) => " <- Звідси ви пішли.",
            (HereMark::Were, Locale::Uk) => " <- Тут ви були.",
        }
    }

    /// C `print_mapseen`: the shops, altars and furniture she knows of, as
    /// one sentence.
    pub fn overview_features(f: &OverviewFeatures<'_>, locale: Locale) -> String {
        let en = locale == Locale::En;
        let mut parts = Vec::new();
        match f.nshop {
            0 => {}
            1 if en => parts.push(an(f.shop)),
            1 => parts.push(shop_uk(f.shop).to_owned()),
            n => parts.push(seen(n, "shop", ("крамниця", "крамниць"), locale)),
        }
        let temple = |n| seen(n, "temple", ("храм", "храмів"), locale);
        let altar = |n| seen(n, "altar", ("вівтар", "вівтарів"), locale);
        let holy = match (f.ntemple, f.naltar) {
            (0, 0) => None,
            (t, 0) => Some(temple(t)),
            (0, a) => Some(altar(a)),
            (t, a) if en => Some(format!("{} and {}", temple(t), altar(a))),
            (t, a) => Some(format!("{} і {}", temple(t), altar(a))),
        };
        parts.extend(holy.map(|holy| match f.god {
            Some(god) if en => format!("{holy} to {god}"),
            Some(god) => format!("{holy} (бог: {god})"),
            None => holy,
        }));
        let furniture = [
            (f.nthrone, "throne", ("трон", "тронів")),
            (f.nfount, "fountain", ("фонтан", "фонтанів")),
            (f.nsink, "sink", ("раковина", "раковин")),
            (f.ngrave, "grave", ("могила", "могил")),
            (f.ntree, "tree", ("дерево", "дерев")),
        ];
        let there = furniture.into_iter().filter(|(n, ..)| *n > 0);
        parts.extend(there.map(|(n, name, uk)| seen(n, name, uk, locale)));
        format!("{PREFIX}{}.", capitalize_first(&parts.join(", ")))
    }

    /// C `print_mapseen`: the note of a special level.
    pub fn overview_note(note: OverviewNote<'_>, locale: Locale) -> String {
        use OverviewNote as N;
        let en = locale == Locale::En;
        let pick = |e: &str, u: &str| if en { e.to_owned() } else { u.to_owned() };
        let text = match note {
            N::Oracle => pick("Oracle of Delphi", "Дельфійський Оракул"),
            N::Sokoban { solved: true } => pick("Solved", "Розв'язано"),
            N::Sokoban { solved: false } => pick("Unsolved", "Не розв'язано"),
            N::BigRoom => pick("A very big room", "Дуже велика кімната"),
            N::Rogue => pick("A primitive area", "Примітивна місцина"),
            N::QuestHome { no_way_back: false } => pick("Home", "Домівка"),
            N::QuestHome { no_way_back: true } => {
                pick("Home (no way back...)", "Домівка (вороття немає...)")
            }
            N::QuestCompleted(who) if en => format!("Completed quest for {who}"),
            N::QuestCompleted(who) => format!("Завдання виконано (провідник: {who})"),
            N::QuestGiven(who) if en => format!("Given quest by {who}"),
            N::QuestGiven(who) => format!("Завдання отримано (провідник: {who})"),
            N::Ludios => pick("Fort Ludios", "Форт Лудіос"),
            N::Castle(None) => pick("The castle", "Замок"),
            N::Castle(Some(None)) => pick(
                "The castle (play 5-note tune to open or close drawbridge)",
                "Замок (мелодія з 5 нот відчиняє й зачиняє звідний міст)",
            ),
            N::Castle(Some(Some(tune))) if en => {
                format!("The castle (play notes \"{tune}\" to open or close drawbridge)")
            }
            N::Castle(Some(Some(tune))) => {
                format!("Замок (ноти \"{tune}\" відчиняють і зачиняють звідний міст)")
            }
            N::Valley => pick("Valley of the Dead", "Долина Мертвих"),
            N::Gateway => pick("Gateway to Moloch's Sanctum", "Брама до Святилища Молоха"),
            N::Sanctum => pick("Moloch's Sanctum", "Святилище Молоха"),
            N::Summoned(who) if en => format!("Summoned by {who}"),
            N::Summoned(who) => format!("Вас кличе провідник: {who}"),
        };
        format!("{PREFIX}{text}.")
    }

    /// C `print_mapseen`: the way to another dungeon, with the level it leads
    /// to if it goes up.
    pub fn overview_branch(
        way: OverviewWay,
        dungeon: &str,
        level: Option<i32>,
        locale: Locale,
    ) -> String {
        use OverviewWay as W;
        let (en, uk) = match way {
            W::Portal { sealed: false } => ("Portal", "Портал"),
            W::Portal { sealed: true } => ("Sealed portal", "Запечатаний портал"),
            W::Connection => ("Connection", "Сполучення"),
            W::OneWay { up: true } => ("One way stairs up", "Сходи вгору в один бік"),
            W::OneWay { up: false } => ("One way stairs down", "Сходи вниз в один бік"),
            W::Stairs { up: true } => ("Stairs up", "Сходи вгору"),
            W::Stairs { up: false } => ("Stairs down", "Сходи вниз"),
        };
        let (way, at) = match locale {
            Locale::En => (format!("{en} to {dungeon}"), "level"),
            Locale::Uk => (format!("{uk}: {dungeon}"), "рівень"),
        };
        let level = level.map_or(String::new(), |n| format!(", {at} {n}"));
        format!("{PREFIX}{way}{level}.")
    }

    /// C `print_mapseen`: "Final resting place for".
    pub fn overview_resting_place(locale: Locale) -> String {
        match locale {
            Locale::En => format!("{PREFIX}Final resting place for"),
            Locale::Uk => format!("{PREFIX}Місце останнього спочинку:"),
        }
    }

    /// C `print_mapseen`: one who rests there, `None` for the hero herself,
    /// and `more` after them.
    pub fn overview_rests(who: Option<&str>, how: &str, more: bool, locale: Locale) -> String {
        let end = if more { ',' } else { '.' };
        let who = who.unwrap_or(match locale {
            Locale::En => "you",
            Locale::Uk => "ви",
        });
        format!("{PREFIX}   {who}, {how}{end}")
    }

    /// C `formatkiller`: ", while %s", `why` being C's `gm.multi_reason`.
    pub fn while_helpless(why: &str, locale: Locale) -> String {
        if locale == Locale::En {
            return format!(", while {why}");
        }
        let uk = match why {
            "attempting to cheat Death" => "під час спроби обдурити Смерть",
            "being toyed with by Fate" => "поки вами бавилася Доля",
            "fainted from lack of food" => "у голодній непритомності",
            "sleeping" => "уві сні",
            "fumbling" => "незграбно спіткнувшись",
            "dressing up" => "під час одягання",
            "disrobing" => "під час роздягання",
            "reading a book" => "під час читання книги",
            "taking off clothes" => "знімаючи одяг",
            "moving through the air" => "під час польоту",
            "getting stoned" => "кам'яніючи",
            "fainted" => "у непритомності",
            "scared by rattling" => "заціпенівши від торохтіння",
            "stuck in a spider web" => "застрягши в павутині",
            // the paralyses, whose monster C names in English
            _ => "не маючи змоги поворухнутися",
        };
        format!(", {uk}")
    }
}

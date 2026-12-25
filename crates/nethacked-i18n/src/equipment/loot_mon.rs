//! What C pickup.c says and asks when the hero loots towards a direction
//! (`doloot_core`), or puts her gold down in confusion (`reverse_loot`).

use nethacked_types::Locale;

use crate::Messages;

/// `doloot_core` after its direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootAt<'a> {
    /// The name of the ceiling.
    Ceiling(&'a str),
    /// `other`: she was asked of a saddle there; `mon_nam`.
    InTheWay {
        other: bool,
        who: &'a str,
    },
    NotAtContainer,
    Nothing {
        other: bool,
        here: bool,
    },
}

/// `reverse_loot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootBack {
    LootHere,
    Debt,
    Exchequer,
}

impl Messages {
    /// C `get_adjacent_loc("Loot in what direction?", "Invalid loot location")`.
    pub fn loot_where(locale: Locale) -> [&'static str; 2] {
        match locale {
            Locale::En => ["Loot in what direction?", "Invalid loot location"],
            Locale::Uk => ["У якому напрямку обшукати?", "Там нема чого обшукувати"],
        }
    }

    pub fn loot_at(line: LootAt, locale: Locale) -> String {
        let en = locale == Locale::En;
        match line {
            LootAt::Ceiling(what) if en => {
                format!("You don't find anything to loot on the {what}.")
            }
            LootAt::Ceiling(_) => "Угорі вам нема чого взяти.".into(),
            LootAt::InTheWay { other, who } if en => {
                let other = if other { "else " } else { "" };
                format!("You can't loot anything {other}there with {who} in the way.")
            }
            LootAt::InTheWay { other, who } => {
                let other = if other { "більше " } else { "" };
                format!("Ви {other}нічого там не візьмете: дорогу заступає {who}.")
            }
            LootAt::NotAtContainer if en => "You have to be at a container to loot it.".into(),
            LootAt::NotAtContainer => "Щоб обшукати вмістище, треба стояти біля нього.".into(),
            LootAt::Nothing { other, here } if en => {
                let other = if other { "else " } else { "" };
                let place = if here { "here" } else { "there" };
                format!("You don't find anything {other}{place} to loot.")
            }
            LootAt::Nothing { other, here } => {
                let other = if other { "більше " } else { "" };
                let place = if here { "тут" } else { "там" };
                format!("Ви {other}не знаходите {place} нічого, що можна взяти.")
            }
        }
    }

    /// `prinv`'s prefix for what a confused hero finds in her own pack.
    pub fn you_find_old_loot(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You find old loot:",
            Locale::Uk => "Ви знаходите стару здобич:",
        }
    }

    pub fn loot_back(line: LootBack, locale: Locale) -> &'static str {
        match (line, locale) {
            (LootBack::LootHere, Locale::En) => "Ok, now there is loot here.",
            (LootBack::LootHere, Locale::Uk) => "Гаразд, тепер тут є що взяти.",
            (LootBack::Debt, Locale::En) => "Thank you for your contribution to reduce the debt.",
            (LootBack::Debt, Locale::Uk) => "Дякуємо за ваш внесок у зменшення боргу.",
            (LootBack::Exchequer, Locale::En) => "The exchequer accepts your contribution.",
            (LootBack::Exchequer, Locale::Uk) => "Скарбниця приймає ваш внесок.",
        }
    }
}

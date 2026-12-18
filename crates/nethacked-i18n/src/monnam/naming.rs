//! The lines of naming a monster (C do_name.c `do_mgivenname`, `alreadynamed`).
//! `who` is the monster's name as C's `distant_monnam` gives it.

use nethacked_types::Locale;

use super::Sex;
use crate::{capitalize_first, Messages};

impl Messages {
    /// `do_mgivenname` while hallucinating (do_name.c:208).
    pub fn never_recognize_it(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "You would never recognize it anyway.",
            Locale::Uk => "Ви все одно ніколи б його не впізнали.",
        }
    }

    /// `do_mgivenname` of the hero herself (do_name.c:222); `looks` is C's
    /// `beautiful()`.
    pub fn creature_cannot_be_renamed(looks: &str, name: &str, locale: Locale) -> String {
        match locale {
            Locale::En => {
                format!("This {looks} creature is called {name} and cannot be renamed.")
            }
            Locale::Uk => {
                let looks = looks_uk(looks);
                format!("Це {looks} створіння звуть {name}, і перейменувати його не можна.")
            }
        }
    }

    /// `do_mgivenname` of a square without a monster the hero can make out
    /// (do_name.c:246).
    pub fn no_monster_there(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "I see no monster there.",
            Locale::Uk => "Там не видно жодного монстра.",
        }
    }

    /// The row of `docallcmd`'s menu that names a monster (do_name.c:525).
    pub fn name_a_monster(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "a monster",
            Locale::Uk => "монстра",
        }
    }

    /// `do_mgivenname`'s goal (do_name.c:213) in `getpos`'s line
    /// (getpos.c:861).
    pub fn move_cursor_to_monster(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Move cursor to the monster you want to name:",
            Locale::Uk => "Наведіть курсор на монстра, якого хочете назвати:",
        }
    }

    /// `do_mgivenname`'s question (do_name.c:250).
    pub fn name_monster(who: &str, locale: Locale) -> String {
        match locale {
            Locale::En => format!("What do you want to call {who}?"),
            Locale::Uk => format!("Яке ім'я дати: {who}?"),
        }
    }

    /// `do_mgivenname` of a unique monster (do_name.c:267).
    pub fn dislikes_being_called_names(who: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} doesn't like being called names!"),
            Locale::Uk => format!("{who} не любить, коли обзиваються!"),
        }
    }

    /// `do_mgivenname` of a priest, a minion, a ghost or a shopkeeper who
    /// cannot answer (do_name.c:278).
    pub fn will_not_accept_the_name(who: &str, name: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} will not accept the name {name}."),
            Locale::Uk => format!("{who} не приймає імені {name}."),
        }
    }

    /// `alreadynamed` of an empty name (do_name.c:166): it keeps `its` name,
    /// or its title.
    pub fn would_rather_keep(who: &str, its: Sex, title: bool, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => {
                let what = if title { "title" } else { "name" };
                format!(
                    "{who} would rather keep {} existing {what}.",
                    its.his(locale)
                )
            }
            Locale::Uk if title => format!("{who} воліє зберегти наявний титул."),
            Locale::Uk => format!("{who} воліє зберегти наявне ім'я."),
        }
    }

    /// `alreadynamed` of a name much like the one it has (do_name.c:184);
    /// `it` is nothing for a Rider, whose pronoun C avoids (do_name.c:182).
    pub fn is_already_called(who: &str, it: Option<Sex>, locale: Locale) -> String {
        match (locale, it) {
            (Locale::En, None) => format!("{} is already called that.", capitalize_first(who)),
            (Locale::En, Some(it)) => {
                format!(
                    "{} is already called {who}.",
                    capitalize_first(it.he(locale))
                )
            }
            (Locale::Uk, None) => format!("{}: це ім'я вже має.", capitalize_first(who)),
            (Locale::Uk, Some(it)) => {
                format!(
                    "{} вже має це ім'я: {who}.",
                    capitalize_first(it.he(locale))
                )
            }
        }
    }

    /// `alreadynamed` of Juiblex called "Jubilex" (do_name.c:191).
    pub fn dislikes_being_called(who: &str, name: &str, locale: Locale) -> String {
        let who = capitalize_first(who);
        match locale {
            Locale::En => format!("{who} doesn't like being called {name}."),
            Locale::Uk => format!("{who} не любить імені {name}."),
        }
    }
}

/// C `beautiful()`'s words (apply.c:997).
fn looks_uk(looks: &str) -> &str {
    match looks {
        "sublime" => "незрівнянне",
        "splendorous" => "пишне",
        "beautiful" => "прекрасне",
        "handsome" => "вродливе",
        "winsome" => "чарівне",
        "amiable" => "приємне",
        "cute" => "миле",
        "plain" => "непоказне",
        "homely" => "простацьке",
        "ugly" => "потворне",
        "hideous" => "огидне",
        other => other,
    }
}

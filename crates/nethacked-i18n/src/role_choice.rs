//! The words of the choice of a character: C role.c `build_plselection_prompt`,
//! `genl_player_setup`, `role_menu_extra`, `plsel_startmenu` and `role_selection_prolog`.

use nethacked_data::choice::Pick;
use nethacked_data::choice_ok::{align_adj, gender_adj, stats_of, Parts};
use nethacked_data::role_tables::race_stats;
use nethacked_data::{Gender, RaceId, RoleId};
use nethacked_types::{Alignment, Locale};

use crate::grammar::{an, s_suffix};
use crate::{t, Messages, ALL_KEYS};

/// The four things to choose, in C's order (`RS_ROLE`..`RS_ALGNMNT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Facet {
    Role,
    Race,
    Gender,
    Alignment,
}

/// What forces a facet, so that a menu does not offer it (C `constrainer`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forced {
    /// By the filter: no other is left.
    ByFilter(Facet),
    RoleRace(RaceId),
    RoleGender(Gender),
    RoleAlign(Alignment),
    RaceAlign(Alignment),
}

/// The words of "Shall I pick ... for you?": what is known of her and what is asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PickPrompt {
    /// "your", not "a".
    pub yours: bool,
    /// The known parts that are named.
    pub named: Parts,
    /// The race goes by its noun ("gnome"), for want of a role after it.
    pub noun: bool,
    /// The gender that the role's name tells; both names while it is open.
    pub called: Pick<Gender>,
    /// "character" for want of a role and a race.
    pub character: bool,
    /// What is asked for, in C's order: race, role, gender, alignment.
    pub open: Vec<Facet>,
}

/// The parts of a hero in a menu's head: C `<role>`, `<race>`, ... for an open one.
fn or_open(name: Option<String>, open: &str) -> String {
    name.unwrap_or_else(|| format!("<{open}>"))
}

fn gender_word(gender: Gender, locale: Locale) -> &'static str {
    match (locale, gender) {
        (Locale::En, _) => gender_adj(gender),
        (Locale::Uk, Gender::Female) => "жінка",
        (Locale::Uk, _) => "чоловік",
    }
}

fn align_word(align: Alignment, locale: Locale) -> &'static str {
    match (locale, align) {
        (Locale::En, _) => align_adj(align),
        (Locale::Uk, Alignment::Lawful) => "законний світогляд",
        (Locale::Uk, Alignment::Neutral) => "нейтральний світогляд",
        (Locale::Uk, _) => "хаотичний світогляд",
    }
}

fn race_word(race: RaceId, locale: Locale) -> &'static str {
    match (locale, race) {
        (Locale::En, _) => race_stats(race).noun,
        (Locale::Uk, RaceId::Human) => "людина",
        (Locale::Uk, RaceId::Elf) => "ельф",
        (Locale::Uk, RaceId::Dwarf) => "дворф",
        (Locale::Uk, RaceId::Gnome) => "гном",
        (Locale::Uk, RaceId::Orc) => "орк",
    }
}

fn facet_word(facet: Facet, locale: Locale) -> &'static str {
    match (locale, facet) {
        (Locale::En, Facet::Role) => "role",
        (Locale::En, Facet::Race) => "race",
        (Locale::En, Facet::Gender) => "gender",
        (Locale::En, Facet::Alignment) => "alignment",
        (Locale::Uk, Facet::Role) => "роль",
        (Locale::Uk, Facet::Race) => "расу",
        (Locale::Uk, Facet::Gender) => "стать",
        (Locale::Uk, Facet::Alignment) => "світогляд",
    }
}

/// `words` joined as C's `promptsep` does: "race, role and gender".
// C: role.c promptsep
fn listed(words: &[&str], and: &str) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_string(),
        [most @ .., last] => format!("{} {and} {last}", most.join(", ")),
    }
}

/// The localized role name; a role with no `role.<name>` key keeps its name.
pub fn role_title(role: &str, locale: Locale) -> String {
    // C spells it "Archeologist"
    let key = format!("role.{}", role.to_lowercase().replace("archeo", "archaeo"));
    ALL_KEYS
        .iter()
        .find(|k| **k == key)
        .map_or_else(|| role.to_string(), |k| t(k, locale).to_string())
}

impl Messages {
    /// A role by its name for a hero of `gend`; both names while that is open.
    // C: role.c setup_rolemenu
    pub fn role_name(role: RoleId, gend: Pick<Gender>, locale: Locale) -> String {
        let stats = stats_of(role);
        match (locale, stats.name_female, gend) {
            (Locale::Uk, ..) => role_title(&format!("{role:?}"), locale),
            (_, Some(female), Pick::Is(Gender::Female)) => female.to_string(),
            (_, Some(female), Pick::None) => format!("{}/{female}", stats.name),
            _ => stats.name.to_string(),
        }
    }

    /// "Shall I pick your human Wizard's gender and alignment for you? [ynaq]"
    // C: role.c build_plselection_prompt, root_plselection_prompt
    pub fn shall_i_pick(p: &PickPrompt, locale: Locale) -> String {
        let open: Vec<&str> = p.open.iter().map(|f| facet_word(*f, locale)).collect();
        if locale == Locale::Uk {
            return format!("Обрати за вас {}? [ynaq]", listed(&open, "і"));
        }
        let mut words = Vec::new();
        words.extend(p.named.align.map(|a| align_word(a, locale).to_string()));
        words.extend(p.named.gend.map(|g| gender_word(g, locale).to_string()));
        words.extend(p.named.race.map(|r| {
            let race = race_stats(r);
            let word = if p.noun { race.noun } else { race.adjective };
            word.to_string()
        }));
        let role = p.named.role;
        words.extend(role.map(|r| Messages::role_name(r, p.called, locale)));
        words.extend(p.character.then(|| "character".to_string()));
        let article = if p.yours { "your" } else { "a" };
        let whose = format!("Shall I pick {article} {}", words.join(" "));
        let whose = s_suffix(&whose.replacen("pick a character", "pick character", 1));
        // C keeps the halves of "priest/priestess" together
        let more = whose.to_lowercase().ends_with("priest/priestess'");
        let s = if more { "s" } else { "" };
        let open = match open.is_empty() {
            true => String::new(),
            false => format!(" {}", listed(&open, "and")),
        };
        format!("{whose}{s}{open} for you? [ynaq]")
    }

    /// The head of a menu: what is picked so far, or, with everything, the whole character.
    // C: role.c plsel_startmenu
    pub fn plsel_head(name: &str, p: &Parts, locale: Locale) -> String {
        let gend = p.gend.map_or(Pick::Random, Pick::Is);
        let role = p.role.map(|r| Messages::role_name(r, gend, locale));
        let gender = p.gend.map(|g| gender_word(g, locale).to_string());
        let align = p.align.map(|a| align_word(a, locale).to_string());
        if let (false, Some(role), Some(race), Some(gender), Some(align)) =
            (name.is_empty(), &role, p.race, &gender, &align)
        {
            // C's "%.20s" of the name
            let name: String = name.chars().take(20).collect();
            return match locale {
                Locale::En => {
                    let race = race_stats(race).adjective;
                    format!("{name} the {align} {gender} {race} {role}")
                }
                Locale::Uk => {
                    let race = race_word(race, locale);
                    format!("{name}: {role}, {race}, {gender}, {align}")
                }
            };
        }
        let race = p.race.map(|r| race_word(r, locale).to_string());
        let open = match locale {
            Locale::En => ["role", "race", "gender", "alignment"],
            Locale::Uk => ["роль", "раса", "стать", "світогляд"],
        };
        [
            or_open(role, open[0]),
            or_open(race, open[1]),
            or_open(gender, open[2]),
            or_open(align, open[3]),
        ]
        .join(" ")
    }

    /// The row of a role in the menu: "a Caveman/Cavewoman".
    // C: role.c setup_rolemenu
    pub fn role_row(role: RoleId, gend: Pick<Gender>, locale: Locale) -> String {
        let name = Messages::role_name(role, gend, locale);
        match locale {
            Locale::En => an(&name),
            Locale::Uk => name,
        }
    }

    // C: role.c setup_racemenu
    pub fn race_row(race: RaceId, locale: Locale) -> &'static str {
        race_word(race, locale)
    }

    // C: role.c setup_gendmenu
    pub fn gender_row(gender: Gender, locale: Locale) -> &'static str {
        gender_word(gender, locale)
    }

    // C: role.c setup_algnmenu
    pub fn align_row(align: Alignment, locale: Locale) -> &'static str {
        align_word(align, locale)
    }

    /// "Pick another race first", which leaves this menu for that one.
    // C: role.c role_menu_extra
    pub fn pick_first(facet: Facet, another: bool, locale: Locale) -> String {
        let what = facet_word(facet, locale);
        match locale {
            Locale::En => format!("Pick{} {what} first", if another { " another" } else { "" }),
            Locale::Uk => {
                let again = if another { "іншу" } else { "" };
                match (facet, another) {
                    (_, false) => format!("Спершу обрати {what}"),
                    (Facet::Alignment, true) => format!("Спершу обрати інший {what}"),
                    _ => format!("Спершу обрати {again} {what}"),
                }
            }
        }
    }

    /// "    role forces human": C fakes a greyed-out row.
    // C: role.c role_menu_extra
    pub fn facet_forced(by: Forced, locale: Locale) -> String {
        let race = |r| race_word(r, locale);
        let (what, forced) = match (locale, by) {
            (Locale::En, Forced::ByFilter(f)) => ("filter forces", facet_word(f, locale)),
            (Locale::En, Forced::RoleRace(r)) => ("role forces", race(r)),
            (Locale::En, Forced::RoleGender(g)) => ("role forces", gender_word(g, locale)),
            (Locale::En, Forced::RoleAlign(a)) => ("role forces", align_word(a, locale)),
            (Locale::En, Forced::RaceAlign(a)) => ("race forces", align_word(a, locale)),
            (Locale::Uk, Forced::ByFilter(f)) => ("фільтр визначає", facet_word(f, locale)),
            (Locale::Uk, Forced::RoleRace(r)) => ("роль визначає:", race(r)),
            (Locale::Uk, Forced::RoleGender(g)) => ("роль визначає:", gender_word(g, locale)),
            (Locale::Uk, Forced::RoleAlign(a)) => ("роль визначає:", align_word(a, locale)),
            (Locale::Uk, Forced::RaceAlign(a)) => ("раса визначає:", align_word(a, locale)),
        };
        format!("    {what} {forced}")
    }

    // C: role.c role_menu_extra
    pub fn set_filtering(reset: bool, locale: Locale) -> &'static str {
        match (locale, reset) {
            (Locale::En, false) => "Set role/race/&c filtering",
            (Locale::En, true) => "Reset role/race/&c filtering",
            (Locale::Uk, false) => "Відфільтрувати ролі, раси тощо",
            (Locale::Uk, true) => "Змінити фільтр ролей, рас тощо",
        }
    }

    // C: role.c role_menu_extra
    pub fn choice_random(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Random",
            Locale::Uk => "Навмання",
        }
    }

    // C: role.c role_menu_extra, genl_player_setup
    pub fn choice_quit(locale: Locale) -> &'static str {
        match locale {
            Locale::En => "Quit",
            Locale::Uk => "Вийти",
        }
    }

    /// The question under a menu of `facet`.
    // C: role.c genl_player_setup
    pub fn pick_a(facet: Facet, locale: Locale) -> &'static str {
        match (locale, facet) {
            (Locale::En, Facet::Role) => "Pick a role or profession",
            (Locale::En, Facet::Race) => "Pick a race or species",
            (Locale::En, Facet::Gender) => "Pick a gender or sex",
            (Locale::En, Facet::Alignment) => "Pick an alignment or creed",
            (Locale::Uk, Facet::Role) => "Оберіть роль або фах",
            (Locale::Uk, Facet::Race) => "Оберіть расу або вид",
            (Locale::Uk, Facet::Gender) => "Оберіть стать",
            (Locale::Uk, Facet::Alignment) => "Оберіть світогляд або віру",
        }
    }

    // C: role.c reset_role_filtering
    pub fn unacceptable(facet: Facet, locale: Locale) -> &'static str {
        match (locale, facet) {
            (Locale::En, Facet::Role) => "Unacceptable roles",
            (Locale::En, Facet::Race) => "Unacceptable races",
            (Locale::En, Facet::Gender) => "Unacceptable genders",
            (Locale::En, Facet::Alignment) => "Unacceptable alignments",
            (Locale::Uk, Facet::Role) => "Небажані ролі",
            (Locale::Uk, Facet::Race) => "Небажані раси",
            (Locale::Uk, Facet::Gender) => "Небажані статі",
            (Locale::Uk, Facet::Alignment) => "Небажані світогляди",
        }
    }

    // C: role.c reset_role_filtering
    pub fn pick_all_that_apply(got: bool, locale: Locale) -> &'static str {
        match (locale, got) {
            (Locale::En, false) => "Pick all that apply",
            (Locale::En, true) => "Pick all that apply and/or unpick any that no longer apply",
            (Locale::Uk, false) => "Оберіть усе, що підходить",
            (Locale::Uk, true) => "Оберіть усе, що підходить, і зніміть те, що більше не підходить",
        }
    }

    /// What C says when the other picks leave nothing to draw and it draws all the same.
    // C: role.c genl_player_setup
    pub fn incompatible(facet: Facet, locale: Locale) -> &'static str {
        match (facet, locale) {
            (Facet::Role, Locale::En) => "Incompatible role!",
            (Facet::Race, Locale::En) => "Incompatible race!",
            (Facet::Gender, Locale::En) => "Incompatible gender!",
            (Facet::Alignment, Locale::En) => "Incompatible alignment!",
            (Facet::Role, Locale::Uk) => "Несумісна роль!",
            (Facet::Race, Locale::Uk) => "Несумісна раса!",
            (Facet::Gender, Locale::Uk) => "Несумісна стать!",
            (Facet::Alignment, Locale::Uk) => "Несумісний світогляд!",
        }
    }

    /// The menu of the last question: its prompt and the first two rows.
    // C: role.c genl_player_setup
    pub fn is_this_ok(locale: Locale) -> [&'static str; 3] {
        match locale {
            Locale::En => [
                "Is this ok? [ynq]",
                "Yes; start game",
                "No; choose role again",
            ],
            Locale::Uk => [
                "Усе гаразд? [ynq]",
                "Так; почати гру",
                "Ні; обрати роль знову",
            ],
        }
    }

    /// The five lines of what is chosen so far; `now` is chosen next, and a role or a race that
    /// leaves no choice shows what it forces.
    // C: role.c role_selection_prolog
    pub fn role_selection_prolog(
        name: &str,
        picks: (Pick<RoleId>, Pick<RaceId>, Pick<Gender>, Pick<Alignment>),
        now: Option<Facet>,
        locale: Locale,
    ) -> [String; 5] {
        let (role, race, gend, align) = picks;
        let words = match locale {
            Locale::En => [" choosing now", " not yet specified", " random"],
            Locale::Uk => [" обирається", " ще не вказано", " навмання"],
        };
        let state = |facet, open: Pick<String>| match open {
            _ if now == Some(facet) => words[0].to_string(),
            Pick::None => words[1].to_string(),
            Pick::Random => words[2].to_string(),
            Pick::Is(word) => word,
        };
        let labels = match locale {
            Locale::En => ["name:", "role:", "race:", "gender:", "alignment:"],
            Locale::Uk => ["ім'я:", "роль:", "раса:", "стать:", "світогляд:"],
        };
        // a random gender leaves both names of the role, as an open one does
        let of = if gend.is().is_some() {
            gend
        } else {
            Pick::None
        };
        let role = as_word(role, |r| Messages::role_name(r, of, locale));
        let race = as_word(race, |r| race_word(r, locale).into());
        let gend = as_word(gend, |g| gender_word(g, locale).into());
        let align = as_word(align, |a| align_word(a, locale).into());
        let name = if name.is_empty() { words[1] } else { name };
        let texts = [
            name.to_string(),
            state(Facet::Role, role),
            state(Facet::Race, race),
            state(Facet::Gender, gend),
            state(Facet::Alignment, align),
        ];
        let mut lines = labels.into_iter().zip(texts);
        std::array::from_fn(|_| {
            let (label, text) = lines.next().expect("five of each");
            format!("{label:>12} {text}")
        })
    }
}

fn as_word<T>(pick: Pick<T>, word: impl Fn(T) -> String) -> Pick<String> {
    match pick {
        Pick::None => Pick::None,
        Pick::Random => Pick::Random,
        Pick::Is(x) => Pick::Is(word(x)),
    }
}

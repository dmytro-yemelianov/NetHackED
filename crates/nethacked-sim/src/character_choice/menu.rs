//! The menus of the choice: their rows, their heads and what a row picks (role.c).

use nethacked_data::choice::Pick;
use nethacked_data::choice_ok::{
    align_adj, gender_adj, stats_of, Parts, ALIGNS, GENDERS, RACE_IDS,
};
use nethacked_data::role_tables::race_stats;
use nethacked_data::{Gender, RaceId, RoleId};
use nethacked_i18n::role_choice::{Facet, Forced};
use nethacked_i18n::Messages;
use nethacked_types::{Alignment, Locale};

use super::ChoiceAsk;
use crate::CharacterChoice;

/// What a row of a menu picks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    Role(RoleId),
    Race(RaceId),
    Gender(Gender),
    Align(Alignment),
    Random,
    /// "Pick another race first".
    First(Facet),
    Filter,
    Quit,
    Yes,
    No,
}

/// A line of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Line {
    /// A head, a forced facet or, empty, a separator.
    Text(String),
    Row {
        letter: char,
        text: String,
        choice: Choice,
        /// Picked from the start (C `MENU_ITEMFLAGS_SELECTED`).
        on: bool,
        /// A second key that is not shown (C's group accelerator).
        accel: Option<char>,
    },
}

fn row(letter: char, text: impl Into<String>, choice: Choice) -> Line {
    Line::Row {
        letter,
        text: text.into(),
        choice,
        on: false,
        accel: None,
    }
}

fn first_letter(name: &str) -> char {
    name.chars().next().unwrap_or('?')
}

impl CharacterChoice {
    /// The letters and the texts of the rows of the question that waits.
    #[cfg(feature = "oracle")]
    pub(crate) fn keys_and_rows(&self, locale: Locale) -> Vec<(char, String)> {
        let ask = self.question.as_ref().map(|q| q.ask);
        let lines = ask.map(|ask| self.menu(ask, locale)).unwrap_or_default();
        let rows = lines.into_iter().filter_map(|line| match line {
            Line::Row { letter, text, .. } => Some((letter, text)),
            Line::Text(_) => None,
        });
        rows.collect()
    }

    /// Every line of the menu that waits, as C prints it.
    #[cfg(feature = "oracle")]
    pub(crate) fn menu_lines(&self, locale: Locale) -> Vec<String> {
        let ask = self.question.as_ref().map(|q| q.ask);
        let lines = ask.map(|ask| self.menu(ask, locale)).unwrap_or_default();
        let texts = lines.into_iter().map(|line| match line {
            Line::Row { text, .. } | Line::Text(text) => text,
        });
        texts.collect()
    }

    /// The menu of `ask` with the picks as they are.
    // C: role.c genl_player_setup, reset_role_filtering
    pub(super) fn menu(&self, ask: ChoiceAsk, locale: Locale) -> Vec<Line> {
        let facet = match ask {
            ChoiceAsk::PickForMe => return Vec::new(),
            ChoiceAsk::Filter => return self.filter_menu(locale),
            ChoiceAsk::Confirm => return self.confirm_menu(locale),
            ChoiceAsk::Role => Facet::Role,
            ChoiceAsk::Race => Facet::Race,
            ChoiceAsk::Gender => Facet::Gender,
            ChoiceAsk::Alignment => Facet::Alignment,
        };
        let mut menu = self.plsel_startmenu(locale);
        menu.extend(self.setup_menu(facet, true, locale));
        menu.push(Line::Row {
            letter: '*',
            text: Messages::choice_random(locale).into(),
            choice: Choice::Random,
            on: true,
            accel: None,
        });
        menu.push(Line::Text(String::new()));
        let facets = [Facet::Role, Facet::Race, Facet::Gender, Facet::Alignment];
        let others = facets.into_iter().filter(|f| *f != facet);
        menu.extend(others.map(|f| self.role_menu_extra(f, locale)));
        let reset = self.picks.filter.gotrolefilter();
        let text = Messages::set_filtering(reset, locale);
        menu.push(row('~', text, Choice::Filter));
        menu.push(row('q', Messages::choice_quit(locale), Choice::Quit));
        menu
    }

    /// The head of a menu.
    // C keeps the separators off a short screen (`maybe_skip_seps`): the choice has no screen,
    // which is C's `rows` of 0
    // C: role.c plsel_startmenu
    fn plsel_startmenu(&self, locale: Locale) -> Vec<Line> {
        let head = Messages::plsel_head(&self.name, &self.picks.parts(), locale);
        vec![Line::Text(head), Line::Text(String::new())]
    }

    // C: role.c genl_player_setup
    // not modelled: `iflags.renameallowed`, "Not yet; choose another name", of the interfaces
    // that let her (M8)
    fn confirm_menu(&self, locale: Locale) -> Vec<Line> {
        let [_, yes, no] = Messages::is_this_ok(locale);
        let mut menu = self.plsel_startmenu(locale);
        menu.push(Line::Row {
            letter: 'y',
            text: yes.into(),
            choice: Choice::Yes,
            on: true,
            accel: None,
        });
        menu.push(row('n', no, Choice::No));
        menu.push(row('q', Messages::choice_quit(locale), Choice::Quit));
        menu
    }

    // C: role.c reset_role_filtering
    fn filter_menu(&self, locale: Locale) -> Vec<Line> {
        let mut menu = Vec::new();
        for facet in [Facet::Role, Facet::Race, Facet::Gender, Facet::Alignment] {
            if facet != Facet::Role {
                menu.push(Line::Text(String::new()));
            }
            menu.push(Line::Text(Messages::unacceptable(facet, locale).into()));
            menu.extend(self.setup_menu(facet, false, locale));
        }
        menu
    }

    /// The rows of a facet's own values: those that go with the other picks, or, for the filter,
    /// all of them, picked where the filter has them.
    fn setup_menu(&self, facet: Facet, filtering: bool, locale: Locale) -> Vec<Line> {
        let p = match filtering {
            true => self.picks.parts(),
            false => Parts::default(),
        };
        match facet {
            Facet::Role => self.setup_rolemenu(p, filtering, locale),
            Facet::Race => self.setup_racemenu(p, filtering, locale),
            Facet::Gender => self.setup_gendmenu(p, filtering, locale),
            Facet::Alignment => self.setup_algnmenu(p, filtering, locale),
        }
    }

    /// The second role of a letter goes by its capital.
    // C: role.c setup_rolemenu
    fn setup_rolemenu(&self, p: Parts, filtering: bool, locale: Locale) -> Vec<Line> {
        let mut last = '\0';
        let mut menu = Vec::new();
        for role in RoleId::ALL {
            let with = Parts {
                role: Some(role),
                ..p
            };
            let ok = self.picks.filter.ok(with);
            if filtering && !ok {
                continue;
            }
            let mut letter = first_letter(stats_of(role).name).to_ascii_lowercase();
            if letter == last {
                letter = letter.to_ascii_uppercase();
            }
            last = letter;
            let gend = p.gend.map_or(Pick::None, Pick::Is);
            menu.push(Line::Row {
                letter,
                text: Messages::role_row(role, gend, locale),
                choice: Choice::Role(role),
                on: !filtering && !ok,
                accel: None,
            });
        }
        menu
    }

    /// C does not test the gender: a race is not constrained by it.
    // C: role.c setup_racemenu
    fn setup_racemenu(&self, p: Parts, filtering: bool, locale: Locale) -> Vec<Line> {
        let filter = &self.picks.filter;
        let rows = RACE_IDS.into_iter().map(|race| {
            let with = Parts {
                race: Some(race),
                ..p
            };
            let ok = filter.ok_race(with) && filter.ok_role(with) && filter.ok_align(with);
            let letter = first_letter(race_stats(race).noun);
            (
                ok,
                letter,
                Messages::race_row(race, locale),
                Choice::Race(race),
            )
        });
        facet_rows(rows, filtering)
    }

    /// C does not test the alignment: a gender is not constrained by it.
    // C: role.c setup_gendmenu
    fn setup_gendmenu(&self, p: Parts, filtering: bool, locale: Locale) -> Vec<Line> {
        let filter = &self.picks.filter;
        let rows = GENDERS.into_iter().map(|gend| {
            let with = Parts {
                gend: Some(gend),
                ..p
            };
            let ok = filter.ok_gend(with) && filter.ok_role(with) && filter.ok_race(with);
            let letter = first_letter(gender_adj(gend));
            let text = Messages::gender_row(gend, locale);
            (ok, letter, text, Choice::Gender(gend))
        });
        facet_rows(rows, filtering)
    }

    /// C does not test the gender: an alignment is not constrained by it.
    // C: role.c setup_algnmenu
    fn setup_algnmenu(&self, p: Parts, filtering: bool, locale: Locale) -> Vec<Line> {
        let filter = &self.picks.filter;
        let rows = ALIGNS.into_iter().map(|align| {
            let with = Parts {
                align: Some(align),
                ..p
            };
            let ok = filter.ok_align(with) && filter.ok_role(with) && filter.ok_race(with);
            let letter = first_letter(align_adj(align));
            let text = Messages::align_row(align, locale);
            (ok, letter, text, Choice::Align(align))
        });
        facet_rows(rows, filtering)
    }

    /// The row that leaves a menu for another facet's, or what leaves that no choice.
    // C: role.c role_menu_extra
    fn role_menu_extra(&self, which: Facet, locale: Locale) -> Line {
        let p = self.picks.parts();
        let (letter, another, forced) = match which {
            Facet::Role => ('?', p.role.is_some(), self.role_forced()),
            Facet::Race => ('/', p.race.is_some(), self.race_forced()),
            Facet::Gender => ('"', p.gend.is_some(), self.gender_forced()),
            Facet::Alignment => ('[', p.align.is_some(), self.align_forced()),
        };
        match forced {
            Some(by) => Line::Text(Messages::facet_forced(by, locale)),
            None => row(
                letter,
                Messages::pick_first(which, another, locale),
                Choice::First(which),
            ),
        }
    }

    fn role_forced(&self) -> Option<Forced> {
        let (role, filter) = (self.picks.initrole.is(), &self.picks.filter);
        let other = |r: &RoleId| Some(*r) != role && !filter.roles.contains(r);
        let any = RoleId::ALL.iter().any(other);
        (!any).then_some(Forced::ByFilter(Facet::Role))
    }

    fn race_forced(&self) -> Option<Forced> {
        let p = self.picks.parts();
        let races = p.role?.allowed().races;
        if races == [RaceId::Human] {
            return Some(Forced::RoleRace(RaceId::Human));
        }
        let left = races
            .iter()
            .filter(|r| !self.picks.filter.races.contains(r));
        (left.eq(p.race.iter()) && p.race.is_some()).then_some(Forced::ByFilter(Facet::Race))
    }

    fn gender_forced(&self) -> Option<Forced> {
        let p = self.picks.parts();
        let genders = p.role?.allowed().genders;
        if let [only] = genders {
            return Some(Forced::RoleGender(*only));
        }
        let filter = &self.picks.filter.genders;
        let left = genders.iter().filter(|g| !filter.contains(g));
        (left.eq(p.gend.iter()) && p.gend.is_some()).then_some(Forced::ByFilter(Facet::Gender))
    }

    /// C has a race that the role forces already.
    fn align_forced(&self) -> Option<Forced> {
        let p = self.picks.parts();
        if let Some([only]) = p.role.map(|r| r.allowed().aligns) {
            return Some(Forced::RoleAlign(*only));
        }
        if let Some([only]) = p.race.map(|r| r.allowed().aligns) {
            return Some(Forced::RaceAlign(*only));
        }
        let filter = &self.picks.filter.aligns;
        let left = ALIGNS.iter().filter(|a| !filter.contains(a));
        let one = left.eq(p.align.iter()) && p.align.is_some();
        one.then_some(Forced::ByFilter(Facet::Alignment))
    }
}

/// The rows of races, genders or alignments: a menu of the filter has capitals, for the small
/// letters are the roles'.
fn facet_rows(
    rows: impl Iterator<Item = (bool, char, &'static str, Choice)>,
    filtering: bool,
) -> Vec<Line> {
    let shown = rows.filter(|(ok, ..)| *ok || !filtering);
    let rows = shown.map(|(ok, letter, text, choice)| Line::Row {
        letter: if filtering {
            letter
        } else {
            letter.to_ascii_uppercase()
        },
        text: text.into(),
        choice,
        on: !filtering && !ok,
        // the pick's menu, not the filter's, takes the capital too
        accel: filtering.then(|| letter.to_ascii_uppercase()),
    });
    rows.collect()
}

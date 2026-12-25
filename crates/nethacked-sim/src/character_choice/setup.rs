//! `genl_player_setup` (role.c): the choice goes from question to question. C's `pick4u` and
//! `nextpick` are read off the question that waits and the picks: a menu comes only after "n",
//! and with "y" or "a" everything is drawn at once.

use nethacked_core::Reply;
use nethacked_data::choice::Pick;
use nethacked_data::choice_ok::{
    align_adj, gender_adj, stats_of, validalign, validgend, validrace, Parts, ALIGNS, GENDERS,
    RACE_IDS,
};
use nethacked_data::role_tables::race_stats;
use nethacked_i18n::role_choice::{Facet, PickPrompt};
use nethacked_i18n::Messages;
use nethacked_types::Locale;

use super::draws::How;
use super::menu::{Choice, Line};
use super::ChoiceAsk;
use crate::CharacterChoice;

impl CharacterChoice {
    /// Starts the choice: asks for what is open, or asks nothing. Four picks that are `Random`
    /// are C's `-@`, which is not asked about.
    // C: role.c genl_player_setup, genl_player_selection
    pub fn genl_player_setup(&mut self, locale: Locale) {
        self.picksomething = self.any_open();
        self.filter_from = None;
        self.rigid_role_checks();
        if self.any_open() {
            let prompt = Messages::shall_i_pick(&self.plselection_prompt(), locale);
            self.ask(ChoiceAsk::PickForMe, prompt, Vec::new());
        } else {
            self.next(None, Facet::Role, locale);
        }
    }

    /// The answer to the question asked; a reply of another kind leaves it. A choice that was
    /// quit has no question and no role.
    pub fn answer(&mut self, reply: &Reply, locale: Locale) {
        let Some(ask) = self.question.as_ref().map(|q| q.ask) else {
            return;
        };
        match (ask, reply) {
            // Escape: the filter stays, and so do the picks
            (ChoiceAsk::Filter, Reply::Quit) => {
                self.question = None;
                self.after_filter(false, locale);
            }
            (_, Reply::Quit) => self.quit(),
            (ChoiceAsk::PickForMe, Reply::Yes) => {
                self.question = None;
                if self.makepicks(None, Facet::Role, true, locale) && self.picksomething {
                    self.confirm(locale);
                }
            }
            (ChoiceAsk::PickForMe, Reply::Text(a)) if a == "a" => {
                self.question = None;
                self.makepicks(None, Facet::Role, true, locale);
            }
            (ChoiceAsk::PickForMe, Reply::No) => {
                self.question = None;
                self.go_on(locale);
            }
            (ChoiceAsk::PickForMe, _) => {}
            (ChoiceAsk::Filter, Reply::Picks(picks)) => {
                let rows = self.choices(picks, locale);
                self.question = None;
                self.reset_role_filtering(&rows);
                self.after_filter(!rows.is_empty(), locale);
            }
            (_, Reply::Picks(picks)) => {
                let rows = self.choices(picks, locale);
                self.question = None;
                self.picked(ask, &rows, locale);
            }
            _ => {}
        }
    }

    /// Whether a pick is C's `ROLE_NONE`.
    fn any_open(&self) -> bool {
        let p = &self.picks;
        p.initrole == Pick::None
            || p.initrace == Pick::None
            || p.initgend == Pick::None
            || p.initalign == Pick::None
    }

    /// She leaves the choice, and with it the game.
    fn quit(&mut self) {
        self.question = None;
        self.picks.initrole = Pick::None;
    }

    /// What the rows picked choose; a row that is not there chooses nothing.
    fn choices(&self, picks: &[(usize, u32)], locale: Locale) -> Vec<Choice> {
        let Some(ask) = self.question.as_ref().map(|q| q.ask) else {
            return Vec::new();
        };
        let rows: Vec<Choice> = self
            .menu(ask, locale)
            .into_iter()
            .filter_map(|line| match line {
                Line::Row { choice, .. } => Some(choice),
                Line::Text(_) => None,
            })
            .collect();
        picks
            .iter()
            .filter_map(|(i, _)| rows.get(*i).copied())
            .collect()
    }

    /// A facet was picked, or the character confirmed. A menu of one with a row picked from the
    /// start gives no row when she picks that one, and both when she picks another.
    fn picked(&mut self, ask: ChoiceAsk, rows: &[Choice], locale: Locale) {
        let choice = match (ask, rows) {
            (ChoiceAsk::Confirm, rows) => rows.last().copied().unwrap_or(Choice::Yes),
            (_, [Choice::Random, other, ..]) => *other,
            (_, rows) => rows.first().copied().unwrap_or(Choice::Random),
        };
        let facet = match ask {
            ChoiceAsk::Race => Facet::Race,
            ChoiceAsk::Gender => Facet::Gender,
            ChoiceAsk::Alignment => Facet::Alignment,
            _ => Facet::Role,
        };
        match choice {
            Choice::Quit => return self.quit(),
            Choice::Yes => return,
            Choice::No => {
                self.open_all();
                return self.go_on(locale);
            }
            Choice::Filter => {
                self.open(facet);
                self.filter_from = Some(menu_of(facet));
                return self.ask_menu(ChoiceAsk::Filter, locale);
            }
            Choice::First(other) => {
                self.open(other);
                self.open(facet);
                return self.next(Some(facet), other, locale);
            }
            Choice::Random => self.draw(facet, None),
            Choice::Role(role) => self.picks.initrole = Pick::Is(role),
            Choice::Race(race) => self.picks.initrace = Pick::Is(race),
            Choice::Gender(gend) => self.picks.initgend = Pick::Is(gend),
            Choice::Align(align) => self.picks.initalign = Pick::Is(align),
        }
        self.next(Some(facet), self.after(facet), locale);
    }

    /// C's `nextpick` once `facet` has been looked at.
    fn after(&self, facet: Facet) -> Facet {
        let p = self.picks.parts();
        match facet {
            Facet::Role => Facet::Race,
            _ if p.role.is_none() => Facet::Role,
            Facet::Race => Facet::Gender,
            _ if p.race.is_none() => Facet::Race,
            Facet::Gender => Facet::Alignment,
            Facet::Alignment => Facet::Gender,
        }
    }

    /// The picks from the first on.
    fn go_on(&mut self, locale: Locale) {
        self.next(None, Facet::Role, locale);
    }

    /// Where the filter's menu goes: from the first pick on, but, with nothing picked in it, back
    /// to the menu that led there, unless that was the roles'.
    // C: role.c genl_player_setup
    fn after_filter(&mut self, some: bool, locale: Locale) {
        match self.filter_from.take() {
            Some(ChoiceAsk::Race) if !some => self.next(None, Facet::Race, locale),
            Some(ChoiceAsk::Gender) if !some => self.next(None, Facet::Gender, locale),
            Some(ChoiceAsk::Alignment) if !some => self.next(None, Facet::Alignment, locale),
            _ => self.go_on(locale),
        }
    }

    /// The picks from `facet` on, after `last`, and the confirmation after them.
    fn next(&mut self, last: Option<Facet>, facet: Facet, locale: Locale) {
        if self.makepicks(last, facet, false, locale) && self.picksomething {
            self.confirm(locale);
        }
    }

    /// Goes round the facets from `next` until all are picked, which is true, or a menu asks.
    /// C looks whether they are at the end of a round. `for_me`: every open one is drawn.
    // C: role.c genl_player_setup
    fn makepicks(
        &mut self,
        mut last: Option<Facet>,
        mut next: Facet,
        for_me: bool,
        locale: Locale,
    ) -> bool {
        loop {
            let p = self.picks.parts();
            let round = last.is_some_and(|last| next <= last);
            if round
                && p.role.is_some()
                && p.race.is_some()
                && p.gend.is_some()
                && p.align.is_some()
            {
                return true;
            }
            if self.needed(next) {
                if for_me || self.is_random(next) {
                    self.draw(next, Some(locale));
                } else if !self.only_one(next) {
                    self.ask_menu(menu_of(next), locale);
                    return false;
                }
            }
            last = Some(next);
            next = self.after(next);
        }
    }

    fn is_random(&self, facet: Facet) -> bool {
        match facet {
            Facet::Role => self.picks.initrole == Pick::Random,
            Facet::Race => self.picks.initrace == Pick::Random,
            Facet::Gender => self.picks.initgend == Pick::Random,
            Facet::Alignment => self.picks.initalign == Pick::Random,
        }
    }

    /// Whether `facet` is open, or does not go with the picks before it.
    fn needed(&self, facet: Facet) -> bool {
        let p = self.picks.parts();
        match (facet, p.role, p.race) {
            (Facet::Role, role, _) => role.is_none(),
            (Facet::Race, Some(role), Some(race)) => !validrace(role, race),
            (Facet::Race, _, race) => race.is_none(),
            (Facet::Gender, Some(role), Some(race)) => {
                p.gend.is_none_or(|g| !validgend(role, race, g))
            }
            (Facet::Gender, ..) => p.gend.is_none(),
            (Facet::Alignment, Some(role), Some(race)) => {
                p.align.is_none_or(|a| !validalign(role, race, a))
            }
            (Facet::Alignment, ..) => p.align.is_none(),
        }
    }

    /// Draws `facet`; when nothing goes with the other picks, one that goes with the role alone,
    /// which C says when it draws unasked: `say` is the language then.
    // C: role.c genl_player_setup
    fn draw(&mut self, facet: Facet, say: Option<Locale>) {
        let p = self.picks.parts();
        let failed;
        match facet {
            Facet::Role => {
                let role = self.pick_role();
                failed = role.is_none();
                self.picks.initrole = Pick::Is(role.unwrap_or_else(|| self.randrole()));
            }
            Facet::Race => {
                let race = self.pick_race(How::Random);
                failed = race.is_none();
                let race = race.or_else(|| Some(self.randrace(p.role?)));
                self.picks.initrace = race.map_or(Pick::None, Pick::Is);
            }
            Facet::Gender => {
                let gend = self.pick_gend(How::Random);
                failed = gend.is_none();
                let gend = gend.or_else(|| Some(self.randgend(p.role?, p.race?)));
                self.picks.initgend = gend.map_or(Pick::None, Pick::Is);
            }
            Facet::Alignment => {
                let align = self.pick_align(How::Random);
                failed = align.is_none();
                let align = align.or_else(|| Some(self.randalign(p.role?, p.race?)));
                self.picks.initalign = align.map_or(Pick::None, Pick::Is);
            }
        }
        if let Some(locale) = say.filter(|_| failed) {
            self.messages
                .push(Messages::incompatible(facet, locale).into());
        }
    }

    /// Picks the value of `facet` that alone goes with the rest, without a draw; false if she
    /// has a choice. If none does, those that go with the role count.
    // C: role.c genl_player_setup
    fn only_one(&mut self, facet: Facet) -> bool {
        let (p, filter) = (self.picks.parts(), &self.picks.filter);
        match facet {
            Facet::Role => false,
            Facet::Race => {
                let with = |r| Parts { race: Some(r), ..p };
                let valid = |r| p.role.is_none_or(|role| validrace(role, r));
                let race = sole(&RACE_IDS, |r| filter.ok_race(with(r)), valid);
                self.picks.initrace = race.map_or(self.picks.initrace, Pick::Is);
                race.is_some()
            }
            Facet::Gender => {
                let with = |g| Parts { gend: Some(g), ..p };
                let valid = |g| match (p.role, p.race) {
                    (Some(role), Some(race)) => validgend(role, race, g),
                    _ => true,
                };
                let gend = sole(&GENDERS, |g| filter.ok_gend(with(g)), valid);
                self.picks.initgend = gend.map_or(self.picks.initgend, Pick::Is);
                gend.is_some()
            }
            Facet::Alignment => {
                let with = |a| Parts {
                    align: Some(a),
                    ..p
                };
                let valid = |a| match (p.role, p.race) {
                    (Some(role), Some(race)) => validalign(role, race, a),
                    _ => true,
                };
                let align = sole(&ALIGNS, |a| filter.ok_align(with(a)), valid);
                self.picks.initalign = align.map_or(self.picks.initalign, Pick::Is);
                align.is_some()
            }
        }
    }

    /// Asks with a menu, once what the picks force is picked.
    // C: role.c plsel_startmenu
    fn ask_menu(&mut self, ask: ChoiceAsk, locale: Locale) {
        if ask != ChoiceAsk::Filter {
            self.rigid_role_checks();
        }
        let prompt = match ask {
            ChoiceAsk::Role => Messages::pick_a(Facet::Role, locale),
            ChoiceAsk::Race => Messages::pick_a(Facet::Race, locale),
            ChoiceAsk::Gender => Messages::pick_a(Facet::Gender, locale),
            ChoiceAsk::Alignment => Messages::pick_a(Facet::Alignment, locale),
            ChoiceAsk::Filter => {
                Messages::pick_all_that_apply(self.picks.filter.gotrolefilter(), locale)
            }
            ChoiceAsk::PickForMe | ChoiceAsk::Confirm => Messages::is_this_ok(locale)[0],
        };
        let (mut rows, mut letters, mut heads, mut on) = (vec![], vec![], vec![], vec![]);
        let mut accels = vec![];
        for line in self.menu(ask, locale) {
            match line {
                Line::Text(text) => heads.push((rows.len(), text)),
                Line::Row {
                    letter,
                    text,
                    on: picked,
                    accel,
                    ..
                } => {
                    if picked {
                        on.push(rows.len());
                    }
                    letters.push(letter);
                    accels.push(accel);
                    rows.push(text);
                }
            }
        }
        self.ask(ask, prompt.into(), rows);
        if let Some(q) = &mut self.question {
            (q.letters, q.accels, q.heads, q.on) = (letters, accels, heads, on);
        }
    }

    fn confirm(&mut self, locale: Locale) {
        self.ask_menu(ChoiceAsk::Confirm, locale);
    }

    /// The rows picked are what the filter has now; the picks start afresh.
    // C: role.c reset_role_filtering, clearrolefilter, setrolefilter
    fn reset_role_filtering(&mut self, rows: &[Choice]) {
        self.picks.filter = Default::default();
        for row in rows {
            // C's `a_string` of the row
            let word = match *row {
                Choice::Role(r) => stats_of(r).name,
                Choice::Race(r) => race_stats(r).noun,
                Choice::Gender(g) => gender_adj(g),
                Choice::Align(a) => align_adj(a),
                _ => continue,
            };
            self.picks.filter.setrolefilter(word);
        }
        self.open_all();
    }

    fn open_all(&mut self) {
        for facet in [Facet::Role, Facet::Race, Facet::Gender, Facet::Alignment] {
            self.open(facet);
        }
    }

    fn open(&mut self, facet: Facet) {
        match facet {
            Facet::Role => self.picks.initrole = Pick::None,
            Facet::Race => self.picks.initrace = Pick::None,
            Facet::Gender => self.picks.initgend = Pick::None,
            Facet::Alignment => self.picks.initalign = Pick::None,
        }
    }

    /// What "Shall I pick ... for you?" names and asks for.
    // C: role.c root_plselection_prompt, build_plselection_prompt, role_gendercount,
    // race_alignmentcount
    fn plselection_prompt(&self) -> PickPrompt {
        let (picks, filter, p) = (&self.picks, &self.picks.filter, self.picks.parts());
        let align = p.align.filter(|_| filter.ok_align(p));
        // what follows has no alignment that the test has thrown out
        let p = Parts { align, ..p };
        let race_ok = p.race.is_some() && filter.ok_race(p);
        let aligns = p.race.map_or(0, |r| r.allowed().aligns.len());
        let genders = p.role.map(|r| r.allowed().genders.len());
        let renamed = p
            .role
            .is_some_and(|r| nethacked_data::choice_ok::stats_of(r).name_female.is_some());
        let gend = p.gend.filter(|_| genders.is_none_or(|n| n > 1 && !renamed));
        let race = p.race.filter(|_| p.role.is_none() || race_ok);
        let mut open = Vec::new();
        if race.is_none() {
            open.push(Facet::Race);
        }
        if picks.initrole == Pick::None {
            open.push(Facet::Role);
        }
        if p.gend.is_none() && genders.is_none_or(|n| n > 1) {
            open.push(Facet::Gender);
        }
        if align.is_none() && (p.race.is_none() || (race_ok && aligns > 1)) {
            open.push(Facet::Alignment);
        }
        if open.is_empty() {
            // the picks may exclude each other
            let all = [
                (picks.initrace == Pick::None, Facet::Race),
                (picks.initrole == Pick::None, Facet::Role),
                (picks.initgend == Pick::None, Facet::Gender),
                (picks.initalign == Pick::None, Facet::Alignment),
            ];
            open.extend(all.into_iter().filter(|(o, _)| *o).map(|(_, f)| f));
        }
        PickPrompt {
            yours: picks.initrace != Pick::None || p.role.is_some(),
            named: Parts {
                role: p.role,
                race,
                gend,
                align,
            },
            noun: p.role.is_none(),
            called: picks.initgend,
            character: p.race.is_none() && p.role.is_none(),
            open,
        }
    }
}

/// The one of `all` that is ok, or, with none, the one that is valid; `None` if there are more.
fn sole<T: Copy>(all: &[T], ok: impl Fn(T) -> bool, valid: impl Fn(T) -> bool) -> Option<T> {
    let mut set: Vec<T> = all.iter().copied().filter(|x| ok(*x)).collect();
    if set.is_empty() {
        set = all.iter().copied().filter(|x| valid(*x)).collect();
    }
    match set[..] {
        [] => Some(all[0]), // C's `k = 0`
        [one] => Some(one),
        _ => None,
    }
}

fn menu_of(facet: Facet) -> ChoiceAsk {
    match facet {
        Facet::Role => ChoiceAsk::Role,
        Facet::Race => ChoiceAsk::Race,
        Facet::Gender => ChoiceAsk::Gender,
        Facet::Alignment => ChoiceAsk::Alignment,
    }
}

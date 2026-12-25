//! `C` and `#name` (C `do_name.c docallcmd`): what the hero names, and the
//! name; `\` and `` ` `` (`o_init.c dodiscovered`, `doclassdisco`), the lists
//! of what she has discovered. None of them takes time.

use nethacked_data::mondata::hides_under;
use nethacked_i18n::{Messages, NameWhat};
use nethacked_sim::{ActionAst, DiscoClass, DiscoLine, SimulationWorld};
use nethacked_types::Coord;

use super::{nothing, Arm};
use crate::command::{
    inventory_letter, refuse, Answer, MenuItem, MenuMode, Plan, Prompt, PromptKind, Reply,
};
use crate::endpages::lines_of_events;
use crate::filters;
use crate::getobj::{carried_ids, Answers};
use crate::look::ask_position;
use crate::menus::{auto_line, heading, line, window, MenuAsk, Row};
use crate::screen::hero_form;
use crate::session::AgentSession;

impl AgentSession {
    // C: do_name.c docallcmd
    pub(crate) fn call_or_name(&mut self, answers: &mut Answers) -> Arm {
        let w = self.world();
        let ask = MenuAsk {
            id: "docallcmd",
            title: Messages::what_to_name(w.locale).into(),
            how: MenuMode::One,
        };
        let picked = ask.select(name_rows(w), answers)?.unwrap_or_default();
        match picked.first() {
            None => nothing(),
            Some((NameWhat::Monster, _)) => self.name_monster(answers),
            Some((NameWhat::Object, _)) => self.name_object(answers),
            Some((NameWhat::Type, _)) => self.call_object(answers),
            Some((NameWhat::FloorType, _)) => self.call_on_floor(answers),
            Some((NameWhat::Discovery, _)) => self.rename_discovery(answers),
            Some((NameWhat::Level, _)) => Ok(Plan::Act(ActionAst::Annotate)),
        }
    }

    /// `^O`: the levels she remembers, in a window.
    // C: dungeon.c dooverview
    pub(crate) fn overview(&mut self, answers: &mut Answers) -> Arm {
        if answers.take().is_some() {
            return nothing();
        }
        let mut events = Vec::new();
        self.world_mut().dooverview(&mut events);
        Err(window("overview", lines_of_events(events)))
    }

    /// C: the `m` row of `docallcmd`: getpos, then `do_mgivenname`'s question.
    /// It passes no time and needs no action: the engine's own call names the
    /// monster and the lines it says are told.
    // C: do_name.c do_mgivenname
    fn name_monster(&mut self, answers: &mut Answers) -> Arm {
        let w = self.world();
        if w.hallucination() {
            // C refuses before getpos
            let never = Messages::never_recognize_it(w.locale);
            return Ok(Plan::Tell(vec![never.into()]));
        }
        let text = Messages::move_cursor_to_monster(self.world().locale);
        let at: Coord = ask_position("call", text, answers)?;
        let question = self.world_mut().mgivenname_prompt(at);
        // without a question the engine says why not
        let line = match question {
            Some(question) => name_from_player("call", question, answers)?,
            None => Some(String::new()),
        };
        let Some(line) = line else {
            return nothing();
        };
        let mut events = Vec::new();
        self.world_mut().do_mgivenname(at, &line, &mut events);
        Ok(Plan::Tell(lines_of_events(events)))
    }

    // C: do_name.c do_oname
    fn name_object(&mut self, answers: &mut Answers) -> Arm {
        let item = self.pick("name", &filters::NAME, answers)?;
        let w = self.world_mut();
        let Some(&id) = carried_ids(w).get(item) else {
            return Err(refuse(""));
        };
        let question = match w.do_oname_prompt(id) {
            Ok(question) => question,
            Err(refusal) => return Ok(Plan::Tell(vec![refusal])),
        };
        match name_from_player("name", question, answers)? {
            Some(name) => Ok(Plan::Act(ActionAst::NameItem { item, name })),
            None => nothing(),
        }
    }

    /// The type of an object in the pack. One she has never seen: the engine
    /// says that she would not recognize another.
    // C: part of `docallcmd` (do_name.c)
    fn call_object(&mut self, answers: &mut Answers) -> Arm {
        let item = self.pick("call", &filters::CALL, answers)?;
        let w = self.world_mut();
        let Some(&id) = carried_ids(w).get(item) else {
            return Err(refuse(""));
        };
        let question = w.docall_prompt(id);
        call(question, answers, |name| ActionAst::CallType { item, name })
    }

    // C: do_name.c namefloorobj
    fn call_on_floor(&mut self, answers: &mut Answers) -> Arm {
        let w = self.world();
        let over = w.plight.uundetected && hero_form(w).is_some_and(hides_under);
        let text = Messages::move_cursor_to_object(over, w.locale);
        let at: Coord = ask_position("call", text, answers)?;
        let question = self.world_mut().namefloorobj_prompt(Some(at));
        let at = Some(at);
        call(question, answers, |name| ActionAst::CallFloor { name, at })
    }

    // C: o_init.c rename_disco
    fn rename_discovery(&mut self, answers: &mut Answers) -> Arm {
        let w = self.world_mut();
        let lines = w.callable_discoveries();
        if lines.is_empty() {
            // the engine says whether she has discovered nothing at all
            return Ok(Plan::Act(rename(None, String::new())));
        }
        // a client sees the text of a row and answers with its place in the
        // menu: the number of a type tells which one it is
        let rows = lines.iter().map(|l| match l {
            DiscoLine::Row { text, .. } => (Some(l), auto_line(text.as_str(), None)),
            other => (None, heading(other.text())),
        });
        let ask = MenuAsk {
            id: "rename_disco",
            title: Messages::pick_a_type_to_name(w.locale).into(),
            how: MenuMode::One,
        };
        let picked = ask.select(rows.collect(), answers)?.unwrap_or_default();
        let Some(&(line, _)) = picked.first() else {
            return nothing();
        };
        let question = match line {
            DiscoLine::Row { idx, .. } => w.rename_disco_prompt(*idx),
            _ => None,
        };
        call(question, answers, |name| rename(Some(line), name))
    }

    // C: o_init.c dodiscovered
    pub(crate) fn discoveries(&mut self, answers: &mut Answers) -> Arm {
        if !self.choose_disco_sort(false, answers)? {
            return nothing();
        }
        let w = self.world_mut();
        let none = Messages::havent_discovered_anything(w.locale);
        list_page("known", answers, none, || w.dodiscovered())
    }

    /// The class comes from a menu, also when there is one.
    // C: o_init.c doclassdisco
    pub(crate) fn class_discoveries(&mut self, answers: &mut Answers) -> Arm {
        if !self.choose_disco_sort(true, answers)? {
            return nothing();
        }
        let w = self.world_mut();
        let classes = w.discovered_classes();
        if classes.is_empty() {
            let line = Messages::havent_discovered_any_items(w.locale);
            return Ok(Plan::Tell(vec![line.into()]));
        }
        let row = |(i, class): (usize, &DiscoClass)| {
            let symbol = match class {
                DiscoClass::Relics => 'r',
                DiscoClass::Artifacts => 'a',
                DiscoClass::Class(class) => class.symbol(),
            };
            let keys = format!("{}{symbol}", inventory_letter(i));
            (
                Some(*class),
                line(Messages::disco_class(*class, w.locale), keys),
            )
        };
        let ask = MenuAsk {
            id: "knownclass",
            title: Messages::view_discoveries_for(w.locale).into(),
            how: MenuMode::One,
        };
        let rows = classes.iter().enumerate().map(row).collect();
        let picked = ask.select(rows, answers)?.unwrap_or_default();
        let Some(&(class, _)) = picked.first() else {
            return nothing();
        };
        let none = Messages::havent_discovered_any(class, w.locale);
        list_page("knownclass", answers, &none, || w.doclassdisco(class))
    }

    /// Asks for the order of the lists, which stays for the next ones; false
    /// for an escape, which ends the command. C asks after the prefix `m`
    /// alone (`iflags.menu_requested`); the commands here have no prefix, so
    /// a count typed before them stands for it.
    // C: o_init.c choose_disco_sort
    fn choose_disco_sort(&mut self, one_class: bool, answers: &mut Answers) -> Result<bool, Reply> {
        if self.prefix == 0 {
            return Ok(true);
        }
        let w = self.world_mut();
        let orders = Messages::disco_orders(w.locale).into_iter();
        let mut rows: Vec<Row<char>> = orders
            .map(|(letter, descr)| (Some(letter), line(descr, letter)))
            .collect();
        if one_class {
            rows.push((None, MenuItem::default()));
            let notes = Messages::disco_order_notes(w.locale);
            rows.extend(notes.map(|note| (None, line(note, ""))));
        }
        let ask = MenuAsk {
            id: "choose_disco_sort",
            title: Messages::ordering_of_discoveries(w.locale).into(),
            how: MenuMode::One,
        };
        let Some(picked) = ask.select(rows, answers)? else {
            return Ok(false);
        };
        if let Some((order, _)) = picked.first() {
            w.set_discosort(*order);
        }
        Ok(true)
    }
}

/// The rows of `docallcmd`'s menu, with C's letters and second keys.
// not modelled: the option `lootabc` (M8)
// C: part of `docallcmd` (do_name.c)
fn name_rows(w: &SimulationWorld) -> Vec<Row<NameWhat>> {
    let mut rows = vec![
        (NameWhat::Monster, "mC"),
        (NameWhat::FloorType, "f,"),
        (NameWhat::Discovery, "d\\"),
        (NameWhat::Level, "al"),
    ];
    if !w.pack_is_empty() {
        rows.splice(1..1, [(NameWhat::Object, "iy"), (NameWhat::Type, "on")]);
    }
    let row = |(what, keys)| (Some(what), line(Messages::name_what(what, w.locale), keys));
    rows.into_iter().map(row).collect()
}

/// The action that calls the type of `line`, a row of the discoveries. The
/// one place that builds it.
fn rename(line: Option<&DiscoLine>, name: String) -> ActionAst {
    let number = match line {
        Some(DiscoLine::Row { number, .. }) => *number as u16,
        _ => 0,
    };
    ActionAst::RenameDiscovery { number, name }
}

/// Asks `question` and calls a type by the answer. Without a question the
/// action goes without a name: the engine says why C does not ask.
fn call(
    question: Option<String>,
    answers: &mut Answers,
    act: impl FnOnce(String) -> ActionAst,
) -> Arm {
    let Some(question) = question else {
        return Ok(Plan::Act(act(String::new())));
    };
    match name_from_player("call", question, answers)? {
        Some(name) => Ok(Plan::Act(act(name))),
        None => nothing(),
    }
}

/// The line the player types. `None`, which changes nothing, is an empty one
/// or an escape; spaces take a name away.
// C: do_name.c name_from_player
fn name_from_player(
    cmd: &str,
    question: String,
    answers: &mut Answers,
) -> Result<Option<String>, Reply> {
    match answers.take() {
        None => Err(Reply::Ask(Prompt {
            id: format!("getlin:{cmd}"),
            text: question,
            kind: PromptKind::Text,
        })),
        Some(Answer::Text(line)) if line.is_empty() || line.starts_with('\x1b') => Ok(None),
        Some(Answer::Text(line)) => Ok(Some(line.clone())),
        Some(Answer::Cancel) => Ok(None),
        Some(_) => Err(refuse("")),
    }
}

/// A list of discoveries in a window, which any answer closes, or `none` when
/// it is empty. The list is made once: the `s` order marks what it shows.
fn list_page(
    cmd: &str,
    answers: &mut Answers,
    none: &str,
    list: impl FnOnce() -> Vec<DiscoLine>,
) -> Arm {
    if answers.take().is_some() {
        return nothing();
    }
    let lines: Vec<String> = list().iter().map(|l| l.text().into()).collect();
    if lines.is_empty() {
        return Ok(Plan::Tell(vec![none.into()]));
    }
    Err(window(cmd, lines))
}

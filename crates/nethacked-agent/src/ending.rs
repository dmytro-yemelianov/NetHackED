//! The end of the game at the command API: `#quit` (C `end.c done2`), the
//! last question before climbing out (C `do.c doup`), and the disclosure
//! after any end (C `end.c disclose`, `really_done`, `topten.c topten`).
//!
//! [`Command::Disclose`](crate::Command::Disclose) is answered like any
//! command: each call replays the answers given so far and asks the next
//! question, shows the next page, or ends with [`Reply::Ended`].

use nethacked_data::roles::race_stats;
use nethacked_i18n::Messages;
use nethacked_sim::{is_real_amulet, ActionAst, EndHow, GameEnd, Killer, SimulationWorld};
use nethacked_types::{Alignment, BranchId, Locale, Tile};

use crate::command::{refuse, Answer, EndSummary, Plan, Prompt, PromptKind, Reply};
use crate::endpages::{
    attributes_page, conduct_page, genocided, genocided_page, overview_page, vanquished_page,
};
use crate::getobj::Answers;
use crate::messages::messages_for;
use crate::rip::{death_text, dnum, end_window, hero_name, is_female};
use crate::session::AgentSession;
use crate::topten::{rank, record_line, score_page, TopTenEntry};
use crate::valuables::final_points;

/// What the end of the game needs from outside the world: the year for the
/// tombstone, the date (yyyymmdd) for the record and the record itself,
/// and the local time (hhmmss) for the dumplog, when a frontend gave one.
#[derive(Debug, Clone, Default)]
pub(crate) struct EndContext {
    pub year: i32,
    pub date: u32,
    pub record: Vec<TopTenEntry>,
    pub time: Option<u32>,
}

/// One DYWYPI question: its `disclose` letter, C's choices and the page a
/// `y` shows.
struct Question {
    key: char,
    choices: &'static str,
    page: Vec<String>,
}

fn yes_no(id: &str, text: &str, choices: &str) -> Reply {
    Reply::Ask(Prompt {
        id: id.into(),
        text: text.into(),
        kind: PromptKind::YesNo {
            choices: choices.into(),
        },
    })
}

/// A text window: any answer goes on past it.
#[allow(clippy::result_large_err)]
fn page(answers: &mut Answers, lines: Vec<String>) -> Result<(), Reply> {
    if lines.is_empty() || answers.take().is_some() {
        return Ok(());
    }
    Err(Reply::Ask(Prompt {
        id: "display_nhwindow:disclose".into(),
        text: String::new(),
        kind: PromptKind::Page { lines },
    }))
}

impl AgentSession {
    /// The year on the tombstone, the date (yyyymmdd) the record keeps and
    /// the record (C's `record` file) the score list is ranked against.
    pub fn set_end_context(&mut self, year: i32, date: u32, record: Vec<TopTenEntry>) {
        let time = self.end_context.time;
        self.end_context = EndContext {
            year,
            date,
            record,
            time,
        };
    }

    /// The local time the game ended, as C `hhmmss()` gives it: 142305 is
    /// 14:23:05. The dumplog writes it after the date ("ended 2026-12-11
    /// 14:23:05."). Without a call, or with a time no clock shows, the
    /// dumplog keeps the date alone.
    pub fn set_end_time(&mut self, hhmmss: u32) {
        let (h, m, s) = (hhmmss / 10_000, hhmmss / 100 % 100, hhmmss % 100);
        // C: struct tm's tm_sec goes to 60 for a leap second
        let valid = h < 24 && m < 60 && s <= 60;
        self.end_context.time = valid.then_some(hhmmss);
    }

    // C: end.c done2
    #[allow(clippy::result_large_err)]
    pub(crate) fn ask_quit(&self, answers: &mut Answers) -> Result<Plan, Reply> {
        if self.world().game_end().is_some() {
            return Err(refuse(""));
        }
        match answers.take() {
            None => Err(yes_no(
                "yn_function:quit",
                Messages::really_quit(self.world().locale),
                "yn",
            )),
            Some(Answer::YesNo('y')) => Ok(Plan::Quit),
            Some(_) => Err(refuse("")),
        }
    }

    /// C `done(QUIT)`: the game ends where it stands; no time passes.
    pub(crate) fn quit(&mut self) -> Reply {
        let events = self.world_mut().end_game(EndHow::Quit, Killer::default());
        let messages = messages_for(&events, self.world().locale);
        self.last_events = events;
        self.remember_lines(&messages);
        Reply::Done {
            events: self.last_events.clone(),
            messages,
            observation: self.get_observation(),
        }
    }

    // C: do.c doup (the question on the first level; C asks it after the
    // stairs, steed, stuck and load checks, which the step then makes)
    #[allow(clippy::result_large_err)]
    pub(crate) fn climb(&self, answers: &mut Answers) -> Result<Plan, Reply> {
        let w = self.world();
        let on_up = self
            .player_coord()
            .is_some_and(|c| matches!(w.level.get_tile(c), Tile::Stairs { up: true }));
        let first = w.depth == 1 && w.current_branch == BranchId::DungeonsOfDoom;
        if !(on_up && first) {
            return Ok(Plan::Act(ActionAst::Ascend));
        }
        match answers.take() {
            None => Err(yes_no(
                "yn_function:up",
                Messages::no_return(w.locale),
                "yn",
            )),
            Some(Answer::YesNo('y')) => Ok(Plan::Act(ActionAst::Ascend)),
            Some(_) => Err(refuse("")),
        }
    }

    // C: end.c disclose, then really_done's end window and topten
    #[allow(clippy::result_large_err)]
    pub(crate) fn disclose(&mut self, answers: &mut Answers) -> Result<Plan, Reply> {
        let Some(mut end) = self.world().game_end().cloned() else {
            return Err(refuse(""));
        };
        // C: really_done identifies the pack before `disclose` (each call
        // replays the answers; naming it again changes nothing)
        self.world_mut().identify_at_end(end.how);
        end.score = final_points(self.world(), &end);
        let loc = self.world().locale;
        let mut stopped = false;
        for q in self.questions(&end) {
            let c = match answers.take() {
                None => {
                    let text = Messages::disclose_question(q.key, loc);
                    return Err(yes_no("yn_function:disclose", text, q.choices));
                }
                Some(Answer::YesNo(c))
                    if q.choices.contains(*c) || (*c == 'a' && matches!(q.key, 'v' | 'g')) =>
                {
                    *c
                }
                Some(Answer::Cancel) => 'q',
                Some(_) => return Err(refuse("")),
            };
            if c == 'q' {
                stopped = true;
                break;
            }
            if matches!(c, 'y' | 'a') {
                page(answers, q.page)?;
            }
        }
        let t0 = self.entry(&end);
        if !stopped {
            page(
                answers,
                end_window(self.world(), &end, self.end_context.year),
            )?;
            let ranking = rank(&self.end_context.record, &t0);
            page(answers, score_page(&ranking, &t0, end.score, loc))?;
        }
        Err(Reply::Ended(EndSummary {
            how: death_text(self.world()),
            score: end.score,
            record_line: record_line(&t0),
            dumplog: self.dumplog(&end),
        }))
    }

    /// C `disclose`'s questions, in C's order; the vanquished and genocided
    /// ones only when there is something to list.
    fn questions(&self, end: &GameEnd) -> Vec<Question> {
        let w = self.world();
        let q = |key, choices, page| Question { key, choices, page };
        let mut out = Vec::new();
        let inventory = self.inventory_page(false);
        if !inventory.is_empty() {
            out.push(q('i', "ynq", inventory));
        }
        out.push(q('a', "ynq", attributes_page(w, end)));
        let vanquished = w.vanquished();
        if !vanquished.is_empty() {
            let choices = if vanquished.len() > 1 { "ynaq" } else { "ynq" };
            out.push(q('v', choices, vanquished_page(w)));
        }
        let gone = genocided(w).len();
        if gone > 0 {
            let choices = if gone > 1 { "ynaq" } else { "ynq" };
            out.push(q('g', choices, genocided_page(w)));
        }
        out.push(q('c', "ynq", conduct_page(w)));
        out.push(q('o', "ynq", overview_page(w, end)));
        out
    }

    /// C `display_inventory` at the end: the rows of the menu, the class
    /// headings and each object as `a - doname`. `dump` is the dumplog's
    /// shape (C `dump_add_menu`: " heading", "  a - object", a blank line).
    pub(crate) fn inventory_page(&self, dump: bool) -> Vec<String> {
        let rows = self.inventory_rows();
        let (head, item) = if dump { (" ", "  ") } else { ("", "") };
        let mut lines: Vec<String> = rows
            .iter()
            .map(|r| match &r.letter {
                Some(letter) if !r.heading => format!("{item}{letter} - {}", r.text),
                _ => format!("{head}{}", r.text),
            })
            .collect();
        if dump && !lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }

    // C: topten.c topten (the new entry, t0)
    fn entry(&self, end: &GameEnd) -> TopTenEntry {
        let w = self.world();
        let hero = w.arena.actors.get(w.player_id);
        let (hp, maxhp) = hero.map_or((0, 0), |p| (p.hp as i32, p.max_hp as i32));
        let code = |s: &str| {
            let mut c = s.chars();
            let head = c.next().map(|h| h.to_ascii_uppercase());
            head.into_iter().chain(c.take(2)).collect::<String>()
        };
        let align = match hero.map(|p| p.alignment) {
            Some(Alignment::Lawful) => "Law",
            Some(Alignment::Chaotic) => "Cha",
            _ => "Neu",
        };
        let date = i64::from(self.end_context.date);
        TopTenEntry {
            version: [5, 0, 0],
            points: end.score,
            deathdnum: dnum(w.current_branch),
            deathlev: end.depth,
            maxlvl: end.deepest,
            hp,
            maxhp,
            deaths: i32::try_from(w.ending.umortality).unwrap_or(i32::MAX),
            deathdate: date,
            birthdate: date,
            uid: 0,
            plrole: code(&w.role_name),
            plrace: code(race_stats(w.hero_race).noun),
            plgend: if is_female(w) { "Fem" } else { "Mal" }.into(),
            plalign: align.into(),
            name: hero_name(w).chars().take(10).collect(),
            death: record_death(w, end),
        }
    }
}

/// C `DTHSZ`: the record's death text holds at most this many characters.
pub(crate) const DTHSZ: usize = 100;

// C: topten.c topten (t0->death): formatkiller(..., TRUE) on the killer
// name really_done has noted the Amulet on. The record keeps C's English.
fn record_death(w: &SimulationWorld, end: &GameEnd) -> String {
    let mut name = end.killer.text(end.how, Locale::En);
    name.push_str(amulet_note(w, end.how));
    let mut death: String = name.chars().take(DTHSZ).collect();
    if let Some(reason) = helpless_reason(w, end.how) {
        // C: ", while <reason>" if it fits, else ", while helpless" if that does
        let fits = |s: &String| death.chars().count() + s.len() < DTHSZ;
        let suffix = [reason, "helpless"]
            .map(|r| format!(", while {r}"))
            .into_iter()
            .find(fits);
        death.extend(suffix);
    }
    death
}

// C: end.c really_done: " (with the Amulet)", or after an escape " (with a
// fake Amulet)" (the Astral Plane's " (in celestial disgrace)" waits for it)
fn amulet_note(w: &SimulationWorld, how: EndHow) -> &'static str {
    let ids = w.invent();
    let carried: Vec<_> = ids.iter().filter_map(|id| w.arena.items.get(*id)).collect();
    if carried.iter().any(|it| is_real_amulet(it)) {
        " (with the Amulet)"
    } else if how == EndHow::Escaped && carried.iter().any(|it| it.name == FAKE_AMULET) {
        " (with a fake Amulet)"
    } else {
        ""
    }
}

/// C `objects[FAKE_AMULET_OF_YENDOR]`'s name, as the sim names the item.
const FAKE_AMULET: &str = "cheap plastic imitation of the Amulet of Yendor";

/// C `end.c death_fixups[]`: a death (`why`) whose while-helpless reason
/// (`exclude`) is replaced by `include`, or removed when `include` is `None`;
/// `unmulti` also clears `multi`, hiding the helplessness altogether.
struct DeathFixup {
    why: EndHow,
    unmulti: bool,
    exclude: &'static str,
    include: Option<&'static str>,
}

const DEATH_FIXUPS: [DeathFixup; 2] = [
    // "petrified by <foo>, while getting stoned": the sim never names this
    // reason yet (the stoning countdown is not a helplessness reason).
    DeathFixup {
        why: EndHow::Stoning,
        unmulti: true,
        exclude: "getting stoned",
        include: None,
    },
    // "died of starvation, while fainted from lack of food" sounds silly.
    DeathFixup {
        why: EndHow::Starving,
        unmulti: false,
        exclude: "fainted from lack of food",
        include: Some("fainted"),
    },
];

/// C `gm.multi_reason` while the hero is helpless (C `multi < 0`) once
/// `fixup_death(how)` has run: the engine's reason (life saving, fainting,
/// sleep) when it names one, else C's fallback "helpless" (paralysis), else
/// the dressing the sim tracks. `None` when not helpless or `unmulti` hid it.
// C: end.c fixup_death (called by really_done before the record is written)
fn helpless_reason(w: &SimulationWorld, how: EndHow) -> Option<&'static str> {
    let mut reason = w.multi_reason();
    if let Some(r) = reason {
        if let Some(fix) = DEATH_FIXUPS.iter().find(|f| f.why == how && f.exclude == r) {
            if fix.unmulti {
                return None;
            }
            reason = fix.include;
            if reason.is_some() {
                return reason;
            }
        }
    }
    if let Some(reason) = reason {
        return Some(reason);
    }
    if w.hero.afflictions.transient.helpless > 0 {
        return Some("helpless");
    }
    let dressing = w.dressing()?;
    // C: do_wear.c accessory_or_armor_on ("dressing up"), armoroff ("disrobing")
    Some(if dressing.putting_on {
        "dressing up"
    } else {
        "disrobing"
    })
}

/// Whether `w`'s game has ended, as the observation reports it.
pub(crate) fn game_over(w: &SimulationWorld) -> bool {
    let dead = w.arena.actors.get(w.player_id).is_none_or(|p| p.is_dead);
    w.game_end().is_some() || dead
}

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
use crate::rip::{death_text, dnum, end_window, hero_name, is_female, summary, tombstone};
use crate::save::Greeting;
use crate::session::AgentSession;
use crate::status::{lines_of, COLNO};
use crate::topten::{rank, record_line, score_page, TopTenEntry};

/// What the end of the game needs from outside the world: the year for the
/// tombstone, the date (yyyymmdd) for the record and the record itself.
#[derive(Debug, Clone, Default)]
pub(crate) struct EndContext {
    pub year: i32,
    pub date: u32,
    pub record: Vec<TopTenEntry>,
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
        self.end_context = EndContext { year, date, record };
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
    pub(crate) fn disclose(&self, answers: &mut Answers) -> Result<Plan, Reply> {
        let Some(end) = self.world().game_end().cloned() else {
            return Err(refuse(""));
        };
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
        let inventory = self.inventory_page();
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

    /// C `display_inventory` at the end: every carried item, lettered.
    fn inventory_page(&self) -> Vec<String> {
        let items = self.inventory();
        items
            .iter()
            .map(|i| format!("{} - {}", i.letter, i.name))
            .collect()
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

    // C: end.c dump_everything, then really_done's dumplog lines
    fn dumplog(&self, end: &GameEnd) -> String {
        let w = self.world();
        let loc = w.locale;
        let mut out = vec![
            format!("NetHackED {}", env!("CARGO_PKG_VERSION")),
            String::new(),
        ];
        let date = date_text(self.end_context.date);
        out.extend([Messages::dump_dates(&date, &date, loc), String::new()]);
        out.extend([self.who(), String::new()]);
        out.extend(self.screen().to_text().lines().map(str::to_string));
        out.extend(lines_of(w, COLNO, false, false));
        out.push(String::new());
        out.extend(self.messages());
        out.extend([
            String::new(),
            Messages::dump_heading("inventory", loc).into(),
        ]);
        out.extend(self.inventory_page());
        out.extend(attributes_page(w, end));
        out.push(String::new());
        out.extend(conduct_page(w));
        out.push(String::new());
        out.extend(overview_page(w, end));
        out.push(String::new());
        out.extend(or_none(
            vanquished_page(w),
            w.vanquished().is_empty(),
            "no_vanquished",
            loc,
        ));
        out.push(String::new());
        out.extend(or_none(
            genocided_page(w),
            genocided(w).is_empty(),
            "no_genocided",
            loc,
        ));
        out.push(String::new());
        if end.how <= EndHow::Genocided {
            out.push(Messages::dump_heading("game_over", loc).into());
            let gold = i64::from(w.player_gold);
            let year = self.end_context.year;
            out.extend(tombstone(&hero_name(w), gold, &death_text(w), year, loc));
            out.push(String::new());
        }
        out.extend(summary(w, end));
        let mut text = out.join("\n");
        text.push('\n');
        text
    }

    /// C `dump_everything`: "%s, %s %s %s %s" (name, alignment, race, role;
    /// the generated data keeps no gender adjective).
    fn who(&self) -> String {
        let w = self.world();
        let g = Greeting::of(w);
        let align = w.arena.actors.get(w.player_id).map(|p| p.alignment);
        let align = nethacked_i18n::t_align(align.unwrap_or(Alignment::Neutral), w.locale);
        format!("{}, {} {} {}", g.name, align.to_lowercase(), g.race, g.role)
    }
}

/// C `DTHSZ`: the record's death text holds at most this many characters.
const DTHSZ: usize = 100;

// C: topten.c topten (t0->death): formatkiller(..., TRUE) on the killer
// name really_done has noted the Amulet on. The record keeps C's English.
fn record_death(w: &SimulationWorld, end: &GameEnd) -> String {
    let mut name = end.killer.text(end.how, Locale::En);
    name.push_str(amulet_note(w, end.how));
    let mut death: String = name.chars().take(DTHSZ).collect();
    if let Some(reason) = helpless_reason(w) {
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
    let ids = w.arena.items_carried_by(w.player_id);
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

/// C `gm.multi_reason` while the hero is helpless (C `multi < 0`). The sim
/// names only dressing; sleep and paralysis keep no reason, so C's
/// fallback "helpless" stands for them.
fn helpless_reason(w: &SimulationWorld) -> Option<&'static str> {
    if w.hero.afflictions.transient.helpless > 0 {
        return Some("helpless");
    }
    let dressing = w.equipment.dressing.as_ref()?;
    // C: do_wear.c accessory_or_armor_on ("dressing up"), armoroff ("disrobing")
    Some(if dressing.putting_on {
        "dressing up"
    } else {
        "disrobing"
    })
}

fn or_none(page: Vec<String>, none: bool, key: &str, loc: Locale) -> Vec<String> {
    if none {
        vec![Messages::dump_heading(key, loc).into()]
    } else {
        page
    }
}

/// yyyymmdd as yyyy-mm-dd.
fn date_text(date: u32) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date / 10_000,
        date / 100 % 100,
        date % 100
    )
}

/// Whether `w`'s game has ended, as the observation reports it.
pub(crate) fn game_over(w: &SimulationWorld) -> bool {
    let dead = w.arena.actors.get(w.player_id).is_none_or(|p| p.is_dead);
    w.game_end().is_some() || dead
}

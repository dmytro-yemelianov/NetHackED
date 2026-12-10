//! A1a: the end of the game at the command API (C `end.c done2`, `disclose`,
//! `really_done`; `do.c doup`; `rip.c genl_outrip`; `topten.c`), checked
//! against the C death, quit and escape traces.
//!
//! The traces were recorded in C's wizard mode: their `ask Die?`, `ask Save
//! bones?` and `ask Dump core?` lines are skipped, and the hero is named
//! "wizard" as there. No trace holds a score list (wizard mode prints "Since
//! you were in wizard mode, the score list will not be checked."): the rank
//! rule, the limits and the list's text below come from `topten.c`
//! (`topten`, `outentry`, `writeentry`).

use nethacked_agent::{
    insert_entry, parse_record, record_text, AgentSession, Answer, Command, EndSummary, PromptKind,
    Reply, TopTenEntry,
};
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::{
    CharacterConfig, EndHow, Gender, Killer, RaceId, RoleId, SimulationWorld, Tile,
};
use nethacked_types::{Alignment, Locale};

const WIZARD_ONLY: [&str; 3] = ["Die?", "Save bones?", "Dump core?"];

/// The trace's hero: a neutral human female Valkyrie named "wizard", with
/// the header's stats, no gold and no other actor.
fn hero(t: &Trace) -> SimulationWorld {
    let config = CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
    };
    let mut w = SimulationWorld::new_with_character(7, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    oracle::hero_from_header(&mut w, t);
    w.player_gold = 0;
    w.ending.umoney0 = 0;
    w
}

fn session(w: SimulationWorld) -> AgentSession {
    let mut s = AgentSession::new_with_world(w).unwrap();
    s.set_end_context(2026, 20261210, Vec::new());
    s
}

/// The die trace's world right after the jackal's last bite (turn 3).
fn died() -> AgentSession {
    let t = oracle::load("die-jackal-dywypi");
    let mut w = hero(&t);
    w.scheduler.turn = 3;
    w.end_game(EndHow::Died, Killer::an("jackal"));
    session(w)
}

/// One pass through the disclosure: `y` to every question, any key past
/// every page. Returns the questions, the pages and the summary.
fn disclose_all(s: &mut AgentSession) -> (Vec<String>, Vec<Vec<String>>, EndSummary) {
    let (mut answers, mut asked, mut pages) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..30 {
        match s.command(Command::Disclose, &answers) {
            Reply::Ask(p) => match p.kind {
                PromptKind::YesNo { .. } => {
                    asked.push(p.text);
                    answers.push(Answer::YesNo('y'));
                }
                PromptKind::Page { lines } => {
                    pages.push(lines);
                    answers.push(Answer::Cancel);
                }
                other => panic!("unexpected prompt {other:?}"),
            },
            Reply::Ended(summary) => return (asked, pages, summary),
            other => panic!("unexpected reply {other:?}"),
        }
    }
    panic!("the disclosure never ended")
}

fn trace_asks(t: &Trace) -> Vec<String> {
    let ask = |e: &TraceEvent| match e {
        TraceEvent::Ask(a) if !WIZARD_ONLY.contains(&a.as_str()) => Some(a.clone()),
        _ => None,
    };
    t.events.iter().filter_map(ask).collect()
}

/// The trace's end window: from the blank line before the tombstone (or
/// the farewell) to the blank line after "You were level ...".
fn trace_end_window(t: &Trace) -> Vec<String> {
    let win: Vec<String> = t
        .events
        .iter()
        .filter_map(|e| match e {
            TraceEvent::Win(w) => Some(w.clone()),
            _ => None,
        })
        .collect();
    let start = match win.iter().position(|l| l.trim() == "----------") {
        Some(i) => i - 1,
        None => win.iter().position(|l| l.starts_with("Farvel")).unwrap(),
    };
    let end = win
        .iter()
        .position(|l| l.starts_with("You were level"))
        .unwrap();
    win[start..=end + 1].to_vec()
}

fn end_window(pages: &[Vec<String>]) -> Vec<String> {
    let page = pages
        .iter()
        .find(|p| p.iter().any(|l| l.starts_with("Farvel")));
    let trim = |l: &String| l.trim_end().to_string();
    page.expect("end window").iter().map(trim).collect()
}

#[test]
fn dywypi_questions_in_c_order() {
    let mut s = died();
    let (asked, _, _) = disclose_all(&mut s);
    assert_eq!(asked, trace_asks(&oracle::load("die-jackal-dywypi")));
}

#[test]
fn tombstone_matches_c() {
    let mut s = died();
    let (_, pages, summary) = disclose_all(&mut s);
    let t = oracle::load("die-jackal-dywypi");
    assert_eq!(end_window(&pages), trace_end_window(&t));
    assert_eq!(summary.how, "killed by a jackal");
    assert_eq!(summary.score, 0);
}

#[test]
fn quit_asks_then_ends() {
    let t = oracle::load("quit-dywypi");
    let mut s = session(hero(&t));
    let Reply::Ask(p) = s.command(Command::Quit, &[]) else {
        panic!("no question");
    };
    assert_eq!(p.text, "Really quit without saving?");
    assert_eq!(
        p.kind,
        PromptKind::YesNo {
            choices: "yn".into()
        }
    );
    let no = s.command(Command::Quit, &[Answer::YesNo('n')]);
    assert!(matches!(no, Reply::Refused { ref message } if message.is_empty()));
    assert!(!s.get_observation().is_game_over);
    let Reply::Done { observation, .. } = s.command(Command::Quit, &[Answer::YesNo('y')]) else {
        panic!("the quit did not end the game");
    };
    assert!(observation.is_game_over);
    assert_eq!(observation.turn, 1);
    assert_eq!(s.world().game_end().map(|e| e.how), Some(EndHow::Quit));
    let (mut asked, pages, _) = disclose_all(&mut s);
    asked.insert(0, p.text);
    assert_eq!(asked, trace_asks(&t));
    assert_eq!(end_window(&pages), trace_end_window(&t));
}

#[test]
fn escape_asks_first() {
    let t = oracle::load("escape-dl1");
    let mut w = hero(&t);
    let at = w.arena.actors[w.player_id].coord;
    w.level.set_tile(at, Tile::Stairs { up: true });
    let mut s = session(w);
    let Reply::Ask(p) = s.command(Command::Up, &[]) else {
        panic!("no question");
    };
    assert_eq!(p.text, "Beware, there will be no return!  Still climb?");
    let no = s.command(Command::Up, &[Answer::YesNo('n')]);
    assert!(matches!(no, Reply::Refused { .. }));
    assert_eq!(s.world().depth, 1);
    assert!(!s.get_observation().is_game_over);
    let Reply::Done { observation, .. } = s.command(Command::Up, &[Answer::YesNo('y')]) else {
        panic!("the climb did not end the game");
    };
    assert!(observation.is_game_over);
    assert_eq!(s.world().game_end().map(|e| e.how), Some(EndHow::Escaped));
    let (mut asked, pages, _) = disclose_all(&mut s);
    asked.insert(0, p.text);
    assert_eq!(asked, trace_asks(&t));
    assert_eq!(end_window(&pages), trace_end_window(&t));
}

#[test]
fn q_skips_the_rest() {
    let mut s = died();
    let Reply::Ask(first) = s.command(Command::Disclose, &[]) else {
        panic!("no question");
    };
    assert_eq!(first.text, "Do you want your possessions identified?");
    assert_eq!(
        first.kind,
        PromptKind::YesNo {
            choices: "ynq".into()
        }
    );
    let q = s.command(Command::Disclose, &[Answer::YesNo('q')]);
    assert!(matches!(q, Reply::Ended(_)), "{q:?}");
    // Past the inventory page, `q` to the attributes: no more questions,
    // no tombstone, no score list.
    let answers = [Answer::YesNo('y'), Answer::Cancel, Answer::YesNo('q')];
    assert!(matches!(
        s.command(Command::Disclose, &answers),
        Reply::Ended(_)
    ));
    // Escape answers `q`, as C's yn_function does with `q` among the choices.
    let esc = [Answer::YesNo('n'), Answer::Cancel];
    assert!(matches!(
        s.command(Command::Disclose, &esc),
        Reply::Ended(_)
    ));
}

#[test]
fn dumplog_has_the_pieces() {
    let mut s = died();
    let (_, _, summary) = disclose_all(&mut s);
    let d = summary.dumplog;
    for piece in [
        "wizard, neutral human Valkyrie",
        "Inventory:",
        "Wizard the Valkyrie's attributes:",
        "Voluntary challenges:",
        "Game over:",
        "/    REST    \\",
        "|      jackal      |",
        "Farvel wizard the Valkyrie...",
        "You died in The Dungeons of Doom on dungeon level 1 with 0 points,",
        "and 0 pieces of gold, after 3 moves.",
        "No creatures were vanquished.",
        "Wizard the Stripling        St:",
        "Dlvl:1  $:0  HP:0(16) Pw:",
    ] {
        assert!(d.contains(piece), "no {piece:?} in\n{d}");
    }
    assert!(d.lines().any(|l| l.contains('@')), "no map in\n{d}");
}

fn entry(points: i64, name: &str, uid: i32) -> TopTenEntry {
    TopTenEntry {
        version: [5, 0, 0],
        points,
        deathdnum: 0,
        deathlev: 3,
        maxlvl: 5,
        hp: 0,
        maxhp: 20,
        deaths: 1,
        deathdate: 20261210,
        birthdate: 20261201,
        uid,
        plrole: "Val".into(),
        plrace: "Hum".into(),
        plgend: "Fem".into(),
        plalign: "Neu".into(),
        name: name.into(),
        death: "killed by a jackal".into(),
    }
}

#[test]
fn garbled_record_is_skipped() {
    let good =
        "5.0.0 1234 0 3 5 0 20 1 20261210 20261201 501 Val Hum Fem Neu alice,killed by a jackal\n";
    let other = "5.0.0 99 2 4 4 7 12 1 20261210 20261209 502 Wiz Elf Mal Cha bob,quit\n";
    let text = format!("{good}5.0.0 12 x garbage\nnot a record line\n{other}");
    let list = parse_record(&text);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], entry(1234, "alice", 501));
    assert_eq!(list[1].death, "quit");
    // C `writeentry` writes them back as they were read.
    assert_eq!(record_text(&list), format!("{good}{other}"));
    // Fewer than POINTSMIN points end C's list: such a line is skipped too.
    assert!(
        parse_record("5.0.0 0 0 1 1 0 16 1 20261210 20261210 0 Val Hum Fem Neu x,quit").is_empty()
    );
}

#[test]
fn record_rank_and_limits() {
    // Descending points; a tie goes below the old entry.
    let mut list = vec![entry(300, "a", 1), entry(200, "b", 2), entry(100, "c", 3)];
    assert_eq!(insert_entry(&mut list, entry(200, "d", 4)), Some(3));
    let points: Vec<i64> = list.iter().map(|e| e.points).collect();
    assert_eq!(points, [300, 200, 200, 100]);
    // PERSMAX (3) entries per uid and role: a fourth lower one is refused.
    let mut mine = vec![
        entry(300, "me", 9),
        entry(200, "me", 9),
        entry(100, "me", 9),
    ];
    assert_eq!(insert_entry(&mut mine, entry(50, "me", 9)), None);
    assert_eq!(mine.len(), 3);
    // A better one goes in and pushes the lowest out.
    assert_eq!(insert_entry(&mut mine, entry(250, "me", 9)), Some(2));
    let points: Vec<i64> = mine.iter().map(|e| e.points).collect();
    assert_eq!(points, [300, 250, 200]);
    // ENTRYMAX (100) entries in all.
    let mut full: Vec<TopTenEntry> = (0..100).map(|i| entry(1000 - i, "x", i as i32)).collect();
    assert_eq!(insert_entry(&mut full, entry(500, "y", 500)), None);
    assert_eq!(insert_entry(&mut full, entry(950, "y", 500)), Some(52));
    assert_eq!(full.len(), 100);
    assert_eq!(full.last().map(|e| e.points), Some(902));
    // Fewer than POINTSMIN points never make the list.
    assert_eq!(insert_entry(&mut Vec::new(), entry(0, "z", 0)), None);
}

#[test]
fn score_list_as_c_shows_it() {
    let t = oracle::load("quit-dywypi");
    let mut w = hero(&t);
    w.player_gold = 1000;
    let mut s = AgentSession::new_with_world(w).unwrap();
    let mut record = vec![entry(5000, "alice", 1)];
    record.extend((2..=12).map(|i| entry(5000 - i64::from(i) * 100, "x", i)));
    s.set_end_context(2026, 20261210, record);
    s.command(Command::Quit, &[Answer::YesNo('y')]);
    let (_, pages, summary) = disclose_all(&mut s);
    assert_eq!(summary.score, 1000);
    assert!(summary
        .record_line
        .starts_with("5.0.0 1000 0 1 1 16 16 0 20261210 20261210 0 Val Hum Fem Neu wizard,quit"));
    let list = pages.last().unwrap();
    assert_eq!(list[0], "You reached the 13th place on the top 100 list.");
    assert_eq!(list[1], "");
    assert_eq!(list[2], format!("{:<71}Hp [max]", " No  Points     Name"));
    // C `outentry`: wrapped before the hit point column, "-" for no HP.
    assert_eq!(
        list[3],
        "  1       5000  alice-Val-Hum-Fem-Neu died in The Dungeons of Doom on"
    );
    let second = format!("{:16}level 3 [max 5].  Killed by a jackal.", "");
    assert_eq!(list[4], format!("{second:<72}-  [20]"));
    // Ranks 1-3, a gap, then two above the new entry and the entry itself.
    let ranks: Vec<&str> = list[3..].iter().map(|l| l.get(..3).unwrap_or("")).collect();
    assert!(ranks.contains(&""));
    let n = list.len();
    assert_eq!(
        list[n - 2],
        " 13       1000  wizard-Val-Hum-Fem-Neu quit in The Dungeons of Doom"
    );
    let tail = format!("{:16}on level 1.", "");
    assert_eq!(list[n - 1], format!("{tail:<71}16  [16]"));
}

#[test]
fn ukrainian_flow_ends() {
    let mut s = died();
    s.set_locale(Locale::Uk).unwrap();
    let mut record = vec![entry(5000, "alice", 1)];
    record.push(entry(10, "bob", 2));
    s.set_end_context(2026, 20261210, record);
    let (asked, pages, summary) = disclose_all(&mut s);
    assert_eq!(asked[0], "Бажаєте розпізнати свої речі?");
    let stone = end_window(&pages);
    assert!(stone.iter().any(|l| l.contains("СПОЧИВАЙ")), "{stone:#?}");
    assert!(stone.iter().all(|l| l.chars().count() < 80));
    assert!(summary.dumplog.contains("Гру завершено:"));
    // The record keeps C's English death text.
    assert!(summary.record_line.ends_with("wizard,killed by a jackal\n"));
}

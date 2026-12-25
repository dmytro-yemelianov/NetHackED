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
use nethacked_arena::{DLevel, ItemId, ItemLocation};
use nethacked_data::ItemKindId;
use nethacked_sim::actions::equipment::Dressing;
use nethacked_sim::helpless::{DynamicReason, MultiReason};
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::progress::{A_CON, A_DEX, A_STR, A_WIS};
use nethacked_sim::{
    CharacterConfig, EndHow, Gender, Killer, RaceId, RoleId, SimulationWorld, Tile,
};
use nethacked_types::{Alignment, BranchId, Buc, Locale};

#[path = "support/made.rs"]
mod support_made;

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
        pettype: Default::default(),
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
    let ask = |s: &mut AgentSession| {
        assert!(matches!(s.command(Command::Up, &[]), Reply::Done { .. }));
        let Reply::Ask(p) = s.command(Command::Answer, &[]) else {
            panic!("no question");
        };
        p
    };
    let p = ask(&mut s);
    assert_eq!(p.text, "Beware, there will be no return!  Still climb?");
    s.command(Command::Answer, &[Answer::YesNo('n')]);
    assert_eq!(s.world().depth, 1);
    assert!(!s.get_observation().is_game_over);
    ask(&mut s);
    let Reply::Done { observation, .. } = s.command(Command::Answer, &[Answer::YesNo('y')]) else {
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

/// The die trace's world, changed by `f` before the jackal's last bite.
fn died_with(f: impl FnOnce(&mut SimulationWorld)) -> AgentSession {
    let t = oracle::load("die-jackal-dywypi");
    let mut w = hero(&t);
    w.scheduler.turn = 3;
    f(&mut w);
    w.end_game(EndHow::Died, Killer::an("jackal"));
    session(w)
}

fn attributes_page(s: &mut AgentSession) -> Vec<String> {
    let (_, pages, _) = disclose_all(s);
    let is_it = |p: &&Vec<String>| p.first().is_some_and(|l| l.ends_with("attributes:"));
    pages.iter().find(is_it).expect("attributes page").clone()
}

fn line_with(page: &[String], needle: &str) -> String {
    let found = page.iter().find(|l| l.contains(needle));
    found
        .unwrap_or_else(|| panic!("no {needle:?} in {page:#?}"))
        .clone()
}

/// The block after `heading` up to the next blank line.
fn block(lines: &[String], heading: &str) -> Vec<String> {
    let start = lines.iter().position(|l| l == heading).expect(heading) + 1;
    let rest = &lines[start..];
    let end = rest.iter().position(String::is_empty).unwrap_or(rest.len());
    rest[..end].to_vec()
}

fn trace_win(t: &Trace) -> Vec<String> {
    let win = |e: &TraceEvent| match e {
        TraceEvent::Win(w) => Some(w.clone()),
        _ => None,
    };
    t.events.iter().filter_map(win).collect()
}

// C: insight.c background_enlightenment, basics_enlightenment and
// one_characteristic against the death and quit traces.
#[test]
fn attributes_page_lines_match_c() {
    let t = oracle::load("die-jackal-dywypi");
    let page = attributes_page(&mut died());
    let win = trace_win(&t);
    for needle in ["experience point", "hit point", "energy points"] {
        assert_eq!(line_with(&page, needle), line_with(&win, needle));
    }
    let heading = "Final Characteristics:";
    assert_eq!(block(&page, heading), block(&win, heading));

    let t = oracle::load("quit-dywypi");
    let mut s = session(hero(&t));
    s.command(Command::Quit, &[Answer::YesNo('y')]);
    let page = attributes_page(&mut s);
    assert_eq!(block(&page, heading), block(&trace_win(&t), heading));
}

// C: insight.c background_enlightenment: the points still needed, "more"
// once some are earned, "was" for one, "for" from level 18, none at 30.
#[test]
fn experience_line_counts_what_is_missing() {
    let line = |exp: u64, level: u32| {
        let mut s = died_with(|w| {
            w.progress.exp = exp;
            w.arena.actors[w.player_id].level = level;
        });
        line_with(&attributes_page(&mut s), "experience point")
    };
    let cases = [
        (
            5,
            1,
            " You had 5 experience points, 15 more were needed to attain level 2.",
        ),
        (
            19,
            1,
            " You had 19 experience points, 1 more was needed to attain level 2.",
        ),
        (
            1,
            1,
            " You had 1 experience point, 19 more were needed to attain level 2.",
        ),
        (
            2_000_000,
            18,
            " You had 2000000 experience points, 560000 more were needed for level 19.",
        ),
        (300_000_000, 30, " You had 300000000 experience points."),
    ];
    for (exp, level, want) in cases {
        assert_eq!(line(exp, level), want);
    }
}

// C: insight.c basics_enlightenment: hit points and energy by their own rules.
#[test]
fn points_lines_follow_c() {
    let lines = |hp: (u32, u32), pw: (u32, u32)| {
        let mut s = died();
        let w = s.world_mut();
        let p = &mut w.arena.actors[w.player_id];
        (p.hp, p.max_hp) = hp;
        (w.player_pw, w.player_max_pw) = pw;
        let page = attributes_page(&mut s);
        (
            line_with(&page, "hit point"),
            line_with(&page, "energy points"),
        )
    };
    let (hp, pw) = lines((2, 2), (1, 1));
    assert_eq!(hp, " You had all 2 hit points.");
    assert_eq!(pw, " You had 1 out of 1 energy points (spell power).");
    let (hp, pw) = lines((1, 1), (0, 0));
    assert_eq!(hp, " You had 1 out of 1 hit point.");
    assert_eq!(pw, " You had no energy points (spell power).");
    let (_, pw) = lines((1, 1), (5, 5));
    assert_eq!(pw, " You had all 5 energy points (spell power).");
    let (_, pw) = lines((1, 1), (3, 5));
    assert_eq!(pw, " You had 3 out of 5 energy points (spell power).");
}

// C: insight.c one_characteristic (final): ACURR, then base and peak when
// they differ and the limit always; attrval prints 18/100.
#[test]
fn characteristics_show_base_peak_and_limit() {
    let mut s = died_with(|w| {
        let p = &mut w.progress;
        p.atemp[A_STR] = -1;
        p.attr_max[A_DEX] = 16;
        p.abon[A_CON] = 2;
        (p.attr_base[A_WIS], p.attr_max[A_WIS], p.abon[A_WIS]) = (8, 9, -1);
    });
    let page = attributes_page(&mut s);
    assert_eq!(
        block(&page, "Final Characteristics:"),
        [
            " Your strength was 16 (base:17, limit:18/100).",
            " Your dexterity was 15 (peak:16, limit:18).",
            " Your constitution was 20 (base:18, innate limit:18).",
            " Your intelligence was 10 (limit:18).",
            " Your wisdom was 7 (base:8, peak:9, limit:18).",
            " Your charisma was 7 (limit:18).",
        ]
    );
    let mut s = died_with(|w| {
        (w.progress.attr_base[A_STR], w.progress.attr_max[A_STR]) = (118, 118);
    });
    let page = attributes_page(&mut s);
    let st = line_with(&page, "strength");
    assert_eq!(st, " Your strength was 18/100 (limit:18/100).");
}

// C: topten.c formatkiller(..., TRUE): ", while <reason>" or ", while
// helpless" when the hero dies helpless (multi < 0).
#[test]
fn record_death_says_while_helpless() {
    let record = |f: fn(&mut SimulationWorld)| {
        let (_, _, summary) = disclose_all(&mut died_with(f));
        summary.record_line
    };
    let asleep = record(|w| w.hero.afflictions.transient.helpless = 5);
    assert!(
        asleep.ends_with("wizard,killed by a jackal, while helpless\n"),
        "{asleep}"
    );
    let dressing = record(|w| {
        let item = w.arena.items_carried_by(w.player_id)[0];
        w.set_dressing(Some(Dressing {
            item,
            putting_on: true,
            turns_left: 3,
        }));
    });
    assert!(dressing.ends_with(",killed by a jackal, while dressing up\n"));
    let disrobing = record(|w| {
        let item = w.arena.items_carried_by(w.player_id)[0];
        w.set_dressing(Some(Dressing {
            item,
            putting_on: false,
            turns_left: 3,
        }));
    });
    assert!(disrobing.ends_with(",killed by a jackal, while disrobing\n"));
    // The tombstone keeps the plain text (rip.c passes FALSE).
    let mut s = died_with(|w| w.hero.afflictions.transient.helpless = 5);
    let (_, _, summary) = disclose_all(&mut s);
    assert_eq!(summary.how, "killed by a jackal");
}

fn carry(w: &mut SimulationWorld, kind: ItemKindId) {
    let loc = ItemLocation::CarriedBy(w.player_id);
    let item = w.ruleset.create_item_record_by_id(kind, loc, Buc::Uncursed);
    w.arena.spawn_item(item.unwrap());
}

// C: end.c really_done: the record's killer name notes the Amulet.
#[test]
fn record_death_notes_the_amulet() {
    let mut s = died_with(|w| carry(w, ItemKindId::AMULET_OF_YENDOR));
    let (_, _, summary) = disclose_all(&mut s);
    assert!(summary
        .record_line
        .ends_with("wizard,killed by a jackal (with the Amulet)\n"));
    assert_eq!(summary.how, "killed by a jackal");

    let t = oracle::load("escape-dl1");
    let mut w = hero(&t);
    carry(&mut w, ItemKindId::FAKE_AMULET_OF_YENDOR);
    // the note follows the kind, not the name
    for (_, item) in w.arena.items.iter_mut() {
        if item.name.contains("imitation") {
            item.name = "plastic toy".into();
        }
    }
    let at = w.arena.actors[w.player_id].coord;
    w.level.set_tile(at, Tile::Stairs { up: true });
    let mut s = session(w);
    s.command(Command::Up, &[]);
    s.command(Command::Answer, &[Answer::YesNo('y')]);
    let (_, pages, summary) = disclose_all(&mut s);
    assert!(
        summary
            .record_line
            .ends_with("wizard,escaped (with a fake Amulet)\n"),
        "{}",
        summary.record_line
    );
    // The words, across C's wrap at the hit point column.
    let list = pages.last().unwrap().join(" ");
    let words: Vec<&str> = list.split_whitespace().collect();
    let text = words.join(" ");
    assert!(
        text.contains("escaped the dungeon with a fake Amulet [max level 1]."),
        "{text}"
    );
}

/// GR26-6. An escape from the Astral Plane is a disgrace, whatever fake she carries.
// C: end.c really_done
#[test]
fn an_escape_from_the_astral_plane_is_recorded_as_a_disgrace() {
    let mut w = hero(&oracle::load("escape-dl1"));
    carry(&mut w, ItemKindId::FAKE_AMULET_OF_YENDOR);
    w.current_branch = BranchId::ElementalPlanes;
    w.dungeon.topology.astral_level = w.u_uz();
    w.end_game(EndHow::Escaped, Killer::default());
    let (_, _, summary) = disclose_all(&mut session(w));
    let line = summary.record_line;
    assert!(
        line.ends_with(",escaped (in celestial disgrace)\n"),
        "{line}"
    );
}

fn d_level(branch: BranchId, level: usize) -> DLevel {
    DLevel {
        dnum: branch as i16,
        dlevel: level as i16,
    }
}

// C: dungeon.c print_mapseen: the dungeon's name alone while only its
// entry level was reached, else "levels A to B"; "are" after an
// ascension, "left from" after an escape, "were" otherwise.
#[test]
fn overview_heading_and_mark_as_c() {
    let overview = |s: &mut AgentSession| {
        let (_, pages, _) = disclose_all(s);
        let is_it = |p: &&Vec<String>| p.first().is_some_and(|l| l.starts_with("The Dungeons"));
        pages.iter().find(is_it).expect("overview").clone()
    };
    let page = overview(&mut died());
    assert_eq!(
        page,
        [
            "The Dungeons of Doom:",
            "   Level 1: <- You were here.",
            "      Final resting place for",
            "         you, killed by a jackal.",
        ]
    );

    let mut s = died_with(|w| {
        w.init_mapseen(d_level(BranchId::DungeonsOfDoom, 2));
        w.depth = 2;
        w.dungeon.dungeons[0].dunlev_ureached = 2;
    });
    assert_eq!(
        overview(&mut s)[..3],
        [
            "The Dungeons of Doom: levels 1 to 2",
            "   Level 1:",
            "   Level 2: <- You were here.",
        ]
    );

    let t = oracle::load("die-jackal-dywypi");
    let mut w = hero(&t);
    w.end_game(EndHow::Ascended, Killer::bare("ascended"));
    let page = overview(&mut session(w));
    assert_eq!(page[1], "   Level 1: <- You are here.");
}

// C: dungeon.c print_mapseen depthstart, end.c really_done and topten.c
// deathlev: a branch is told by its depth, and Sokoban climbs.
#[test]
fn a_branch_is_told_by_its_depth() {
    let in_branch = |branch, level, before: &[(BranchId, usize)]| {
        died_with(|w| {
            support_made::made(w);
            w.dungeon.mapseen.clear();
            for &(b, l) in before.iter().chain(&[(branch, level)]) {
                w.init_mapseen(d_level(b, l));
                w.dungeon.dungeons[b as usize].dunlev_ureached = l as i16;
            }
            (w.current_branch, w.depth) = (branch, level);
        })
    };
    let pages = |s: &mut AgentSession| {
        let (_, pages, _) = disclose_all(s);
        pages.concat()
    };
    let has = |all: &[String], line: &str| assert!(all.iter().any(|l| l == line), "{all:#?}");

    let mut s = in_branch(
        BranchId::GnomishMines,
        2,
        &[(BranchId::DungeonsOfDoom, 1), (BranchId::GnomishMines, 1)],
    );
    let end = s.world().game_end().unwrap().clone();
    assert_eq!((end.depth, end.deepest), (5, 5));
    let all = pages(&mut s);
    has(&all, "The Gnomish Mines: levels 4 to 5");
    has(&all, "   Level 4:");
    has(&all, "   Level 5: <- You were here.");
    has(&all, " You were in the Gnomish Mines, on level 5.");

    let mut s = in_branch(BranchId::Sokoban, 2, &[(BranchId::Sokoban, 4)]);
    let all = pages(&mut s);
    // she entered it 6 deep, at its fourth level
    has(&all, "Sokoban: levels 6 up to 4");
    has(&all, "   Level 4: <- You were here.");
}

// C: topten.c outentry: the Planes by name, in the player's language.
#[test]
fn score_list_names_the_planes() {
    let planes = |loc| {
        let mut s = died();
        s.set_locale(loc).unwrap();
        let mut astral = entry(9000, "astra", 1);
        (astral.deathdnum, astral.deathlev) = (7, -5);
        let mut water = entry(8000, "aqua", 2);
        (water.deathdnum, water.deathlev) = (7, -4);
        s.set_end_context(2026, 20261210, vec![astral, water]);
        let (_, pages, _) = disclose_all(&mut s);
        pages.last().unwrap().join("\n")
    };
    let en = planes(Locale::En);
    assert!(
        en.contains("astra-Val-Hum-Fem-Neu died on the Astral Plane."),
        "{en}"
    );
    assert!(
        en.contains("aqua-Val-Hum-Fem-Neu died on the Plane of Water."),
        "{en}"
    );
    let uk = planes(Locale::Uk);
    assert!(!uk.contains(" on the "), "{uk}");
}

// ---- K2: the score's valuables, the dumplog's time and spells ----

/// Carries `n` of `kind` at `at` and returns the item.
fn put(w: &mut SimulationWorld, kind: ItemKindId, n: u32, at: ItemLocation) -> ItemId {
    let mut item = w.ruleset.create_item_record_by_id(kind, at, Buc::Uncursed);
    let item = item.as_mut().expect("item kind");
    item.quantity = n;
    w.arena.spawn_item(item.clone())
}

/// The escape trace's hero, changed by `f`, climbed out of the dungeon.
fn escaped_with(f: impl FnOnce(&mut SimulationWorld)) -> AgentSession {
    let t = oracle::load("escape-dl1");
    let mut w = hero(&t);
    f(&mut w);
    let at = w.arena.actors[w.player_id].coord;
    w.level.set_tile(at, Tile::Stairs { up: true });
    let mut s = session(w);
    s.command(Command::Up, &[]);
    s.command(Command::Answer, &[Answer::YesNo('y')]);
    s
}

// C: end.c really_done (ESCAPED): get_valuables over the inventory and
// container contents (artifacts left out, every glass in one slot),
// u.urexp += count * oc_cost, then sort_valuables (most first) and the
// "%8ld %s (worth %ld %s)," lines after the points line. The trace's
// escape has 0 points; ruby 3500, emerald 2500, jacinth 3250, both amulets
// 150 and glass 0 (objects.h). artifact_score adds 5/2 of the Eye's 4000.
#[test]
fn escape_counts_and_lists_valuables_as_c() {
    let mut s = escaped_with(|w| {
        let me = ItemLocation::CarriedBy(w.player_id);
        put(w, ItemKindId::JACINTH, 1, me.clone());
        put(w, ItemKindId::RUBY, 2, me.clone());
        put(w, ItemKindId::WORTHLESS_RED_GLASS, 3, me.clone());
        put(w, ItemKindId::EMERALD, 2, me.clone());
        put(w, ItemKindId::AMULET_VERSUS_POISON, 1, me.clone());
        let sack = put(w, ItemKindId::SACK, 1, me.clone());
        put(
            w,
            ItemKindId::AMULET_OF_ESP,
            1,
            ItemLocation::InContainer(sack),
        );
        put(
            w,
            ItemKindId::WORTHLESS_BLUE_GLASS,
            1,
            ItemLocation::InContainer(sack),
        );
        let eye = put(w, ItemKindId::ART_EYE_OF_THE_AETHIOPICA, 1, me);
        assert!(w.arena.items.get(eye).unwrap().artifact_id.is_some());
    });
    let (_, pages, summary) = disclose_all(&mut s);
    assert_eq!(summary.score, 25_550);
    assert!(
        summary.record_line.starts_with("5.0.0 25550 "),
        "{}",
        summary.record_line
    );
    let window = end_window(&pages);
    let at = window
        .iter()
        .position(|l| l.starts_with("You escaped"))
        .unwrap();
    let expected = [
        "You escaped from the dungeon with 25550 points,",
        "       4 worthless pieces of colored glass,",
        "       2 rubies (worth 7000 zorkmids),",
        "       2 emeralds (worth 5000 zorkmids),",
        "       1 jacinth stone (worth 3250 zorkmids),",
        "       1 amulet of ESP (worth 150 zorkmids),",
        "       1 amulet versus poison (worth 150 zorkmids),",
        "and 0 pieces of gold, after 2 moves.",
    ];
    assert_eq!(window[at..at + expected.len()], expected);
    for line in expected {
        assert!(summary.dumplog.contains(&format!("{line}\n")), "{line}");
    }
}

/// 500 gold in a sack and 4500 in a bag within it.
fn stash_5000(w: &mut SimulationWorld) {
    let sack = put(w, ItemKindId::SACK, 1, ItemLocation::CarriedBy(w.player_id));
    let bag = put(w, ItemKindId::SACK, 1, ItemLocation::InContainer(sack));
    for (n, at) in [(500, sack), (4500, bag)] {
        put(w, ItemKindId::GOLD_PIECE, n, ItemLocation::InContainer(at));
    }
}

// C: end.c really_done (umoney += hidden_gold(TRUE), gd.done_money), rip.c
// genl_outrip, insight.c basics_enlightenment. A death costs a tenth.
#[test]
fn the_end_counts_the_gold_in_her_containers() {
    let mut s = escaped_with(stash_5000);
    let (_, pages, summary) = disclose_all(&mut s);
    assert_eq!(summary.score, 5000);
    assert!(end_window(&pages).contains(&"and 5000 pieces of gold, after 2 moves.".into()));

    for (purse, wallet, stashed) in [
        (0, "was empty, but", "5000 zorkmids"),
        (20, "contained 20 zorkmids, and", "5000 more"),
    ] {
        let mut s = died_with(|w| {
            stash_5000(w);
            w.player_gold = purse;
        });
        let (_, pages, summary) = disclose_all(&mut s);
        let all = 5000 + purse;
        assert_eq!(summary.score, i64::from(all - all / 10));
        let shown = [
            format!("{all} Au"),
            format!("and {all} pieces of gold, after 3 moves."),
            format!(" Your wallet {wallet}\n you had {stashed} stashed away in your pack."),
        ];
        let window = end_window(&pages).join("\n");
        for line in &shown[..2] {
            assert!(window.contains(line), "{line:?} in\n{window}");
        }
        for line in &shown {
            assert!(summary.dumplog.contains(line), "{line:?}");
        }
    }
}

// C: end.c really_done: valuables count only for ESCAPED and ASCENDED.
#[test]
fn a_death_counts_no_valuables() {
    let mut s = died_with(|w| {
        let me = ItemLocation::CarriedBy(w.player_id);
        put(w, ItemKindId::RUBY, 2, me);
    });
    let (_, _, summary) = disclose_all(&mut s);
    assert_eq!(summary.score, 0);
    // the inventory lists the rubies; the valuables list gives their worth
    assert!(!summary.dumplog.contains("(worth"));
}

#[test]
fn ukrainian_valuables_lines() {
    let mut s = escaped_with(|w| {
        let me = ItemLocation::CarriedBy(w.player_id);
        put(w, ItemKindId::RUBY, 2, me.clone());
        put(w, ItemKindId::WORTHLESS_RED_GLASS, 1, me);
    });
    s.set_locale(Locale::Uk).unwrap();
    let (_, _, summary) = disclose_all(&mut s);
    let d = summary.dumplog;
    assert!(
        d.contains("       2 шт. рубін (вартістю 7000 зоркмідів),\n"),
        "{d}"
    );
    assert!(
        d.contains("       1 шт. нікчемного кольорового скла,\n"),
        "{d}"
    );
}

// C: end.c dump_everything: "Game began %4.4s-%2.2s-%2.2s %2.2s:%2.2s:%2.2s,
// ended ...". The session keeps no start time, so the start is the date.
#[test]
fn dumplog_writes_the_end_time() {
    let dates = |s: &mut AgentSession| {
        let (_, _, summary) = disclose_all(s);
        let line = summary
            .dumplog
            .lines()
            .find(|l| l.starts_with("Game began"));
        line.unwrap().to_string()
    };
    let mut s = died();
    assert_eq!(dates(&mut s), "Game began 2026-12-10, ended 2026-12-10.");
    s.set_end_time(142_305);
    let with_time = "Game began 2026-12-10, ended 2026-12-10 14:23:05.";
    assert_eq!(dates(&mut s), with_time);
    // The context set later keeps the time.
    s.set_end_context(2026, 20_261_210, Vec::new());
    assert_eq!(dates(&mut s), with_time);
    s.set_end_time(90_005);
    assert_eq!(
        dates(&mut s),
        "Game began 2026-12-10, ended 2026-12-10 09:00:05."
    );
    // No clock shows 24:61:00: the time is unknown again.
    s.set_end_time(246_100);
    assert_eq!(dates(&mut s), "Game began 2026-12-10, ended 2026-12-10.");
}

// C: end.c dump_everything: enlightenment, a blank line, (the gamelog,)
// then spell.c show_spells: "You didn't know any spells." and a blank line,
// then weapon.c show_skills: "Skills:", each range's heading and its
// unrestricted skills as the dump window writes a menu (" %s"), names
// padded to the longest, and dump_end_menu("")'s blank line.
#[test]
fn dumplog_says_no_spells_as_c() {
    let mut s = died();
    let (_, _, summary) = disclose_all(&mut s);
    let spells = "\n\nYou didn't know any spells.\n\nSkills:\n Fighting Skills\n";
    assert!(summary.dumplog.contains(spells), "{}", summary.dumplog);
    let rows = [
        "   bare handed combat [Unskilled]\n",
        "   two weapon combat  [Unskilled]\n",
        " Weapon Skills\n   dagger             [Basic]\n",
        "   spear              [Basic]\n",
        "   sling              [Unskilled]\n Spellcasting Skills\n",
        "   escape spells      [Unskilled]\n\nVoluntary challenges:\n",
    ];
    for row in rows {
        assert!(summary.dumplog.contains(row), "{row:?}");
    }
    assert!(!summary.dumplog.contains("   knife"), "a restricted skill");

    let mut s = died();
    s.set_locale(Locale::Uk).unwrap();
    let (_, _, summary) = disclose_all(&mut s);
    assert!(summary
        .dumplog
        .contains("\nВи не знали жодного закляття.\n\n"));

    // A caster's lines need the engine's spell failure and retention: no
    // section rather than a wrong one.
    let mut s = died_with(|w| {
        w.spells.spl_book.push(nethacked_sim::spell::Spell {
            sp_id: nethacked_data::ItemKindId::SPE_FORCE_BOLT,
            sp_lev: 1,
            sp_know: 20_000,
        })
    });
    let (_, _, summary) = disclose_all(&mut s);
    assert!(!summary.dumplog.contains("know any spells"));
}

// C: topten.c formatkiller: ", while %s" with gm.multi_reason while multi < 0;
// eat.c newuhs names fainting "fainted from lack of food".
#[test]
fn record_death_says_while_fainted() {
    let t = oracle::load("die-jackal-dywypi");
    let mut w = hero(&t);
    w.moveloop.debug_hunger = false;
    w.player_nutrition = 2;
    let mut s = session(w);
    for _ in 0..2 {
        s.command(Command::Wait, &[]);
    }
    assert_eq!(s.world().multi_reason(), Some("fainted from lack of food"));
    s.world_mut().end_game(EndHow::Died, Killer::an("jackal"));
    let (_, _, summary) = disclose_all(&mut s);
    let death = "wizard,killed by a jackal, while fainted from lack of food\n";
    assert!(
        summary.record_line.ends_with(death),
        "{}",
        summary.record_line
    );
}

// C: topten.c formatkiller: ", while %s" with the text uhitm.c
// dynamic_multi_reason wrote ("paralyzed by a gelatinous cube").
#[test]
fn record_death_says_who_paralysed_the_hero() {
    let (_, _, summary) = disclose_all(&mut died_with(|w| {
        w.hero.afflictions.transient.helpless = 5;
        let text = "paralyzed by a gelatinous cube".into();
        let why = DynamicReason { m_id: 9, text };
        w.moveloop.multi_reason = Some(MultiReason::Dynamic(why));
    }));
    let death = "killed by a jackal, while paralyzed by a gelatinous cube\n";
    let line = summary.record_line;
    assert!(line.ends_with(death), "{line}");
}

// C: end.c fixup_death: death_fixups[] turns "died of starvation, while
// fainted from lack of food" into "..., while fainted".
#[test]
fn starving_while_fainted_records_fainted() {
    let t = oracle::load("die-jackal-dywypi");
    let mut w = hero(&t);
    w.moveloop.debug_hunger = false;
    w.player_nutrition = 2;
    let mut s = session(w);
    let mut said = Vec::new();
    for _ in 0..2 {
        said.extend(reply_messages(s.command(Command::Wait, &[])));
    }
    assert!(said.iter().any(|m| m == "You faint from lack of food."));
    // C newuhs: below -(100 + 10 * Con) she starves on the turns rn2 allows.
    s.world_mut().player_nutrition = -1000;
    let mut said = Vec::new();
    for _ in 0..60 {
        said = reply_messages(s.command(Command::Wait, &[]));
        if said.iter().any(|m| m == "You die from starvation.") {
            break;
        }
    }
    assert!(
        said.iter().any(|m| m == "You die from starvation."),
        "{said:?}"
    );
    let (_, _, summary) = disclose_all(&mut s);
    assert!(
        summary
            .record_line
            .ends_with("died of starvation, while fainted\n"),
        "{}",
        summary.record_line
    );
}

/// The messages of a step that kept the session going or ended it.
fn reply_messages(r: Reply) -> Vec<String> {
    match r {
        Reply::Done { messages, .. } => messages,
        other => panic!("step: {other:?}"),
    }
}

// ---- A3: the disclosure names the pack as C's `done` leaves it ----

/// Carries a potion of healing the hero has not identified and has not
/// looked at up close.
fn with_unknown_potion(w: &mut SimulationWorld) {
    let me = ItemLocation::CarriedBy(w.player_id);
    let id = put(w, ItemKindId::POT_HEALING, 1, me);
    let obj = &mut w.arena.items.get_mut(id).unwrap().obj;
    (obj.known, obj.dknown, obj.bknown) = (false, false, false);
}

// C: end.c really_done identifies the pack (`discover_object`, `known`,
// `bknown`, `dknown`) before `disclose` shows it; display_inventory lists
// it by class, as the dumplog's menu does (" heading", "  a - object").
#[test]
fn the_disclosure_and_the_dumplog_list_the_identified_pack_by_class() {
    let mut s = died_with(with_unknown_potion);
    let before: Vec<String> = s.inventory().into_iter().map(|i| i.name).collect();
    assert!(before
        .iter()
        .any(|n| n.contains("potion") && !n.contains("healing")));
    let (_, pages, summary) = disclose_all(&mut s);
    let page = &pages[0];
    assert_eq!(page[0], "Weapons", "{page:?}");
    assert!(
        page.iter()
            .any(|l| l.contains(" - ") && l.contains("potion of healing")),
        "{page:?}"
    );
    let d = summary.dumplog;
    assert!(d.contains("Inventory:\n Weapons\n  a - "), "{d}");
    assert!(d.contains("\n Potions\n  "), "{d}");
    assert!(d.contains("potion of healing"), "{d}");
}

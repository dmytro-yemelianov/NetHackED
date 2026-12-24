//! The end of a game: drive `Command::Disclose` to `Ended`, then keep the
//! high-score list (`<data dir>/record`) and the dumplog
//! (`<data dir>/dumplog/<name>-<turn>.txt`). The engine decides every question,
//! page and score line; the terminal asks, shows and moves files.

use crate::app::{ask_answer, draw, App};
use crate::saves::{data_dir, safe_name};
use nethacked_agent::{
    insert_entry, parse_record, record_text, AgentSession, Answer, Command, EndSummary, PromptKind,
    Reply,
};
use std::io::{self, Stdout};
use std::path::{Path, PathBuf};

/// `(year, yyyymmdd)` of a Unix time in seconds (proleptic Gregorian, UTC).
pub(crate) fn civil_date(secs: u64) -> (i32, u32) {
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year as i32, (year * 10_000 + month * 100 + day) as u32)
}

fn record_path(dir: &Path) -> PathBuf {
    dir.join("record")
}

/// The record file's entries; a missing or garbled file reads as empty.
fn read_record(dir: &Path) -> Vec<nethacked_agent::TopTenEntry> {
    let text = std::fs::read(record_path(dir)).unwrap_or_default();
    parse_record(&String::from_utf8_lossy(&text))
}

/// `(year, yyyymmdd, hhmmss)` from the output of `date +%Y%m%d%H%M%S`.
fn parse_local_stamp(out: &str) -> Option<(i32, u32, u32)> {
    let text = out.trim();
    if text.len() != 14 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let date: u32 = text[..8].parse().ok()?;
    let time: u32 = text[8..].parse().ok()?;
    if time / 10_000 > 23 || time / 100 % 100 > 59 || time % 100 > 60 {
        return None;
    }
    Some(((date / 10_000) as i32, date, time))
}

/// Now in local time, date and time from one `date` call so they cannot
/// disagree (C `calendar.c yyyymmdd`, `hhmmss` use `localtime`); UTC when the
/// system `date` is not there.
fn local_stamp() -> (i32, u32, u32) {
    let local = std::process::Command::new("date")
        .arg("+%Y%m%d%H%M%S")
        .output()
        .ok()
        .and_then(|o| parse_local_stamp(&String::from_utf8_lossy(&o.stdout)));
    local.unwrap_or_else(|| {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (year, date) = civil_date(secs);
        let day = secs % 86_400;
        (
            year,
            date,
            (day / 3_600 * 10_000 + day / 60 % 60 * 100 + day % 60) as u32,
        )
    })
}

/// Give the session the year, the date and the record it ends against. Called
/// again when the end flow starts: C takes the time in `really_done`.
pub(crate) fn set_context(session: &mut AgentSession, dir: &Path) {
    let (year, date, time) = local_stamp();
    session.set_end_context(year, date, read_record(dir));
    session.set_end_time(time);
}

/// Add this game's line to the record file (C `topten`'s rewrite).
fn update_record(dir: &Path, line: &str) -> io::Result<()> {
    let mut list = read_record(dir);
    if let Some(entry) = parse_record(line).pop() {
        insert_entry(&mut list, entry);
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(record_path(dir), record_text(&list))
}

fn write_dumplog(dir: &Path, name: &str, turn: u64, text: &str) -> io::Result<()> {
    let folder = dir.join("dumplog");
    std::fs::create_dir_all(&folder)?;
    std::fs::write(folder.join(format!("{}-{turn}.txt", safe_name(name))), text)
}

/// Keep what the end produced; a failed write is said on the top line.
fn keep_results(app: &mut App, dir: &Path, summary: &EndSummary) {
    let world = app.session.world();
    let name = world
        .arena
        .actors
        .get(world.player_id)
        .map_or(String::new(), |p| p.name.clone());
    let turn = world.scheduler.turn;
    let results = update_record(dir, &summary.record_line)
        .and_then(|()| write_dumplog(dir, &name, turn, &summary.dumplog));
    if let Err(e) = results {
        app.message = format!("{}: {e}", dir.display());
    }
}

/// C `end.c done`'s tail: the questions and pages, the tombstone, the score
/// list, then `Ended`. Leaves the session done.
pub(crate) fn run_end_flow(stdout: &mut Stdout, app: &mut App) -> io::Result<()> {
    // C `tty_yn_function` calls `more()` first: the last death page ("You
    // die...") is read before the first question.
    let last = std::mem::take(&mut app.message);
    if !last.is_empty() {
        draw(stdout, app, &format!("{last} {}", app.session.more_label()))?;
        crate::app::read_key(stdout)?;
    }
    set_context(&mut app.session, &data_dir());
    let mut answers = Vec::new();
    loop {
        match app.session.command(Command::Disclose, &answers) {
            Reply::Ask(prompt) => answers.push(ask_answer(stdout, app, &prompt)?),
            Reply::Ended(summary) => {
                keep_results(app, &data_dir(), &summary);
                break;
            }
            Reply::Refused { message } => {
                app.message = message;
                break;
            }
            Reply::Done { .. } | Reply::Saved { .. } => break,
        }
    }
    // The results are kept: a hangup from here on has nothing left to do.
    app.done = true;
    let note = std::mem::take(&mut app.message);
    if !note.is_empty() {
        draw(stdout, app, &note)?;
        crate::app::read_key(stdout)?;
    }
    Ok(())
}

/// C `done()` after a hangup (`done_hup`): nothing is drawn or asked. The
/// disclosure questions are skipped (`done_stopprint`), the record line and
/// the dumplog are kept. Leaves the session done.
pub(crate) fn end_without_input(app: &mut App, dir: &Path) {
    set_context(&mut app.session, dir);
    let mut answers = Vec::new();
    loop {
        match app.session.command(Command::Disclose, &answers) {
            Reply::Ask(prompt) => answers.push(match prompt.kind {
                PromptKind::YesNo { .. } => Answer::YesNo('n'),
                _ => Answer::Cancel,
            }),
            Reply::Ended(summary) => {
                keep_results(app, dir, &summary);
                break;
            }
            _ => break,
        }
    }
    app.done = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quit_app(dir: &Path) -> App {
        use nethacked_agent::Answer;
        let mut session = AgentSession::new(3).unwrap();
        set_context(&mut session, dir);
        session.command(Command::Quit, &[]);
        session.command(Command::Quit, &[Answer::YesNo('y')]);
        App {
            session,
            seed: 3,
            message: String::new(),
            save_file: dir.join("save/hero.ned"),
            done: false,
            farewell: None,
        }
    }

    #[test]
    fn a_dead_hero_is_not_saved_after_a_hangup_but_the_end_is_kept() {
        let dir = std::env::temp_dir().join(format!("nh-tui-hupend-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = quit_app(&dir);
        assert!(app.session.world().game_end().is_some());
        crate::app::end_after_hangup(&mut app, &dir).unwrap();
        assert!(app.done);
        assert!(record_path(&dir).exists(), "the record line is kept");
        assert!(!app.save_file.exists(), "a dead hero is not saved");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// C `dosacrifice` on the Astral high altar, then the end without a
    /// terminal: her words and her line in the record.
    #[test]
    fn an_ascension_ends_with_her_words_and_her_line() {
        use nethacked_agent::Answer;
        use nethacked_types::Locale;
        for (locale, words) in [
            (Locale::En, "You went to your reward with"),
            (Locale::Uk, "Ви отримали свою нагороду з"),
        ] {
            let dir = std::env::temp_dir()
                .join(format!("nh-tui-ascend-{}-{locale:?}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let mut app = quit_app(&dir);
            let mut s = AgentSession::new(19).unwrap();
            s.set_dev(true);
            s.set_locale(locale).unwrap();
            // a game of no points is not recorded (C topten): she has gold
            let stage = r#"{"goto":"astral","items":[{"name":"gold piece","qty":500},
                {"name":"Amulet of Yendor"}]}"#;
            s.stage(stage).unwrap();
            s.stage(r#"{"terrain":[{"kind":"high_altar"}]}"#).unwrap();
            let amulet = s.inventory().last().unwrap().letter;
            let offered = s.command(Command::Offer, &[Answer::Item(amulet)]);
            assert!(matches!(offered, Reply::Done { observation, .. } if observation.is_game_over));
            app.session = s;
            crate::app::end_after_hangup(&mut app, &dir).unwrap();
            assert!(app.done && !app.save_file.exists());
            let record = std::fs::read_to_string(record_path(&dir)).unwrap();
            assert!(record.contains(",ascended"), "{record}");
            let log = std::fs::read_dir(dir.join("dumplog")).unwrap().next();
            let log = std::fs::read_to_string(log.unwrap().unwrap().path()).unwrap();
            assert!(log.contains(words), "{log}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_date(0), (1970, 19_700_101));
        assert_eq!(civil_date(1796860800), (2026, 20_261_210));
        assert_eq!(civil_date(951_782_400), (2000, 20_000_229));
    }

    #[test]
    fn local_stamp_parses_date_output_only() {
        assert_eq!(
            parse_local_stamp("20270101142305\n"),
            Some((2027, 20_270_101, 142_305))
        );
        assert_eq!(
            parse_local_stamp("20270101000000"),
            Some((2027, 20_270_101, 0))
        );
        assert_eq!(parse_local_stamp("20270101246000"), None);
        assert_eq!(parse_local_stamp("2027-01-01"), None);
        assert_eq!(parse_local_stamp("20270101"), None);
        assert_eq!(parse_local_stamp(""), None);
        let (year, date, time) = local_stamp();
        assert_eq!(year as u32, date / 10_000);
        assert!(time / 10_000 < 24);
    }

    #[test]
    fn garbled_or_missing_record_reads_empty_and_is_rewritten() {
        let dir = std::env::temp_dir().join(format!("nh-tui-rec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(read_record(&dir).is_empty());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(record_path(&dir), [0xff, 0xfe, b'x', b'\n', 0, 1]).unwrap();
        assert!(read_record(&dir).is_empty());
        update_record(&dir, "garbage").unwrap();
        assert!(read_record(&dir).is_empty());
        assert!(record_path(&dir).exists());
        write_dumplog(&dir, "a b", 5, "log").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("dumplog/a_b-5.txt")).unwrap(),
            "log"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quit_ends_through_disclose_and_writes_a_fresh_record() {
        use nethacked_agent::{Answer, PromptKind};
        let dir = std::env::temp_dir().join(format!("nh-tui-end-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut session = AgentSession::new(3).unwrap();
        set_context(&mut session, &dir);
        let Reply::Ask(_) = session.command(Command::Quit, &[]) else {
            panic!("quit asks");
        };
        let Reply::Done { observation, .. } = session.command(Command::Quit, &[Answer::YesNo('y')])
        else {
            panic!("quit ends");
        };
        assert!(observation.is_game_over);
        let mut answers = Vec::new();
        let summary = loop {
            match session.command(Command::Disclose, &answers) {
                Reply::Ask(p) => answers.push(match p.kind {
                    PromptKind::YesNo { .. } => Answer::YesNo('n'),
                    _ => Answer::Cancel,
                }),
                Reply::Ended(s) => break s,
                other => panic!("unexpected {other:?}"),
            }
        };
        update_record(&dir, &summary.record_line).unwrap();
        assert!(record_path(&dir).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_lines_fit_a_narrow_terminal() {
        let session = AgentSession::new(3).unwrap();
        for width in [0, 1, 20, 40, 59, 80] {
            for line in session.status_lines(width, true, true) {
                assert!(line.chars().count() <= width.max(1), "{width}: {line}");
            }
        }
    }
}

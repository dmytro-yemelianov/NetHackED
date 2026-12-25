//! The host's time: C calendar.c, and allmain.c `moveloop_preamble`'s lines
//! of the moon and of Friday the 13th.

use nethacked_agent::AgentSession;
use nethacked_sim::SimulationWorld;

const HOUR: i64 = 3600;
/// 2026-11-24 00:00 (full moon), 2026-12-09 (new) and 2026-11-13, a Friday.
const FULL: i64 = 1_795_478_400;
const NEW: i64 = 1_796_774_400;
const FRIDAY: i64 = 1_794_528_000;

fn session() -> AgentSession {
    AgentSession::new(7).unwrap()
}

#[test]
fn a_session_without_a_time_is_at_noon_with_no_moon() {
    let s = session();
    assert!(!s.world().night() && !s.world().midnight());
    assert!(!s.world().clock.full_moon() && !s.world().clock.new_moon());
}

#[test]
fn the_moon_and_the_day_give_their_luck_once_a_session() {
    let mut s = session();
    let luck = s.world().player_luck;
    assert_eq!(s.start_clock(FULL), ["You are lucky!  Full moon tonight."]);
    assert_eq!(s.world().player_luck, luck + 1);
    // the next session takes the old luck back (save.c:142)
    let friday = "Watch out!  Bad things can happen on Friday the 13th.";
    assert_eq!(s.start_clock(FRIDAY), [friday]);
    assert_eq!(s.world().player_luck, luck - 1);
    assert_eq!(s.start_clock(NEW), ["Be careful!  New moon tonight."]);
    assert_eq!(s.world().player_luck, luck);
}

#[test]
fn the_night_is_from_ten_to_six_and_midnight_is_its_third_hour() {
    let mut s = session();
    s.start_clock(FULL);
    for hour in 0..24 {
        s.world_mut().set_time(FULL + hour * HOUR + HOUR - 1);
        assert_eq!(s.world().night(), !(6..22).contains(&hour), "{hour}");
        assert_eq!(s.world().midnight(), hour == 0, "{hour}");
    }
    // a day later the moon is still the session's
    s.world_mut().set_time(NEW);
    assert!(s.world().clock.full_moon());
}

#[test]
fn the_save_keeps_the_time() {
    let mut s = session();
    s.start_clock(FULL + 23 * HOUR);
    let json = serde_json::to_string(s.world()).unwrap();
    let back: SimulationWorld = serde_json::from_str(&json).unwrap();
    assert_eq!(back.clock, s.world().clock);
    assert!(back.night());
}

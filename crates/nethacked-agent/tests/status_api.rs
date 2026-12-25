//! A1b: the status lines, the rank titles and a direction answered with the
//! hero's own spot.
//!
//! C reference: `botl.c do_statusline1`, `do_statusline2`, `rank_of`,
//! `get_strength_str`; `cmd.c getdir`; `dokick.c dokick`; `dothrow.c
//! throw_obj`; `lock.c doclose`; `zap.c dozap`.

use nethacked_agent::{
    command_for_key, direction_for_key, AgentSession, Answer, Command, Reply, Status,
};
use nethacked_arena::ItemLocation;
use nethacked_data::props::intrinsic::{FROMFORM, FROMOUTSIDE};
use nethacked_data::role_tables::ROLE_STATS;
use nethacked_data::roles::CharacterConfig;
use nethacked_data::{ItemKindId as I, Prop};
use nethacked_i18n::Messages;
use nethacked_types::{BranchId, Buc, Direction, Locale, PetrificationState};

#[path = "support/made.rs"]
mod support_made;

/// A Valkyrie at turn 1 as C starts one (no gold, AC 6), her attributes
/// fixed: Str 18/50, Int 7, Wis 9, Dex 14, Con 18, Cha 10.
fn valkyrie() -> AgentSession {
    let mut s = AgentSession::new_with_character(3, CharacterConfig::default()).unwrap();
    let w = s.world_mut();
    w.progress.attr_base = [68, 7, 9, 14, 18, 10];
    w.player_gold = 0;
    w.arena.actors.get_mut(w.player_id).unwrap().ac = 6;
    s
}

fn vitals(s: &AgentSession) -> String {
    let st = s.status();
    format!(
        "HP:{}({}) Pw:{}({}) AC:{:<2}",
        st.hp, st.hpmax, st.pw, st.pwmax, st.ac
    )
}

#[test]
fn classic_lines_match_c() {
    let s = valkyrie();
    let st = s.status();
    assert_eq!((st.turn, st.xl, st.exp, st.gold), (1, 1, 0, 0));
    assert_eq!(st.title, "Hero the Stripling");
    assert_eq!(st.attrs, ["18/50", "7", "9", "14", "18", "10"]);
    assert_eq!((st.align.as_str(), st.dlvl.as_str()), ("Neutral", "Dlvl:1"));
    assert_eq!((st.hp, st.hpmax, st.ac), (16, 16, 6));
    // "Woman-at-arms" is the role's longest title: the stats start at 13 + 15.
    let [one, two] = s.status_lines(80, false, false);
    assert_eq!(
        one,
        "Hero the Stripling          St:18/50 Dx:14 Co:18 In:7 Wi:9 Ch:10  Neutral"
    );
    assert_eq!(two, format!("Dlvl:1  $:0  {} Xp:1", vitals(&s)));
    assert_eq!(two, "Dlvl:1  $:0  HP:16(16) Pw:2(2) AC:6  Xp:1");
}

// C: botl.c describe_level: depth(&u.uz), not the number in the branch
#[test]
fn a_branch_shows_its_depth() {
    let mut s = valkyrie();
    let w = s.world_mut();
    support_made::made(w);
    (w.current_branch, w.depth) = (BranchId::GnomishMines, 2);
    assert_eq!(s.status().dlvl, "Dlvl:5"); // the stairs are on level 3
    let w = s.world_mut();
    (w.current_branch, w.depth) = (BranchId::Sokoban, 3);
    assert_eq!(s.status().dlvl, "Dlvl:5"); // up from the entrance, 6 deep
}

#[test]
fn time_and_exp_flags() {
    let mut s = valkyrie();
    s.world_mut().progress.exp = 7;
    let [_, two] = s.status_lines(80, true, true);
    assert_eq!(two, format!("Dlvl:1  $:0  {} Xp:1/7 T:1", vitals(&s)));
    let [_, two] = s.status_lines(80, true, false);
    assert!(two.ends_with(" Xp:1 T:1"), "{two}");
    let [_, two] = s.status_lines(80, false, true);
    assert!(two.ends_with(" Xp:1/7"), "{two}");
}

// C: botl.c condtests[bl_stun], Stunned: a bat's form has it without a timer
#[test]
fn a_form_that_is_always_stunned_shows_it() {
    let mut s = valkyrie();
    s.world_mut().set_intrinsic(Prop::Stunned, FROMFORM);
    assert_eq!(s.status().conditions, ["Stun"]);
}

#[test]
fn conditions_in_c_order() {
    let mut s = valkyrie();
    let w = s.world_mut();
    w.player_nutrition = 100;
    w.uhs = nethacked_sim::HungerState::Hungry;
    w.hero.afflictions.transient.hallucinating = 5;
    w.hero.afflictions.transient.confused = 5;
    w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    let st = s.status();
    assert_eq!(st.hunger, "Hungry");
    assert_eq!(st.encumbrance, "");
    assert_eq!(st.conditions, ["Blind", "Conf", "Hallu"]);
    // C pads the hunger word to 8 (`hu_stat[]`).
    let [_, two] = s.status_lines(80, false, false);
    let tail = "Xp:1   Hungry   Blind Conf Hallu";
    assert_eq!(two, format!("Dlvl:1  $:0  {} {tail}", vitals(&s)));

    // Stone comes before hunger; exactly 80 columns keeps C's order.
    let w = s.world_mut();
    let stone = PetrificationState { turns_remaining: 3 };
    w.hero.afflictions.petrification = Some(stone);
    w.hero.afflictions.transient.stunned = 2;
    let st = s.status();
    assert_eq!(st.conditions, ["Stone", "Blind", "Stun", "Conf", "Hallu"]);
    let [_, two] = s.status_lines(80, false, false);
    let tail = "Xp:1   Stone Hungry   Blind Stun Conf Hallu";
    assert_eq!(two, format!("Dlvl:1  $:0  {} {tail}", vitals(&s)));
    assert_eq!(two.len(), 80);

    // Levitating, it is too long: C's third order, blanks squeezed.
    let w = s.world_mut();
    w.set_intrinsic(Prop::Levitation, FROMOUTSIDE);
    let [_, two] = s.status_lines(80, false, false);
    let vitals = vitals(&s).trim_end().to_string();
    let cond = "Stone Hungry Blind Stun Conf Hallu Lev";
    assert_eq!(two, format!("Dlvl:1 $:0 {vitals} {cond} Xp:1"));
}

#[test]
fn narrow_width_cuts_without_panic() {
    let mut s = valkyrie();
    let [one, two] = s.status_lines(40, false, false);
    assert_eq!(one, "Hero the Stripling          St:18/50 Dx:");
    // C's third order: the conditions before the experience, blanks squeezed.
    assert_eq!(two, format!("Dlvl:1 $:0 {} Xp:1", vitals(&s).trim_end()));
    // The fourth: the vitals first.
    assert_eq!(s.status_lines(10, false, false)[1], "HP:16(16)");
    s.world_mut().hero.afflictions.transient.confused = 5;
    for locale in [Locale::En, Locale::Uk] {
        s.set_locale(locale).unwrap();
        for width in [40, 10, 0] {
            for line in s.status_lines(width, true, true) {
                assert!(line.chars().count() <= width, "{width}: {line:?}");
            }
        }
    }
}

/// Waits a turn; returns the step's messages.
fn wait(s: &mut AgentSession) -> Vec<String> {
    match s.command(Command::Wait, &[]) {
        Reply::Done { messages, .. } => messages,
        other => panic!("wait: {other:?}"),
    }
}

// C: eat.c newuhs (u.uhs = FAINTED with "You faint from lack of food.",
// unfaint back to FAINTING) and botl.c hu_stat[FAINTED] "Fainted ".
#[test]
fn fainted_shows_on_the_status_line() {
    let mut s = valkyrie();
    let w = s.world_mut();
    w.moveloop.debug_hunger = false;
    w.player_nutrition = 2;
    wait(&mut s);
    assert_eq!(s.status().hunger, "Weak");
    assert_eq!(wait(&mut s), ["You faint from lack of food."]);
    assert!(s.world().fainted());
    assert_eq!(s.status().hunger, "Fainted");
    let [_, two] = s.status_lines(80, false, false);
    assert!(two.ends_with("Xp:1   Fainted"), "{two}");
    s.set_locale(Locale::Uk).unwrap();
    assert_eq!(s.status().hunger, "Непритомний");
    s.set_locale(Locale::En).unwrap();
    let mut woke = false;
    for _ in 0..12 {
        if wait(&mut s)
            .iter()
            .any(|m| m == "You regain consciousness.")
        {
            woke = true;
            break;
        }
    }
    assert!(woke);
    assert!(!s.world().fainted());
    assert_eq!(s.status().hunger, "Fainting");
}

#[test]
fn ukrainian_status_differs() {
    let mut s = valkyrie();
    s.world_mut().hero.afflictions.transient.confused = 5;
    let en: Status = s.status();
    let en_lines = s.status_lines(80, true, true);
    s.set_locale(Locale::Uk).unwrap();
    let uk = s.status();
    let uk_lines = s.status_lines(80, true, true);
    assert_ne!(uk.title, en.title);
    assert!(uk.title.starts_with("Hero"), "{}", uk.title);
    assert_ne!((&uk.align, &uk.dlvl), (&en.align, &en.dlvl));
    assert_ne!(uk.conditions, en.conditions);
    assert_eq!((uk.hp, uk.attrs.clone()), (en.hp, en.attrs.clone()));
    for (uk, en) in uk_lines.iter().zip(&en_lines) {
        assert_ne!(uk, en);
    }
    // Every C rank title has a Ukrainian one.
    for role in ROLE_STATS {
        for rank in role.ranks {
            for title in [Some(rank.male), rank.female].into_iter().flatten() {
                assert_ne!(Messages::rank_title(title, Locale::Uk), title, "{title}");
            }
        }
    }
}

#[test]
fn status_survives_json() {
    let st = valkyrie().status();
    let json = serde_json::to_string(&st).unwrap();
    assert_eq!(serde_json::from_str::<Status>(&json).unwrap(), st);
}

#[test]
fn direction_self_keys() {
    // At a direction prompt `.` and `s` are the hero's own spot (C `getdir`);
    // outside one they rest and search.
    for key in ['.', 's'] {
        assert_eq!(direction_for_key(key), Some(Direction::None));
    }
    assert_eq!(direction_for_key('h'), Some(Direction::West));
    assert_eq!(direction_for_key('>'), Some(Direction::Down));
    assert_eq!(direction_for_key('x'), None);
    assert_eq!(command_for_key('s'), Some(Command::Search));
    assert_eq!(command_for_key('.'), Some(Command::Wait));

    let me = [Answer::Direction(Direction::None)];
    let refused = |s: &mut AgentSession, cmd| match s.command(cmd, &me) {
        Reply::Refused { message } => message,
        other => panic!("expected Refused, got {other:?}"),
    };
    let mut s = valkyrie();
    // C dokick: no dx, no dy cancels.
    assert_eq!(refused(&mut s, Command::Kick), "");
    // C throw_obj: no dx, dy or dz, for `f` with a quivered dagger.
    let w = s.world_mut();
    let loc = ItemLocation::CarriedBy(w.player_id);
    let dagger = w
        .ruleset
        .create_item_record_by_id(I::DAGGER, loc, Buc::Uncursed);
    let dagger = w.arena.spawn_item(dagger.unwrap());
    w.set_uquiver(Some(dagger));
    assert_eq!(
        refused(&mut s, Command::Fire),
        "You cannot throw an object at yourself."
    );
    // C doclose: the hero's own spot.
    assert_eq!(refused(&mut s, Command::Close), "You are in the way!");
    assert_eq!(s.status().turn, 1);

    // C dozap: a wand zapped at no direction is zapped at the hero.
    let w = s.world_mut();
    let loc = ItemLocation::CarriedBy(w.player_id);
    let wand = w
        .ruleset
        .create_item_record_by_id(I::WAN_STRIKING, loc, Buc::Uncursed);
    w.arena.spawn_item(wand.unwrap());
    let letter = s.inventory().last().unwrap().letter;
    let zap = s.command(Command::Zap, &[Answer::Item(letter), me[0].clone()]);
    assert!(matches!(zap, Reply::Done { .. }), "{zap:?}");
}

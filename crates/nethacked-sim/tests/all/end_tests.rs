//! The end of the game (C end.c `done`, `done_in_by`, `savelife`,
//! `really_done`'s score; exper.c `more_experienced`; mon.c `mondead`'s
//! `mvitals[].died`), checked against the C death, quit and escape traces
//! where they show the killer and the score inputs.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::progress::A_CON;
use nethacked_sim::{
    ActionAst, Buc, Coord, EndHow, EndState, GameEvent, ItemKindId, Killer, MonsterSpeciesId,
    Ruleset, RulesetRef, SimulationWorld,
};
use nethacked_types::{Locale, PetrificationState, SlimingState, Tile};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;

/// A world with the hero alone on her level.
fn alone(seed: u64) -> SimulationWorld {
    let mut w = one_hero::new(seed);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    w
}

fn carry(w: &mut SimulationWorld, kind: ItemKindId) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let item = w.ruleset.create_item_record_by_id(kind, at, Buc::Uncursed);
    w.arena.spawn_item(item.expect("item"))
}

fn hero_at(w: &SimulationWorld) -> Coord {
    w.arena.actors[w.player_id].coord
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// C's tombstone (if any) and end summary, frames stripped, as one string.
fn summary(t: &Trace) -> String {
    let win = |e: &TraceEvent| match e {
        TraceEvent::Win(w) => Some(w.trim().trim_matches('|').trim().to_string()),
        _ => None,
    };
    let text = t
        .events
        .iter()
        .filter_map(win)
        .collect::<Vec<_>>()
        .join(" ");
    let start = text.find("REST").or_else(|| text.find("Farvel"));
    text[start.expect("summary")..].to_string()
}

/// The number written right before `word` in C's summary.
fn number_before(text: &str, word: &str) -> i64 {
    let head = &text[..text.find(word).expect(word)];
    head.trim_end().rsplit(' ').next().unwrap().parse().unwrap()
}

/// Waits until the game ends or `stop` is logged; returns all events. A
/// starving hero may faint for a while first (C newuhs).
fn wait_until(w: &mut SimulationWorld, stop: &str) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..300 {
        events.extend(w.step_menu_requested(ActionAst::Wait));
        if w.game_end().is_some() || lines(&events).iter().any(|l| l == stop) {
            break;
        }
    }
    events
}

#[test]
fn death_by_monster_records_killer() {
    let t = oracle::load("die-jackal-dywypi");
    let mut w = alone(3);
    oracle::hero_from_header(&mut w, &t);
    let jackal = w.spawn_monster_near(MonsterSpeciesId::JACKAL, hero_at(&w));
    w.arena.actors[jackal.expect("jackal")].is_peaceful = false;
    let (mut searches, mut events) = (0, Vec::new());
    while w.game_end().is_none() && searches < 100 {
        events = w.step_menu_requested(ActionAst::Search);
        searches += 1;
    }
    let end = w.game_end().expect("the jackal kills her").clone();
    assert_eq!(end.how, EndHow::Died);
    assert_eq!(w.killer_text().as_deref(), Some("killed by a jackal"));
    assert_eq!(lines(&events).last(), oracle::messages(&t).last());
    assert!(w.arena.actors[w.player_id].is_dead);
    // C: "killed by a / jackal" on the stone; "on dungeon level 1 with 0
    // points, and 0 pieces of gold, after 3 moves" for three searches.
    let c = summary(&t);
    assert!(c.contains("killed by a jackal"), "{c}");
    let c_searches = t
        .events
        .iter()
        .filter(|e| **e == TraceEvent::Cmd("key s".into()));
    let moves: u64 = t.header["moves"].parse().unwrap();
    let c_moves = number_before(&c, " moves");
    assert_eq!(c_moves as u64, moves + c_searches.count() as u64 - 1);
    assert_eq!(end.turn, moves + searches - 1);
    assert_eq!(end.score, number_before(&c, " points"));
    assert_eq!(i64::from(end.depth), number_before(&c, " with "));
}

#[test]
fn starvation_and_stoning_killers() {
    let mut w = alone(4243);
    w.player_nutrition = -1000;
    wait_until(&mut w, "");
    assert_eq!(w.game_end().map(|e| e.how), Some(EndHow::Starving));
    assert_eq!(w.killer_text().as_deref(), Some("died of starvation"));

    let mut w = alone(5);
    w.hero.afflictions.petrification = Some(PetrificationState { turns_remaining: 1 });
    let events = wait_until(&mut w, "");
    assert_eq!(w.game_end().map(|e| e.how), Some(EndHow::Stoning));
    assert_eq!(w.killer_text().as_deref(), Some("killed by petrification"));
    // C timeout.c: stoned_dialogue's last text, then done_timeout with no
    // line of its own; "You turn to stone..." is done_in_by's.
    let log = lines(&events);
    assert!(log.contains(&"You are a statue.".to_string()), "{log:?}");
    assert!(
        !log.contains(&"You turn to stone...".to_string()),
        "{log:?}"
    );

    let mut w = alone(6);
    w.hero.afflictions.sliming = Some(SlimingState { turns_remaining: 1 });
    wait_until(&mut w, "");
    assert_eq!(w.game_end().map(|e| e.how), Some(EndHow::TurnedSlime));
    assert_eq!(w.killer_text().as_deref(), Some("turned into green slime"));
}

/// C newuhs (eat.c): a hero who does not faint starves once `u.uhunger <
/// -(100 + 10 * ACURR(A_CON))`, never above it; a Wait takes at most one
/// point of nutrition (one in ten while fainted).
#[test]
fn starvation_reads_constitution() {
    for (con, nutrition, starves) in [
        (18, -200, false),
        (18, -280, true),
        (3, -120, false),
        (3, -130, true),
    ] {
        let mut w = alone(16);
        w.progress.attr_base[A_CON] = con;
        w.player_nutrition = nutrition;
        let waits = if starves { 100 } else { 5 };
        let mut log = Vec::new();
        for _ in 0..waits {
            log.extend(lines(&w.step_menu_requested(ActionAst::Wait)));
            if w.game_end().is_some() {
                break;
            }
        }
        let how = w.game_end().map(|e| e.how);
        let want = starves.then_some(EndHow::Starving);
        assert_eq!(how, want, "Con {con} at {nutrition}: {log:?}");
        if starves {
            assert!(w.player_nutrition < -(100 + 10 * con));
        }
    }
}

/// C really_done (end.c): `if (svm.moves <= 1 && how < PANICKED)` the
/// first-move line; a quit (after PANICKED) or a later death has none.
#[test]
fn a_death_on_the_first_move_does_not_pass_go() {
    let go = "Do not pass Go.  Do not collect 200 zorkmids.".to_string();
    let end = |turn: u64, how: EndHow| {
        let mut w = alone(17);
        w.scheduler.turn = turn;
        lines(&w.end_game(how, Killer::an("jackal")))
    };
    assert_eq!(end(1, EndHow::Died), [go.clone()]);
    assert_eq!(end(1, EndHow::Stoning), [go.clone()]);
    assert!(!end(2, EndHow::Died).contains(&go));
    assert!(!end(1, EndHow::Quit).contains(&go));
}

#[test]
fn lifesaving_once() {
    let mut w = alone(7);
    let amulet = carry(&mut w, ItemKindId::AMULET_OF_LIFE_SAVING);
    w.setworn(Some(amulet), nethacked_sim::WornMask::W_AMUL);
    let con = w.hero_attr(A_CON);
    w.player_nutrition = -1000;
    let events = wait_until(&mut w, "The medallion crumbles to dust!");
    let saved = [
        "You die from starvation.",
        "But wait...",
        "Your medallion begins to glow!",
        "You feel much better!",
        "The medallion crumbles to dust!",
    ];
    let log = lines(&events);
    let at = log.iter().position(|l| l == saved[0]).expect("starved");
    assert_eq!(log[at..at + saved.len()], saved.map(String::from));
    assert!(w.game_end().is_none());
    let hero = &w.arena.actors[w.player_id];
    assert!(!hero.is_dead);
    // C savelife: HP min(max, 50 + 10 * (Con / 2)) after Con loses one.
    assert_eq!(w.hero_attr(A_CON), con - 1);
    let givehp = 50 + 10 * ((con - 1) / 2);
    assert_eq!(hero.hp, hero.max_hp.min(givehp as u32));
    assert_eq!(w.player_nutrition, 900);
    assert!(w.uamul().is_none() && !w.arena.items.contains_key(amulet));
    assert_eq!(w.ending.umortality, 1);

    w.player_nutrition = -1000;
    wait_until(&mut w, "");
    assert_eq!(w.game_end().map(|e| e.how), Some(EndHow::Starving));
    assert_eq!(w.ending.umortality, 2);
}

/// C mattacku (mhitu.c) goes on after `done_in_by` returns from life
/// saving: the monster's remaining attacks still roll, and the hit that
/// was survived is not lethal.
#[test]
fn a_monster_attacks_on_after_life_saving() {
    let t = oracle::load("die-jackal-dywypi");
    let mut w = alone(1);
    oracle::hero_from_header(&mut w, &t);
    let amulet = carry(&mut w, ItemKindId::AMULET_OF_LIFE_SAVING);
    w.setworn(Some(amulet), nethacked_sim::WornMask::W_AMUL);
    let ape = w.spawn_monster_near(MonsterSpeciesId::APE, hero_at(&w));
    let ape = ape.expect("ape");
    w.arena.actors[ape].is_peaceful = false;
    for _ in 0..50 {
        w.arena.actors[w.player_id].hp = 1;
        let events = w.step_menu_requested(ActionAst::Search);
        if !lines(&events).iter().any(|l| l == "But wait...") {
            continue;
        }
        let swings = events.iter().filter(|e| match e {
            GameEvent::AttackLanded { attacker, .. } => *attacker == ape,
            GameEvent::AttackMissed { attacker, .. } => *attacker == ape,
            _ => false,
        });
        assert_eq!(swings.count(), 3, "claw, claw, bite: {events:?}");
        let lethal = |e: &GameEvent| matches!(e, GameEvent::AttackLanded { lethal: true, .. });
        assert!(!events.iter().any(lethal), "{events:?}");
        assert!(w.game_end().is_none());
        return;
    }
    panic!("the ape never brought her to 0 HP");
}

/// `<` on the first level, and yes to C's question (do.c `doup`).
fn climbs_out(w: &mut SimulationWorld) -> Vec<GameEvent> {
    let (turn, rng) = (w.scheduler.turn, w.rng.clone());
    assert!(w.step_player_action(ActionAst::Ascend).is_empty());
    let asked = w.pending_question().expect("asked").text;
    assert_eq!(asked, "Beware, there will be no return!  Still climb?");
    assert!(w.game_end().is_none() && w.scheduler.turn == turn && w.rng == rng);
    w.step_player_action(ActionAst::Answer(Reply::Yes))
}

// C: do.c doup: ECMD_OK on any answer but y
#[test]
fn a_refused_climb_takes_no_time() {
    let mut w = alone(9);
    on_dl1_up_stairs(&mut w);
    w.step_player_action(ActionAst::Ascend);
    let before = (w.scheduler.turn, w.scheduler.hero_energy);
    assert!(w
        .step_player_action(ActionAst::Answer(Reply::No))
        .is_empty());
    assert_eq!((w.scheduler.turn, w.scheduler.hero_energy), before);
    assert!(w.pending.is_none() && w.game_end().is_none());
}

fn on_dl1_up_stairs(w: &mut SimulationWorld) {
    let here = hero_at(w);
    support_made::stairs_at(w, here, true);
    assert_eq!(w.depth, 1);
}

#[test]
fn victory_ends_ascended() {
    let mut w = alone(8);
    let amulet = carry(&mut w, ItemKindId::AMULET_OF_YENDOR);
    let hero = &w.arena.actors[w.player_id];
    let (here, own) = (hero.coord, hero.alignment);
    w.level.set_tile(here, Tile::high_altar(own));
    let at = w.invent().iter().position(|&i| i == amulet).unwrap();
    let events = w.step_player_action(ActionAst::Sacrifice(at));
    assert!(events.contains(&GameEvent::Victory));
    assert_eq!(w.game_end().map(|e| e.how), Some(EndHow::Ascended));
    assert_eq!(w.killer_text().as_deref(), Some("ascended"));
    assert!(!w.arena.actors[w.player_id].is_dead);
}

#[test]
fn dl1_up_without_amulet_escapes() {
    let t = oracle::load("escape-dl1");
    let mut w = alone(9);
    oracle::hero_from_header(&mut w, &t);
    on_dl1_up_stairs(&mut w);
    let events = climbs_out(&mut w);
    assert_eq!(lines(&events), oracle::messages(&t));
    let end = w.game_end().expect("escaped").clone();
    assert_eq!(end.how, EndHow::Escaped);
    assert_eq!(w.killer_text().as_deref(), Some("escaped"));
    assert!(!w.arena.actors[w.player_id].is_dead);
    // C: "You escaped from the dungeon with 0 points, and 0 pieces of gold,
    // after 2 moves."
    let c = summary(&t);
    assert_eq!(end.score, number_before(&c, " points"));
    assert_eq!(end.turn as i64, number_before(&c, " moves"));
}

#[test]
fn score_matches_c_formula() {
    // the castle lies 25 deep in the dungeon of the helper's seed, Orcus town 35
    let end = |how: EndHow, level: &str| {
        let mut w = alone(10);
        (w.progress.urexp, w.ending.umoney0, w.player_gold) = (1000, 50, 500);
        support_made::stand_at(&mut w, level);
        // C dunlev_reached, which `goto_level` records
        let (dnum, dlevel) = (w.current_branch as usize, w.depth as i16);
        w.dungeon.dungeons[dnum].dunlev_ureached = dlevel;
        w.end_game(how, Killer::an("soldier ant"));
        let end = w.game_end().expect("ended");
        (end.score, end.deepest)
    };
    // gain 450, less a tenth: 405; 50 * 24 = 1200; 1000 * (25 - 20) = 5000.
    assert_eq!(end(EndHow::Died, "castle"), (1000 + 405 + 1200 + 5000, 25));
    // Ascension keeps the tenth and doubles the total.
    assert_eq!(
        end(EndHow::Ascended, "castle"),
        (2 * (1000 + 450 + 1200 + 5000), 25)
    );
    // Below level 30 the bonus stops at 10,000.
    assert_eq!(
        end(EndHow::Escaped, "orcus"),
        (1000 + 450 + 1700 + 10_000, 35)
    );

    let t = oracle::load("quit-dywypi");
    let mut w = alone(11);
    oracle::hero_from_header(&mut w, &t);
    w.end_game(EndHow::Quit, Killer::default());
    let c = summary(&t);
    let end = w.game_end().expect("quit");
    assert_eq!(end.score, number_before(&c, " points"));
    assert_eq!(end.turn as i64, number_before(&c, " move."));
    assert_eq!(w.killer_text().as_deref(), Some("quit"));
}

#[test]
fn vanquished_counts_by_species() {
    let mut w = alone(12);
    for species in [
        MonsterSpeciesId::NEWT,
        MonsterSpeciesId::JACKAL,
        MonsterSpeciesId::JACKAL,
    ] {
        let id = w.spawn_monster_near(species, hero_at(&w)).expect("spawned");
        w.arena.actors[id].hp = 1;
        w.arena.actors[id].is_peaceful = false;
        for _ in 0..50 {
            let Some(mon) = w.arena.actors.get(id).filter(|m| !m.is_dead) else {
                break;
            };
            w.step_player_action(ActionAst::MeleeAttack(mon.coord));
        }
    }
    let got = w.vanquished();
    assert_eq!(got, vec![("jackal".into(), 2), ("newt".into(), 1)]);
    // C more_experienced(exp, 0): the score grows by four times the experience.
    assert!(w.progress.exp > 0);
    assert_eq!(w.score_experience(), 4 * w.progress.exp as i64);
}

#[test]
fn old_save_without_game_end_loads() {
    let w = SimulationWorld::new_with_seed(13);
    let mut v = serde_json::to_value(&w).unwrap();
    v.as_object_mut().unwrap().remove("ending");
    v["progress"].as_object_mut().unwrap().remove("urexp");
    let json = serde_json::to_string(&v).unwrap();
    let rs = Ruleset::vanilla();
    let back = SimulationWorld::from_save_json(&json, rs.clone(), &RulesetRef::vanilla()).unwrap();
    assert_eq!(back.ending, EndState::default());
    assert!(back.game_end().is_none());
    assert_eq!(back.score_experience(), 0);

    let mut w = alone(14);
    w.end_game(EndHow::Escaped, Killer::default());
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, rs, &RulesetRef::vanilla()).unwrap();
    assert_eq!(back.game_end(), w.game_end());
}

#[test]
fn no_turn_after_the_end() {
    let mut w = alone(15);
    w.end_game(EndHow::Quit, Killer::default());
    let turn = w.scheduler.turn;
    for action in [ActionAst::Wait, ActionAst::Search, ActionAst::Ascend] {
        assert!(w.step_player_action(action).is_empty());
    }
    assert_eq!(w.scheduler.turn, turn);
    assert!(w.end_game(EndHow::Died, Killer::an("jackal")).is_empty());
    assert_eq!(w.game_end().map(|e| e.how), Some(EndHow::Quit));
}

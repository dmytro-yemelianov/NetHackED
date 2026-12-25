//! F1: `#terrain`, `#genocided`, `#invoke`, a detection and the questions of a meal at the
//! command API, which the terminal and the page drive.

use nethacked_agent::commands::ActionArgs;
use nethacked_agent::{AgentSession, Answer, CellKind, Command, Prompt, Reply};
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_sim::{Buc, Coord, SimulationWorld, Tile};

#[allow(unused_imports)]
use one_hero as _;
#[allow(dead_code)]
#[path = "../../nethacked-sim/tests/all/support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "../../nethacked-sim/tests/all/support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{hero, new_object};

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

fn carry(w: &mut SimulationWorld, kind: K) -> ItemId {
    let letter = (b'a' + w.invent().len() as u8) as char;
    let at = ItemLocation::CarriedBy(w.player_id);
    let id = new_object(w, kind, at, Buc::Uncursed, 0);
    w.arena.items[id].obj.invlet = letter;
    id
}

/// A food ration at her feet.
fn feet(w: &mut SimulationWorld) {
    let at = ItemLocation::Floor(w.hero_coord());
    new_object(w, K::FOOD_RATION, at, Buc::Uncursed, 0);
}

fn done(reply: Reply) -> Vec<String> {
    match reply {
        Reply::Done { messages, .. } => messages,
        other => panic!("expected the command to go through, got {other:?}"),
    }
}

fn prompt(reply: Reply) -> Prompt {
    match reply {
        Reply::Ask(p) => p,
        other => panic!("expected a question, got {other:?}"),
    }
}

#[test]
fn e_asks_about_the_food_at_her_feet_before_the_pack() {
    let mut w = hero();
    carry(&mut w, K::APPLE);
    feet(&mut w);
    let mut s = session(w);
    done(s.command(Command::Eat, &[]));
    let q = s.pending_question().expect("the floor first");
    assert!(q.text.contains("food ration"), "{}", q.text);
    done(s.command(Command::Answer, &[Answer::YesNo('n')]));
    let q = s.pending_question().expect("then the pack");
    assert!(q.text.starts_with("What do you want to eat?"), "{}", q.text);
}

#[test]
fn e_over_bare_floor_asks_the_pack_at_once() {
    let mut w = hero();
    carry(&mut w, K::APPLE);
    let mut s = session(w);
    let p = prompt(s.command(Command::Eat, &[]));
    assert!(p.text.starts_with("What do you want to eat?"), "{}", p.text);
}

#[test]
fn genocided_and_invoke_answer() {
    let mut s = session(hero());
    let said = done(s.command(Command::Genocided, &[]));
    assert!(said.iter().any(|l| l.contains("genocided")), "{said:?}");
    let mut w = hero();
    carry(&mut w, K::CRYSTAL_BALL);
    let mut s = session(w);
    let p = prompt(s.command(Command::Invoke, &[]));
    assert!(
        p.text.starts_with("What do you want to invoke?"),
        "{}",
        p.text
    );
}

/// `#terrain` draws the ground without monsters and objects until the look about is over.
#[test]
fn terrain_shows_the_ground_alone() {
    let mut w = hero();
    let at = Coord::new_unchecked(w.hero_coord().x + 1, w.hero_coord().y);
    w.level.set_tile(at, Tile::Room);
    new_object(
        &mut w,
        K::FOOD_RATION,
        ItemLocation::Floor(at),
        Buc::Uncursed,
        0,
    );
    w.update_memory();
    let mut s = session(w);
    assert_eq!(s.screen().rows[at.y][at.x].kind, CellKind::Object);
    done(s.command(Command::Terrain, &[]));
    let menu = prompt(s.command(Command::Answer, &[]));
    done(s.command(Command::Answer, &[Answer::Menu(vec![0])]));
    assert!(!menu.text.is_empty());
    let shown = s.screen();
    assert_eq!(shown.rows[at.y][at.x].kind, CellKind::Terrain);
    let drawn = shown.rows.iter().flatten();
    assert!(drawn.clone().all(|c| c.kind == CellKind::Terrain));
    let hero = s.world().hero_coord();
    done(s.command(Command::Answer, &[Answer::Position(hero)]));
    assert_eq!(s.screen().rows[at.y][at.x].kind, CellKind::Object);
}

/// A detection clears the screen and draws what it found, and the hero.
#[test]
fn object_detection_draws_what_it_found() {
    let mut w = hero();
    let at = Coord::new_unchecked(w.hero_coord().x + 30, w.hero_coord().y);
    new_object(
        &mut w,
        K::FOOD_RATION,
        ItemLocation::Floor(at),
        Buc::Uncursed,
        0,
    );
    carry(&mut w, K::POT_OBJECT_DETECTION);
    let mut s = session(w);
    assert_eq!(s.screen().rows[at.y][at.x].kind, CellKind::Blank);
    done(s.command(Command::Quaff, &[Answer::Item('a')]));
    let q = s.pending_question().expect("she looks about");
    assert!(q.browse.is_some(), "{}", q.text);
    let shown = s.screen();
    assert_eq!(shown.rows[at.y][at.x].kind, CellKind::Object);
    let drawn = shown.rows.iter().flatten();
    assert_eq!(drawn.filter(|c| c.kind != CellKind::Blank).count(), 2);
}

/// The text actions, which MCP and the Python environment play by.
#[test]
fn the_text_actions_and_their_answers_play_terrain_and_a_meal() {
    let mut w = hero();
    feet(&mut w);
    let mut s = session(w);
    let act = |s: &mut AgentSession, name: &str, text: Option<&str>| {
        let args = ActionArgs {
            text: text.map(String::from),
            ..Default::default()
        };
        s.step_named(name, &args).unwrap();
    };
    act(&mut s, "terrain", None);
    act(&mut s, "answer", Some("0"));
    assert!(s.pending_question().is_some_and(|q| q.browse.is_some()));
    let hero = s.world().hero_coord();
    act(&mut s, "answer", Some(&format!("{},{}", hero.x, hero.y)));
    assert!(s.pending_question().is_none());
    act(&mut s, "genocided", None);
    act(&mut s, "eat_here", None);
    act(&mut s, "answer", Some("y"));
    assert!(s.pending_question().is_none());
}

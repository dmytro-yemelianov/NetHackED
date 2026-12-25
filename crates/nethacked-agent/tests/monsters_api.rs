//! M5a A2: monsters in the agent API: `C` on a monster, the pet of a new game,
//! the monsters of `stage`, the first status line in Ukrainian, the `I`.

use nethacked_agent::screen::CellKind;
use nethacked_agent::{parse_pettype, AgentSession, Answer, Command, Reply};
use nethacked_arena::MApType;
use nethacked_data::{CharacterConfig, PetType};
use nethacked_i18n::Messages;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Locale};
use serde_json::json;

#[path = "support/made.rs"]
mod support_made;

fn dev() -> AgentSession {
    support_made::dev_on_open_floor(14)
}

fn said(reply: Reply) -> Vec<String> {
    match reply {
        Reply::Done { messages, .. } => messages,
        Reply::Refused { message } => vec![message],
        other => panic!("expected the end, got {other:?}"),
    }
}

/// A monster `dx` squares east of the hero, staged with `extra` fields.
fn stage_east(s: &mut AgentSession, name: &str, dx: i32, extra: serde_json::Value) -> Coord {
    let mut m = json!({"name": name, "dx": dx, "dy": 0});
    m.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    s.stage(&json!({"monsters": [m]}).to_string()).unwrap();
    let here = s.world().hero_coord();
    Coord::new_unchecked(here.x + dx as usize, here.y)
}

#[test]
fn c_names_a_monster_and_refuses_an_empty_square() {
    let mut s = dev();
    let at = stage_east(&mut s, "newt", 1, json!({}));
    let Reply::Ask(menu) = s.command(Command::Call, &[]) else {
        panic!("the menu comes first");
    };
    assert!(format!("{:?}", menu.kind).contains("a monster"));
    let pick = Answer::Menu(vec![0]);
    let Reply::Ask(pos) = s.command(Command::Call, std::slice::from_ref(&pick)) else {
        panic!("getpos next");
    };
    assert_eq!(pos.text, Messages::move_cursor_to_monster(Locale::En));
    let answers = [pick.clone(), Answer::Position(at)];
    let Reply::Ask(q) = s.command(Command::Call, &answers) else {
        panic!("the name is asked");
    };
    assert!(q.text.contains("newt"), "{}", q.text);
    let named = [
        pick.clone(),
        Answer::Position(at),
        Answer::Text("Nib".into()),
    ];
    said(s.command(Command::Call, &named));
    let w = s.world();
    let mon = w.arena.actors.values().find(|a| a.coord == at).unwrap();
    assert_eq!(mon.mon.mgivenname.as_deref(), Some("Nib"));
    // an empty square: the engine's line, no question
    let empty = Coord::new_unchecked(at.x + 1, at.y);
    let none = [pick, Answer::Position(empty)];
    let said = said(s.command(Command::Call, &none));
    assert_eq!(said, [Messages::no_monster_there(Locale::En)]);
}

#[test]
fn a_new_game_takes_the_pettype() {
    let pets = |pet: PetType| {
        let config = CharacterConfig {
            pettype: pet,
            ..Default::default()
        };
        let s = AgentSession::new_with_character(3, config).unwrap();
        let w = s.world();
        let tame = w.arena.actors.values().filter(|a| a.is_tame);
        let names = tame.filter_map(|a| w.ruleset.monster_for_actor(a).map(|d| d.name.clone()));
        names.collect::<Vec<_>>()
    };
    assert!(pets(PetType::None).is_empty());
    assert_eq!(pets(PetType::Dog), ["little dog"]);
    assert_eq!(pets(PetType::Cat), ["kitten"]);
    assert_eq!(parse_pettype(Some("horse")), Ok(PetType::Horse));
    assert_eq!(parse_pettype(Some("none")), Ok(PetType::None));
    assert_eq!(parse_pettype(None), Ok(PetType::Any));
    assert!(parse_pettype(Some("snake")).is_err());
}

#[test]
fn stage_places_a_monster_in_each_state() {
    let mut s = dev();
    let at = stage_east(&mut s, "newt", 1, json!({"sleeping": true, "hidden": true}));
    let w = s.world();
    let newt = w.arena.actors.values().find(|a| a.coord == at).unwrap();
    assert!(newt.mon.msleeping && newt.mon.mundetected);
    let at = stage_east(
        &mut s,
        "jackal",
        2,
        json!({"tame": true, "weapon": "dagger", "fleeing": 5}),
    );
    let w = s.world();
    let jackal = w.arena.actors.values().find(|a| a.coord == at).unwrap();
    assert!(jackal.is_tame && jackal.is_peaceful && jackal.is_fleeing);
    assert_eq!(jackal.mon.mfleetim, 5);
    assert!(jackal
        .mon
        .mw
        .is_some_and(|i| w.arena.items[i].name == "dagger"));
    let at = stage_east(&mut s, "giant mimic", 3, json!({"disguise": "boulder"}));
    let w = s.world();
    let mimic = w.arena.actors.values().find(|a| a.coord == at).unwrap();
    assert_eq!(mimic.mon.m_ap_type, MApType::Object);
    let at = stage_east(&mut s, "small mimic", 4, json!({"disguise": "doorway"}));
    let mimic = s
        .world()
        .arena
        .actors
        .values()
        .find(|a| a.coord == at)
        .unwrap();
    assert_eq!(mimic.mon.m_ap_type, MApType::Furniture);
    let bad = json!({"monsters": [{"name": "newt", "dx": 5, "disguise": "no such thing"}]});
    assert!(s.stage(&bad.to_string()).is_err());
}

#[test]
fn the_first_status_line_fits_80_columns_in_ukrainian() {
    for role in ["Valkyrie", "Archaeologist", "Wizard", "Healer", "Tourist"] {
        let mut s = AgentSession::new(5).unwrap();
        let config =
            nethacked_agent::parse_character(1, None, Some(role), None, None, None).unwrap();
        let mut w = SimulationWorld::new_with_character(5, config);
        w.locale = Locale::Uk;
        s.reset(w).unwrap();
        let [line1, _] = s.status_lines(80, false, false);
        assert!(line1.chars().count() <= 80, "{role}: {line1}");
        assert!(line1.contains(&s.status().align), "{role}: {line1}");
    }
}

#[test]
fn the_screen_draws_i_where_an_unseen_monster_is_remembered() {
    let mut s = dev();
    let here = s.world().hero_coord();
    let at = Coord::new_unchecked(here.x + 1, here.y);
    s.world_mut().level.remembered_unseen.insert(at);
    let cell = s.screen().rows[at.y][at.x];
    assert_eq!((cell.ch, cell.kind), ('I', CellKind::Remembered));
    let look = said(s.command(Command::Glance, &[Answer::Position(at)]));
    assert!(look[0].contains("remembered, unseen, creature"), "{look:?}");
}

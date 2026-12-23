//! Gate 3 review GR7: what the screen and `;` show of a mimic, and `#name`
//! while hallucinating. C: display.c display_monster, pager.c lookat.

use nethacked_agent::screen::{Cell, CellKind};
use nethacked_agent::{AgentSession, Answer, Command, Reply};
use nethacked_arena::MApType;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_types::Coord;
use serde_json::json;
use std::collections::HashSet;

#[path = "support/made.rs"]
mod support_made;

/// A giant mimic two squares east of the hero (`dx` of `extra` overrides),
/// and its square.
fn mimic(extra: serde_json::Value) -> (AgentSession, Coord) {
    let mut s = support_made::dev_on_open_floor(14);
    let mut m = json!({"name": "giant mimic", "dx": 2, "dy": 0});
    m.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let dx = m["dx"].as_u64().unwrap() as usize;
    s.stage(&json!({"monsters": [m]}).to_string()).unwrap();
    let h = s.world().hero_coord();
    (s, Coord::new_unchecked(h.x + dx, h.y))
}

fn cell(s: &AgentSession, at: Coord) -> Cell {
    s.screen().rows[at.y][at.x]
}

fn glance(s: &mut AgentSession, at: Coord) -> String {
    match s.command(Command::Glance, &[Answer::Position(at)]) {
        Reply::Done { messages, .. } => messages.join("\n"),
        other => panic!("{other:?}"),
    }
}

fn set_shape(s: &mut AgentSession, at: Coord, ap: MApType, look: u32) {
    let w = s.world_mut();
    let id = w.actor_at(at).unwrap();
    w.arena.actors[id].mon.m_ap_type = ap;
    w.arena.actors[id].mon.mappearance = look;
}

#[test]
fn a_strange_object_mimic_is_drawn_as_the_strange_object() {
    let (mut s, at) = mimic(json!({"disguise": "dagger"}));
    set_shape(&mut s, at, MApType::Object, 0);
    let c = cell(&s, at);
    assert_eq!((c.ch, c.kind), (']', CellKind::Object));
    let said = glance(&mut s, at);
    assert!(said.ends_with("(strange object)"), "{said}");
}

#[test]
fn a_disguised_mimic_has_the_kind_and_the_name_of_what_it_shows() {
    let (mut s, at) = mimic(json!({"disguise": "closed door"}));
    let c = cell(&s, at);
    assert_eq!((c.ch, c.kind), ('+', CellKind::Terrain));
    assert!(glance(&mut s, at).ends_with("(closed door)"));
    let (mut s, at) = mimic(json!({"disguise": "dagger"}));
    let c = cell(&s, at);
    assert_eq!((c.ch, c.kind), (')', CellKind::Object));
    assert!(
        glance(&mut s, at).ends_with("(a dagger)"),
        "{}",
        glance(&mut s, at)
    );
}

#[test]
fn a_mimic_the_hero_senses_is_drawn_as_the_monster() {
    let (mut s, at) = mimic(json!({"disguise": "closed door"}));
    s.world_mut()
        .set_intrinsic(Prop::ProtFromShapeChangers, FROMOUTSIDE);
    let c = cell(&s, at);
    assert_eq!((c.ch, c.kind), ('m', CellKind::Monster));
    assert!(glance(&mut s, at).contains("giant mimic, mimicking a closed door"));
}

#[test]
fn name_refuses_at_once_while_hallucinating() {
    let mut s = AgentSession::new(7).unwrap();
    s.world_mut().hero.afflictions.transient.hallucinating = 100;
    let Reply::Ask(_) = s.command(Command::Call, &[]) else {
        panic!("the menu comes first");
    };
    let r = s.command(Command::Call, &[Answer::Menu(vec![0])]);
    let Reply::Done { messages, .. } = r else {
        panic!("no cursor prompt: {r:?}");
    };
    assert!(messages
        .join(" ")
        .contains("You would never recognize it anyway."));
}

/// GR8-17. C: display.c display_monster, an undiscovered mimic tells nothing.
#[test]
fn an_undiscovered_mimic_is_not_a_visible_actor() {
    let (mut s, _) = mimic(json!({"disguise": "closed door"}));
    let named = |s: &AgentSession| {
        let o = s.get_observation();
        o.visible_actors.iter().any(|a| a.name.contains("mimic"))
    };
    assert!(!named(&s));
    s.world_mut()
        .set_intrinsic(Prop::ProtFromShapeChangers, FROMOUTSIDE);
    assert!(named(&s), "a mimic the hero senses is a monster");
}

/// GR8-18. C: display.c:599 `mtame && !Hallucination`.
#[test]
fn a_hallucinating_hero_sees_no_pet_mark() {
    let mut s = AgentSession::new(7).unwrap();
    s.set_dev(true);
    s.stage(&json!({"monsters": [{"name": "kitten", "dx": 2, "dy": 0, "tame": true}]}).to_string())
        .unwrap();
    let h = s.world().hero_coord();
    let at = Coord::new_unchecked(h.x + 2, h.y);
    assert!(cell(&s, at).pet);
    s.world_mut().hero.afflictions.transient.hallucinating = 100;
    assert!(!cell(&s, at).pet);
}

/// GR8-4: C display.c display_monster draws a disguise only for a mimic
/// `PHYSICALLY_SEEN`, and pager.c lookat names what the map shows.
#[test]
fn an_invisible_door_mimic_is_the_floor_to_the_look() {
    let (mut s, at) = mimic(json!({"disguise": "closed door"}));
    let w = s.world_mut();
    let id = w.actor_at(at).unwrap();
    w.arena.actors[id].mon.minvis = true;
    let c = cell(&s, at);
    assert_eq!((c.ch, c.kind), ('.', CellKind::Terrain));
    let said = glance(&mut s, at);
    assert!(said.ends_with("(floor of a room)"), "{said}");
}

/// GR8-7: C display.c display_monster writes the disguise of a mimic in
/// sight into the hero's memory (furniture: `levl[x][y].glyph`; an object:
/// `map_object`), and lookat names it out of sight.
#[test]
fn a_mimic_out_of_sight_stays_on_the_map_as_what_it_showed() {
    let looks = [
        ("closed door", '+', CellKind::Terrain, "(closed door)"),
        ("dagger", ')', CellKind::Object, "(a dagger)"),
    ];
    for (disguise, ch, kind, name) in looks {
        let (mut s, at) = mimic(json!({"disguise": disguise}));
        s.command(Command::Wait, &[]);
        let seen = cell(&s, at);
        assert_eq!((seen.ch, seen.kind), (ch, kind));
        s.world_mut().hero.afflictions.transient.blinded = 100;
        let c = cell(&s, at);
        let remembered = (ch, seen.color, CellKind::Remembered);
        assert_eq!((c.ch, c.color, c.kind), remembered, "{disguise}");
        let said = glance(&mut s, at);
        assert!(said.ends_with(name), "{said}");
    }
}

/// GR8-8: pager.c lookat names an altar by `altarmask_at`, which reads the
/// `MCORPSENM` of a mimic posing as one (pray.c altarmask_at).
#[test]
fn an_altar_mimic_has_the_god_of_its_mcorpsenm() {
    let masks = [
        (Some(4), "(lawful altar)"),
        (Some(1), "(chaotic altar)"),
        (None, "(unaligned altar)"),
    ];
    for (mask, name) in masks {
        let (mut s, at) = mimic(json!({"disguise": "altar"}));
        let w = s.world_mut();
        let id = w.actor_at(at).unwrap();
        w.arena.actors[id].mon.mcorpsenm = mask;
        let said = glance(&mut s, at);
        assert!(said.ends_with(name), "{said}");
    }
}

/// GR8-9: pager.c object_from_map observes the made-up object of a mimic
/// next to a hero who sees (`observe_object`): its look, and its type is met.
#[test]
fn a_potion_mimic_next_to_the_hero_is_seen_up_close() {
    let (mut s, at) = mimic(json!({"dx": 1, "disguise": "potion of healing"}));
    assert!(!s.world().oc_encountered(K::POT_HEALING));
    let said = glance(&mut s, at);
    assert!(
        said.ends_with(" potion)") && !said.ends_with("(a potion)"),
        "{said}"
    );
    assert!(s.world().oc_encountered(K::POT_HEALING));
}

/// GR8-9: to a hallucinating hero the map shows a random object for a
/// mimic's (display.h obj_to_glyph), and lookat names that one.
#[test]
fn a_hallucinating_hero_names_a_random_object_for_a_mimic() {
    let (mut s, at) = mimic(json!({"disguise": "dagger"}));
    s.world_mut().hero.afflictions.transient.hallucinating = 100;
    let said: HashSet<String> = (0..3).map(|_| glance(&mut s, at)).collect();
    let dagger = said.iter().any(|t| t.ends_with("(a dagger)"));
    assert!(said.len() > 1 && !dagger, "{said:?}");
}

/// F139: a door, an object and a boulder are drawn as the engine's
/// `disguise_glyph` says.
#[test]
fn the_screen_draws_a_disguise_as_the_engine_says() {
    for disguise in ["closed door", "dagger", "boulder"] {
        let (s, at) = mimic(json!({"disguise": disguise}));
        let id = s.world().actor_at(at).unwrap();
        let (ch, color) = s.world().disguise_glyph(id).unwrap();
        let c = cell(&s, at);
        assert_eq!((c.ch, c.color), (ch, color), "{disguise}");
    }
}

// C: pager.c lookat, display.c display_monster: furniture a mimic left stays remembered
#[test]
fn furniture_that_a_mimic_left_is_still_named() {
    let (mut s, at) = mimic(json!({"disguise": "closed door"}));
    let named = glance(&mut s, at);
    assert!(named.contains("closed door"), "{named}");
    let w = s.world_mut();
    w.update_memory();
    w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    let mimic = w.actor_at(at).unwrap();
    w.arena.actors.remove(mimic);
    w.update_memory();
    assert_eq!(cell(&s, at).kind, CellKind::Remembered);
    let said = glance(&mut s, at);
    assert!(said.contains("closed door"), "{said}");
}

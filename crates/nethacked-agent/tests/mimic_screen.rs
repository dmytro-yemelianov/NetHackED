//! Gate 3 review GR7: what the screen and `;` show of a mimic, and `#name`
//! while hallucinating. C: display.c display_monster, pager.c lookat.

use nethacked_agent::screen::{Cell, CellKind};
use nethacked_agent::{AgentSession, Answer, Command, Reply};
use nethacked_arena::MApType;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::Prop;
use nethacked_types::Coord;
use serde_json::json;

/// A giant mimic two squares east of the hero, and its square.
fn mimic(extra: serde_json::Value) -> (AgentSession, Coord) {
    let mut s = AgentSession::new(7).unwrap();
    s.set_dev(true);
    let mut m = json!({"name": "giant mimic", "dx": 2, "dy": 0});
    m.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    s.stage(&json!({"monsters": [m]}).to_string()).unwrap();
    let h = s.world().hero_coord();
    (s, Coord::new_unchecked(h.x + 2, h.y))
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

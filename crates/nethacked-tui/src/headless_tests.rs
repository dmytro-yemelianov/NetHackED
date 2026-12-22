//! The release's headless run of the terminal (Q11): one game with its pet, a
//! closed door and a sleeping monster, read off the screen the client draws
//! and off `;`. The page is played by `scripts/web-smoke.sh`.

use crate::render::{screen_lines, style_for};
use nethacked_agent::{AgentSession, Answer, CellKind, Command, Reply};
use nethacked_sim::Coord;
use nethacked_types::{DoorState, Tile};

fn at(s: &AgentSession, dx: i32, dy: i32) -> Coord {
    let h = s.world().hero_coord();
    Coord::new_unchecked((h.x as i32 + dx) as usize, (h.y as i32 + dy) as usize)
}

fn glance(s: &mut AgentSession, c: Coord) -> String {
    match s.command(Command::Glance, &[Answer::Position(c)]) {
        Reply::Done { messages, .. } => messages.join("\n"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_game_with_a_pet_a_closed_door_and_a_sleeper_is_drawn_and_told() {
    // a seed whose hero starts on bare floor with nothing beside her
    let mut s = AgentSession::new(4).unwrap();
    s.set_dev(true);
    let sleeper = r#"{"monsters":[{"name":"newt","dx":3,"dy":0,"sleeping":true,"peaceful":true}]}"#;
    s.stage(sleeper).unwrap();
    let door = at(&s, 0, -1);
    s.world_mut().level.set_tile(
        door,
        Tile::Door {
            state: DoorState::Closed,
            trapped: false,
        },
    );
    let rows = s.screen().rows;
    // the pet: the one marked cell, reverse video as C's `wc2_petattr`
    let pets: Vec<_> = rows.iter().flatten().filter(|c| c.pet).collect();
    assert_eq!(pets.len(), 1, "one pet");
    assert_eq!(pets[0].kind, CellKind::Monster);
    assert!(style_for(pets[0])
        .attributes
        .has(crossterm::style::Attribute::Reverse));
    // the door and the sleeper
    assert_eq!(rows[door.y][door.x].ch, '+');
    let newt = at(&s, 3, 0);
    assert_eq!(rows[newt.y][newt.x].ch, ':');
    assert!(!rows[newt.y][newt.x].pet);
    let said = glance(&mut s, newt);
    assert!(said.contains("peaceful newt"), "{said}");
    assert!(glance(&mut s, door).contains("door"), "door");
    let lines = screen_lines(&s.screen(), 80, 24);
    assert!(lines.iter().any(|l| l.contains('+')) && lines.iter().any(|l| l.contains(':')));
}

fn staged(json: &str) -> AgentSession {
    let mut s = AgentSession::new(7).unwrap();
    s.set_dev(true);
    s.stage(json).unwrap();
    s
}

#[test]
fn a_breath_is_drawn_square_by_square_over_the_map() {
    let mut s = staged(r#"{"monsters":[{"name":"red dragon","dx":4,"dy":0}],"hp":500}"#);
    let mut fx = Vec::new();
    for _ in 0..60 {
        s.step_menu_requested(nethacked_sim::ActionAst::Wait)
            .unwrap();
        fx = s.effects();
        if !fx.is_empty() {
            break;
        }
    }
    let squares: Vec<_> = fx.iter().flat_map(|e| e.squares()).collect();
    assert!(!squares.is_empty(), "the dragon breathed");
    let mut out = Vec::new();
    crate::render::draw_effects(&mut out, &fx, (0, 0), (80, 24)).unwrap();
    let text = String::from_utf8(out).unwrap();
    // fire is bright red (C zapcolors); each square is one MoveTo and one symbol
    assert!(text.contains("\x1b[38;5;9m"), "{text:?}");
    assert!(text.contains('-'));
}

#[test]
fn a_nymph_and_an_engulfed_hero_are_drawn() {
    let s = staged(
        r#"{"monsters":[{"name":"water nymph","dx":2,"dy":0,"carries":[{"name":"mirror"}]}]}"#,
    );
    let n = at(&s, 2, 0);
    assert_eq!(s.screen().rows[n.y][n.x].ch, 'n');
    let s = staged(r#"{"monsters":[{"name":"fog cloud","dx":2,"dy":0}],"hero":{"engulfed_by":0}}"#);
    let lines = screen_lines(&s.screen(), 80, 24);
    let drawn: usize = lines
        .iter()
        .map(|l| l.chars().filter(|c| *c != ' ').count())
        .sum();
    assert_eq!(drawn, 9, "only the stomach: {lines:?}");
    assert!(s
        .screen()
        .rows
        .iter()
        .flatten()
        .any(|c| c.kind == CellKind::Swallow));
}

#[test]
fn the_new_conditions_have_ukrainian_words() {
    for c in ["FoodPois", "TermIll", "Grab"] {
        let uk = nethacked_i18n::Messages::status_condition(c, nethacked_i18n::Locale::Uk);
        assert_ne!(uk, c);
    }
}

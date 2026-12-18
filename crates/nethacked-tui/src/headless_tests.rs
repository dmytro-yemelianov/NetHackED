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
    let mut s = AgentSession::new(42).unwrap();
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

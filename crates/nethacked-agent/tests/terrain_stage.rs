//! M6A A1: the `stage` action lays each kind of terrain.

use nethacked_agent::AgentSession;
use nethacked_sim::Coord;
use nethacked_types::{DoorState, Tile, TrapType};
use serde_json::json;

fn staged(terrain: serde_json::Value) -> (AgentSession, Coord) {
    let mut s = AgentSession::new(42).unwrap();
    s.set_dev(true);
    s.stage(&json!({ "terrain": terrain }).to_string()).unwrap();
    let here = s.world().hero_coord();
    (s, here)
}

#[test]
fn each_square_is_laid_under_the_hero() {
    let kinds: [(&str, fn(&Tile) -> bool); 7] = [
        ("fountain", |t| matches!(t, Tile::Fountain { .. })),
        ("sink", |t| matches!(t, Tile::Sink { .. })),
        ("throne", |t| matches!(t, Tile::Throne { .. })),
        ("water", |t| *t == Tile::Pool),
        ("lava", |t| *t == Tile::Lava),
        ("iron_bars", |t| *t == Tile::IronBars),
        ("locked_door", |t| {
            matches!(
                t,
                Tile::Door {
                    state: DoorState::Locked,
                    ..
                }
            )
        }),
    ];
    for (kind, is) in kinds {
        let (s, here) = staged(json!([{ "kind": kind }]));
        assert!(is(s.world().level.get_tile(here)), "{kind}");
    }
}

#[test]
fn a_hole_and_the_boxes_are_laid() {
    let (s, here) = staged(json!([{ "kind": "hole", "dx": 1, "seen": true }]));
    let at = Coord::new(here.x as usize + 1, here.y as usize).unwrap();
    let trap = s.world().level.traps.get(&at).unwrap();
    assert!(trap.trap_type == TrapType::Hole && trap.tseen);
    let (s, here) = staged(json!([{ "kind": "box" }]));
    let w = s.world();
    let floor = w.arena.items_at_floor(here);
    assert!(floor.iter().any(|id| w.arena.items[*id].locked));
    let (s, here) = staged(json!([{ "kind": "buried_box", "trapped": true }]));
    let w = s.world();
    assert!(w.arena.items_at_floor(here).is_empty());
    let buried = nethacked_arena::ItemLocation::Buried(here);
    let found = |i: &nethacked_arena::ItemRecord| i.location == buried && i.trapped;
    assert!(w.arena.items.values().any(found));
}

#[test]
fn a_square_off_the_map_is_refused() {
    let mut s = AgentSession::new(42).unwrap();
    s.set_dev(true);
    let off = json!({"terrain":[{"kind":"lava","dx":200}]}).to_string();
    assert!(s.stage(&off).is_err());
}

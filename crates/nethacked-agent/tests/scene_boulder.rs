//! A trap's boulder is told as an object on its way, from where it lay to where it lies.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_arena::ItemLocation;
use nethacked_data::{create_item_record, ItemKindId as K};
use nethacked_dungeon::Rect;
use nethacked_scene::{check_pair, Effect, Pos, Scene};
use nethacked_sim::ActionAst;
use nethacked_types::{Buc, Coord, Direction, Tile, TrapRecord, TrapType, TrapVl};

/// The scenes before and after the hero, alone on open floor, steps east onto a rolling boulder
/// trap whose boulder lies three squares north of it and rolls three squares south.
fn onto_the_trap() -> (Scene, Scene) {
    let mut session = AgentSession::new(42).unwrap();
    let w = session.world_mut();
    let (me, hero) = (w.player_id, Coord::new(40, 10).unwrap());
    w.arena.actors[me].coord = hero;
    w.arena.actors.retain(|id, _| id == me);
    let at = |x: isize, y: isize| {
        let (x, y) = (hero.x as isize + x, hero.y as isize + y);
        Coord::new(x as usize, y as usize).unwrap()
    };
    for c in (-3..=5).flat_map(|x| (-3..=3).map(move |y| at(x, y))) {
        w.level.set_tile(c, Tile::Room);
        for id in w.arena.items_at_floor(c) {
            w.arena.destroy_item(id);
        }
    }
    w.level.rooms.truncate(1);
    w.level.rooms[0].rect = Rect {
        x1: 37,
        y1: 7,
        x2: 45,
        y2: 13,
    };
    w.level.lit = None; // the room is lit
    let mut trap = TrapRecord::new(TrapType::RollingBoulder, at(1, 0));
    (trap.launch, trap.vl) = (Some(at(1, -3)), TrapVl::Launch2(at(1, 3)));
    w.level.traps.insert(trap.coord, trap);
    let boulder = create_item_record(K::BOULDER, ItemLocation::Floor(at(1, -3)), Buc::Uncursed);
    w.arena.spawn_item(boulder);
    w.vision_recalc();
    w.update_memory();

    let mut tracker = SceneTracker::new();
    let before = tracker.translate_session(&session, &[], &[]);
    session.step(ActionAst::Move(Direction::East)).unwrap();
    let after = tracker.translate_session(&session, &[], &[]);
    assert_eq!(after.check(), Ok(()));
    assert_eq!(check_pair(&before, &after), Ok(()));
    (before, after)
}

#[test]
fn a_traps_boulder_rolls_from_where_it_lay() {
    let (before, after) = onto_the_trap();
    let boulder = |s: &Scene, p: Pos| {
        let top = s.cell(p).and_then(|c| c.objects.as_ref()).map(|o| &o.top);
        top.filter(|l| l.key == "obj:rock:boulder").cloned()
    };
    let rolls = after.effects.iter().find_map(|e| match e {
        Effect::Flight { look, path } => Some((look, path)),
        _ => None,
    });
    let (look, path) = rolls.expect("it is drawn");
    let (first, last) = (path[0], path[path.len() - 1]);
    assert_eq!(path.len(), 7, "{path:?}");
    assert_eq!(boulder(&before, first).as_ref(), Some(look));
    assert_eq!(boulder(&after, first), None);
    assert_eq!(boulder(&after, last).as_ref(), Some(look));
}

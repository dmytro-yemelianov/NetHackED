//! E1a: map memory, C glyphs and the one screen.
//!
//! C reference: `display.c _map_location`, `map_object`, `map_trap`,
//! `back_to_glyph`; `drawing.c def_oc_syms`, `def_monsyms`, `defsyms`;
//! `include/defsym.h` `PCHAR` (door symbols), `include/color.h`.

use nethacked_agent::{AgentSession, Cell, CellKind};
use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{create_monster_record, ItemKindId as I, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, SimulationWorld, COLNO, ROWNO};
use nethacked_types::{Buc, Coord, DoorState, Tile, TrapRecord, TrapState, TrapType};

const HERO: Coord = Coord::new_unchecked(40, 10);
const BROWN: u8 = 3; // C color.h CLR_BROWN
const CYAN: u8 = 6; // CLR_CYAN (HI_METAL)
const YELLOW: u8 = 11; // CLR_YELLOW (HI_GOLD)

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// Stone everywhere but one lit walled room (floor x 35..=45, y 6..=14) holding
/// only the hero, at `HERO`.
fn lit_room() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    let others: Vec<ActorId> = w
        .arena
        .actors
        .iter()
        .filter(|(_, a)| !a.is_player)
        .map(|(id, _)| id)
        .collect();
    for id in others {
        w.arena.destroy_actor(id);
    }
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.set_uquiver(None);
    w.unpaid_items.clear();
    w.level.traps.clear();
    w.level.rooms.clear();
    w.level.lit = None; // no grid of light: the rooms answer
    w.level.is_dark = false;
    for x in 0..COLNO {
        for y in 0..ROWNO {
            w.level.set_tile(at(x, y), Tile::Stone);
        }
    }
    for x in 34..=46 {
        w.level.set_tile(at(x, 5), Tile::Wall { horizontal: true });
        w.level.set_tile(at(x, 15), Tile::Wall { horizontal: true });
    }
    for y in 6..=14 {
        w.level
            .set_tile(at(34, y), Tile::Wall { horizontal: false });
        w.level
            .set_tile(at(46, y), Tile::Wall { horizontal: false });
        for x in 35..=45 {
            w.level.set_tile(at(x, y), Tile::Room);
        }
    }
    w.arena.actors.get_mut(w.player_id).unwrap().coord = HERO;
    w
}

fn door(state: DoorState) -> Tile {
    Tile::Door {
        state,
        trapped: false,
    }
}

fn put_monster(w: &mut SimulationWorld, species: M, c: Coord) {
    let rec = create_monster_record(species, c, &mut nethacked_sim::default_rng());
    w.arena.spawn_actor(rec);
}

fn put_item(w: &mut SimulationWorld, kind: I, c: Coord) {
    let loc = ItemLocation::Floor(c);
    let item = w.ruleset.create_item_record_by_id(kind, loc, Buc::Uncursed);
    w.arena.spawn_item(item.unwrap());
}

fn cell(s: &AgentSession, c: Coord) -> Cell {
    s.screen().rows[c.y][c.x]
}

#[test]
fn monsters_and_objects_use_c_glyphs() {
    let mut w = lit_room();
    put_monster(&mut w, M::JACKAL, at(42, 10));
    put_monster(&mut w, M::NEWT, at(42, 12));
    put_item(&mut w, I::DAGGER, at(38, 10));
    put_item(&mut w, I::POT_WATER, at(38, 12));
    put_item(&mut w, I::GOLD_PIECE, at(38, 8));
    w.level.set_tile(at(34, 10), door(DoorState::Closed));
    w.level.set_tile(at(40, 5), door(DoorState::Open));
    w.level.set_tile(at(46, 10), door(DoorState::Open));
    let s = AgentSession::new_with_world(w).unwrap();

    let want = |ch, kind, color| Cell {
        ch,
        kind,
        color,
        pet: false,
    };
    assert_eq!(cell(&s, HERO).ch, '@');
    assert_eq!(cell(&s, HERO).kind, CellKind::Hero);
    assert_eq!(cell(&s, at(42, 10)), want('d', CellKind::Monster, BROWN));
    assert_eq!(cell(&s, at(42, 12)), want(':', CellKind::Monster, YELLOW));
    assert_eq!(cell(&s, at(38, 10)), want(')', CellKind::Object, CYAN));
    assert_eq!(cell(&s, at(38, 12)).ch, '!');
    assert_eq!(cell(&s, at(38, 12)).kind, CellKind::Object);
    assert_eq!(cell(&s, at(38, 8)), want('$', CellKind::Object, YELLOW));
    // defsym.h S_vcdoor '+'; S_hodoor '|' in a top wall, S_vodoor '-' in a side wall.
    assert_eq!(cell(&s, at(34, 10)), want('+', CellKind::Terrain, BROWN));
    assert_eq!(cell(&s, at(40, 5)), want('|', CellKind::Terrain, BROWN));
    assert_eq!(cell(&s, at(46, 10)), want('-', CellKind::Terrain, BROWN));
}

#[test]
fn explored_cells_stay_drawn() {
    let mut w = lit_room();
    put_monster(&mut w, M::NEWT, at(38, 12));
    let trap = at(42, 12);
    w.level.traps.insert(
        trap,
        TrapRecord {
            id: 1,
            trap_type: TrapType::Arrow,
            state: TrapState::Revealed,
            coord: trap,
        },
    );
    for x in 5..=9 {
        for y in 5..=9 {
            w.level.set_tile(at(x, y), Tile::Room);
        }
    }
    let mut s = AgentSession::new_with_world(w).unwrap();
    assert_eq!(cell(&s, at(38, 12)).kind, CellKind::Monster);

    // Leave the room: the hero now stands in a far, separate room.
    let pid = s.world().player_id;
    s.world_mut().arena.actors.get_mut(pid).unwrap().coord = at(7, 7);
    s.step(ActionAst::Wait).unwrap();

    let screen = s.screen();
    assert_eq!(screen.rows[7][7].kind, CellKind::Hero);
    assert_eq!(screen.rows[5][5].kind, CellKind::Terrain);
    let floor = screen.rows[HERO.y][HERO.x];
    assert_eq!((floor.ch, floor.kind), ('.', CellKind::Remembered));
    let seen_trap = screen.rows[trap.y][trap.x];
    assert_eq!((seen_trap.ch, seen_trap.kind), ('^', CellKind::Remembered));
    let monsters = screen.rows.iter().flatten();
    assert!(monsters.clone().all(|c| c.kind != CellKind::Monster));
    assert!(
        monsters.clone().all(|c| c.ch != ':'),
        "the newt is not remembered"
    );
    assert_eq!(screen.rows[0][0].kind, CellKind::Blank, "never seen");
}

#[test]
fn memory_belongs_to_the_level() {
    let mut s = AgentSession::new(42).unwrap();
    let x = s.player_coord().unwrap();
    assert!(s.world().remembered_glyph(x).is_some(), "the start is seen");

    let down = s.world().level.stairs_down;
    let pid = s.world().player_id;
    s.world_mut().arena.actors.get_mut(pid).unwrap().coord = down;
    s.step(ActionAst::Descend).unwrap();
    assert_eq!(s.world().depth, 2);
    let (seen, _) = s.world().compute_perception();
    assert_eq!(s.world().remembered_glyph(x).is_some(), seen.contains(&x));
    let remembered = (0..COLNO)
        .flat_map(|cx| (0..ROWNO).map(move |cy| at(cx, cy)))
        .filter(|&c| s.world().remembered_glyph(c).is_some())
        .count();
    assert_eq!(
        remembered,
        seen.len(),
        "level 2 remembers only what was seen"
    );

    s.step(ActionAst::Ascend).unwrap();
    assert_eq!(s.world().depth, 1);
    let (seen, _) = s.world().compute_perception();
    assert!(!seen.contains(&x), "x is out of sight on return");
    assert!(s.world().remembered_glyph(x).is_some());
}

fn strip_key(v: &mut serde_json::Value, key: &str) -> usize {
    match v {
        serde_json::Value::Object(map) => {
            let own = usize::from(map.remove(key).is_some());
            own + map.values_mut().map(|x| strip_key(x, key)).sum::<usize>()
        }
        serde_json::Value::Array(items) => items.iter_mut().map(|x| strip_key(x, key)).sum(),
        _ => 0,
    }
}

#[test]
fn old_saves_load() {
    let mut s = AgentSession::new(42).unwrap();
    s.step(ActionAst::Wait).unwrap();
    let mut json = serde_json::to_value(s.world()).unwrap();
    assert!(strip_key(&mut json, "memory") > 0);
    let w: SimulationWorld = serde_json::from_value(json).expect("old save loads");
    for x in 0..COLNO {
        for y in 0..ROWNO {
            assert_eq!(w.remembered_glyph(at(x, y)), None);
        }
    }
}

#[test]
fn ascii_map_is_the_screen() {
    let mut s = AgentSession::new(42).unwrap();
    s.step(ActionAst::Wait).unwrap();
    let screen = s.screen();
    assert_eq!(screen.rows.len(), ROWNO);
    assert!(screen.rows.iter().all(|r| r.len() == COLNO));
    assert_eq!(s.get_observation().ascii_map, screen.to_text());
}

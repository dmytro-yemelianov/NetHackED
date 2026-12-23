//! What the levels of C add to the terminal: `^O`, `#overview` and `#annotate`
//! by C's keys, each new map tile with C's symbol and colour, and the symbols
//! of the Rogue level. Expected symbols and colours are those of `defsym.h`
//! and `color.h`.

use crate::flow_tests::{play, play_question, session};
use crate::prompts::key_char;
use crate::render::style_for;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use crossterm::style::Color;
use nethacked_agent::screen::CellKind;
use nethacked_agent::{command_for_key, AgentSession, Command};
use nethacked_arena::ItemLocation;
use nethacked_sim::{ActionAst, Coord};
use nethacked_types::{Alignment, Buc, DbDir, DbUnder, DoorState, Locale, Tile, TrapType};

const LOCALES: [Locale; 2] = [Locale::En, Locale::Uk];

fn command_of(c: char, mods: KeyModifiers) -> Option<Command> {
    command_for_key(key_char(KeyEvent::new(KeyCode::Char(c), mods))?)
}

// C: cmd.c extcmdlist[] (C('o') overview, M('A') annotate)
#[test]
fn the_overview_and_annotate_keys_are_c_keys() {
    let ctrl = KeyModifiers::CONTROL;
    let alt = KeyModifiers::ALT;
    assert_eq!(command_of('o', ctrl), Some(Command::Overview));
    assert_eq!(command_of('щ', ctrl), Some(Command::Overview));
    assert_eq!(command_of('A', alt), Some(Command::Annotate));
    assert_eq!(command_of('Ф', alt), Some(Command::Annotate));
}

// C: dungeon.c dooverview, print_mapseen
#[test]
fn the_overview_opens_a_window_on_ctrl_o_and_by_name() {
    for (locale, dungeon) in LOCALES
        .into_iter()
        .zip(["The Dungeons of Doom", "Підземелля Загибелі"])
    {
        for (top, script) in [("\x0f", &[""][..]), ("#", &["overview", ""][..])] {
            let mut s = session(locale, "{}");
            let p = play(&mut s, top, script);
            p.finished();
            let page = &p.screens[0];
            assert!(page.contains(dungeon), "{locale:?}: {page}");
        }
    }
}

// C: dungeon.c donamelevel, query_annotation
#[test]
fn an_annotation_shows_in_the_overview() {
    for locale in LOCALES {
        for (top, script) in [("\u{c1}", &[][..]), ("#", &["annotate"][..])] {
            let mut s = session(locale, "{}");
            play(&mut s, top, script).finished();
            play_question(&mut s, &["a cache"]).finished();
            let p = play(&mut s, "\x0f", &[""]);
            assert!(p.screens[0].contains("a cache"), "{}", p.screens[0]);
        }
    }
}

/// The square east of the hero, emptied of what stands or lies there.
fn beside(s: &mut AgentSession) -> Coord {
    let w = s.world_mut();
    let h = w.hero_coord();
    let at = Coord::new_unchecked(h.x + 1, h.y);
    for id in w.arena.items_at_floor(at) {
        w.arena.items.remove(id);
    }
    if let Some(mon) = w.actor_at(at) {
        w.arena.actors.remove(mon);
    }
    w.level.traps.remove(&at);
    w.level.engravings.remove(&at);
    at
}

/// The cell east of the hero with `tile` there: its symbol and colour, and the
/// colour the terminal draws it in.
fn shown(s: &mut AgentSession, tile: Tile) -> (char, u8, Option<Color>) {
    let at = beside(s);
    s.world_mut().level.set_tile(at, tile);
    s.world_mut().vision_recalc();
    cell_at(s, at)
}

fn cell_at(s: &AgentSession, at: Coord) -> (char, u8, Option<Color>) {
    let cell = s.screen().rows[at.y][at.x];
    (cell.ch, cell.color, style_for(&cell).foreground_color)
}

fn bridge(open: bool) -> Tile {
    Tile::Drawbridge {
        open,
        dir: DbDir::East,
        under: DbUnder::Moat,
    }
}

fn altar(align: Alignment, sanctum: bool) -> Tile {
    Tile::Altar {
        align,
        shrine: sanctum,
        sanctum,
    }
}

// C: defsym.h PCHAR, display.h altar_to_glyph
#[test]
fn each_new_tile_has_c_symbol_and_colour() {
    use Color::*;
    let want = [
        (Tile::Ladder { up: true }, '<', 3, DarkYellow),
        (Tile::Ladder { up: false }, '>', 3, DarkYellow),
        (Tile::Ice { was_moat: false }, '.', 6, DarkCyan),
        (Tile::Air, ' ', 6, DarkCyan),
        (Tile::Cloud, '#', 7, Grey),
        (Tile::Water, '}', 12, Blue),
        (Tile::LavaWall, '}', 9, Red),
        (
            Tile::Tree {
                looted: false,
                swarm: false,
            },
            '#',
            2,
            DarkGreen,
        ),
        (Tile::IronBars, '#', 6, DarkCyan),
        (bridge(true), '.', 3, DarkYellow),
        (bridge(false), '}', 4, DarkBlue),
        (Tile::DrawbridgeWall, '#', 3, DarkYellow),
        (altar(Alignment::Unaligned, false), '_', 1, DarkRed),
        (altar(Alignment::Chaotic, false), '_', 7, Grey),
        (altar(Alignment::Lawful, false), '_', 7, Grey),
        (altar(Alignment::Lawful, true), '_', 13, Magenta),
    ];
    let mut s = session(Locale::En, "{}");
    for (tile, ch, color, drawn) in want {
        assert_eq!(
            shown(&mut s, tile.clone()),
            (ch, color, Some(drawn)),
            "{tile:?}"
        );
    }
}

// C: defsym.h S_magic_portal, S_vibrating_square
#[test]
fn the_portal_and_the_vibrating_square_have_c_symbol_and_colour() {
    for (kind, ch, color) in [
        (TrapType::MagicPortal, '^', 13),
        (TrapType::VibratingSquare, '~', 5),
    ] {
        let mut s = session(Locale::En, "{}");
        let at = beside(&mut s);
        let w = s.world_mut();
        w.level.set_tile(at, Tile::Room);
        assert!(w.maketrap(at, kind, &mut Vec::new()), "{kind:?}");
        w.level.traps.get_mut(&at).unwrap().tseen = true;
        w.vision_recalc();
        let cell = cell_at(&s, at);
        assert_eq!((cell.0, cell.1), (ch, color), "{kind:?}");
    }
}

// C: symbols.c init_rogue_symbols, drawing.c def_r_oc_syms
#[test]
fn the_rogue_level_draws_c_rogue_symbols() {
    let mut s = session(Locale::En, r#"{"goto":"rogue"}"#);
    let door = Tile::Door {
        state: DoorState::Open,
        trapped: false,
    };
    assert_eq!(shown(&mut s, door).0, '+');
    assert_eq!(shown(&mut s, Tile::Stairs { up: true }).0, '%');
    assert_eq!(shown(&mut s, Tile::Stairs { up: false }).0, '%');
    for (name, ch) in [
        ("apple", ':'),
        ("leather armor", ']'),
        ("amulet of life saving", ','),
        ("gold piece", '*'),
        ("dagger", ')'),
    ] {
        let at = beside(&mut s);
        let w = s.world_mut();
        w.level.set_tile(at, Tile::Room);
        let rec = w
            .ruleset
            .create_item_record(name, ItemLocation::Floor(at), Buc::Uncursed)
            .unwrap_or_else(|| panic!("no {name}"));
        w.arena.spawn_item(rec);
        w.vision_recalc();
        assert_eq!(cell_at(&s, at).0, ch, "{name}");
    }
}

// C: pager.c do_screen_description: the shown symbols only when `looked`
#[test]
fn a_typed_symbol_means_the_default_set_on_the_rogue_level() {
    let mut s = session(Locale::En, r#"{"goto":"rogue"}"#);
    let typed = s.whatis('%').remove(0);
    assert!(typed.contains("piece of food"), "{typed}");
    assert!(!typed.contains("staircase"), "{typed}");
    let at = beside(&mut s);
    s.world_mut().level.set_tile(at, Tile::Stairs { up: true });
    s.world_mut().vision_recalc();
    let looked = s.farlook(at);
    assert!(looked.contains("staircase"), "{looked}");
}

/// The square `dx`, `dy` from the hero, emptied, with `tile` there.
fn lay(s: &mut AgentSession, dx: isize, dy: isize, tile: Tile) -> Coord {
    let w = s.world_mut();
    let h = w.hero_coord();
    let at = Coord::new_unchecked(h.x.wrapping_add_signed(dx), h.y.wrapping_add_signed(dy));
    for id in w.arena.items_at_floor(at) {
        w.arena.items.remove(id);
    }
    if let Some(mon) = w.actor_at(at) {
        w.arena.actors.remove(mon);
    }
    w.level.traps.remove(&at);
    w.level.set_tile(at, tile);
    w.vision_recalc();
    at
}

fn colours(s: &AgentSession) -> std::collections::BTreeSet<u8> {
    s.screen().rows.iter().flatten().map(|c| c.color).collect()
}

// C: symbols.c init_rogue_symbols (nocolor), display.c reset_glyphmap
#[test]
fn the_rogue_level_has_no_colour() {
    const NO_COLOR: u8 = 8; // color.h
    let mut s = session(Locale::En, r#"{"goto":"rogue"}"#);
    let open = Tile::Door {
        state: DoorState::Open,
        trapped: false,
    };
    let door = lay(&mut s, 1, 0, open);
    let apple = lay(&mut s, 0, 1, Tile::Room);
    let w = s.world_mut();
    let rec = w
        .ruleset
        .create_item_record("apple", ItemLocation::Floor(apple), Buc::Uncursed)
        .expect("apple");
    w.arena.spawn_item(rec);
    let trap = lay(&mut s, 0, -1, Tile::Room);
    let w = s.world_mut();
    assert!(w.maketrap(trap, TrapType::BearTrap, &mut Vec::new()));
    w.level.traps.get_mut(&trap).unwrap().tseen = true;
    let monster = lay(&mut s, -1, 0, Tile::Room);
    s.stage(r#"{"monsters":[{"name":"red dragon","dx":-1,"dy":0,"peaceful":true}]}"#)
        .unwrap();
    let hero = s.world().hero_coord();
    for (at, ch) in [
        (door, '+'),
        (apple, ':'),
        (trap, '^'),
        (monster, 'D'),
        (hero, '@'),
    ] {
        let shown = cell_at(&s, at);
        assert_eq!((shown.0, shown.1), (ch, NO_COLOR));
    }
    assert_eq!(colours(&s), [NO_COLOR].into(), "every cell");

    s.stage(r#"{"intrinsics":[{"prop":"Blinded"}]}"#).unwrap();
    for (at, name) in [(door, "open door"), (trap, "bear trap")] {
        assert_eq!(s.screen().rows[at.y][at.x].kind, CellKind::Remembered);
        let looked = s.farlook(at);
        assert!(looked.contains(name), "{looked}");
        assert_eq!(cell_at(&s, at).1, NO_COLOR);
    }

    // the engine's memory keeps its colours, and so does any other level
    assert_eq!(s.world().level.memory.get(&door), Some(&('+', 3)));
    s.stage(r#"{"goto":"oracle"}"#).unwrap();
    assert!(colours(&s).iter().any(|c| *c != NO_COLOR));
}

// C: display.c reset_glyphmap: every glyph, those of a ray and of an
// engulfer too
#[test]
fn a_ray_and_an_engulfer_have_no_colour_on_the_rogue_level() {
    let mut s = session(Locale::En, r#"{"goto":"rogue"}"#);
    for dx in 1..=4 {
        lay(&mut s, dx, 0, Tile::Room);
    }
    s.stage(r#"{"monsters":[{"name":"red dragon","dx":4,"dy":0}],"hp":500}"#)
        .unwrap();
    let mut ray = Vec::new();
    for _ in 0..60 {
        s.step_menu_requested(ActionAst::Wait).unwrap();
        ray = s.effects();
        if !ray.is_empty() {
            break;
        }
    }
    let cells: Vec<_> = ray.iter().flat_map(|e| e.squares()).collect();
    assert!(!cells.is_empty(), "the dragon breathed");
    assert!(cells.iter().all(|(_, c)| c.color == 8), "{cells:?}");

    let dragon = lay(&mut s, 1, 0, Tile::Room);
    s.stage(r#"{"monsters":[{"name":"purple worm","dx":1,"dy":0}],"hp":500}"#)
        .unwrap();
    let w = s.world_mut();
    let worm = w.actor_at(dragon).expect("the worm");
    w.set_ustuck(Some(worm));
    w.plight.uswallow = true;
    w.vision_recalc();
    assert!(s
        .screen()
        .rows
        .iter()
        .flatten()
        .any(|c| c.kind == CellKind::Swallow));
    assert_eq!(colours(&s), [8].into());
}

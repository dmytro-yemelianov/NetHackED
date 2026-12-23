//! Card V1: the dungeon overview. The four traces walk through C's staged level: its own script
//! makes it here, the hero does what the trace's hero did, and every line C showed of a level the
//! trace knows must be the engine's.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[allow(dead_code)]
#[path = "support/made.rs"]
mod support_made;

use nethacked_arena::DLevel;
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::{ActionAst, Buc, Coord, SimulationWorld};
use nethacked_types::{BranchId, Direction, Locale, Tile, COLNO, ROWNO};

use pack_hero::{act, carry_spe, hero, index};

const FIRST: DLevel = DLevel { dnum: 0, dlevel: 1 };

/// A file of the scenario `name`, without the lines that speak to C's debugging alone.
fn scenario(name: &str, ext: &str) -> String {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/oracle/scenarios"
    );
    let text = std::fs::read_to_string(format!("{dir}/{name}.{ext}")).expect("the scenario");
    let lines = text.lines().filter(|l| !l.starts_with("nh.debug_flags"));
    lines.collect::<Vec<_>>().join("\n")
}

fn fountain(w: &SimulationWorld) -> Coord {
    let mut all = (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| Coord::new_unchecked(x, y)));
    let is = |c: &Coord| matches!(w.level.get_tile(*c), Tile::Fountain { .. });
    all.find(is).expect("the fountain")
}

/// The staged level of the scenario `name`, with a hero in its first room who can choose where a
/// level teleport takes her.
fn staged(name: &str) -> SimulationWorld {
    let mut w = hero();
    support_made::made(&mut w);
    w.init_mapseen(FIRST);
    let ring = carry_spe(&mut w, K::RIN_TELEPORT_CONTROL, Buc::Uncursed, 0);
    w.setworn(Some(ring), WornMask::W_RINGL);
    w.in_mklev = true;
    w.clear_level_structures();
    let loaded = w.load_level_text("staged.lua", Some(&scenario(name, "lua")), &mut Vec::new());
    loaded.unwrap_or_else(|e| panic!("{e}"));
    w.in_mklev = false;
    let at = fountain(&w);
    // the fountain is at the map's 2, 1 and she stands at its 2, 2
    let pid = w.player_id;
    w.arena.actors[pid].coord = Coord::new_unchecked(at.x, at.y + 1);
    w.update_memory();
    w
}

/// She reads a cursed scroll of teleportation, and says where to.
fn go(w: &mut SimulationWorld, to: &str) -> Vec<String> {
    let scroll = carry_spe(w, K::SCR_TELEPORTATION, Buc::Cursed, 0);
    let item = index(w, scroll);
    act(w, ActionAst::Read(item));
    act(w, ActionAst::Answer(Reply::Text(to.into())))
}

fn walk(w: &mut SimulationWorld, steps: usize) {
    for _ in 0..steps {
        act(w, ActionAst::Move(Direction::East));
    }
}

fn asked(w: &SimulationWorld) -> String {
    w.pending_question().map_or(String::new(), |q| q.text)
}

fn name(w: &mut SimulationWorld, name: &str) {
    act(w, ActionAst::Annotate);
    act(w, ActionAst::Answer(Reply::Text(name.into())));
}

fn overview(w: &mut SimulationWorld) -> Vec<String> {
    act(w, ActionAst::Overview)
}

/// The level below is C's own and no trace holds it: here it is bare, but for the fountain that
/// C's last overview tells of.
fn bare(w: &mut SimulationWorld, t: &Trace) {
    let last = t
        .events
        .iter()
        .rev()
        .take_while(|e| !matches!(e, TraceEvent::Cmd(_)));
    let mut menu: Vec<&str> = last
        .filter_map(|e| match e {
            TraceEvent::Menu(row) => Some(row.as_str()),
            _ => None,
        })
        .collect();
    menu.reverse();
    let level = format!("   Level {}:", w.depth);
    let row = menu
        .iter()
        .position(|row| row.starts_with(&level))
        .unwrap_or(menu.len());
    let has = menu
        .get(row + 1)
        .is_some_and(|row| *row == "      A fountain.");
    w.clear_level_structures();
    w.level.last_seen.clear();
    let at = w.arena.actors[w.player_id].coord;
    w.level.set_tile(at, Tile::Room);
    if has {
        let beside = Coord::new_unchecked(if at.x > 1 { at.x - 1 } else { at.x + 1 }, at.y);
        w.level.set_tile(
            beside,
            Tile::Fountain {
                looted: false,
                blessed: false,
                warned: false,
            },
        );
    }
    w.update_memory();
}

/// Plays the script of `name`: every question and every overview must be C's.
fn assert_told(name: &str) {
    let t = oracle::load(name);
    let mut asks = t.events.iter().filter_map(|e| match e {
        TraceEvent::Ask(text) => Some(text.clone()),
        _ => None,
    });
    let mut menus = t
        .events
        .split(|e| !matches!(e, TraceEvent::Menu(_)))
        .filter(|m| !m.is_empty());
    let mut w = staged(name);
    let mut travels = false;
    for line in scenario(name, "script").lines() {
        match line {
            "key l" => walk(&mut w, 1),
            "key ^V" => travels = true,
            "ext annotate" => {
                act(&mut w, ActionAst::Annotate);
                assert_eq!(Some(asked(&w)), asks.next(), "{name}");
            }
            "ext overview" => {
                let c = menus.next().expect("C's overview").iter().map(|e| match e {
                    TraceEvent::Menu(row) => row.clone(),
                    _ => unreachable!(),
                });
                assert_eq!(overview(&mut w), c.collect::<Vec<_>>(), "{name}");
            }
            _ => match line.strip_prefix("line ") {
                Some(to) if std::mem::take(&mut travels) => {
                    let back = to == "1";
                    go(&mut w, to);
                    assert_eq!(w.depth.to_string(), to);
                    if !back {
                        bare(&mut w, &t);
                    }
                }
                Some(text) => {
                    let text = text.replace("\\s", " ");
                    act(&mut w, ActionAst::Answer(Reply::Text(text)));
                }
                None => {}
            },
        }
    }
    assert!(asks.next().is_none() && menus.next().is_none(), "{name}");
}

#[test]
fn the_overview_of_every_trace_is_c_s() {
    for name in [
        "overview-walk",
        "overview-named",
        "annotate-level",
        "annotate-clear",
    ] {
        assert_told(name);
    }
}

// C: dungeon.c recalc_mapseen, room_discovered: a room counts once she has entered it
#[test]
fn a_shop_seen_from_outside_is_not_in_the_overview() {
    let mut w = staged("overview-walk");
    let first = |w: &mut SimulationWorld| overview(w)[2].clone();
    assert_eq!(first(&mut w), "      A fountain.");
    walk(&mut w, 3);
    // she is in the temple, and looks through its open door into the shop
    assert_eq!(
        first(&mut w),
        "      A temple and an altar to Odin, a fountain."
    );
    walk(&mut w, 3);
    assert_eq!(
        first(&mut w),
        "      A general store, a temple and an altar to Odin, a fountain."
    );
}

// C: dungeon.c interest_mapseen, print_mapseen; no function of 5.0 sets `forgot`
#[test]
fn a_forgotten_level_is_left_out_until_she_is_back() {
    let mut w = staged("overview-walk");
    go(&mut w, "2");
    let there = |w: &mut SimulationWorld| overview(w).iter().any(|l| l.starts_with("   Level 1:"));
    assert!(there(&mut w));
    let mut chain = w.dungeon.mapseen.iter_mut();
    chain.find(|m| m.lev == FIRST).unwrap().flags.forgot = true;
    assert!(!there(&mut w));
    go(&mut w, "1");
    assert!(there(&mut w));
}

// C: do.c goto_level, dungeon.c print_level_annotation, lev_by_name
#[test]
fn a_name_is_told_on_arrival_and_takes_her_there() {
    let mut w = staged("overview-named");
    name(&mut w, "  the   market ");
    assert_eq!(w.lev_by_name("The Market"), 0, "she has not left it yet");
    go(&mut w, "2");
    assert_eq!(w.lev_by_name("The Market"), 1);
    assert_eq!(w.lev_by_name("oracle"), 0, "she has not been there");
    let lines = go(&mut w, "the market");
    assert_eq!(w.depth, 1);
    let told = "You remember this level as the market.";
    assert!(lines.iter().any(|l| l == told), "{lines:?}");
}

// C: dungeon.c lev_by_name: "the", "level", and Delphi for the Oracle's
#[test]
fn a_special_level_is_known_by_its_names_once_visited() {
    let mut w = hero();
    support_made::stand_at(&mut w, "oracle");
    w.init_mapseen(DLevel {
        dnum: 0,
        dlevel: w.depth as i16,
    });
    let depth = w.depth as i32;
    go_with_control(&mut w, "1");
    for name in ["oracle", "the Oracle level", "DELPHI"] {
        assert_eq!(w.lev_by_name(name), depth, "{name}");
    }
    assert_eq!(w.lev_by_name("medusa"), 0);
}

fn go_with_control(w: &mut SimulationWorld, to: &str) {
    let ring = carry_spe(w, K::RIN_TELEPORT_CONTROL, Buc::Uncursed, 0);
    w.setworn(Some(ring), WornMask::W_RINGL);
    go(w, to);
}

// C: dungeon.c dooverview, donamelevel, in the player's language
#[test]
fn the_overview_in_ukrainian() {
    let mut w = staged("overview-walk");
    w.set_locale(Locale::Uk);
    walk(&mut w, 6);
    name(&mut w, "ринок");
    act(&mut w, ActionAst::Annotate);
    assert_eq!(asked(&w), "Чим замінити напис \"ринок\"?");
    act(&mut w, ActionAst::Answer(Reply::Quit));
    assert_eq!(
        overview(&mut w),
        [
            "Підземелля Загибелі:",
            "   Рівень 1: \"ринок\" <- Ви тут.",
            "      Крамниця всякої всячини, храм і вівтар (бог: Odin), фонтан.",
        ]
    );
}

// C: dungeon.c print_dungeon, print_branch
#[test]
fn a_wizard_is_told_of_every_dungeon() {
    let mut w = hero();
    support_made::stand_at(&mut w, "oracle");
    let mut events = Vec::new();
    w.print_dungeon(false, &mut 0, &mut 0, &mut events);
    let lines = pack_hero::lines(&events);
    let doom = &w.dungeon.dungeons[0];
    let first = format!("The Dungeons of Doom: levels 1 to {}", doom.num_dunlevs);
    assert_eq!(lines[0], first);
    let (tune, castle) = (&w.dungeon.tune, doom.num_dunlevs);
    for line in [
        format!("* oracle: {}", w.depth),
        format!("  castle: {castle} (tune {tune})"),
    ] {
        assert!(lines.contains(&line), "{line} in {lines:#?}");
    }
    // the fort has no place until its portal is made
    assert!(lines.iter().any(|l| l.starts_with("Fort Ludios: depth ")));
    assert!(lines.contains(&"   Portal to Fort Ludios".to_string()));
    let mines = w
        .dungeon
        .branches
        .iter()
        .find(|b| b.end2.dnum == BranchId::GnomishMines as i16);
    let entry = mines.unwrap().end1.dlevel;
    assert!(lines.contains(&format!("  Stair to The Gnomish Mines: {entry}")));
}

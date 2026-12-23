//! The rooms, doors, furniture and traps of the level files (card L3): C's traces of whole
//! levels, and files of a few lines.

#[path = "support/isaac64.rs"]
mod isaac64;

use nethacked_arena::ItemLocation;
use nethacked_core::EngravingMedium;
use nethacked_dungeon::room::rtype::{FOODSHOP, OROOM, THEMEROOM};
use nethacked_dungeon::room::{MAXNROFROOMS, ROOMOFFSET, SHARED};
use nethacked_sim::oracle::{self, replay_level, Draw, LevelMode, LevelTrace, Reach};
use nethacked_sim::SimulationWorld;
use nethacked_types::{BranchId, Coord, DoorState, Tile, TrapType, TrapVl, COLNO, ROWNO};

/// Every level of the trace runs as in C, to its end or to another card's stub that comes
/// after `least` draws.
#[track_caller]
fn assert_replays(name: &str, least: usize) {
    let t = LevelTrace::parse(&oracle::load(&format!("levels/splev-{name}")));
    for i in 0..t.levels.len() {
        let (seed, n) = t.raws_of(i);
        let mut isaac = isaac64::Isaac64::new(seed);
        let raws: Vec<u64> = (0..n).map(|_| isaac.next_u64()).collect();
        let report = replay_level(&t, i, LevelMode::Load, &raws);
        match report.verdict() {
            Ok(Reach::Whole) => println!("{name} {i}: whole"),
            Ok(Reach::UpTo { stub, draws }) => {
                println!("{name} {i}: {draws} draws, then {stub}");
                assert!(draws >= least, "{name} {i}: {draws} draws, then {stub}");
            }
            Err(why) => panic!("{name} {i}: {why}"),
        }
    }
}

macro_rules! replays {
    ($($test:ident: $name:literal, $least:literal;)*) => {$(
        #[test]
        fn $test() {
            assert_replays($name, $least);
        }
    )*};
}

// Arc-fila is not here yet: its trace holds the first 100 draws as one hash, and `lspo_object`
// comes after 11 of them. Its row can come with `des.object` and `des.monster`.
replays! {
    minetown_2: "minetn-2", 37;
    minetown_3: "minetn-3", 21;
    minetown_4: "minetn-4", 63;
    minetown_7: "minetn-7", 27;
    archeologist_fill_b: "Arc-filb", 11;
    monk_fill_a: "Mon-fila", 12;
    monk_fill_b: "Mon-filb", 13;
    priest_fill_a: "Pri-fila", 12;
    priest_fill_b: "Pri-filb", 11;
    rogue_fill_a: "Rog-fila", 13;
    rogue_fill_b: "Rog-filb", 12;
    wizard_fill_a: "Wiz-fila", 12;
    wizard_fill_b: "Wiz-filb", 12;
}

/// A level of stone, with room for rooms.
fn blank() -> SimulationWorld {
    let mut world = SimulationWorld::new_with_seed(7);
    for (x, y) in (0..COLNO).flat_map(|x| (0..ROWNO).map(move |y| (x, y))) {
        world.level.set_tile(at(x, y), Tile::Stone);
    }
    world.level.set_rooms(Vec::new());
    world.level.nroom = 0;
    world.level.traps.clear();
    world.level.engravings.clear();
    world.init_rect(); // as C clears a level
    world
}

/// [`blank`] with floor from 10, 5 to 30, 15 and no room.
fn cave() -> SimulationWorld {
    let mut world = blank();
    for (x, y) in (10..=30).flat_map(|x| (5..=15).map(move |y| (x, y))) {
        world.level.set_tile(at(x, y), Tile::Room);
    }
    world
}

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// The square a file without a map calls `x`, `y`: C's `gx.xstart` is 1, `gy.ystart` 0.
fn file_at(x: usize, y: usize) -> Coord {
    at(x + 1, y)
}

/// The draws a run must begin with; what follows is the world's own.
fn tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |&(func, x, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![x],
        result,
        site: String::new(),
    };
    w.attach_soft_tape(draws.iter().map(draw).collect());
}

/// Runs `text` as the level file `t.lua`, of a level that is not flipped.
fn load(world: &mut SimulationWorld, text: &str) -> Result<(), String> {
    let text = format!("des.level_flags('noflip') {text}");
    let loaded = world.load_level_text("t.lua", Some(&text), &mut Vec::new());
    loaded.map_err(|e| e.to_string())
}

#[track_caller]
fn made(mut world: SimulationWorld, text: &str) -> SimulationWorld {
    load(&mut world, text).unwrap();
    world
}

/// A room of 12 by 8 in the middle of the map, its floor from 35, 7.
const ROOM: &str = "x = 3, y = 3, xalign = 'center', yalign = 'top', w = 12, h = 8, lit = 1";

/// The rooms of a file, `room` first.
fn in_a_room(kind: &str, contents: &str) -> String {
    format!("des.room({{ type = '{kind}', {ROOM}, contents = function(rm) {contents} end }})")
}

// C: sp_lev.c lspo_room, build_room, create_subroom, l_push_mkroom_table
#[test]
fn a_shop_in_a_room_knows_its_squares_and_its_contents_get_its_size() {
    let inner = "
        if rm.width ~= 12 or rm.height ~= 8 or rm.type ~= 'ordinary' then error('outer') end
        if not rm.lit or rm.irregular or not rm.needjoining then error('outer') end
        x0, y0 = rm.region.x1, rm.region.y1
        des.room({ type = 'Food Shop', x = 3, y = 2, w = 4, h = 3, lit = 0, filled = 0,
            joined = false, contents = function(sub)
                if sub.width ~= 4 or sub.height ~= 3 or sub.type ~= 'food shop' then
                    error('inner')
                end
                if sub.lit or sub.needjoining or sub.region.x1 ~= x0 + 3 then
                    error('inner')
                end
            end })";
    let w = made(blank(), &in_a_room("ordinary", inner));
    let (outer, sub) = (w.level.rooms[0], w.level.subrooms[0]);
    assert_eq!((w.level.rooms.len(), w.level.subrooms.len()), (1, 1));
    assert!(outer.irregular && !sub.irregular, "a room with a subroom");
    assert_eq!((outer.nsubrooms, outer.sbrooms[0]), (1, 0));
    assert_eq!((outer.rtype, sub.rtype), (OROOM, FOODSHOP));
    assert_eq!((outer.needfill, sub.needfill), (1, 0));
    // C topologizes a room when it is built: the shop's floor and walls are its own
    let subno = (MAXNROFROOMS + 1) as u8 + ROOMOFFSET;
    let floor = at(sub.x1 + 1, sub.y1 + 1);
    assert_eq!((sub.x1 + 1, sub.y1 + 1), (outer.x1 + 4, outer.y1 + 3));
    assert_eq!(w.level.roomno(floor), subno);
    let wall = w.level.sq(at(sub.x1, sub.y1 + 1));
    assert!(wall.edge && wall.roomno == SHARED);
    assert_eq!(w.level.roomno(at(outer.x1 + 1, outer.y1 + 1)), ROOMOFFSET);
}

// C: sp_lev.c lspo_room, create_subroom
#[test]
fn rooms_nest_to_the_fifth_and_a_failed_room_fails_those_in_it() {
    // each is two smaller; at 3 by 3 there is no room for another, and none for its contents
    let small = "des.room({ type = 'ordinary', w = 3, h = 3, x = 2, y = 2, contents = function()
        des.room({ contents = function() des.room({}); error('never') end }) end })";
    let w = made(blank(), &in_a_room("ordinary", small));
    assert_eq!((w.level.rooms.len(), w.level.subrooms.len()), (1, 1));
    let nest =
        "function nest() des.room({ x = 0, y = 0, w = 12, h = 8, contents = nest }) end nest()";
    let error = load(&mut blank(), &in_a_room("ordinary", nest)).unwrap_err();
    assert!(error.contains("Too deeply nested rooms?!"), "{error}");
    let half = load(&mut blank(), "des.room({ x = 3, w = 5, h = 5 })").unwrap_err();
    assert!(half.contains("Room must have both x and y"), "{half}");
    let half = load(&mut blank(), "des.room({ x = 3, y = 3, w = 5 })").unwrap_err();
    assert!(half.contains("Room must have both w and h"), "{half}");
}

// C: sp_lev.c lspo_room (gt.themeroom_failed), check_room (gi.in_mk_themerooms)
#[test]
fn a_themed_room_with_no_place_fails_the_theme() {
    let mut w = blank();
    w.making_mut().in_mk_themerooms = true;
    w.level.set_tile(at(40, 9), Tile::Room); // something in its place
    load(&mut w, &in_a_room("themed", "error('never')")).unwrap();
    assert!(w.level.rooms.is_empty());
    let mut w = blank();
    w.making_mut().in_mk_themerooms = true;
    let text = format!("des.room({{ type = 'themed', {ROOM} }})");
    load(&mut w, &text).unwrap();
    let room = w.level.rooms[0];
    assert_eq!((room.rtype, room.needfill), (THEMEROOM, 0), "unfilled");
}

// C: sp_lev.c create_door, lspo_door, search_door, create_corridor
#[test]
fn a_corridor_joins_the_doors_of_two_rooms() {
    let w = made(
        blank(),
        "des.room({ x = 1, y = 3, w = 5, h = 5, xalign = 'left', yalign = 'top', lit = 1 })
         des.room({ x = 4, y = 3, w = 5, h = 5, xalign = 'left', yalign = 'top', lit = 1 })
         des.door('closed', 7, 11); des.door('locked', 47, 10)
         des.corridor({ srcroom = 0, srcdoor = 0, srcwall = 'east',
                        destroom = 1, destdoor = 0, destwall = 'west' })
         des.corridor({ srcroom = 0, srcdoor = 0, srcwall = 'south',
                        destroom = 1, destdoor = 0, destwall = 'west' })",
    );
    let (a, b) = (w.level.rooms[0], w.level.rooms[1]);
    let (from, to) = (at(a.x2, a.y1 + 3), at(b.x1, b.y1 + 2));
    let door = |state| Tile::Door {
        state,
        trapped: false,
    };
    assert_eq!(*w.level.get_tile(from), door(DoorState::Closed));
    assert_eq!(*w.level.get_tile(to), door(DoorState::Locked));
    let dug = |t: &Tile| matches!(t, Tile::Corr | Tile::SecretCorr);
    assert!(dug(w.level.get_tile(at(from.x + 1, from.y))));
    assert!(dug(w.level.get_tile(at(to.x - 1, to.y))));
}

// C: sp_lev.c create_door
#[test]
fn a_door_by_chance_draws_its_wall_then_its_place() {
    let mut w = blank();
    let inner = "des.room({ x = 3, y = 2, w = 4, h = 3, lit = 1, contents = function()
        des.door({ state = 'secret', wall = 'north' }) end })";
    // the shuffle of align[], the chance of each room, then walls until the north one
    let walls = [("rn2", 4, 1), ("rn2", 4, 0), ("rn2", 4, 2)];
    let rooms = [
        ("rn2", 3, 0),
        ("rn2", 2, 0),
        ("rn2", 100, 5),
        ("rn2", 100, 5),
    ];
    tape(&mut w, &[&rooms[..], &walls[..]].concat());
    load(&mut w, &in_a_room("ordinary", inner)).unwrap();
    let (room, sub) = (w.level.rooms[0], w.level.subrooms[0]);
    let (locked, trapped) = (false, false);
    let secret = Tile::SecretDoor { locked, trapped };
    assert_eq!(*w.level.get_tile(at(sub.x1 + 3, sub.y1)), secret);
    // C makes no door to solid stone: the outer room has none
    let text = in_a_room("ordinary", "des.door({ state = 'closed' })");
    let w = made(blank(), &text);
    let doors = (room.x1..=room.x2).flat_map(|x| (room.y1..=room.y2).map(move |y| at(x, y)));
    let door = |c: Coord| matches!(w.level.get_tile(c), Tile::Door { .. });
    assert!(!doors.into_iter().any(door));
}

// C: sp_lev.c lspo_door, sel_set_door
#[test]
fn a_door_at_a_square_has_the_state_it_is_told() {
    let states = [
        ("open", DoorState::Open),
        ("closed", DoorState::Closed),
        ("locked", DoorState::Locked),
        ("nodoor", DoorState::NoDoor),
        ("broken", DoorState::Broken),
    ];
    for (name, state) in states {
        let w = made(cave(), &format!("des.door('{name}', 12, 6)"));
        let door = Tile::Door {
            state,
            trapped: false,
        };
        assert_eq!(*w.level.get_tile(file_at(12, 6)), door, "{name}");
    }
    // a secret door is a closed one, and one that is there stays secret
    let w = made(
        cave(),
        "des.door('secret', 12, 6); des.door('secret', 14, 6); des.door('locked', 14, 6)",
    );
    let secret = |locked| Tile::SecretDoor {
        locked,
        trapped: false,
    };
    assert_eq!(*w.level.get_tile(file_at(12, 6)), secret(false));
    assert_eq!(*w.level.get_tile(file_at(14, 6)), secret(true));
}

// C: sp_lev.c l_create_stairway
#[test]
fn stairs_and_ladders_go_where_they_are_told_and_a_trap_there_goes() {
    let mut w = cave();
    (w.current_branch, w.depth) = (BranchId::DungeonsOfDoom, 3);
    w.maketrap(file_at(12, 6), TrapType::Dart, &mut Vec::new());
    load(
        &mut w,
        "des.stair('up', 12, 6); des.stair({ dir = 'down', coord = { 14, 6 } })
         des.ladder('up', 16, 6); des.ladder({ x = 18, y = 6 })",
    )
    .unwrap();
    assert!(w.level.traps.is_empty());
    let tiles = [12, 14, 16, 18].map(|x| w.level.get_tile(file_at(x, 6)).clone());
    let (up, down) = (true, false);
    assert_eq!(tiles[..2], [Tile::Stairs { up }, Tile::Stairs { up: down }]);
    assert_eq!(tiles[2..], [Tile::Ladder { up }, Tile::Ladder { up: down }]);
    let ways: Vec<_> = (w.level.stairs.iter())
        .map(|s| (s.sx, s.up, s.isladder, s.tolev.1))
        .collect();
    for way in [
        (13, true, false, 2),
        (15, false, false, 4),
        (17, true, true, 2),
        (19, false, true, 4),
    ] {
        assert!(ways.contains(&way), "{way:?} of {ways:?}");
    }
    // one by chance is on floor, a corridor or ice
    let w = made(cave(), "des.ladder('down')");
    assert_eq!(w.level.stairs.first().map(|s| s.isladder), Some(true));
    let error = load(&mut cave(), "des.stair('sideways', 1, 1)").unwrap_err();
    assert!(error.contains("invalid option 'sideways'"), "{error}");
}

// C: sp_lev.c create_altar; priest.c priestini
#[test]
fn a_temples_altar_is_a_shrine_with_a_priest_and_another_is_not() {
    for (kind, asked, shrine, sanctum) in [
        ("temple", "altar", false, false),
        ("temple", "shrine", true, false),
        ("temple", "sanctum", true, true),
        ("ordinary", "shrine", false, false),
    ] {
        let altar = format!("des.altar({{ x = 5, y = 4, type = '{asked}' }})");
        let w = made(blank(), &in_a_room(kind, &altar));
        let room = w.level.rooms[0];
        let tile = w.level.get_tile(at(room.x1 + 6, room.y1 + 5));
        let bits = match tile {
            Tile::Altar {
                shrine, sanctum, ..
            } => (*shrine, *sanctum),
            other => panic!("{kind} {asked}: {other:?}"),
        };
        assert_eq!(bits, (shrine, sanctum), "{kind} {asked}");
        assert_eq!(w.level.flags.has_temple, shrine, "{kind} {asked}");
        let priest = w.findpriest(ROOMOFFSET);
        assert_eq!(priest.is_some(), shrine, "{kind} {asked}");
        assert_eq!(w.has_shrine(priest), shrine, "{kind} {asked}");
    }
}

// C: sp_lev.c lspo_grave, lspo_engraving; engrave.c make_engr_at
#[test]
fn a_grave_and_an_engraving_have_their_text() {
    let w = made(
        cave(),
        "des.grave(12, 6, 'Here lies'); des.grave({ x = 14, y = 6, text = 'I' })
         des.engraving({ x = 16, y = 6, type = 'burn', text = 'Elbereth', degrade = false,
                         guardobjects = true })
         des.engraving({ 18, 6 }, 'dust', 'Hi')",
    );
    for (x, text) in [(12, "Here lies"), (14, "I")] {
        assert!(matches!(
            w.level.get_tile(file_at(x, 6)),
            Tile::Grave { .. }
        ));
        assert_eq!(w.level.engravings[&file_at(x, 6)].text, text);
    }
    let burnt = &w.level.engravings[&file_at(16, 6)];
    assert_eq!(burnt.medium, EngravingMedium::Burned);
    assert!(burnt.guardobjects && burnt.nowipeout);
    let dust = &w.level.engravings[&file_at(18, 6)];
    assert_eq!(dust.text, "Hi");
    assert!(matches!(dust.medium, EngravingMedium::Dust(_)));
    assert!(!dust.guardobjects && !dust.nowipeout);
    let error = load(&mut cave(), "des.engraving({ 1, 1 }, 'dust')").unwrap_err();
    assert!(error.contains("Wrong parameters"), "{error}");
}

// C: sp_lev.c lspo_trap, create_trap; trap.c maketrap, find_random_launch_coord
#[test]
fn a_trap_has_its_kind_its_flags_and_the_place_it_sends_or_rolls_from() {
    let mut w = cave();
    (w.current_branch, w.depth) = (BranchId::DungeonsOfDoom, 3);
    load(
        &mut w,
        "des.trap('Bear', 12, 6); des.trap('dart', { 14, 6 })
         des.trap({ type = 'web', x = 16, y = 6, spider_on_web = false, seen = true })
         des.trap({ type = 'teleport', coord = { 18, 6 }, teledest = { 20, 9 } })
         des.trap({ type = 'rolling boulder', x = 20, y = 10, launchfrom = { -5, 0 } })",
    )
    .unwrap();
    let trap = |x, y| w.level.traps[&file_at(x, y)];
    assert_eq!(trap(12, 6).trap_type, TrapType::BearTrap);
    assert_eq!(trap(14, 6).trap_type, TrapType::Dart);
    let web = trap(16, 6);
    assert!(web.trap_type == TrapType::Web && web.tseen);
    let monsters: Vec<_> = w.arena.actors.values().map(|m| m.coord).collect();
    assert!(!monsters.contains(&file_at(16, 6)), "no spider");
    assert_eq!(trap(18, 6).trap_type, TrapType::Teleport);
    assert_eq!(trap(18, 6).launch, Some(file_at(20, 9)));
    let roller = trap(20, 10);
    assert_eq!(roller.launch, Some(file_at(15, 10)));
    assert_eq!(roller.vl, TrapVl::Launch2(file_at(25, 10)));
    let mut there =
        (w.arena.items.values()).filter(|i| i.location == ItemLocation::Floor(file_at(15, 10)));
    assert!(there.any(|i| i.name == "boulder"));
    let error = load(&mut cave(), "des.trap('mouse')").unwrap_err();
    assert!(error.contains("Unknown trap type"), "{error}");
    // a random one, in the room and on its floor
    let w = made(
        blank(),
        &in_a_room("ordinary", "des.trap(); des.trap('random')"),
    );
    let room = w.level.rooms[0];
    assert!(w.level.traps.keys().all(|&c| room.rect.contains_inner(c)));
}

// C: sp_lev.c rndtrap
#[test]
fn a_random_trap_of_a_level_is_one_that_can_be_there() {
    let mut w = cave();
    (w.current_branch, w.depth) = (BranchId::DungeonsOfDoom, 3);
    w.level.no_teleport = true;
    let kinds: Vec<_> = (0..2000).filter_map(|_| w.rndtrap()).collect();
    for never in [
        TrapType::Hole,
        TrapType::VibratingSquare,
        TrapType::MagicPortal,
        TrapType::Teleport,
        TrapType::LevelTeleport,
    ] {
        assert!(!kinds.contains(&never), "{never:?}");
    }
    assert!(kinds.contains(&TrapType::RockFall) && kinds.contains(&TrapType::TrapDoor));
}

// C: sp_lev.c fill_special_room; shknam.c stock_room
#[test]
fn a_shop_of_a_file_is_stocked_as_an_ordinary_one() {
    let inner = "des.room({ type = 'candle shop', x = 3, y = 2, w = 4, h = 3, lit = 1 })";
    let mut w = made(blank(), &in_a_room("ordinary", inner));
    let sub = w.level.subrooms[0];
    let door = at(sub.x1 + 2, sub.y1);
    let (state, trapped) = (DoorState::Closed, false);
    w.level.set_tile(door, Tile::Door { state, trapped });
    let shop = MAXNROFROOMS + 1;
    w.add_door(door, shop);
    let before = w.arena.items.len();
    // the room it is in is filled, and with it the shop
    w.fill_special_room(0, &mut Vec::new());
    let keeper = (w.arena.actors.values()).find(|m| m.mon.eshk.is_some());
    let keeper = keeper.expect("a shopkeeper");
    let eshk = keeper.mon.eshk.as_ref().unwrap();
    assert_eq!(eshk.shoproom as usize, shop + usize::from(ROOMOFFSET));
    assert_eq!((eshk.shd.x as usize, eshk.shd.y as usize), (door.x, door.y));
    assert!(w.level.flags.has_shop && w.arena.items.len() > before);
}

// C: sp_lev.c lspo_feature, l_table_getset_feature_flag
#[test]
fn a_feature_has_the_flags_its_table_sets() {
    let mut w = cave();
    let fountain = Tile::Fountain {
        looted: false,
        warned: false,
        blessed: false,
    };
    w.level.set_tile(file_at(12, 6), fountain);
    let looted = false;
    w.level.set_tile(file_at(14, 6), Tile::Throne { looted });
    load(
        &mut w,
        "des.feature({ type = 'fountain', x = 12, y = 6, warned = true })
         des.feature({ type = 'throne', coord = { 14, 6 }, looted = 1 })",
    )
    .unwrap();
    let Tile::Fountain { looted, warned, .. } = *w.level.get_tile(file_at(12, 6)) else {
        panic!("no fountain");
    };
    assert_eq!((looted, warned), (false, true));
    let looted = true;
    assert_eq!(*w.level.get_tile(file_at(14, 6)), Tile::Throne { looted });
    let error = load(&mut cave(), "des.feature('lake', 1, 1)").unwrap_err();
    assert!(error.contains("invalid option 'lake'"), "{error}");
}

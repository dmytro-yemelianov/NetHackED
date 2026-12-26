//! Card G1: the tables `nh`, `u` and `obj` a level file reads, the state of a dungeon's themes,
//! and the game's own files run as far as they go.

use nethacked_data::level_files::LEVEL_FILES;
use nethacked_data::ItemKindId;
use nethacked_lua::Value;
use nethacked_sim::dungeon::DungeonDef;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile, TrapType};

fn world() -> SimulationWorld {
    SimulationWorld::new_with_seed(11)
}

/// A world with one dungeon, which has a name.
fn world_with_a_dungeon() -> SimulationWorld {
    let mut world = world();
    let dname = "The Dungeons of Doom".into();
    world.dungeon.dungeons = vec![DungeonDef {
        dname,
        ..Default::default()
    }];
    world
}

/// What the lines give, as Lua's `tostring` writes it, or the text of the error.
fn run(world: &mut SimulationWorld, text: &str) -> Result<Vec<String>, String> {
    let mut lua = world.nhl_init().unwrap();
    let values = lua.exec(world, "t.lua", text.as_bytes());
    let texts = values.map(|values| values.iter().map(shown).collect());
    world.nhl_done(lua);
    texts.map_err(|e| e.to_string())
}

fn shown(v: &Value) -> String {
    match v {
        Value::Nil => "nil".into(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Str(s) => String::from_utf8_lossy(s).into_owned(),
        other => other.type_name().to_string(),
    }
}

/// `text` gives `expected`, its values joined with a space.
fn gives(world: &mut SimulationWorld, text: &str, expected: &str) {
    let got = run(world, text).unwrap().join(" ");
    assert_eq!(got, expected, "{text}");
}

#[test]
fn nh_gives_words_names_and_numbers() {
    let mut w = world_with_a_dungeon();
    for (text, expected) in [
        ("return nh.an('orc'), nh.makeplural('elf')", "an orc elves"),
        ("return nh.makesingular('boxes')", "box"),
        ("return nh.s_suffix('Izchak')", "Izchak's"),
        ("return nh.ing_suffix('dig')", "digging"),
        ("return nh.dnum_name(0)", "The Dungeons of Doom"),
        ("return nh.int_to_pmname(0)", "giant ant"),
        ("return nh.int_to_pmname(-1)", ""),
        ("return nh.int_to_objname(nhc.FIRST_OBJECT)", "arrow )"),
        ("return nh.is_genocided('orc')", "false"),
        (
            "return nh.debug_themerm(true), nh.debug_themerm(false)",
            "nil nil",
        ),
        ("return nhc.COLNO, nhc.ROWNO, nhc.LOW_PM", "80 21 0"),
        ("return nh.rn2(1), nh.random(5, 1), nh.rn2(0)", "0 5 0"),
    ] {
        gives(&mut w, text, expected);
    }
    w.making_mut().themerm = Some("Pillars".into());
    gives(&mut w, "return nh.debug_themerm(false)", "Pillars");
    let error = run(&mut w, "\nnh.rn2()").unwrap_err();
    assert_eq!(error, "Wrong args (line 2 t.lua)");
}

#[test]
fn nh_random_draws_as_rn2() {
    let (mut run_world, mut drawn) = (world(), world());
    let got = run(&mut run_world, "return nh.random(3, 1000), math.random(5)").unwrap();
    let _shuffle = [drawn.rn2(3), drawn.rn2(2)];
    let expected = [3 + drawn.rn2(1000), 1 + drawn.rn2(5)];
    assert_eq!(got, expected.map(|n| n.to_string()));
    assert_eq!(run_world.rn2(1_000_000), drawn.rn2(1_000_000));
}

#[test]
fn what_nh_tells_goes_to_the_caller_in_order() {
    let mut events = Vec::new();
    let text = "nh.pline('One.'); nh.verbalize('Two.'); nh.impossible('Three.')";
    let mut w = world();
    let loaded = w.load_level_text("t.lua", Some(text), &mut events);
    assert!(loaded.is_ok());
    let said = format!("{events:?}");
    let at = |line: &str| said.find(line).expect(line);
    assert!(at("One.") < at("\\\"Two.\\\"") && at("Two.") < at("Three."));
}

#[test]
fn nh_reads_the_level() {
    let mut w = world();
    let at = Coord::new_unchecked(10, 5);
    w.level.set_tile(at, Tile::Room);
    w.maketrap(at, TrapType::Pit, &mut Vec::new());
    let text = "local t = nh.gettrap(10, 5); return t.tx, t.ty, t.ttyp_name, t.tseen, t.conjoined";
    gives(&mut w, text, "10 5 pit false 0");
    let text = "local m = nh.getmap({ 10, 5 }); return m.mapchr, m.has_trap";
    gives(&mut w, text, ". true");
    let text = "nh.deltrap(10, 5); return nh.getmap(10, 5).has_trap";
    gives(&mut w, text, "false");
    for (text, error) in [
        ("nh.gettrap(10, 5)", "No trap at location (line 1 t.lua)"),
        (
            "nh.getmap(90, 5)",
            "Coordinates out of range (line 1 t.lua)",
        ),
        ("nh.getmap(5)", "Incorrect arguments (line 1 t.lua)"),
    ] {
        assert_eq!(run(&mut w, text).unwrap_err(), error);
    }
}

#[test]
fn a_square_has_the_timer_of_melting_ice_only() {
    let mut w = world();
    let moves = w.scheduler.turn;
    let text = "nh.start_timer_at(10, 5, 'melt-ice', 7)
        nh.start_timer_at(11, 5, 'rot-corpse', 7)
        local now = nh.peek_timer_at(10, 5, 'melt-ice')
        local other = nh.has_timer_at(11, 5, 'rot-corpse')
        nh.stop_timer_at({ 10, 5 }, 'melt-ice')
        return now, other, nh.has_timer_at(10, 5, 'melt-ice')";
    gives(&mut w, text, &format!("{} false false", moves + 7));
}

#[test]
fn u_reads_the_hero_and_cannot_be_written() {
    let mut w = world();
    let at = w.hero_coord();
    let place = format!("{} {} {}", at.x, at.y, w.role_name());
    gives(&mut w, "return u.ux, u.uy, u.role", &place);
    gives(
        &mut w,
        "return u.depth, u.dnum, u.invocation_level",
        "1 0 false",
    );
    let unknown = run(&mut w, "return u.nose").unwrap_err();
    assert_eq!(unknown, "Unknown u table index (line 1 t.lua)");
    // C: nhlua.c nhl_meta_u_index, the fields of a form
    (w.hero.mh, w.hero.mhmax, w.hero.mtimedone) = (3, 7, 500);
    (w.hero.umonster, w.hero.umonnum) = (11, 12);
    let form = "return u.mh, u.mhmax, u.mtimedone, u.umonster, u.umonnum";
    gives(&mut w, form, "3 7 500 11 12");
    let set = run(&mut w, "u.uhp = 3").unwrap_err();
    assert_eq!(set, "Cannot set u table values (line 1 t.lua)");
    let text = "u.clear_inventory(); local none = u.inventory:isnull()
        u.giveobj(obj.new('blessed food ration'))
        local o = u.inventory:totable(); return none, o.otyp_name, o.blessed";
    gives(&mut w, text, "true food ration 1");
}

#[test]
fn an_object_is_made_placed_and_filled() {
    let mut w = world();
    let text = "local box = obj.new('empty chest'); box:placeobj(10, 5)
        box:addcontent(obj.new('rock')); local rock = box:contents()
        local t = obj.at(10, 5):totable()
        return t.ox, t.oy, t.otyp_name, t.has_contents, rock:container():class().name,
            rock:class().material, rock:next():isnull(), obj.at(11, 5):totable().NO_OBJ";
    gives(&mut w, text, "10 5 chest 1 chest stone true 1");
    let floor = w.arena.items_at_floor(Coord::new_unchecked(10, 5));
    assert_eq!(w.otyp(floor[0]), Some(ItemKindId::CHEST));
    let error = run(&mut w, "obj.isnull(1)").unwrap_err();
    let expected = "t.lua:1: bad argument #1 to 'isnull' (userdata expected, got number)";
    assert_eq!(error, expected);
}

#[test]
fn an_object_on_no_list_is_gone_with_the_state() {
    let mut w = world();
    let before = w.arena.items.len();
    gives(
        &mut w,
        "local o = obj.new('rock'); return o:isnull()",
        "false",
    );
    assert_eq!(w.arena.items.len(), before);
}

#[test]
fn the_timers_of_an_object_start_and_stop() {
    let mut w = world();
    let text = "local o = obj.new('newt corpse'); o:placeobj(10, 5)
        o:stop_timer('rot-corpse'); o:start_timer('zombify-mon', 9)
        local z = o:peek_timer('zombify-mon'); local left = o:stop_timer('zombify-mon')
        return z, left, o:has_timer('rot-corpse'), o:has_timer('zombify-mon')";
    let when = w.scheduler.turn + 9;
    gives(&mut w, text, &format!("{when} 9 false false"));
}

#[test]
fn the_themes_draw_their_align_once() {
    let mut w = world_with_a_dungeon();
    let read = b"return align[1], align[2], align[3]";
    let mut first = w.nhl_init_themes(0).unwrap();
    let order: Vec<_> = first.exec(&mut w, "t.lua", read).unwrap();
    let mut undrawn = w.clone();
    let mut again = w.nhl_init_themes(0).unwrap();
    assert_eq!(again.exec(&mut w, "t.lua", read).unwrap(), order);
    assert_eq!(w.rn2(1_000_000), undrawn.rn2(1_000_000));
    // the state draws again
    again
        .exec(&mut w, "t.lua", b"return nh.rn2(1000000)")
        .unwrap();
    assert_ne!(w.rn2(1_000_000), undrawn.rn2(1_000_000));
}

/// Each file runs to its end, or to a mistake that a function not ported yet explains; the
/// failure names the first such function of each file.
#[test]
fn every_level_file_of_the_game_runs_up_to_a_stub() {
    let mut wrong = Vec::new();
    let levels = LEVEL_FILES
        .iter()
        .filter(|(_, text)| text.contains("\ndes."));
    let mut ran = 0;
    for (name, text) in levels {
        let mut w = world();
        w.take_entered_stubs();
        let result = w.load_level_text(name, Some(text), &mut Vec::new());
        ran += 1;
        let first = w.take_entered_stubs().first().copied();
        println!("{name}: {}", first.unwrap_or("no stub"));
        if let (Err(error), None) = (result, first) {
            wrong.push(format!("{name}: {error}"));
        }
    }
    assert!(ran > 100, "{ran} files");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

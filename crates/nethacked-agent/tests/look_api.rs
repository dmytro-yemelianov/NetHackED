//! E1b: the look commands and "You see here".
//!
//! C reference: `invent.c look_here`; `pickup.c check_here`; `pager.c do_look`,
//! `dowhatis`, `doquickwhatis`, `do_screen_description`, `add_cmap_descr`,
//! `lookat`, `look_at_monster`; `objnam.c just_an`; `invent.c dfeature_at`;
//! `engrave.c read_engr_at`.

use nethacked_agent::{AgentSession, Answer, Command, MenuMode, Prompt, PromptKind, Reply};
use nethacked_arena::{ActorId, ItemLocation};
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::symbols::{MAP_SYMS, MONSTER_CLASS_SYMS, OBJECT_CLASS_SYMS};
use nethacked_data::{create_monster_record, ItemKindId as I, MonsterSpeciesId as M};
use nethacked_dungeon::region::{NhRect, NhRegion};
use nethacked_i18n::t_explain;
use nethacked_sim::{ActionAst, SimulationWorld, COLNO, ROWNO};
use nethacked_types::{BranchId, Buc, Coord, Direction, DoorState, Locale, Tile};
use nethacked_types::{TrapRecord, TrapType};

#[path = "support/made.rs"]
mod support_made;

const HERO: Coord = Coord::new_unchecked(40, 10);
const EAST: Coord = Coord::new_unchecked(41, 10);
const JACKAL: Coord = Coord::new_unchecked(42, 12);
/// A room cell behind the east wall: never seen.
const UNSEEN: Coord = Coord::new_unchecked(60, 10);

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// Stone everywhere but one lit walled room (floor x 35..=45, y 6..=14)
/// holding only the hero at `HERO`, and an unseen room cell at `UNSEEN`.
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
        w.level.set_tile(at(x, 5), Tile::HWALL);
        w.level.set_tile(at(x, 15), Tile::HWALL);
    }
    for y in 6..=14 {
        w.level.set_tile(at(34, y), Tile::VWALL);
        w.level.set_tile(at(46, y), Tile::VWALL);
        for x in 35..=45 {
            w.level.set_tile(at(x, y), Tile::Room);
        }
    }
    w.level.set_tile(UNSEEN, Tile::Room);
    w.arena.actors.get_mut(w.player_id).unwrap().coord = HERO;
    w
}

fn put_monster(w: &mut SimulationWorld, species: M, c: Coord) {
    let rec = create_monster_record(species, c, &mut nethacked_sim::default_rng());
    w.arena.spawn_actor(rec);
}

fn put_items(w: &mut SimulationWorld, kind: I, c: Coord, n: usize) {
    for _ in 0..n {
        let loc = ItemLocation::Floor(c);
        let item = w.ruleset.create_item_record_by_id(kind, loc, Buc::Uncursed);
        w.arena.spawn_item(item.unwrap());
    }
}

fn put_trap(w: &mut SimulationWorld, trap_type: TrapType, coord: Coord) {
    let trap = TrapRecord {
        tseen: true,
        ..TrapRecord::new(trap_type, coord)
    };
    w.level.traps.insert(coord, trap);
}

fn engrave(w: &mut SimulationWorld, text: &str, medium: EngravingMedium, c: Coord) {
    w.level.set_engraving(c, Engraving::new(text, medium));
}

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

fn done(reply: Reply) -> Vec<String> {
    match reply {
        Reply::Done { messages, .. } => messages,
        other => panic!("expected Done, got {other:?}"),
    }
}

fn ask(reply: Reply) -> Prompt {
    match reply {
        Reply::Ask(prompt) => prompt,
        other => panic!("expected Ask, got {other:?}"),
    }
}

#[test]
fn look_here_names_the_object() {
    let mut w = lit_room();
    put_items(&mut w, I::DAGGER, HERO, 1);
    let mut s = session(w);
    assert_eq!(s.look_here(), vec!["You see here a +0 dagger."]);
    assert_eq!(done(s.command(Command::Look, &[])), s.look_here());
    assert_eq!(s.messages(), s.look_here(), "the line goes to ^P");

    let mut w = lit_room();
    put_items(&mut w, I::DAGGER, HERO, 1);
    put_items(&mut w, I::POT_WATER, HERO, 1);
    let lines = session(w).look_here();
    assert_eq!(lines[0], "Things that are here:");
    assert_eq!(lines.len(), 3);
    assert!(lines.iter().any(|l| l.contains("dagger")), "{lines:?}");

    let mut empty = session(lit_room());
    assert_eq!(empty.look_here(), vec!["You see no objects here."]);
}

#[test]
fn stepping_onto_objects_says_so() {
    let mut w = lit_room();
    put_items(&mut w, I::DAGGER, EAST, 1);
    put_items(&mut w, I::DAGGER, at(42, 10), 5);
    put_items(&mut w, I::DAGGER, at(43, 10), 10);
    let mut twin = session(w.clone());
    let mut s = session(w);

    let reply = s.command(Command::Move(Direction::East), &[]);
    twin.step(ActionAst::Move(Direction::East)).unwrap();
    assert_eq!(done(reply).last().unwrap(), "You see here a +0 dagger.");
    assert_eq!(s.last_events, twin.last_events, "no extra event");

    let several = done(s.command(Command::Move(Direction::East), &[]));
    assert_eq!(several.last().unwrap(), "There are several objects here.");
    let many = done(s.command(Command::Move(Direction::East), &[]));
    assert_eq!(many.last().unwrap(), "There are many objects here.");
    let bare = done(s.command(Command::Move(Direction::East), &[]));
    assert!(!bare.iter().any(|l| l.contains("objects")), "{bare:?}");
}

#[test]
fn glance_asks_a_position() {
    let mut w = lit_room();
    put_monster(&mut w, M::JACKAL, JACKAL);
    let mut s = session(w);

    let prompt = ask(s.command(Command::Glance, &[]));
    assert_eq!(prompt.id, "getpos:glance");
    assert_eq!(prompt.text, "Pick a monster, object or location.");
    assert_eq!(prompt.kind, PromptKind::Position);

    let lines = done(s.command(Command::Glance, &[Answer::Position(JACKAL)]));
    assert_eq!(lines, vec!["d        a dog or other canine (jackal)"]);
    // C lists what '.' can be in defsyms[] order (drawbridge dropped after
    // three), then lookat's name.
    assert_eq!(
        s.farlook(at(38, 8)),
        ".        a doorway or the floor of a room or the dark part of a room or ice (floor of a room)"
    );
    assert!(s.farlook(HERO).starts_with("@        a human or elf ("));
}

#[test]
fn whatis_by_symbol() {
    let mut w = lit_room();
    put_monster(&mut w, M::JACKAL, JACKAL);
    let mut s = session(w);

    let prompt = ask(s.command(Command::WhatIs, &[]));
    assert_eq!(prompt.id, "select_menu:whatis");
    assert_eq!(prompt.text, "What do you want to look at:");
    let PromptKind::Menu { items, mode } = prompt.kind else {
        panic!("expected a menu");
    };
    assert_eq!(mode, MenuMode::One);
    assert_eq!(items[0].text, "something on the map");
    assert_eq!(items[0].keys, "/y");
    assert_eq!(items[1].text, "something else (by symbol or name)");
    assert_eq!(items[1].keys, "?n");

    let text = ask(s.command(Command::WhatIs, &[Answer::Menu(vec![1])]));
    assert_eq!(text.text, "Specify what? (type the word)");
    assert_eq!(text.kind, PromptKind::Text);
    let by_symbol = [Answer::Menu(vec![1]), Answer::Text("d".into())];
    let lines = done(s.command(Command::WhatIs, &by_symbol));
    assert_eq!(lines, vec!["d        a dog or other canine"]);
    assert_eq!(
        s.whatis('$'),
        vec!["$        a pile of coins or a valid position"]
    );
    assert_eq!(s.whatis('Q'), vec!["Q        a quantum mechanic"]);

    let pos = ask(s.command(Command::WhatIs, &[Answer::Menu(vec![0])]));
    assert_eq!(
        pos.text,
        "Please move the cursor to a monster, object or location."
    );
    let on_map = [Answer::Menu(vec![0]), Answer::Position(JACKAL)];
    assert_eq!(
        done(s.command(Command::WhatIs, &on_map)),
        vec![s.farlook(JACKAL)]
    );
}

#[test]
fn looking_is_free() {
    let mut w = lit_room();
    put_monster(&mut w, M::JACKAL, JACKAL);
    put_items(&mut w, I::DAGGER, HERO, 1);
    let mut s = session(w);
    let turn = s.get_observation().turn;
    // C `look_here` names the object by `doname`, which observes it (the
    // type is encountered): that is the one change a look makes.
    done(s.command(Command::Look, &[]));
    let before = serde_json::to_value(s.world()).unwrap();

    done(s.command(Command::Look, &[]));
    done(s.command(Command::Glance, &[Answer::Position(JACKAL)]));
    let by_symbol = [Answer::Menu(vec![1]), Answer::Text("d".into())];
    done(s.command(Command::WhatIs, &by_symbol));

    assert_eq!(s.get_observation().turn, turn);
    assert_eq!(serde_json::to_value(s.world()).unwrap(), before);
    assert_eq!(s.messages().len(), 4, "each line goes to ^P");
}

#[test]
fn unseen_cells_tell_nothing() {
    let mut w = lit_room();
    put_monster(&mut w, M::JACKAL, UNSEEN);
    let s = session(w);
    let text = s.farlook(UNSEEN);
    assert!(!text.contains("jackal"), "{text}");
    // C: ' ' can be a ghost, nothing, unexplored, stone or air.
    assert_eq!(text, "         can be many things (unexplored area)");
}

#[test]
fn look_texts_are_translated() {
    let explains = MAP_SYMS
        .iter()
        .map(|m| m.explain)
        .chain(OBJECT_CLASS_SYMS.iter().map(|o| o.explain))
        .chain(MONSTER_CLASS_SYMS.iter().map(|m| m.explain))
        .filter(|e| !e.is_empty());
    let missing: Vec<_> = explains
        .filter(|e| t_explain(e, Locale::Uk) == *e)
        .collect();
    assert!(missing.is_empty(), "untranslated: {missing:?}");

    let mut w = lit_room();
    put_monster(&mut w, M::JACKAL, JACKAL);
    put_items(&mut w, I::DAGGER, HERO, 1);
    w.set_locale(Locale::Uk);
    let mut s = session(w);
    for line in [
        s.farlook(JACKAL),
        s.look_here()[0].clone(),
        s.whatis('d')[0].clone(),
    ] {
        assert!(!line.contains("dog") && !line.contains("dagger"), "{line}");
        assert!(!line.contains("jackal") && !line.contains("You "), "{line}");
    }
}

/// C `look_here`: a seen trap, then the dungeon feature (which stands in for
/// "You see no objects here."), then the engraving (`read_engr_at`), then the
/// objects; with several objects the engraving comes after the list.
#[test]
fn look_here_tells_trap_feature_and_engraving() {
    let mut w = lit_room();
    support_made::stairs_at(&mut w, HERO, false);
    assert_eq!(
        session(w.clone()).look_here(),
        ["There is a staircase down here."]
    );
    put_items(&mut w, I::DAGGER, HERO, 1);
    let lines = session(w.clone()).look_here();
    assert_eq!(
        lines,
        [
            "There is a staircase down here.",
            "You see here a +0 dagger."
        ]
    );
    // The first level's up stairs, which C marks traversed.
    w.level.stairs.clear();
    support_made::stairs_at(&mut w, HERO, true);
    let way = &mut w.level.stairs[0];
    (way.tolev, way.u_traversed) = ((BranchId::ElementalPlanes as i16, 1), true);
    let up = session(w).look_here();
    assert_eq!(up[0], "There is a staircase up out of the dungeon here.");

    let mut w = lit_room();
    engrave(&mut w, "Elbereth", EngravingMedium::Dust, HERO);
    let dust = [
        "Something is written here in the dust.",
        "You read: \"Elbereth\".",
        "You see no objects here.",
    ];
    assert_eq!(session(w).look_here(), dust);

    let mut w = lit_room();
    put_trap(&mut w, TrapType::Arrow, HERO);
    engrave(&mut w, "Elbereth!", EngravingMedium::Carved, HERO);
    put_items(&mut w, I::DAGGER, HERO, 1);
    let carved = [
        "There is an arrow trap here.",
        "Something is engraved here on the floor.",
        "You read: \"Elbereth!\"",
        "You see here a +0 dagger.",
    ];
    assert_eq!(session(w).look_here(), carved);

    let mut w = lit_room();
    let open = Tile::Door {
        state: DoorState::Open,
        trapped: false,
    };
    w.level.set_tile(HERO, open);
    engrave(&mut w, "x", EngravingMedium::Burned, HERO);
    put_items(&mut w, I::DAGGER, HERO, 2);
    let lines = session(w).look_here();
    assert_eq!(
        lines[..2],
        ["There is an open door here.", "Things that are here:"]
    );
    let burned = [
        "Some text has been burned into the doorway here.",
        "You read: \"x\".",
    ];
    assert_eq!(lines[lines.len() - 2..], burned);

    let mut w = lit_room();
    w.level
        .set_tile(HERO, Tile::altar(nethacked_types::Alignment::Lawful));
    let altar = session(w).look_here();
    assert!(
        altar[0].starts_with("There is an altar to ") && altar[0].ends_with(" (lawful) here."),
        "{altar:?}"
    );
}

/// C `pickup.c check_here`: with nothing on the square only the engraving is
/// read; with objects `look_here` runs, pile limit included.
#[test]
fn stepping_reads_the_feature_and_engraving() {
    let mut w = lit_room();
    engrave(&mut w, "Elbereth", EngravingMedium::Dust, EAST);
    support_made::stairs_at(&mut w, at(42, 10), false);
    put_items(&mut w, I::DAGGER, at(42, 10), 1);
    support_made::stairs_at(&mut w, at(43, 10), true);
    support_made::stairs_at(&mut w, at(44, 10), false);
    put_items(&mut w, I::DAGGER, at(44, 10), 5);
    let mut s = session(w);
    let east = |s: &mut AgentSession| done(s.command(Command::Move(Direction::East), &[]));

    let dust = east(&mut s);
    let read = [
        "Something is written here in the dust.",
        "You read: \"Elbereth\".",
    ];
    assert_eq!(dust[dust.len() - 2..], read);
    let one = east(&mut s);
    let seen = [
        "There is a staircase down here.",
        "You see here a +0 dagger.",
    ];
    assert_eq!(one[one.len() - 2..], seen);
    let bare = east(&mut s);
    assert!(!bare.iter().any(|l| l.contains("staircase")), "{bare:?}");
    let pile = east(&mut s);
    let several = [
        "There is a staircase down here.",
        "There are several objects here.",
    ];
    assert_eq!(pile[pile.len() - 2..], several);
}

#[test]
fn look_here_speaks_the_locale() {
    let mut w = lit_room();
    support_made::stairs_at(&mut w, HERO, false);
    engrave(&mut w, "Elbereth", EngravingMedium::Dust, HERO);
    w.set_locale(Locale::Uk);
    let lines = session(w).look_here();
    let uk = [
        "Тут є сходи вниз.",
        "Тут щось написано в пилу.",
        "Ви читаєте: \"Elbereth\".",
    ];
    assert_eq!(lines, uk);
}

// The top object of a pile (C pager.c look_at_object, invent.c look_here) is
// the newest one, also when a freed slot gave it a lower place in the arena.
#[test]
fn a_look_names_the_top_object() {
    let mut w = lit_room();
    for c in [EAST, HERO] {
        put_items(&mut w, I::DAGGER, c, 1);
        put_items(&mut w, I::POT_WATER, c, 1);
        let dagger = w.arena.items_at_floor(c)[1];
        w.arena.destroy_item(dagger);
        // the arrow takes the freed slot, so it comes before the potion there
        put_items(&mut w, I::ARROW, c, 1);
    }
    let mut s = session(w);
    let seen = s.farlook(EAST);
    assert!(seen.contains("arrow"), "{seen}");
    assert!(!seen.contains("potion"), "{seen}");
    // the list of `:` runs from the top
    let lines = s.look_here();
    assert!(
        lines[1].contains("arrow") && lines[2].contains("potion"),
        "{lines:?}"
    );
}

/// A cockatrice corpse on the hero's square.
fn put_cockatrice_corpse(w: &mut SimulationWorld, c: Coord) {
    let loc = ItemLocation::Floor(c);
    let mut item = w
        .ruleset
        .create_item_record_by_id(I::CORPSE, loc, Buc::Uncursed)
        .unwrap();
    item.corpse_species = Some(nethacked_arena::CorpseSpecies::Vanilla("COCKATRICE".into()));
    w.arena.spawn_item(item);
}

// C: invent.c:4282-4285 look_here, 4343 feel_cockatrice; trap.c:3850 instapetrify
#[test]
fn a_blind_look_feels_the_cockatrice_corpse_and_turns_her_to_stone() {
    let mut w = lit_room();
    put_cockatrice_corpse(&mut w, HERO);
    w.hero.afflictions.transient.blinded = 50;
    let mut s = session(w.clone());
    let lines = done(s.command(Command::Look, &[]));
    assert_eq!(lines[0], "You try to feel what is lying here on the floor.");
    assert!(lines[1].starts_with("You feel here") && lines[1].ends_with("cockatrice corpse."));
    assert_eq!(
        lines[2..4],
        [
            "Touching the cockatrice corpse is a fatal mistake...",
            "You turn to stone...",
        ]
    );
    assert!(s.world().game_end().is_some());
    // seen, the corpse is not touched
    w.hero.afflictions.transient.blinded = 0;
    let mut s = session(w);
    let seen = done(s.command(Command::Look, &[]));
    assert!(
        seen.len() == 1 && seen[0].starts_with("You see here"),
        "{seen:?}"
    );
    assert!(s.world().game_end().is_none());
}

// C: invent.c:4292-4310 look_here: the list stops at the corpse she feels
#[test]
fn a_blind_look_at_a_pile_stops_at_the_cockatrice_corpse() {
    let mut w = lit_room();
    put_items(&mut w, I::DAGGER, HERO, 1);
    put_cockatrice_corpse(&mut w, HERO);
    put_items(&mut w, I::POT_WATER, HERO, 1);
    w.hero.afflictions.transient.blinded = 50;
    let lines = done(session(w).command(Command::Look, &[]));
    let felt = lines.iter().position(|l| l.ends_with("corpse..."));
    let touch = lines.iter().position(|l| l.starts_with("Touching"));
    assert!(felt.is_some() && touch == felt.map(|f| f + 1), "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("water")), "{lines:?}");
}

// C: pager.c lookat, S_cloud: the gas and not the floor under it
#[test]
fn a_cloud_of_gas_is_named_and_not_what_it_hides() {
    let mut w = lit_room();
    let (x, y) = (JACKAL.x as i16, JACKAL.y as i16);
    let rect = NhRect {
        lx: x,
        hx: x,
        ly: y,
        hy: y,
    };
    w.level.regions.push(NhRegion {
        bounding_box: rect,
        rects: vec![rect],
        attach_2_u: false,
        attach_2_m: 0,
        enter_msg: None,
        leave_msg: None,
        ttl: 9,
        expire_f: -1,
        can_enter_f: -1,
        enter_f: -1,
        can_leave_f: -1,
        leave_f: -1,
        inside_f: -1,
        player_flags: 0,
        monsters: vec![],
        visible: true,
        glyph: 0, // no poison's
        arg: 0,
    });
    let look = |w: SimulationWorld| session(w).farlook(JACKAL);
    let text = look(w.clone());
    assert!(text.ends_with("(fog/vapor cloud)"), "{text}");
    w.set_locale(Locale::Uk);
    let text = look(w);
    assert!(text.ends_with("(хмара туману чи пари)"), "{text}");
}

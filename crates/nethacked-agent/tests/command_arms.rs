//! E0c: the key map and the command arms beyond `zap`.
//!
//! C reference: `cmd.c extcmdlist[]`, `sdir`, `reset_commands`; the getobj
//! callbacks `any_obj_ok`, `wield_ok`, `ready_ok`, `equip_ok`, `drink_ok`,
//! `read_ok`, `eat_ok`, `apply_ok`, `rub_ok`, `offer_ok`, `stylus_ok`;
//! `do_wear.c dotakeoff`, `doremring`; `lock.c doopen`, `doclose`;
//! `pray.c dopray`; `spell.c getspell`; `steed.c doride`;
//! `win/tty/getline.c tty_get_ext_cmd`.

use nethacked_agent::{
    command_for_key, command_for_name, command_help, default_keymap, unknown_command_text,
    AgentSession, Answer, Command, Prompt, PromptKind, Reply,
};
use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{create_monster_record, ItemKindId as I, MonsterSpeciesId};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, DoorState, Locale, Tile};

/// A fresh world in a lit room whose only items are `kinds`, carried in order.
fn world_with(kinds: &[I]) -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    w.set_locale(Locale::En);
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
    for x in 30..=50 {
        for y in 5..=15 {
            w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    w.arena.actors.get_mut(w.player_id).unwrap().coord = HERO;
    for &kind in kinds {
        let loc = ItemLocation::CarriedBy(w.player_id);
        let item = w.ruleset.create_item_record_by_id(kind, loc, Buc::Uncursed);
        w.arena.spawn_item(item.unwrap());
    }
    w
}

const HERO: Coord = Coord::new_unchecked(40, 10);
const EAST: Coord = Coord::new_unchecked(41, 10);

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

fn ids(w: &SimulationWorld) -> Vec<ItemId> {
    w.arena.items_carried_by(w.player_id)
}

fn ask(reply: Reply) -> Prompt {
    match reply {
        Reply::Ask(p) => p,
        other => panic!("expected Ask, got {other:?}"),
    }
}

fn refused(reply: Reply) -> String {
    match reply {
        Reply::Refused { message } => message,
        other => panic!("expected Refused, got {other:?}"),
    }
}

fn letters(p: Prompt) -> String {
    match p.kind {
        PromptKind::Item { candidates, .. } => candidates.iter().map(|c| c.letter).collect(),
        other => panic!("item prompt expected, got {other:?}"),
    }
}

/// `cmd` with `answers` steps like `action` on a twin world.
fn assert_done_like(w: SimulationWorld, cmd: Command, answers: &[Answer], action: ActionAst) {
    let mut twin = w.clone();
    let mut s = session(w);
    let expected = twin.step_player_action(action);
    // the session draws the map after every command, one that took no time too
    twin.update_memory();
    match s.command(cmd, answers) {
        Reply::Done { events, .. } => assert_eq!(events, expected),
        other => panic!("expected Done, got {other:?}"),
    }
    let json = |w: &SimulationWorld| serde_json::to_value(w).unwrap();
    assert_eq!(json(s.world()), json(&twin));
}

#[test]
fn keymap_matches_c() {
    use Command::*;
    let keys = [
        ('z', Zap),
        ('q', Quaff),
        (':', Look),
        (';', Glance),
        ('/', WhatIs),
        ('\x10', PrevMsg),
        ('\x04', Kick),
        ('E', Engrave),
        ('P', PutOn),
        ('R', Remove),
        ('h', Move(Direction::West)),
        ('n', Move(Direction::SouthEast)),
        ('.', Wait),
        (',', Pickup),
        ('<', Up),
        ('\u{f0}', Pray),
    ];
    let map = default_keymap();
    for (key, cmd) in keys {
        assert_eq!(command_for_key(key), Some(cmd.clone()), "{key:?}");
        assert!(map.contains(&(key, cmd)), "{key:?} not in default_keymap");
    }
    // C `do_run_west`: the capital of a walk key.
    assert_eq!(command_for_key('H'), Some(ShiftMove(Direction::West)));
    assert_eq!(command_for_name("pray"), Some(Pray));
    assert_eq!(command_for_name("untrap"), Some(Untrap));
    assert_eq!(command_for_name("movewest"), Some(Move(Direction::West)));
    assert_eq!(command_for_name("conduct"), None);
    let mut seen: Vec<char> = map.iter().map(|(k, _)| *k).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), map.len(), "one command per key");
}

#[test]
fn every_item_command_offers_what_c_suggests() {
    use Command::*;
    // a wand, b potion, c scroll, d food, e armor, f ring, g weapon
    let kit = [
        I::WAN_STRIKING,
        I::POT_WATER,
        I::SCR_IDENTIFY,
        I::FOOD_RATION,
        I::LEATHER_ARMOR,
        I::RIN_ADORNMENT,
        I::DAGGER,
    ];
    let cases = [
        (Drop, "abcdefg"),
        (Wield, "g"),
        (Wear, "e"),
        (PutOn, "f"),
        (Quaff, "b"),
        (Read, "c"),
        (Eat, "d"),
        (Apply, "a"),
        (Zap, "a"),
        (Quiver, "g"),
        (Engrave, "afg"),
    ];
    let mut s = session(world_with(&kit));
    for (cmd, expected) in cases {
        let p = ask(s.command(cmd.clone(), &[]));
        assert_eq!(p.id, format!("getobj:{}", c_name(&cmd)));
        assert_eq!(letters(p), expected, "{cmd:?}");
    }
    let p = ask(s.command(Engrave, &[]));
    assert_eq!(p.text, "What do you want to write with? [- afg or ?*]");
    assert_eq!(
        refused(s.command(Rub, &[])),
        "You don't have anything to rub."
    );
    // C read_ok downplays the rest and GETOBJ_PROMPT asks anyway; with
    // nothing suggested, `?` lists the downplayed (C `altlets`).
    let mut bare = session(world_with(&[I::DAGGER]));
    let p = ask(bare.command(Read, &[]));
    assert_eq!(p.text, "What do you want to read? [*]");
    assert_eq!(letters(p), "a");
}

fn c_name(cmd: &Command) -> String {
    serde_json::to_value(cmd)
        .unwrap()
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn wield_offers_bare_hands() {
    let mut s = session(world_with(&[I::POT_WATER]));
    let p = ask(s.command(Command::Wield, &[]));
    assert_eq!(p.text, "What do you want to wield? [- or ?*]");
    let w = world_with(&[I::POT_WATER, I::DAGGER]);
    assert_done_like(w, Command::Wield, &[Answer::Item('b')], ActionAst::Wield(1));
}

#[test]
fn takeoff_and_remove_count_worn_things_first() {
    let kit = [
        I::LEATHER_ARMOR,
        I::ORCISH_HELM,
        I::AMULET_OF_ESP,
        I::RIN_ADORNMENT,
    ];
    let mut s = session(world_with(&kit));
    let none = refused(s.command(Command::TakeOff, &[]));
    assert_eq!(none, "Not wearing any armor or accessories.");
    let none = refused(s.command(Command::Remove, &[]));
    assert_eq!(none, "Not wearing any accessories or armor.");

    let mut w = world_with(&kit);
    let id = ids(&w);
    w.setworn(Some(id[0]), nethacked_sim::WornMask::W_ARM);
    w.setworn(Some(id[2]), nethacked_sim::WornMask::W_AMUL);
    // One armor piece and one accessory: C takes them without asking.
    assert_done_like(w.clone(), Command::TakeOff, &[], ActionAst::TakeOff(0));
    assert_done_like(w.clone(), Command::Remove, &[], ActionAst::Remove(2));

    w.setworn(
        Some(id[1]),
        nethacked_sim::worn::armor_mask(ArmorSlot::Helmet),
    );
    let mut s = session(w);
    assert_eq!(letters(ask(s.command(Command::TakeOff, &[]))), "ab");
    // The ring is downplayed for W, which forces the prompt.
    let wear = ask(s.command(Command::Wear, &[]));
    assert_eq!(wear.text, "What do you want to wear? [*]");
    let worn = refused(s.command(Command::Wear, &[Answer::Item('a')]));
    assert_eq!(worn, "You are already wearing that!");
}

#[test]
fn direction_commands_target_the_neighbour() {
    let mut w = world_with(&[]);
    let door = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    w.level.set_tile(EAST, door);
    let east = [Answer::Direction(Direction::East)];
    assert_done_like(w.clone(), Command::Open, &east, ActionAst::OpenDoor(EAST));
    assert_done_like(w.clone(), Command::Kick, &east, ActionAst::Kick(EAST));
    assert_done_like(w.clone(), Command::Untrap, &east, ActionAst::Untrap(EAST));
    let mut s = session(w);
    let p = ask(s.command(Command::Close, &[]));
    assert_eq!(
        (p.id.as_str(), p.kind),
        ("getdir:close", PromptKind::Direction)
    );
    assert_eq!(
        refused(s.command(Command::Open, &[Answer::Cancel])),
        "Never mind."
    );
    for cmd in [
        Command::Close,
        Command::Kick,
        Command::Fire,
        Command::Untrap,
    ] {
        assert_eq!(refused(s.command(cmd, &[Answer::Cancel])), "");
    }
}

#[test]
fn pray_asks_first() {
    let mut s = session(world_with(&[]));
    let before = serde_json::to_value(s.world()).unwrap();
    let p = ask(s.command(Command::Pray, &[]));
    assert_eq!(p.id, "yn_function:pray");
    assert_eq!(p.text, "Are you sure you want to pray?");
    assert_eq!(
        p.kind,
        PromptKind::YesNo {
            choices: "yn".into()
        }
    );
    assert_eq!(refused(s.command(Command::Pray, &[Answer::YesNo('n')])), "");
    assert_eq!(serde_json::to_value(s.world()).unwrap(), before);
    let w = world_with(&[]);
    assert_done_like(w, Command::Pray, &[Answer::YesNo('y')], ActionAst::Pray);
}

// C: dokick.c dokick
#[test]
fn a_rider_is_asked_whether_she_kicks_her_steed() {
    let ride = || {
        let mut w = world_with(&[]);
        let pony = create_monster_record(MonsterSpeciesId::PONY, HERO, &mut w.rng.clone());
        let steed_id = w.arena.spawn_actor(pony);
        w.hero.mount = Some(nethacked_types::MountState { steed_id });
        w.update_memory(); // the session draws the map before the kick too
        w
    };
    let mut s = session(ride());
    let p = ask(s.command(Command::Kick, &[]));
    assert_eq!(
        (p.id.as_str(), p.text.as_str()),
        ("yn_function:kick", "Kick your steed?")
    );
    assert_eq!(refused(s.command(Command::Kick, &[Answer::YesNo('n')])), "");
    let kick = ActionAst::Kick(HERO);
    assert_done_like(ride(), Command::Kick, &[Answer::YesNo('y')], kick);
}

#[test]
fn cast_picks_a_known_spell_then_a_direction() {
    let mut s = session(world_with(&[]));
    s.world_mut().spells.spl_book.clear();
    let none = refused(s.command(Command::Cast, &[]));
    assert_eq!(none, "You don't know any spells right now.");

    let mut w = world_with(&[]);
    let known = |sp_id, sp_lev| nethacked_sim::spell::Spell {
        sp_id,
        sp_lev,
        sp_know: 20_000,
    };
    w.spells.spl_book = vec![
        known(nethacked_data::ItemKindId::SPE_FORCE_BOLT, 1),
        known(nethacked_data::ItemKindId::SPE_EXTRA_HEALING, 3),
    ];
    w.player_pw = 50;
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Cast, &[]));
    assert_eq!(
        (p.id.as_str(), p.text.as_str()),
        ("select_menu:cast", "Choose which spell to cast")
    );
    let PromptKind::Menu { items, .. } = p.kind else {
        panic!("menu expected");
    };
    assert!(items[0].heading);
    assert!(items[2].text.starts_with("extra healing"));
    assert_eq!(items[2].keys, "b");
    let bolt = [Answer::Menu(vec![1])];
    assert_done_like(w, Command::Cast, &bolt, ActionAst::CastAsk(0));
}

#[test]
fn engrave_asks_for_the_text() {
    let w = world_with(&[I::DAGGER]);
    let mut s = session(w.clone());
    let p = ask(s.command(Command::Engrave, &[Answer::Item('-')]));
    assert_eq!(p.id, "getlin:engrave");
    assert_eq!(p.text, "What do you want to write in the dust here?");
    // with no text the engine tells what she writes with, then "Never mind."
    for text in ["", "Elbereth"] {
        let answers = [Answer::Item('-'), Answer::Text(text.into())];
        let action = ActionAst::Engrave {
            text: text.into(),
            medium: nethacked_core::engraving::EngravingMedium::Dust,
        };
        assert_done_like(w.clone(), Command::Engrave, &answers, action);
    }
}

#[test]
fn ride_offer_and_quiver_check_c_preconditions() {
    let mut s = session(world_with(&[]));
    let quiver = refused(s.command(Command::Quiver, &[]));
    assert_eq!(quiver, "You have nothing to ready for firing.");
    assert_eq!(
        refused(s.command(Command::Offer, &[])),
        "You are not on an altar."
    );

    let mut w = world_with(&[]);
    let pony = create_monster_record(
        MonsterSpeciesId::PONY,
        EAST,
        &mut nethacked_sim::default_rng(),
    );
    w.arena.spawn_actor(pony);
    let east = [Answer::Direction(Direction::East)];
    assert_done_like(
        w,
        Command::Ride,
        &east,
        ActionAst::Ride(Some(Direction::East)),
    );

    // K2: `Q` takes no time (wield.c doquiver_core), so only the events
    // and the quiver are compared (no turn refreshes the twin's map).
    let w = world_with(&[I::ARROW]);
    let arrow = ids(&w)[0];
    let mut twin = w.clone();
    let mut s = session(w);
    let expected = twin.step_player_action(ActionAst::Quiver(arrow));
    match s.command(Command::Quiver, &[Answer::Item('a')]) {
        Reply::Done { events, .. } => assert_eq!(events, expected),
        other => panic!("expected Done, got {other:?}"),
    }
    assert_eq!(s.world().uquiver(), Some(arrow));
    assert_eq!(s.world().scheduler.turn, twin.scheduler.turn);
}

#[test]
fn every_bound_command_has_help() {
    for (key, cmd) in default_keymap() {
        let en = command_help(&cmd, Locale::En);
        let uk = command_help(&cmd, Locale::Uk);
        assert!(!en.is_empty() && !uk.is_empty(), "{key:?} {cmd:?}");
        assert_ne!(en, uk, "{cmd:?} has no Ukrainian help");
    }
    assert_eq!(command_help(&Command::Zap, Locale::En), "zap a wand");
    let unknown = unknown_command_text("foo", Locale::En);
    assert_eq!(unknown, "#foo: unknown extended command.");
    assert!(!unknown_command_text("foo", Locale::Uk).is_empty());
}

/// C `getobj` `-` where the callback excludes hands: `mime_action` with
/// `ing_suffix` of the word.
#[test]
fn hands_where_c_mimes() {
    let kit = [I::WAN_STRIKING, I::POT_WATER, I::LEATHER_ARMOR];
    let mut s = session(world_with(&kit));
    let hands = [Answer::Item('-')];
    for (cmd, text) in [
        (Command::Zap, "You mime zapping something."),
        (Command::Drop, "You mime dropping something."),
        (Command::Quaff, "You mime drinking something."),
        (Command::Wear, "You mime wearing something."),
        (Command::Read, "You mime reading something."),
    ] {
        assert_eq!(refused(s.command(cmd, &hands)), text);
    }
    let mut w = world_with(&kit);
    w.set_locale(Locale::Uk);
    let mut s = session(w);
    let uk = refused(s.command(Command::Zap, &hands));
    assert_eq!(uk, "Ви вдаєте, ніби хочете задіяти щось.");
}

/// C `ready_weapon(NULL)` with nothing wielded, and `doquiver_core` `-` with
/// nothing quivered (C `ready_ok(NULL)` downplays hands): no time passes.
#[test]
fn hands_when_already_empty() {
    let mut s = session(world_with(&[I::DAGGER, I::ARROW]));
    let hands = [Answer::Item('-')];
    let bare = refused(s.command(Command::Wield, &hands));
    assert_eq!(bare, "You are already bare handed.");
    let p = ask(s.command(Command::Quiver, &[]));
    assert!(!p.text.contains("[- "), "{}", p.text);
    let quiver = refused(s.command(Command::Quiver, &hands));
    assert_eq!(quiver, "You already have no ammunition readied!");

    let mut w = world_with(&[I::LEATHER_GLOVES]);
    let gloves = ids(&w)[0];
    w.setworn(Some(gloves), nethacked_sim::WornMask::W_ARMG);
    let mut s = session(w);
    let gloved = refused(s.command(Command::Wield, &hands));
    assert_eq!(gloved, "You are already empty handed.");
}

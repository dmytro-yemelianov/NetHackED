//! A0b: the welcome, the engine's frame texts, the blind look, packed `^P`
//! and the end-flow commands.
//!
//! C reference: `allmain.c welcome`; `invent.c look_here`,
//! `display_pickinv`; `engrave.c read_engr_at`; `win/tty/topl.c
//! update_topl`, `remember_topl`; `end.c done2`.

use nethacked_agent::{command_for_key, command_for_name, AgentSession, Command, Reply};
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::roles::{CharacterConfig, Gender, RaceId, RoleId};
use nethacked_data::{ItemKindId as I, Prop};
use nethacked_sim::SimulationWorld;
use nethacked_types::{Alignment, Buc, Coord, Direction, Locale, Tile};

fn wizard() -> CharacterConfig {
    CharacterConfig {
        name: "Merlin".into(),
        role: RoleId::Wizard,
        race: RaceId::Human,
        gender: Gender::Male,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    }
}

/// The hero on bare floor with nothing on it, and the floor east of it.
fn bare_floor(blind: bool) -> (SimulationWorld, Coord) {
    let mut w = SimulationWorld::new_with_seed(7);
    let hero = w.arena.actors.get(w.player_id).unwrap().coord;
    let east = Coord::new_unchecked(hero.x + 1, hero.y);
    w.arena.items = Default::default();
    w.set_uwep(None);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.set_dressing(None);
    w.level.traps.clear();
    for c in [hero, east] {
        w.level.set_tile(c, Tile::Room);
        if let Some(other) = w.actor_at(c).filter(|&id| id != w.player_id) {
            w.arena.destroy_actor(other);
        }
    }
    w.hero_props.get_mut(Prop::Blinded).intrinsic = u32::from(blind) * FROMOUTSIDE;
    (w, hero)
}

fn put(w: &mut SimulationWorld, kind: I, c: Coord) {
    let loc = nethacked_arena::ItemLocation::Floor(c);
    let item = w.ruleset.create_item_record_by_id(kind, loc, Buc::Uncursed);
    w.arena.spawn_item(item.unwrap());
}

fn done(reply: Reply) -> Vec<String> {
    match reply {
        Reply::Done { messages, .. } => messages,
        other => panic!("expected Done, got {other:?}"),
    }
}

#[test]
fn welcome_is_c_text() {
    let valk = AgentSession::new_with_character(3, CharacterConfig::default()).unwrap();
    assert_eq!(
        valk.welcome(),
        ["Velkommen Hero, welcome to NetHack!  You are a neutral human Valkyrie."]
    );
    let mut wiz = AgentSession::new_with_character(3, wizard()).unwrap();
    let en = wiz.welcome();
    assert_eq!(
        en,
        ["Hello Merlin, welcome to NetHack!  You are a neutral male human Wizard."]
    );
    wiz.set_locale(Locale::Uk).unwrap();
    let uk = wiz.welcome();
    assert_eq!(uk.len(), 1);
    assert_ne!(uk, en);
    assert!(uk[0].contains("Merlin"), "{uk:?}");
    // C `urace.adj`: an elf is "elven".
    let elf = CharacterConfig {
        name: "Galadriel".into(),
        race: RaceId::Elf,
        gender: Gender::Female,
        alignment: Alignment::Chaotic,
        ..wizard()
    };
    let elf = AgentSession::new_with_character(3, elf).unwrap();
    assert_eq!(
        elf.welcome(),
        ["Hello Galadriel, welcome to NetHack!  You are a chaotic female elven Wizard."]
    );
}

#[test]
fn more_and_empty_texts_come_from_engine() {
    let mut s = AgentSession::new(1).unwrap();
    assert_eq!(s.more_label(), "--More--");
    assert_eq!(s.empty_inventory_text(), "Not carrying anything.");
    s.set_locale(Locale::Uk).unwrap();
    assert_ne!(s.more_label(), "--More--");
    assert_ne!(s.empty_inventory_text(), "Not carrying anything.");
}

#[test]
fn blind_look_feels_the_floor() {
    let (mut w, hero) = bare_floor(true);
    // A blind hero feels no dust engraving (C `read_engr_at`).
    w.level
        .set_engraving(hero, Engraving::new("Elbereth", EngravingMedium::Dust(1)));
    let mut s = AgentSession::new_with_world(w).unwrap();
    assert_eq!(
        done(s.command(Command::Look, &[])),
        [
            "You try to feel what is lying here on the floor.",
            "You feel no objects here."
        ]
    );
    s.world_mut().level.remove_engraving(hero);
    put(s.world_mut(), I::DAGGER, hero);
    assert_eq!(
        s.look_here(),
        [
            "You try to feel what is lying here on the floor.",
            "You feel here a +0 dagger."
        ]
    );
    put(s.world_mut(), I::DAGGER, hero);
    let several = s.look_here();
    assert_eq!(several[1], "Things that you feel here:", "{several:?}");

    // Stepping onto an object blind: C `check_here` feels it.
    let (mut w, hero) = bare_floor(true);
    put(&mut w, I::DAGGER, Coord::new_unchecked(hero.x + 1, hero.y));
    let mut s = AgentSession::new_with_world(w).unwrap();
    let lines = done(s.command(Command::Move(Direction::East), &[]));
    assert!(
        lines.ends_with(&[
            "You try to feel what is lying here on the floor.".to_string(),
            "You feel here a +0 dagger.".to_string()
        ]),
        "{lines:?}"
    );

    // A levitating blind hero cannot reach the floor.
    let (mut w, hero) = bare_floor(true);
    w.set_intrinsic(Prop::Levitation, FROMOUTSIDE);
    put(&mut w, I::DAGGER, hero);
    let mut s = AgentSession::new_with_world(w).unwrap();
    assert_eq!(
        s.look_here(),
        [
            "You try to feel what is lying beneath you.",
            "But you can't reach it!"
        ]
    );
}

#[test]
fn prev_msg_shows_packed_lines() {
    let (mut w, hero) = bare_floor(false);
    w.level
        .set_engraving(hero, Engraving::new("Elbereth", EngravingMedium::Dust(1)));
    let mut s = AgentSession::new_with_world(w).unwrap();
    let lines = done(s.command(Command::Look, &[]));
    assert_eq!(lines.len(), 3, "{lines:?}");
    // C `update_topl` joins the first two on one top line; `^P` shows it.
    let pages = [
        "Something is written here in the dust.  You read: \"Elbereth\".",
        "You see no objects here.",
    ];
    assert_eq!(s.messages(), pages);
    assert_eq!(done(s.command(Command::PrevMsg, &[])), pages);
}

#[test]
fn disclose_and_count_refuse_quit_asks() {
    let mut s = AgentSession::new(1).unwrap();
    let turn = s.get_observation().turn;
    // Disclose waits for the end of the game (A1a); Count is A2's.
    for cmd in [Command::Disclose, Command::Count(5)] {
        match s.command(cmd.clone(), &[]) {
            Reply::Refused { message } => assert!(message.is_empty(), "{cmd:?}"),
            other => panic!("{cmd:?}: expected Refused, got {other:?}"),
        }
    }
    assert!(matches!(s.command(Command::Quit, &[]), Reply::Ask(_)));
    assert_eq!(s.get_observation().turn, turn);
    assert_eq!(command_for_name("quit"), Some(Command::Quit));
    assert_eq!(command_for_key('5'), Some(Command::Count(5)));
}

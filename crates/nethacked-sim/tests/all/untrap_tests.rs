//! M6a T4: `#untrap` and the trapped boxes, against C's traces and by the C
//! lines that no trace reaches.

use nethacked_arena::ItemId;
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Alignment, Coord, Direction, TrapType};

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, give, room, set_trap, spawn, HERO};

const HERE: Coord = Coord::new_unchecked(HERO.0, HERO.1);
const EAST: Coord = Coord::new_unchecked(HERO.0 + 1, HERO.1);

/// The traces that agree with C to the end; three more are in `m6a_gate1`.
const WHOLE: [&str; 18] = [
    "untrap-arrow",
    "untrap-arrow-ok",
    "untrap-bear",
    "untrap-bear-ok",
    "untrap-board",
    "untrap-board-ok",
    "untrap-dart",
    "untrap-landmine",
    "untrap-web-ok",
    "untrap-box",
    "untrap-wand",
    "unt-box",
    "unt-box-ok",
    "unt-box-known",
    "unt-grateful",
    "unt-help-pit",
    "unt-help-web",
    "box-trapped",
];

// C: trap.c dountrap to chest_trap, openholdingtrap, closeholdingtrap
#[test]
fn the_traces_of_untrap_replay_whole() {
    let mut bad = Vec::new();
    for name in WHOLE {
        let r = replay_turns(&oracle::load(name));
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        if end.is_some() || r.agreed != r.played {
            bad.push(format!("{name}: {} agreed, {end:?}", r.agreed));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // C draws the range of the zap (zap.c:3449, bhit, M7)
    let r = replay_turns(&oracle::load("unt-open-falling"));
    assert!(r.difference.unwrap().text.contains("weffects"));
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    w.step_player_action(action)
        .iter()
        .filter_map(text)
        .collect()
}

fn zap(dir: Direction) -> ActionAst {
    let energy = nethacked_core::energy::NORMAL_SPEED;
    ActionAst::ZapWand { dir, energy }
}

/// [`room`] with the draws of `seed`.
fn seeded(seed: u64) -> SimulationWorld {
    let mut w = room();
    w.rng = rand::SeedableRng::seed_from_u64(seed);
    w
}

/// Every line of `seeds` scenes, joined.
fn lines_of(seeds: u64, scene: impl Fn(&mut SimulationWorld) -> Vec<String>) -> Vec<String> {
    (0..seeds).flat_map(|s| scene(&mut seeded(s))).collect()
}

fn has(lines: &[String], line: &str) -> bool {
    lines.iter().any(|l| l == line)
}

fn in_pack(w: &mut SimulationWorld, kind: K, artifact: &str) -> ItemId {
    let hero = w.player_id;
    let id = give(w, hero, kind);
    w.arena.items[id].artifact_id = Some(artifact.into());
    id
}

// C: trap.c:5544 reward_untrap; zap.c bhitm, a wand of opening
#[test]
fn a_lawful_hero_feels_that_she_did_the_right_thing() {
    let frees = |align: Alignment| {
        lines_of(200, |w| {
            let hero = w.player_id;
            w.arena.actors[hero].alignment = align;
            set_trap(w, EAST, TrapType::BearTrap);
            let mon = spawn(w, M::KOBOLD, EAST);
            w.arena.actors[mon].mon.mtrapped = true;
            give(w, hero, K::WAN_OPENING);
            let lines = act(w, zap(Direction::East));
            assert!(!w.arena.actors[mon].mon.mtrapped, "{lines:?}");
            lines
        })
    };
    let right = "You feel that you did the right thing.";
    assert!(has(&frees(Alignment::Lawful), right));
    assert!(!has(&frees(Alignment::Neutral), right));
}

// C: trap.c:5581 disarm_holdingtrap
#[test]
fn sting_cuts_and_fire_brand_burns_a_web() {
    for (kind, art, line) in [
        (K::ELVEN_DAGGER, "ART_STING", "Sting cuts through the web!"),
        (
            K::LONG_SWORD,
            "ART_FIRE_BRAND",
            "Fire Brand burns through the web!",
        ),
    ] {
        let lines = lines_of(20, |w| {
            let blade = in_pack(w, kind, art);
            w.setworn(Some(blade), WornMask::W_WEP);
            set_trap(w, EAST, TrapType::Web);
            w.level.traps.get_mut(&EAST).unwrap().tseen = true;
            act(w, ActionAst::Untrap(EAST))
        });
        assert!(has(&lines, line), "{lines:?}");
    }
}

// C: trap.c:5651 disarm_squeaky_board, invent.c consume_obj_charge
#[test]
fn grease_mends_a_squeaky_board_for_one_charge() {
    let mut mended = 0;
    for seed in 0..40 {
        let mut w = seeded(seed);
        let hero = w.player_id;
        let grease = give(&mut w, hero, K::CAN_OF_GREASE);
        let item = &mut w.arena.items[grease];
        (item.enchantment, item.obj.invlet) = (3, 'g');
        set_trap(&mut w, EAST, TrapType::SqueakyBoard);
        w.level.traps.get_mut(&EAST).unwrap().tseen = true;
        act(&mut w, ActionAst::Untrap(EAST));
        let lines = act(&mut w, ActionAst::Answer(Reply::Text("g".into())));
        let done = has(&lines, "You repair the squeaky board.");
        mended += u32::from(done);
        assert_eq!(done, !w.level.traps.contains_key(&EAST));
        assert_eq!(w.arena.items[grease].enchantment, 3 - i32::from(done) as i8);
    }
    assert!(mended > 0);
}

/// She looks for traps on the box under her and says yes to both questions.
fn untrap_box(w: &mut SimulationWorld, trapped: bool) -> Vec<String> {
    let b = drop_at(w, HERE, K::LARGE_BOX);
    let item = &mut w.arena.items[b];
    (item.trapped, item.trap_known) = (trapped, false);
    w.hero.afflictions.transient.confused = 1000;
    act(w, ActionAst::Untrap(HERE));
    act(w, ActionAst::Answer(Reply::Yes));
    let lines = match w.pending_question() {
        Some(_) => act(w, ActionAst::Answer(Reply::Yes)),
        None => Vec::new(),
    };
    assert!(!w.arena.items.get(b).is_some_and(|i| i.trapped) || lines.is_empty());
    lines
}

// C: trap.c:5800, :5814 disarm_box
#[test]
fn a_confused_hero_fails_but_for_the_master_key_and_finds_traps_that_are_not() {
    let keyed = lines_of(20, |w| {
        let key = in_pack(w, K::SKELETON_KEY, "ART_MASTER_KEY_OF_THIEVERY");
        w.arena.items[key].buc = nethacked_sim::Buc::Blessed;
        untrap_box(w, true)
    });
    // the draw of a confused direction may lead her off the box
    assert!(has(&keyed, "You disarm it!") && !has(&keyed, "You set it off!"));
    let bare = lines_of(40, |w| untrap_box(w, true));
    assert!(!has(&bare, "You disarm it!"));
    assert!(has(&bare, "You set it off!"));
    let clean = lines_of(40, |w| untrap_box(w, false));
    assert!(has(&clean, "That large box was not trapped."), "{clean:?}");
}

// C: zap.c zapyourself; trap.c openfallingtrap, closeholdingtrap
#[test]
fn a_wand_zapped_at_herself_springs_what_is_under_her() {
    let zapped = |kind: K, trap: TrapType| {
        let mut w = seeded(1);
        let hero = w.player_id;
        give(&mut w, hero, kind);
        set_trap(&mut w, HERE, trap);
        act(&mut w, zap(Direction::None));
        w
    };
    assert_ne!(zapped(K::WAN_LOCKING, TrapType::Web).plight.utrap, 0);
    assert_eq!(zapped(K::WAN_OPENING, TrapType::Web).plight.utrap, 0);
    assert_eq!(zapped(K::WAN_LOCKING, TrapType::Pit).plight.utrap, 0);
    let w = zapped(K::WAN_OPENING, TrapType::RockFall);
    assert!(w
        .arena
        .items
        .iter()
        .any(|(id, _)| w.otyp(id) == Some(K::ROCK)));
    assert_eq!(w.hero_coord(), at(HERO.0, HERO.1));
}

// C: trap.c:5410 move_into_trap sets u.umoved; timeout.c:905 trips her by it
#[test]
fn a_hero_who_falls_into_the_trap_she_disarms_has_moved() {
    let (mut fell, mut stayed) = (0, 0);
    for seed in 0..60 {
        let mut w = seeded(seed);
        set_trap(&mut w, EAST, TrapType::Web);
        w.level.traps.get_mut(&EAST).unwrap().tseen = true;
        let fumble = w.hero_props.get_mut(Prop::Fumbling);
        (fumble.extrinsic, fumble.intrinsic) = (WornMask::W_ARMG.bits(), 1);
        let lines = act(&mut w, ActionAst::Untrap(EAST));
        assert!(w.pending.is_none(), "{lines:?}");
        let moved = w.hero_coord() == EAST;
        let tripped = w.multi_reason() == Some("fumbling");
        assert_eq!(tripped, moved, "seed {seed}: {lines:?}");
        *(if moved { &mut fell } else { &mut stayed }) += 1;
    }
    assert!(fell > 0 && stayed > 0, "{fell} {stayed}");
}

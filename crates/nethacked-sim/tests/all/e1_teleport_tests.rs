//! M6a E1: teleporting within a level and between levels (C teleport.c,
//! do.c): the replays of its traces, and what they do not reach through the
//! hero's commands.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;

use nethacked_arena::ItemLocation;
use nethacked_core::{Reply, RunMode};
use nethacked_data::{ItemKindId as K, Prop, WornMask};
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_dungeon::room::{Rect, Room, RoomType};
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{ActionAst, Buc, Coord, SimulationWorld};
use nethacked_types::{BranchId, Direction, TrapType};

use crate::temple_tests::{before, said};
use pack_hero::{act, carry_spe, hero, index};

/// Of each trace: the commands that agree with C, what is at the first that
/// does not (`None`: the whole trace agrees), and who owns it.
#[rustfmt::skip]
const REPLAYS: [(&str, usize, Option<&str>, &str); 20] = [
    ("tele-command", 5, None, ""),
    ("tele-controlled", 3, None, ""),
    ("tele-level", 3, None, ""),
    ("tele-level-random", 3, None, ""),
    ("tele-forbidden", 2, None, ""),
    ("tele-random", 4, None, ""),
    ("tele-confused", 2, None, ""),
    ("tele-vault-hero", 3, None, ""),
    ("tele-exclude", 4, None, ""),
    ("tele-T-trap", 2, None, ""),
    ("trap-teleport-hero", 7, None, ""),
    ("trap-level-teleport-hero", 4, None, ""),
    ("tele-vault-mon", 10, None, ""),
    ("tele-wand-mon", 0, Some("C: rn2([19])=1 at exercise"), "M7: weffects, the wands of the hero"),
    ("tele-whistle", 0, Some("C made 3 draws"), "M7: apply.c use_magic_whistle"),
    ("trap-teleport-mon", 10, None, ""),
    ("trap-level-teleport-mon", 10, None, ""),
    ("push-teleport", 3, None, ""),
    ("push-level-teleport", 3, None, ""),
    ("rb-levtele", 3, None, ""),
];

#[test]
fn the_teleport_traces_agree_up_to_what_another_card_owns() {
    let mut wrong = Vec::new();
    for (name, agreed, at, owner) in REPLAYS {
        let r = replay_turns(&oracle::load(name));
        let stop = (r.difference.as_ref())
            .map(|d| format!("{}: {}", d.stub.unwrap_or("no stub"), d.text))
            .or(r.stopped.clone());
        let holds = match (&stop, at) {
            (None, None) => r.agreed == r.played,
            (Some(stop), Some(at)) => stop.contains(at),
            _ => false,
        };
        if !holds || r.agreed != agreed {
            wrong.push(format!(
                "{name}, {agreed} agreed ({owner}): {stop:?} {}",
                r.agreed
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A hero who reads a cursed scroll of teleportation, with teleport control
/// or not: the level teleport and its lines.
fn reads_cursed(control: bool) -> (SimulationWorld, Vec<String>) {
    let mut w = hero();
    if control {
        let ring = carry_spe(&mut w, K::RIN_TELEPORT_CONTROL, Buc::Uncursed, 0);
        w.setworn(Some(ring), WornMask::W_RINGL);
    }
    let scroll = carry_spe(&mut w, K::SCR_TELEPORTATION, Buc::Cursed, 0);
    let item = index(&w, scroll);
    let lines = act(&mut w, ActionAst::Read(item));
    (w, lines)
}

fn answer(w: &mut SimulationWorld, reply: Reply) -> Vec<String> {
    act(w, ActionAst::Answer(reply))
}

fn asks(w: &SimulationWorld) -> String {
    w.pending_question().map_or(String::new(), |q| q.text)
}

fn has(lines: &[String], line: &str) -> bool {
    lines.iter().any(|l| l == line)
}

const ASK: &str = "To what level do you want to teleport?";

// C: teleport.c level_tele, do.c deferred_goto
#[test]
fn a_typed_number_takes_her_there_when_the_turn_ends() {
    let (mut w, _) = reads_cursed(true);
    assert_eq!(asks(&w), ASK);
    let turn = w.scheduler.turn;
    answer(&mut w, Reply::Text("down".into()));
    assert_eq!(asks(&w), format!("{ASK} [type a number or name]"));
    assert_eq!(w.scheduler.turn, turn, "a question takes no time");
    let lines = answer(&mut w, Reply::Text("3".into()));
    assert_eq!((w.current_branch, w.depth), (BranchId::DungeonsOfDoom, 3));
    assert!(
        has(&lines, "You materialize on a different level!"),
        "{lines:?}"
    );
    assert!(w.oc_name_known(K::SCR_TELEPORTATION));
    assert!(w.scheduler.turn > turn);
}

// C: teleport.c level_tele: Escape cancels, 0 asks about Nowhere
#[test]
fn escape_keeps_her_and_nowhere_is_death() {
    let (mut w, _) = reads_cursed(true);
    answer(&mut w, Reply::Quit);
    assert_eq!((w.depth, w.pending.is_none()), (1, true));

    let (mut w, _) = reads_cursed(true);
    answer(&mut w, Reply::Text("0".into()));
    assert_eq!(asks(&w), "Go to Nowhere.  Are you sure?");
    answer(&mut w, Reply::No);
    assert!(w.pending.is_none() && w.ending.game.is_none() && w.depth == 1);

    let (mut w, _) = reads_cursed(true);
    answer(&mut w, Reply::Text("0".into()));
    let lines = answer(&mut w, Reply::Yes);
    assert!(has(
        &lines,
        "You scream in agony as your body begins to warp..."
    ));
    assert!(has(&lines, "You cease to exist."), "{lines:?}");
    assert!(has(
        &lines,
        "Your possessions land on the floor with a thud."
    ));
    assert!(w.ending.game.is_some());
}

// C: teleport.c level_tele, a negative number
#[test]
fn above_the_dungeon_she_falls_or_goes_to_heaven() {
    let (mut w, _) = reads_cursed(true);
    let lines = answer(&mut w, Reply::Text("-3".into()));
    assert_eq!(
        lines[..3],
        [
            "You are now high above the clouds...",
            "Unfortunately, you don't know how to fly.",
            "You plummet a few thousand feet to your death.",
        ]
    );
    assert!(w.ending.game.is_some());

    let (mut w, _) = reads_cursed(true);
    let lines = answer(&mut w, Reply::Text("-10".into()));
    assert_eq!(lines[0], "You arrive in heaven.");
    assert_eq!(lines[1], "\"Thou art early, but we'll admit thee.\"");

    let (mut w, _) = reads_cursed(true);
    w.hero_props
        .get_mut(nethacked_data::Prop::Levitation)
        .intrinsic = 50;
    let lines = answer(&mut w, Reply::Text("-9".into()));
    assert!(has(&lines, "(In fact, you're on Cloud 9!)"), "{lines:?}");
    assert!(has(&lines, "You float gently down to earth."), "{lines:?}");
    assert!(w.ending.game.is_some(), "she escaped");
}

// C: teleport.c scrolltele, noteleport_level; level_tele does not ask it
#[test]
fn a_level_that_forbids_teleports_does_not_forbid_a_level_teleport() {
    let mut w = hero();
    w.level.no_teleport = true;
    let here = w.hero_coord();
    let scroll = carry_spe(&mut w, K::SCR_TELEPORTATION, Buc::Uncursed, 0);
    let item = index(&w, scroll);
    let lines = act(&mut w, ActionAst::Read(item));
    let line = "A mysterious force prevents you from teleporting!";
    assert!(has(&lines, line) && w.hero_coord() == here, "{lines:?}");
    let (mut w, _) = reads_cursed(true);
    w.level.no_teleport = true;
    answer(&mut w, Reply::Text("2".into()));
    assert_eq!(w.depth, 2);
}

// C: teleport.c teleds, shk.c u_left_shop, rob_shop
#[test]
fn she_robs_the_shop_she_teleports_out_of() {
    let (l, group) = before("shop-teleport", "escaped the shop", 1);
    let mut w = l.world;
    w.move_update(false);
    let pack = w.invent();
    let item = (pack.iter())
        .position(|&o| w.otyp(o) == Some(K::SCR_TELEPORTATION))
        .expect("the scroll");
    w.arena.items[pack[item]].buc = Buc::Blessed; // C's hero was in debug mode
    let events = w.step_player_action(ActionAst::Read(item));
    let asked = matches!(w.pending, Some(PendingQuestion::Position(_)));
    assert!(asked, "{:?} {:?}", said(&events), w.pending);
    let to = Coord::new_unchecked(22, 9);
    let events = w.step_player_action(ActionAst::Answer(Reply::Position(to)));
    let want = crate::temple_tests::msgs(&group);
    assert_eq!(said(&events)[..want.len()], want);
    assert_eq!(w.hero_coord(), to);
}

/// The hero stands on a trap she has seen.
fn on_a(w: &mut SimulationWorld, typ: TrapType, once: bool) {
    let here = w.hero_coord();
    w.maketrap(here, typ, &mut Vec::new());
    let t = w.level.traps.get_mut(&here).unwrap();
    (t.tseen, t.once) = (true, once);
}

// C: teleport.c dotele, vault_tele
#[test]
fn she_jumps_into_the_vault_by_its_teleporter() {
    let mut w = hero();
    let mut vault = Room::new(Rect::new(8, 3, 1, 1), RoomType::Normal);
    vault.rtype = VAULT;
    w.level.rooms = vec![vault];
    on_a(&mut w, TrapType::Teleport, true);
    let lines = act(&mut w, ActionAst::Teleport);
    assert!(has(&lines, "This is a vault teleport, usable once only."));
    assert_eq!(asks(&w), "Jump in?");
    let lines = answer(&mut w, Reply::Yes);
    assert_eq!(lines[0], "You jump onto the teleportation trap.");
    assert!(has(&lines, "You materialize in a different location!"));
    let c = w.hero_coord();
    assert!((8..=9).contains(&c.x) && (3..=4).contains(&c.y), "{c:?}");
    assert!(w.level.traps.is_empty(), "usable once only");
}

// C: teleport.c dotele, level_tele_trap (FORCETRAP: no word of the step, and
// no Antimagic)
#[test]
fn she_triggers_a_level_teleporter() {
    let mut w = hero();
    on_a(&mut w, TrapType::LevelTeleport, false);
    act(&mut w, ActionAst::Teleport);
    assert_eq!(asks(&w), "There is a level teleporter here. Trigger it?");
    let lines = answer(&mut w, Reply::Yes);
    assert_eq!(lines[0], "You trigger a level teleport trap!");
    assert!(
        lines.iter().any(|l| l.starts_with("You feel ")),
        "{lines:?}"
    );
    assert!(w.hero.afflictions.transient.confused > 0);
}

// C: teleport.c dotele: teleportitis is too weak below level 12
#[test]
fn she_cannot_teleport_at_will_yet() {
    let mut w = hero();
    let ring = carry_spe(&mut w, K::RIN_TELEPORTATION, Buc::Uncursed, 0);
    w.setworn(Some(ring), WornMask::W_RINGL);
    let (turn, here) = (w.scheduler.turn, w.hero_coord());
    let lines = act(&mut w, ActionAst::Teleport);
    assert_eq!(lines, ["You are not able to teleport at will."]);
    assert_eq!((w.scheduler.turn, w.hero_coord()), (turn, here));
}

// C: teleport.c dotele: with no teleportitis she is told what she knows of
// the spell of teleport away
#[test]
fn she_is_told_she_cannot_cast_a_forgotten_teleport() {
    let mut w = hero();
    let lines = act(&mut w, ActionAst::Teleport);
    assert_eq!(lines, ["You don't know that spell."]);
    w.spells.spl_book.push(nethacked_sim::spell::Spell {
        sp_id: K::SPE_TELEPORT_AWAY,
        sp_lev: 6,
        sp_know: 0,
    });
    let lines = act(&mut w, ActionAst::Teleport);
    assert_eq!(lines, ["You can't cast that spell."]);
}

// C: mkobj.c mkcorpstat at <0,0>, teleport.c rloco
#[test]
fn a_corpse_of_no_place_lands_anywhere_good() {
    let mut w = hero();
    let id = w.mk_named_object(K::CORPSE, None, None, None);
    let ItemLocation::Floor(at) = w.arena.items[id].location else {
        panic!("it is on the floor");
    };
    assert!((8..=12).contains(&at.x) && (3..=7).contains(&at.y));
    assert_ne!(at, w.hero_coord(), "goodpos keeps the hero's square");
}

/// A hero with teleport control whose Fumbling runs out this turn, west of
/// an unseen trap of `typ`.
fn fumbles_before(typ: TrapType) -> SimulationWorld {
    let mut w = hero();
    let ring = carry_spe(&mut w, K::RIN_TELEPORT_CONTROL, Buc::Uncursed, 0);
    w.setworn(Some(ring), WornMask::W_RINGL);
    let fumble = w.hero_props.get_mut(Prop::Fumbling);
    (fumble.extrinsic, fumble.intrinsic) = (WornMask::W_ARMG.bits(), 1);
    w.maketrap(Coord::new_unchecked(11, 5), typ, &mut Vec::new());
    w
}

/// Whether the hero trips in the turn that the last of `replies` ends. The
/// game is saved and loaded at each question.
fn trips(mut w: SimulationWorld, action: ActionAst, replies: &[Reply]) -> bool {
    let turn = w.scheduler.turn;
    act(&mut w, action);
    for reply in replies {
        assert!(w.pending.is_some(), "{reply:?}");
        assert_eq!((w.scheduler.turn, w.multi_reason()), (turn, None));
        w = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
        answer(&mut w, reply.clone());
    }
    assert!(w.pending.is_none() && w.scheduler.turn > turn);
    let tripped = w.multi_reason() == Some("fumbling");
    // the step counts for its own turn only
    w.hero.afflictions.transient.helpless = 0;
    w.moveloop.multi_reason = None;
    w.hero_props.get_mut(Prop::Fumbling).intrinsic = 1;
    act(&mut w, ActionAst::Wait);
    assert_eq!(w.multi_reason(), None);
    tripped
}

// C: hack.c:2968, before the trap asks; allmain.c:513, before the next
// command only; timeout.c:905
#[test]
fn a_step_onto_a_trap_that_asks_is_a_move() {
    let east = ActionAst::Move(Direction::East);
    let run = ActionAst::Run(Direction::East, RunMode::Shift);
    let text = |s: &str| Reply::Text(s.into());
    let to = Reply::Position(Coord::new_unchecked(8, 3));
    let level = |action: &ActionAst, replies: &[Reply]| {
        trips(
            fumbles_before(TrapType::LevelTeleport),
            action.clone(),
            replies,
        )
    };
    for action in [&east, &run] {
        assert!(level(action, &[Reply::Quit]), "{action:?}");
        assert!(level(action, &[text("3")]), "to another level");
        assert!(level(action, &[text("down"), text("0"), Reply::No]));
        let w = fumbles_before(TrapType::Teleport);
        // a wrong kind of answer asks again
        assert!(trips(w, action.clone(), &[Reply::Yes, to.clone()]));
    }

    // a scroll that asks the same is no move
    let mut w = fumbles_before(TrapType::LevelTeleport);
    let scroll = carry_spe(&mut w, K::SCR_TELEPORTATION, Buc::Cursed, 0);
    let read = ActionAst::Read(index(&w, scroll));
    assert!(!trips(w, read, &[text("down"), Reply::Quit]));
}

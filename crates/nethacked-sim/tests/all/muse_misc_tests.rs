//! U3: a monster's other items, its cures of stoning and of sliming (C muse.c
//! `find_misc`, `use_misc`, `mloot_container`, `munstone`, `munslime`). The
//! replays of the traces come first, then the lines of C no trace reaches.

use nethacked_arena::{ActorId, ActorSex, ItemId, ItemLocation, MSpeed};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm, WornMask};
use nethacked_sim::helpless::NoMoveMsg;
use nethacked_sim::oracle::{self, CallArgs, CallOutcome, CallRet, DiffKind, Draw};
use nethacked_sim::{Buc, Coord, SimulationWorld};
use nethacked_types::{TrapRecord, TrapState, TrapType};

#[path = "support/gear.rs"]
mod gear;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/replay.rs"]
mod replay;
use gear::{give, give_worn, monster, of_species, said, tape};
use pack_hero::{carry_spe, hero, new_object};

use super::mattackm_tests::{replay_mattackm, replay_mdamagem};

/// C's `MUSE_*` of `has_misc` (muse.c:2083-2092).
const GAIN_LEVEL: i32 = 1;
const POT_INVISIBILITY: i32 = 3;
const WAN_POLYMORPH: i32 = 5;
const POT_SPEED: i32 = 6;
const WAN_SPEED_MONSTER: i32 = 7;
const BULLWHIP: i32 = 8;
const POT_POLYMORPH: i32 = 9;
const BAG: i32 = 10;

/// The functions U3 ports that were stubs.
const U3: [&str; 5] = [
    "find_misc",
    "use_misc",
    "munstone",
    "munslime",
    "mon_consume_unstone",
];

/// The Rust side of C `find_misc`: its answer, and `gm.m.misc` by `o_id`.
fn finds(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mon = a.mon.expect("find_misc's monster");
    let found = w.find_misc(mon);
    let misc = w.attack.muse.misc;
    let o_id = misc.map_or(0, |id| i64::from(w.arena.items[id].obj.o_id));
    let mut out = CallOutcome::new(CallRet::Int(found.into()), Vec::new());
    out.results.insert("misc".into(), o_id);
    out
}

/// The Rust side of C `use_misc`: `gm.m.misc` is the object the `ret` line
/// names, `has_misc` the `MUSE_*` of its kind.
fn uses(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mon = a.mon.expect("use_misc's monster");
    let o_id = a.ret_int("misc").unwrap_or(0);
    let pack = w.minvent(mon);
    let obj = pack
        .into_iter()
        .find(|&o| i64::from(w.arena.items[o].obj.o_id) == o_id);
    let has = match obj.and_then(|o| w.otyp(o)) {
        Some(K::POT_GAIN_LEVEL) => GAIN_LEVEL,
        Some(K::POT_INVISIBILITY) => POT_INVISIBILITY,
        Some(K::BULLWHIP) => BULLWHIP,
        Some(K::SACK | K::OILSKIN_SACK | K::BAG_OF_HOLDING) => BAG,
        other => panic!("use_misc of {other:?}"),
    };
    (w.attack.muse.misc, w.attack.muse.has_misc) = (obj, has);
    let mut events = Vec::new();
    let ret = w.use_misc(mon, &mut events);
    CallOutcome::new(CallRet::Int(ret.into()), events)
}

// C: muse.c find_misc
#[test]
fn every_find_misc_of_the_trace_agrees() {
    replay::replay_with("find_misc", &["muse-misc"], finds).agrees_but_for(&[]);
}

// C: muse.c use_misc, mloot_container
#[test]
fn every_use_misc_of_the_trace_agrees() {
    replay::replay_with("use_misc", &["muse-misc"], uses).agrees_but_for(&[]);
}

/// `ActorRecord.movement` is unsigned: a monster that has moved this turn and
/// loses its next one (`movement -= NORMAL_SPEED`, muse.c muse_unslime) is
/// below 0 in C and at 0 in the engine.
// F179 (M5c card Q3): C's movement is an int
pub(crate) fn unsigned_movement(d: &oracle::Diff) -> bool {
    let below = d.text.split_once(" movement: C -");
    d.kind == DiffKind::Mon && below.is_some_and(|(_, rest)| rest.ends_with(", Rust 0"))
}

// C: mhitm.c mattackm, mdamagem; muse.c munstone, munslime
#[test]
fn the_fights_against_stoning_and_slime_agree() {
    for name in ["muse-stone", "muse-slime"] {
        for r in [replay_mattackm(name), replay_mdamagem(name)] {
            println!("{name}: {}", r.summary());
            let differed = r
                .differed
                .iter()
                .filter(|c| !c.diffs.iter().all(unsigned_movement));
            assert!(
                r.calls > 0 && differed.count() == 0,
                "{name}: {}",
                r.summary()
            );
            // up to the first stub of another lane, none of U3's
            let stubs: Vec<&String> = r.entered.keys().collect();
            assert!(
                !stubs.iter().any(|s| U3.contains(&s.as_str())),
                "{name}: {stubs:?}"
            );
        }
    }
}

/// A hostile monster next to the hero, its pack empty, with many hit points.
fn neighbour(w: &mut SimulationWorld, name: &str, x: usize) -> ActorId {
    let mon = monster(w, name, x);
    let a = &mut w.arena.actors[mon];
    (a.hp, a.max_hp, a.sex) = (50, 50, Some(ActorSex::Male));
    // where it believes the hero is: C dochug's set_apparxy
    (a.mon.mux, a.mon.muy) = (10, 5);
    mon
}

/// `use_misc` of `obj` as `has`: its answer and its lines.
fn use_it(
    w: &mut SimulationWorld,
    mon: ActorId,
    obj: Option<ItemId>,
    has: i32,
) -> (i32, Vec<String>) {
    (w.attack.muse.misc, w.attack.muse.has_misc) = (obj, has);
    let mut ret = 0;
    let lines = said(w, |w, ev| ret = w.use_misc(mon, ev));
    (ret, lines)
}

/// The draws `draws` first, then the engine's own.
fn open_tape(w: &mut SimulationWorld, draws: &[(&str, i64, i64)]) {
    let draw = |&(func, arg, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    };
    w.attach_open_tape(draws.iter().map(draw).collect());
}

fn kinds(w: &SimulationWorld, mon: ActorId) -> Vec<Option<K>> {
    w.minvent(mon).into_iter().map(|id| w.otyp(id)).collect()
}

/// A sack with a dart, an arrow and a dagger in it.
fn full_sack(w: &mut SimulationWorld, mon: ActorId) -> ItemId {
    let sack = give(w, mon, K::SACK, Buc::Uncursed, 0);
    for kind in [K::DART, K::ARROW, K::DAGGER] {
        new_object(w, kind, ItemLocation::InContainer(sack), Buc::Uncursed, 0);
    }
    sack
}

// C: muse.c find_misc (muse.c:2235)
#[test]
fn a_monster_with_a_bag_draws_c_s_rn2_5_for_it() {
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    give(&mut w, gnome, K::BAG_OF_TRICKS, Buc::Uncursed, 5);
    give(&mut w, gnome, K::LARGE_BOX, Buc::Uncursed, 0);
    let sack = full_sack(&mut w, gnome);
    // the pack: sack, box, bag of tricks; the box is empty. The sack is
    // chosen, and nomore skips the rest
    tape(&mut w, &[("rn2", 5, 0)]);
    assert!(w.find_misc(gnome));
    assert_eq!(w.tape_left(), 0);
    assert_eq!(
        (w.attack.muse.misc, w.attack.muse.has_misc),
        (Some(sack), BAG)
    );
    // a draw of 1 to 4 for the sack; the box's draw; none for the bag of tricks
    tape(&mut w, &[("rn2", 5, 3), ("rn2", 5, 0)]);
    assert!(!w.find_misc(gnome));
    assert_eq!(w.tape_left(), 0);
}

// C: allmain.c moveloop_core; muse.c find_misc (muse.c:2235)
#[test]
fn the_items_traces_agree_at_the_bag_draw() {
    for name in ["items-search", "items-meat-cube", "death-belongings"] {
        let r = oracle::replay_turns(&oracle::load(name));
        println!("{name}: {} agree, then {:?}", r.agreed, r.difference);
        let at_the_bag = r
            .difference
            .as_ref()
            .is_some_and(|d| d.kind == DiffKind::Draw && d.text.contains("find_misc"));
        assert!(!at_the_bag, "{name}: {:?}", r.difference);
    }
}

// C: muse.c find_misc (nomore, muse.c:2151)
#[test]
fn find_misc_keeps_the_last_viable_item_and_nomore_skips_the_rest() {
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    let speed = give(&mut w, gnome, K::POT_SPEED, Buc::Uncursed, 0);
    give(&mut w, gnome, K::POT_GAIN_LEVEL, Buc::Uncursed, 0);
    // gain level first, speed last: the last one wins
    assert!(w.find_misc(gnome));
    assert_eq!(
        (w.attack.muse.misc, w.attack.muse.has_misc),
        (Some(speed), POT_SPEED)
    );
    // a second potion of speed, then a sack: nomore skips both, no draw
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    full_sack(&mut w, gnome);
    give(&mut w, gnome, K::POT_SPEED, Buc::Uncursed, 0);
    let first = give(&mut w, gnome, K::POT_SPEED, Buc::Uncursed, 0);
    tape(&mut w, &[]);
    assert!(w.find_misc(gnome));
    assert_eq!(w.attack.muse.misc, Some(first));
    assert_eq!(w.tape_left(), 0);
}

/// C mquaffmsg's line for a gnome in view (muse.c:293-297).
fn drinks(line: &str) -> bool {
    line.starts_with("The gnome drinks a") && line.ends_with(" potion!")
}

// C: muse.c use_misc (MUSE_POT_GAIN_LEVEL)
#[test]
fn a_gain_level_potion_is_drunk_and_a_cursed_one_lifts_the_monster_up() {
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    let potion = give(&mut w, gnome, K::POT_GAIN_LEVEL, Buc::Uncursed, 0);
    let level = w.arena.actors[gnome].level;
    let (ret, lines) = use_it(&mut w, gnome, Some(potion), GAIN_LEVEL);
    assert!(ret == 1 || ret == 2);
    // mquaffmsg first (muse.c:2402)
    assert!(drinks(&lines[0]), "{lines:?}");
    assert_eq!(lines[1], "The gnome seems more experienced.");
    assert!(w.arena.actors[gnome].level > level);
    assert!(kinds(&w, gnome).is_empty());
    // on the first level of the Dungeons a cursed one cannot lift it
    let cursed = give(&mut w, gnome, K::POT_GAIN_LEVEL, Buc::Cursed, 0);
    let (ret, lines) = use_it(&mut w, gnome, Some(cursed), GAIN_LEVEL);
    // the first was made known (muse.c:2434-2435)
    let expected = [
        "The gnome drinks a potion of gain level!",
        "The gnome looks uneasy.",
    ];
    assert_eq!((ret, lines), (2, expected.map(String::from).to_vec()));
    // deeper it rises through the ceiling
    w.depth = 3;
    let cursed = give(&mut w, gnome, K::POT_GAIN_LEVEL, Buc::Cursed, 0);
    let (ret, lines) = use_it(&mut w, gnome, Some(cursed), GAIN_LEVEL);
    assert_eq!(ret, 2);
    assert_eq!(lines[1], "The gnome rises up, through the ceiling!");
    assert!(w
        .arena
        .items
        .get(cursed)
        .is_none_or(|p| p.location != ItemLocation::CarriedBy(gnome)));
}

// C: muse.c use_misc (MUSE_POT_INVISIBILITY), you_aggravate
#[test]
fn an_invisible_monster_quaffs_and_a_cursed_potion_aggravates_the_hero() {
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    let potion = give(&mut w, gnome, K::POT_INVISIBILITY, Buc::Uncursed, 0);
    let (ret, lines) = use_it(&mut w, gnome, Some(potion), POT_INVISIBILITY);
    assert_eq!((ret, drinks(&lines[0])), (2, true));
    assert_eq!(lines[1..], ["Suddenly you cannot see the gnome."]);
    assert!(w.arena.actors[gnome].mon.minvis);
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    let cursed = give(&mut w, gnome, K::POT_INVISIBILITY, Buc::Cursed, 0);
    let (_, lines) = use_it(&mut w, gnome, Some(cursed), POT_INVISIBILITY);
    assert!(drinks(&lines[0]), "{lines:?}");
    let expected = [
        "The gnome briefly seems to be transparent.",
        "For some reason, the gnome's presence is known to you.",
        "You feel aggravated at the gnome.",
    ];
    assert_eq!(lines[1..], expected);
    assert!(!w.arena.actors[gnome].mon.minvis);
}

// C: muse.c:2644-2646 you_aggravate: an unconscious hero comes round next
// turn, with its nomovemsg
#[test]
fn a_cursed_potion_of_invisibility_jolts_a_sleeper_awake() {
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    w.hero.afflictions.transient.helpless = 20;
    w.moveloop.usleep = 1;
    let cursed = give(&mut w, gnome, K::POT_INVISIBILITY, Buc::Cursed, 0);
    let (_, lines) = use_it(&mut w, gnome, Some(cursed), POT_INVISIBILITY);
    let dreamed = "You dream that you feel aggravated at the gnome.";
    assert_eq!(lines.last().map(String::as_str), Some(dreamed));
    assert_eq!(w.hero.afflictions.transient.helpless, 1);
    assert_eq!(w.moveloop.nomovemsg, Some(NoMoveMsg::Aggravated));
}

// C: muse.c use_misc (MUSE_WAN_SPEED_MONSTER, MUSE_POT_SPEED)
#[test]
fn a_monster_zaps_speed_on_itself() {
    for (kind, has) in [
        (K::WAN_SPEED_MONSTER, WAN_SPEED_MONSTER),
        (K::POT_SPEED, POT_SPEED),
    ] {
        let mut w = hero();
        let gnome = neighbour(&mut w, "gnome", 11);
        let obj = give(&mut w, gnome, kind, Buc::Uncursed, 4);
        let (ret, lines) = use_it(&mut w, gnome, Some(obj), has);
        assert_eq!(ret, 2);
        // mzapwand's line (muse.c:182-185), or mquaffmsg's
        let used = match kind == K::POT_SPEED {
            true => drinks(&lines[0]),
            false => lines[0].starts_with("The gnome zaps himself with a "),
        };
        assert!(used, "{lines:?}");
        assert_eq!(lines[1..], ["The gnome is suddenly moving faster."]);
        assert_eq!(w.arena.actors[gnome].mon.mspeed, MSpeed::Fast);
        // the potion is drunk, the wand stays
        assert_eq!(kinds(&w, gnome).is_empty(), kind == K::POT_SPEED);
    }
}

fn species(w: &SimulationWorld, mon: ActorId) -> Option<Pm> {
    let m = &w.arena.actors[mon];
    w.ruleset.monster_for_actor(m).and_then(|d| d.id)
}

// C: muse.c use_misc (MUSE_WAN_POLYMORPH, MUSE_POT_POLYMORPH, MUSE_POLY_TRAP),
// muse_newcham_mon
#[test]
fn a_monster_polymorphs_by_wand_potion_and_trap() {
    // a wearer of gray dragon scales turns into a gray dragon
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    let wand = give(&mut w, gnome, K::WAN_POLYMORPH, Buc::Uncursed, 4);
    give_worn(
        &mut w,
        gnome,
        K::GRAY_DRAGON_SCALES,
        Buc::Uncursed,
        0,
        WornMask::W_ARM,
    );
    assert_eq!(use_it(&mut w, gnome, Some(wand), WAN_POLYMORPH).0, 2);
    assert_eq!(species(&w, gnome), Some(Pm::GRAY_DRAGON));
    // the potion is drunk first
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    let potion = give(&mut w, gnome, K::POT_POLYMORPH, Buc::Uncursed, 0);
    let (ret, lines) = use_it(&mut w, gnome, Some(potion), POT_POLYMORPH);
    assert_eq!((ret, drinks(&lines[0])), (2, true));
    assert_eq!(lines[1], "The gnome suddenly mutates!");
    assert!(w
        .arena
        .items
        .get(potion)
        .is_none_or(|p| p.location != ItemLocation::CarriedBy(gnome)));
    // a trap next to it: find_misc chooses it, use_misc jumps onto it
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    let at = Coord::new_unchecked(11, 4);
    let trap = TrapRecord {
        id: 1,
        trap_type: TrapType::Polymorph,
        state: TrapState::Hidden,
        coord: at,
    };
    w.level.traps.insert(at, trap);
    assert!(w.find_misc(gnome));
    let has = w.attack.muse.has_misc;
    let (ret, lines) = use_it(&mut w, gnome, None, has);
    assert_eq!(
        (ret, &lines[0][..]),
        (2, "The gnome deliberately jumps onto a polymorph trap!")
    );
    assert_eq!(w.arena.actors[gnome].coord, at);
}

// C: muse.c mloot_container
#[test]
fn a_monster_loots_a_bag_in_c_s_order_of_draws() {
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 11);
    let sack = full_sack(&mut w, gnome);
    let inside = w.arena.items_in_container(sack);
    // two things: the third of three, then the first of two; an unknown
    // sack is a "bag"
    let draws = [
        ("rn2", 10, 5),
        ("rn2", 4, 1),
        ("rn2", 3, 2),
        ("rn2", 3, 1),
        ("rn2", 2, 0),
    ];
    tape(&mut w, &draws);
    let (ret, lines) = use_it(&mut w, gnome, Some(sack), BAG);
    assert_eq!((ret, w.tape_left()), (2, 0));
    let carried = |id| w.arena.items[id].location == ItemLocation::CarriedBy(gnome);
    assert!(carried(inside[2]) && carried(inside[0]) && !carried(inside[1]));
    assert_eq!(lines.len(), 2);
    assert!(
        lines[0].starts_with("The gnome removes ") && lines[0].ends_with(" from a bag."),
        "{lines:?}"
    );
    assert!(lines[1].starts_with("He removes "), "{lines:?}");
    // from afar it rummages, once (Norep)
    let mut w = hero();
    let gnome = neighbour(&mut w, "gnome", 12);
    let sack = full_sack(&mut w, gnome);
    let draws = [
        ("rn2", 10, 5),
        ("rn2", 4, 1),
        ("rn2", 3, 0),
        ("rn2", 3, 1),
        ("rn2", 2, 0),
    ];
    tape(&mut w, &draws);
    let (_, lines) = use_it(&mut w, gnome, Some(sack), BAG);
    assert_eq!(lines, ["The gnome rummages through a bag."]);
}

/// A dwarf with a bullwhip next to the hero, who wields a dagger.
fn whip_fight(w: &mut SimulationWorld) -> (ActorId, ItemId, ItemId) {
    let dwarf = neighbour(w, "dwarf", 11);
    let whip = give_worn(w, dwarf, K::BULLWHIP, Buc::Uncursed, 0, WornMask::W_WEP);
    let dagger = carry_spe(w, K::DAGGER, Buc::Uncursed, 0);
    w.set_uwep(Some(dagger));
    (dwarf, whip, dagger)
}

// C: muse.c use_misc (MUSE_BULLWHIP)
#[test]
fn a_bullwhip_takes_the_weapon_to_each_of_four_places() {
    let first = [
        "The dwarf flicks a bullwhip towards your hand!",
        "The bullwhip wraps around the dagger you're wielding!",
    ];
    let last = [
        "The whip slips free.",
        "The dwarf yanks the dagger from your hand!",
        "The dwarf yanks the dagger to the floor!",
        "The dwarf snatches the dagger!",
    ];
    for (where_to, line) in last.iter().enumerate() {
        let mut w = hero();
        let (dwarf, whip, dagger) = whip_fight(&mut w);
        tape(&mut w, &[("rn2", 4, where_to as i64)]);
        let (ret, lines) = use_it(&mut w, dwarf, Some(whip), BULLWHIP);
        assert_eq!((ret, w.tape_left()), (1, 0));
        assert_eq!(lines, [first[0], first[1], line]);
        let at = w.arena.items[dagger].location.clone();
        let expected = match where_to {
            0 => ItemLocation::CarriedBy(w.player_id),
            1 => ItemLocation::Floor(Coord::new_unchecked(11, 5)),
            2 => ItemLocation::Floor(Coord::new_unchecked(10, 5)),
            _ => ItemLocation::CarriedBy(dwarf),
        };
        assert_eq!(at, expected);
        assert_eq!(w.uwep().is_some(), where_to == 0);
    }
}

// C: muse.c use_misc (MUSE_BULLWHIP, muse.c:2559 and :2580)
#[test]
fn a_welded_weapon_makes_the_whip_slip_free() {
    // C's welded branch is not reached: a welded weapon cannot be let go, so
    // the whip goes for the second weapon, and with none it does nothing
    let mut w = hero();
    let (dwarf, whip, dagger) = whip_fight(&mut w);
    w.arena.items[dagger].buc = Buc::Cursed;
    tape(&mut w, &[("rn2", 4, 3)]);
    let (ret, lines) = use_it(&mut w, dwarf, Some(whip), BULLWHIP);
    assert_eq!((ret, lines, w.uwep()), (0, vec![], Some(dagger)));
    let spare = carry_spe(&mut w, K::KNIFE, Buc::Uncursed, 0);
    w.setworn(Some(spare), WornMask::W_SWAPWEP);
    tape(&mut w, &[("rn2", 4, 3)]);
    let (ret, lines) = use_it(&mut w, dwarf, Some(whip), BULLWHIP);
    assert_eq!(
        (ret, lines.last().map(String::as_str)),
        (1, Some("The dwarf snatches the knife!"))
    );
    assert_eq!(w.uwep(), Some(dagger));
}

fn lizard(w: &mut SimulationWorld, mon: ActorId) -> ItemId {
    let corpse = give(w, mon, K::CORPSE, Buc::Uncursed, 0);
    of_species(w, corpse, "LIZARD");
    corpse
}

// C: muse.c munstone, mon_consume_unstone
#[test]
fn a_monster_eats_a_lizard_to_cure_stoning_and_steadies_itself() {
    let mut w = hero();
    let lord = neighbour(&mut w, "gnome lord", 11);
    lizard(&mut w, lord);
    w.arena.actors[lord].mon.mconf = true;
    let mut cured = false;
    let lines = said(&mut w, |w, ev| cured = w.munstone(lord, false, ev));
    assert!(cured);
    let expected = [
        "The gnome lord is slowing down.",
        "The gnome lord eats a lizard corpse.",
        "The gnome lord seems limber!",
        "The gnome lord seems steadier now.",
    ];
    assert_eq!(lines, expected);
    assert!(!w.arena.actors[lord].mon.mconf && kinds(&w, lord).is_empty());
}

// C: muse.c mon_consume_unstone (muse.c:2942-2953)
#[test]
fn acid_cures_stoning_and_the_stomach_pays_rnd_15() {
    let mut w = hero();
    let lord = neighbour(&mut w, "gnome lord", 11);
    give(&mut w, lord, K::POT_ACID, Buc::Uncursed, 0);
    tape(&mut w, &[("rnd", 15, 7)]);
    let lines = said(&mut w, |w, ev| assert!(w.munstone(lord, false, ev)));
    assert_eq!((w.tape_left(), w.arena.actors[lord].hp), (0, 43));
    assert!(lines[1].starts_with("The gnome lord quaffs "));
    assert_eq!(
        lines[2..],
        [
            "The gnome lord has a very bad case of stomach acid.",
            "The gnome lord seems limber!"
        ]
    );
    // with 7 hit points or fewer it dies, seen or not: "It" when unseen
    gear::blind_hero(&mut w);
    w.arena.actors[lord].hp = 7;
    give(&mut w, lord, K::POT_ACID, Buc::Uncursed, 0);
    open_tape(&mut w, &[("rnd", 15, 7)]);
    let lines = said(&mut w, |w, ev| assert!(w.munstone(lord, false, ev)));
    assert_eq!(lines.last().map(String::as_str), Some("It dies!"));
}

// C: muse.c mon_consume_unstone (muse.c:2970-2975); dogmove.c dog_nutrition
#[test]
fn a_tame_monster_s_hunger_grows_by_the_corpse() {
    use nethacked_data::monsters::MonsterSize as Z;
    let mut w = hero();
    let kitten = neighbour(&mut w, "kitten", 11);
    w.newedog(kitten);
    w.initedog(kitten, true);
    lizard(&mut w, kitten);
    w.arena.actors[kitten].mon.edog.as_mut().unwrap().hungrytime = 0;
    w.arena.actors[kitten].mon.mconf = true;
    let said_moves = w.scheduler.turn as i64;
    said(&mut w, |w, ev| assert!(w.munstone(kitten, false, ev)));
    // C dog_nutrition: the corpse's nutrition by the eater's size
    let factor = match w.ruleset.monster("kitten").unwrap().size {
        Z::Tiny => 8,
        Z::Small => 6,
        Z::Medium => 5,
        Z::Large => 4,
        Z::Huge => 3,
        Z::Gigantic => 2,
    };
    let nutrit = i64::from(w.ruleset.monster("lizard").unwrap().corpse_nutrition) * factor;
    let edog = w.arena.actors[kitten].mon.edog.as_ref().unwrap();
    assert_eq!(edog.hungrytime, said_moves + nutrit);
    assert!(!w.arena.actors[kitten].mon.mconf);
}

/// `munslime` of a gnome lord two squares from the hero, with `kind`: its
/// answer and its lines.
fn unslime_with(kind: Option<K>, spe: i8) -> (bool, Vec<String>, SimulationWorld, ActorId) {
    let mut w = hero();
    let lord = neighbour(&mut w, "gnome lord", 12);
    if let Some(kind) = kind {
        give(&mut w, lord, kind, Buc::Uncursed, spe);
    }
    let mut cured = false;
    let lines = said(&mut w, |w, ev| cured = w.munslime(lord, false, ev));
    (cured, lines, w, lord)
}

// C: muse.c munslime, muse_unslime, cures_sliming
#[test]
fn a_monster_burns_away_slime_with_each_cure() {
    let away = "The gnome lord's slime is burned away!";
    for kind in [K::SCR_FIRE, K::POT_OIL, K::WAN_FIRE, K::FIRE_HORN] {
        let (cured, lines, w, lord) = unslime_with(Some(kind), 4);
        assert!(cured, "{kind:?}");
        assert_eq!(lines[0], "The gnome lord starts turning green.");
        assert!(lines.iter().any(|l| l == away), "{kind:?}: {lines:?}");
        let spent = !matches!(kind, K::WAN_FIRE | K::FIRE_HORN);
        assert_eq!(kinds(&w, lord).is_empty(), spent, "{kind:?}");
    }
    // the oil's d(3,4) is said but not taken off (C's quirk)
    let mut w = hero();
    let lord = neighbour(&mut w, "gnome lord", 12);
    give(&mut w, lord, K::POT_OIL, Buc::Uncursed, 0);
    // makeknown(POT_OIL) exercises wisdom before the dice
    let draw = |func: &str, args: Vec<i64>, result| Draw {
        func: func.into(),
        args,
        result,
        site: String::new(),
    };
    w.attach_tape(vec![draw("rn2", vec![19], 0), draw("d", vec![3, 4], 7)]);
    let lines = said(&mut w, |w, ev| assert!(w.munslime(lord, false, ev)));
    assert!(lines
        .iter()
        .any(|l| l.starts_with("The gnome lord is burned")));
    assert_eq!((w.tape_left(), w.arena.actors[lord].hp), (0, 50));
    // a hell hound pup breathes fire on itself
    let mut w = hero();
    let pup = neighbour(&mut w, "hell hound pup", 12);
    open_tape(&mut w, &[("rn2", 3, 0), ("rn2", 10, 0)]);
    let lines = said(&mut w, |w, ev| assert!(w.munslime(pup, false, ev)));
    assert!(
        lines
            .iter()
            .any(|l| l == "The hell hound pup's slime is burned away!"),
        "{lines:?}"
    );
    assert_eq!(w.arena.actors[pup].mspec_used, 5);
}

// C: muse.c muse_unslime (muse.c:3152-3159)
#[test]
fn a_confused_monster_wastes_a_scroll_of_fire() {
    let mut w = hero();
    let lord = neighbour(&mut w, "gnome lord", 12);
    give(&mut w, lord, K::SCR_FIRE, Buc::Uncursed, 0);
    w.arena.actors[lord].mon.mconf = true;
    let mut cured = true;
    let lines = said(&mut w, |w, ev| cured = w.munslime(lord, false, ev));
    assert!(!cured);
    let label = w.oc_descr(K::SCR_FIRE).unwrap();
    assert_eq!(
        lines,
        [
            "The gnome lord starts turning green.",
            &format!("The gnome lord reads a scroll labeled {label}!"),
            "Being confused, the gnome lord mispronounces the magic words...",
            "Oh, what a pretty fire!"
        ]
    );
    assert!(kinds(&w, lord).is_empty());
}

// C: muse.c munslime (muse.c:3068-3096)
#[test]
fn munslime_shuffles_the_squares_as_c_does() {
    // round (11, 5): (10, 4), (10, 6), (11, 4), (11, 6), (12, 4), (12, 5),
    // (12, 6); the hero stands on (10, 5)
    for draws in [vec![("rn2", 7, 6)], vec![("rn2", 7, 0), ("rn2", 6, 5)]] {
        let mut w = hero();
        let lord = neighbour(&mut w, "gnome lord", 11);
        let at = Coord::new_unchecked(12, 6);
        let trap = TrapRecord {
            id: 1,
            trap_type: TrapType::Fire,
            state: TrapState::Hidden,
            coord: at,
        };
        w.level.traps.insert(at, trap);
        tape(&mut w, &draws);
        let lines = said(&mut w, |w, ev| assert!(w.munslime(lord, false, ev)));
        assert_eq!(w.tape_left(), 0);
        assert_eq!(w.arena.actors[lord].coord, at);
        assert_eq!(lines[1], "The gnome lord moves onto a fire trap!");
    }
}

// C: uhitm.c do_stone_mon; mhitm.c mhitm_ad_slim; muse.c munstone, munslime
#[test]
fn do_stone_mon_and_the_slime_branch_are_complete() {
    let mut w = hero();
    let lord = neighbour(&mut w, "gnome lord", 11);
    lizard(&mut w, lord);
    let other = neighbour(&mut w, "gnome lord", 12);
    give(&mut w, other, K::SCR_FIRE, Buc::Uncursed, 0);
    w.take_entered_stubs();
    said(&mut w, |w, ev| {
        assert!(w.munstone(lord, false, ev));
        assert!(w.munslime(other, false, ev));
    });
    let entered = w.take_entered_stubs();
    assert!(
        !entered.iter().any(|s| *s == "munstone" || *s == "munslime"),
        "{entered:?}"
    );
}

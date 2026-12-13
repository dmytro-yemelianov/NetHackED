//! Throwing and firing as C's `dothrow.c`: `t` with its count prefix and
//! the volley, `f` with fire-assist, ammunition by hand, the boomerang,
//! throwing up, and welded weapons, through `step_player_action`. Replays
//! `throw-daggers`, `fire-arrows` and `throw-up`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{
    create_item_record, create_monster_record, CharacterConfig, ItemKindId as K, MonsterSpeciesId,
    RoleId, WornMask,
};
use nethacked_sim::oracle::{self, Trace};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, Locale, Skill, SkillLevel, Tile};

#[path = "support/aim.rs"]
mod aim;

const HERE: Coord = Coord::new_unchecked(10, 5);
const EAST: Coord = Coord::new_unchecked(11, 5);

/// A new hero of `role` at (10,5), alone, with nothing carried, St and Dx
/// 10 and 5000 HP, in a lit room from (5,1) to (20,9) walled by stone.
fn hero(role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    // Freed last-first, so new items take the slots (and letters) in order.
    let mut gone: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    gone.reverse();
    for id in gone {
        w.arena.destroy_item(id);
    }
    for x in 4..=21 {
        for y in 0..=10 {
            let room = (5..=20).contains(&x) && (1..=9).contains(&y);
            let tile = if room { Tile::Room } else { Tile::Stone };
            w.level.set_tile(Coord::new_unchecked(x, y), tile);
        }
    }
    w.arena.actors[pid].coord = HERE;
    (w.progress.attr_base[0], w.progress.attr_max[0]) = (10, 10);
    (w.progress.attr_base[3], w.progress.attr_max[3]) = (10, 10);
    let p = &mut w.arena.actors[pid];
    (p.hp, p.max_hp) = (5000, 5000);
    w.hero.base_hp = 5000;
    w.hero.base_max_hp = 5000;
    w.player_luck = 0;
    w
}

/// Carries a new `kind` with `buc`, `spe` and `quan`.
fn carry(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8, quan: u32) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = create_item_record(kind, at, buc);
    item.enchantment = spe;
    item.weight = item.weight / item.quantity.max(1) * quan;
    item.quantity = quan;
    w.arena.spawn_item(item)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// Runs `action`: its lines, and whether it took time.
fn act(w: &mut SimulationWorld, action: ActionAst) -> (Vec<String>, bool) {
    let turn = (w.scheduler.turn, w.scheduler.hero_energy);
    let events = w.step_player_action(action);
    let took = (w.scheduler.turn, w.scheduler.hero_energy) != turn;
    (lines(&events), took)
}

/// `t` of the carried `id` toward `dir`, capped at `limit`.
fn throw(
    w: &mut SimulationWorld,
    id: ItemId,
    limit: Option<u32>,
    dir: Direction,
) -> (Vec<String>, bool) {
    let item = index(w, id);
    let action = ActionAst::Throw {
        item,
        count: None,
        shotlimit: limit,
        dir: Some(dir),
    };
    act(w, action)
}

/// A `species` east of the hero that never moves, with `ac` and `hp`.
fn target(w: &mut SimulationWorld, species: MonsterSpeciesId, ac: i32, hp: u32) -> ActorId {
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let mut mon = create_monster_record(species, EAST, &mut rng);
    (mon.speed, mon.hp, mon.max_hp) = (0, hp, hp);
    let id = w.arena.spawn_actor(mon);
    aim::aim_at(w, id, ac);
    id
}

fn set_skill(w: &mut SimulationWorld, skill: Skill, level: SkillLevel) {
    w.hero.skills.skills.insert(skill, level);
}

/// The quantity of `kind` carried, and on the floor at each square.
fn count(w: &SimulationWorld, kind: K) -> (u32, Vec<(Coord, u32)>) {
    let mut carried = 0;
    let mut floor = Vec::new();
    for (_, item) in w.arena.items.iter() {
        if item.name != create_item_record(kind, ItemLocation::Limbo, Buc::Uncursed).name {
            continue;
        }
        match item.location {
            ItemLocation::CarriedBy(p) if p == w.player_id => carried += item.quantity,
            ItemLocation::Floor(at) => floor.push((at, item.quantity)),
            _ => {}
        }
    }
    floor.sort_by_key(|(at, _)| (at.x, at.y));
    (carried, floor)
}

#[test]
fn daggers_multishot_split_the_stack() {
    let mut w = hero(RoleId::Rogue);
    set_skill(&mut w, Skill::Dagger, SkillLevel::Basic);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    target(&mut w, MonsterSpeciesId::STRAW_GOLEM, 10, 500);
    // Every draw is 1 % x: the Rogue's volley of 1 + 1 is rnd(2) = 2.
    w.attach_raw(vec![1; 4096]);
    let (said, took) = throw(&mut w, daggers, None, Direction::East);
    w.attach_raw(Vec::new());
    assert_eq!(
        said,
        [
            "You throw 2 daggers.",
            "The 1st dagger hits the straw golem.",
            "The 2nd dagger hits the straw golem.",
        ]
    );
    assert!(took);
    // Two split off one by one and lie under the golem, one stack again (C
    // stackobj); none is lost.
    assert_eq!(count(&w, K::DAGGER), (3, vec![(EAST, 2)]));
    assert_eq!(w.arena.items[daggers].quantity, 3);
}

#[test]
fn count_prefix_caps_the_volley() {
    // An Expert Rogue's volley is up to 4; rnd(4) = 4 here.
    let mut w = hero(RoleId::Rogue);
    set_skill(&mut w, Skill::Dagger, SkillLevel::Expert);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 2);
    w.attach_raw(vec![3; 4096]);
    let (said, took) = throw(&mut w, daggers, Some(10), Direction::East);
    w.attach_raw(Vec::new());
    // The stack caps a prefix larger than it.
    assert_eq!(said, ["You throw 2 daggers."]);
    assert!(took);
    let (carried, floor) = count(&w, K::DAGGER);
    assert_eq!(carried, 0);
    assert_eq!(floor.iter().map(|(_, q)| q).sum::<u32>(), 2);
    // The prefix caps the volley, and a volley of 1 is singular.
    let mut w = hero(RoleId::Rogue);
    set_skill(&mut w, Skill::Dagger, SkillLevel::Expert);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    w.attach_raw(vec![3; 4096]);
    let (said, _) = throw(&mut w, daggers, Some(1), Direction::East);
    w.attach_raw(Vec::new());
    assert_eq!(said, ["You throw 1 dagger."]);
    assert_eq!(count(&w, K::DAGGER).0, 4);
}

/// `t` with getobj's `count` of the carried `id` (C getobj's split).
fn throw_part(
    w: &mut SimulationWorld,
    id: ItemId,
    count: u32,
    limit: Option<u32>,
    dir: Option<Direction>,
) -> (Vec<String>, bool) {
    let item = index(w, id);
    let action = ActionAst::Throw {
        item,
        count: Some(count),
        shotlimit: limit,
        dir,
    };
    act(w, action)
}

// C: invent.c getobj (split_otmp, :2075-2084); dothrow.c throw_obj
// (unsplit_stack, :278-292); mkobj.c splitobj, unsplitobj
#[test]
fn a_counted_throw_splits_first_and_unsplits_what_is_left() {
    // An Expert Rogue's volley of the whole stack is rnd(4) = 4 here; one
    // split off is a stack of one, so no volley is rolled and nothing said
    // (dothrow.c:163 obj->quan > 1, :243 shotlimit 0).
    let mut w = hero(RoleId::Rogue);
    set_skill(&mut w, Skill::Dagger, SkillLevel::Expert);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    let weight = w.arena.items[daggers].weight;
    w.attach_raw(vec![3; 4096]);
    let (said, took) = throw_part(&mut w, daggers, 1, None, Some(Direction::East));
    w.attach_raw(Vec::new());
    assert!(said.is_empty(), "{said:?}");
    assert!(took);
    assert_eq!(count(&w, K::DAGGER).0, 4);
    assert_eq!(w.arena.items_carried_by(w.player_id), [daggers]);

    // Three split off and a prefix of 2: "You throw 2 daggers." (C
    // dothrow.c:245 "You %s %d %s."), and the third goes back into the
    // stack it came from, not into a slot of its own.
    let mut w = hero(RoleId::Rogue);
    set_skill(&mut w, Skill::Dagger, SkillLevel::Expert);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    w.attach_raw(vec![3; 4096]);
    let (said, _) = throw_part(&mut w, daggers, 3, Some(2), Some(Direction::East));
    w.attach_raw(Vec::new());
    assert_eq!(said, ["You throw 2 daggers."]);
    assert_eq!(w.arena.items_carried_by(w.player_id), [daggers]);
    assert_eq!(w.arena.items[daggers].quantity, 3);

    // The direction cancelled: the split is undone, and its o_id draw
    // (mkobj.c:521 rnd(2)) stays drawn, as in C. No time passes.
    let mut w = hero(RoleId::Rogue);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    let nextoid = oracle::Draw {
        func: "rnd".into(),
        args: vec![2],
        result: 1,
        site: "next_ident mkobj.c:521".into(),
    };
    w.attach_tape(vec![nextoid.clone()]);
    let (said, took) = throw_part(&mut w, daggers, 1, None, None);
    assert_eq!(w.tape_left(), 0, "getobj's split drew its o_id");
    assert!(said.is_empty() && !took, "{said:?}");
    assert_eq!(w.arena.items_carried_by(w.player_id), [daggers]);
    let stack = &w.arena.items[daggers];
    assert_eq!((stack.quantity, stack.weight), (5, weight));

    // The hero's own spot refuses (dothrow.c:134), and the split is undone.
    w.attach_tape(vec![nextoid]);
    let (said, took) = throw_part(&mut w, daggers, 1, None, Some(Direction::None));
    assert_eq!(said, ["You cannot throw an object at yourself."]);
    assert!(!took);
    assert_eq!(w.arena.items_carried_by(w.player_id), [daggers]);
    assert_eq!(w.arena.items[daggers].quantity, 5);
}

#[test]
fn throw_wielded_unwields_without_asking() {
    let mut w = hero(RoleId::Valkyrie);
    let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    w.set_uwep(Some(dagger));
    let (said, took) = throw(&mut w, dagger, None, Direction::East);
    assert!(said.is_empty(), "{said:?}");
    assert!(took);
    assert_eq!(w.uwep(), None);
    // St 10: range 10/2 - 10/40 = 5 squares east.
    let at = Coord::new_unchecked(15, 5);
    assert_eq!(w.arena.items[dagger].location, ItemLocation::Floor(at));
}

#[test]
fn throw_welded_refused() {
    for (kind, hands) in [(K::TWO_HANDED_SWORD, "hands"), (K::LONG_SWORD, "hand")] {
        let mut w = hero(RoleId::Valkyrie);
        let sword = carry(&mut w, kind, Buc::Cursed, 0, 1);
        w.set_uwep(Some(sword));
        let (said, took) = throw(&mut w, sword, None, Direction::East);
        let line = format!("You cannot throw something welded to your {hands}.");
        assert_eq!(said, [line]);
        assert!(!took);
        assert_eq!(w.uwep(), Some(sword));
        assert_eq!(
            w.arena.items[sword].location,
            ItemLocation::CarriedBy(w.player_id)
        );
    }
}

/// One arrow thrown east at a golem of AC 5 with every draw `v % x`, with
/// a wielded bow when `bow`: the lines, and where the arrow lies.
fn arrow_at_golem(v: u64, bow: bool, golem: bool) -> (Vec<String>, Option<Coord>) {
    let mut w = hero(RoleId::Valkyrie);
    (w.progress.attr_base[0], w.progress.attr_max[0]) = (18, 18);
    set_skill(&mut w, Skill::Bow, SkillLevel::Basic);
    if bow {
        let bow = carry(&mut w, K::BOW, Buc::Uncursed, 0, 1);
        w.set_uwep(Some(bow));
    }
    let arrows = carry(&mut w, K::ARROW, Buc::Uncursed, 0, 5);
    if golem {
        target(&mut w, MonsterSpeciesId::STRAW_GOLEM, 5, 500);
    }
    w.attach_raw(vec![v; 4096]);
    let (said, _) = throw(&mut w, arrows, None, Direction::East);
    w.attach_raw(Vec::new());
    let at = w.arena.items.iter().find_map(|(_, i)| match i.location {
        ItemLocation::Floor(at) if i.name == w.arena.items[arrows].name => Some(at),
        _ => None,
    });
    (said, at)
}

#[test]
fn arrows_without_a_bow_are_thrown_by_hand() {
    let by_hand = "You aren't wielding a bow, so you throw your arrow by hand.";
    // Half range: St 18 gives 9, halved to 4; a bow gives 9 + 1.
    let (said, at) = arrow_at_golem(1, false, false);
    assert_eq!(said, [by_hand]);
    assert_eq!(at, Some(Coord::new_unchecked(14, 5)));
    let (said, at) = arrow_at_golem(1, true, false);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(at, Some(Coord::new_unchecked(20, 5)));
    // One arrow, -4 to hit: to-hit 4 by hand (8 with the bow) against
    // rnd(20) = 5. The bow's hit does rnd(6) = 5; by hand an arrow is no
    // weapon (uhitm.c:1076): rnd(2) = 2, and St 18's +2, which a launched
    // arrow does not get.
    let (said, _) = arrow_at_golem(4, false, true);
    assert_eq!(said, [by_hand, "The arrow misses the straw golem."]);
    let (said, _) = arrow_at_golem(4, true, true);
    assert_eq!(said, ["The arrow hits the straw golem!"]);
    let (said, _) = arrow_at_golem(3, false, true);
    assert_eq!(said, [by_hand, "The arrow hits the straw golem."]);
}

#[test]
fn fire_wields_a_carried_bow() {
    let mut w = hero(RoleId::Valkyrie);
    let sword = carry(&mut w, K::LONG_SWORD, Buc::Uncursed, 0, 1);
    let bow = carry(&mut w, K::BOW, Buc::Uncursed, 0, 1);
    let arrows = carry(&mut w, K::ARROW, Buc::Uncursed, 0, 5);
    w.set_uwep(Some(sword));
    w.set_uquiver(Some(arrows));
    // C queues `x`, `w` of the bow and `f`; the first `f` takes no time.
    let plan = w.fireassist(Direction::East).expect("a plan");
    let bow_at = index(&w, bow);
    let expected = [
        ActionAst::Swap,
        ActionAst::Wield(bow_at),
        ActionAst::Fire(Direction::East),
    ];
    assert_eq!(plan, expected);
    let (said, took) = act(&mut w, ActionAst::Fire(Direction::East));
    assert_eq!((said.len(), took), (0, false));
    w.attach_raw(vec![1; 4096]);
    for step in plan {
        act(&mut w, step);
    }
    w.attach_raw(Vec::new());
    assert_eq!((w.uwep(), w.uswapwep()), (Some(bow), Some(sword)));
    assert_eq!(w.arena.items[arrows].quantity, 4);
    assert_eq!(w.fireassist(Direction::East), None);
    // With the bow as the alternate weapon, `x` then `f`.
    act(&mut w, ActionAst::Swap);
    let plan = w.fireassist(Direction::East);
    assert_eq!(
        plan,
        Some(vec![ActionAst::Swap, ActionAst::Fire(Direction::East)])
    );
}

#[test]
fn fire_with_an_empty_quiver() {
    let mut w = hero(RoleId::Valkyrie);
    let (said, took) = act(&mut w, ActionAst::Fire(Direction::East));
    assert_eq!(
        (said.as_slice(), took),
        (&["You have no ammunition readied.".to_string()][..], false)
    );
}

#[test]
fn boomerang_returns() {
    // The counterclockwise path east comes back to the hero on its 10th
    // step; rn2(20) = 1 is below Dx 10, so the hero catches it.
    for wielded in [false, true] {
        let mut w = hero(RoleId::Valkyrie);
        let boomerang = carry(&mut w, K::BOOMERANG, Buc::Uncursed, 0, 1);
        if wielded {
            w.set_uwep(Some(boomerang));
        }
        w.attach_raw(vec![1; 4096]);
        let (said, took) = throw(&mut w, boomerang, None, Direction::East);
        w.attach_raw(Vec::new());
        assert_eq!(said, ["You skillfully catch the boomerang."]);
        assert!(took);
        let item = &w.arena.items[boomerang];
        assert_eq!(item.location, ItemLocation::CarriedBy(w.player_id));
        assert_eq!(w.uwep() == Some(boomerang), wielded);
    }
    // rn2(20) = 15 is not below Dx 10: it hits the hero (AC 10 + 10 >
    // rnd(20) = 16) for rnd(9) = 7, and falls at her feet.
    let mut w = hero(RoleId::Valkyrie);
    let boomerang = carry(&mut w, K::BOOMERANG, Buc::Uncursed, 0, 1);
    w.arena.actors[w.player_id].ac = 10;
    w.attach_raw(vec![15; 4096]);
    let (said, _) = throw(&mut w, boomerang, None, Direction::East);
    w.attach_raw(Vec::new());
    assert_eq!(said, ["You are hit by a boomerang!"]);
    assert_eq!(w.arena.items[boomerang].location, ItemLocation::Floor(HERE));
}

#[test]
fn throw_up_falls_on_head() {
    // Every draw is 81 % x. rn2(5) = 1: it hits the ceiling; nothing
    // breaks, and the dagger hits for rnd(4) = 2 (regen_hp's rn2(100) = 81
    // heals nothing).
    let mut w = hero(RoleId::Valkyrie);
    let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    w.attach_raw(vec![81; 4096]);
    let (said, took) = throw(&mut w, dagger, None, Direction::Up);
    w.attach_raw(Vec::new());
    assert_eq!(
        said,
        [
            "A +0 dagger hits the ceiling, then falls back on top of your head.",
            "A +0 dagger hits the floor.",
        ]
    );
    assert!(took);
    assert_eq!(w.arena.actors[w.player_id].hp, 4998);
    assert_eq!(w.arena.items[dagger].location, ItemLocation::Floor(HERE));
    // A hard helmet takes it down to 1.
    let mut w = hero(RoleId::Valkyrie);
    let helm = carry(&mut w, K::DWARVISH_IRON_HELM, Buc::Uncursed, 0, 1);
    w.setworn(Some(helm), WornMask::W_ARMH);
    let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    w.attach_raw(vec![81; 4096]);
    let (said, _) = throw(&mut w, dagger, None, Direction::Up);
    w.attach_raw(Vec::new());
    assert_eq!(said[1], "Fortunately, you are wearing a hard helmet.");
    assert_eq!(w.arena.actors[w.player_id].hp, 4999);
}

/// The trace's draws without `mcalcmove`: the engine's golem never moves.
fn engine_draws(t: &Trace) -> Vec<oracle::Draw> {
    let site = |d: &oracle::Draw| d.site.split(' ').next().unwrap_or("").to_string();
    oracle::draws(t)
        .into_iter()
        .filter(|d| site(d) != "mcalcmove")
        .collect()
}

/// A straw golem east of the hero, with its own AC and 20 HP.
fn straw_golem(w: &mut SimulationWorld) -> ActorId {
    let ac = w
        .ruleset
        .monster_by_id(MonsterSpeciesId::STRAW_GOLEM)
        .unwrap()
        .ac;
    target(w, MonsterSpeciesId::STRAW_GOLEM, ac, 20)
}

#[test]
fn throw_daggers_trace_replays() {
    for i in 1..=3 {
        let name = format!("throw-daggers-{i:02}");
        let t = oracle::load(&name);
        let mut w = hero(RoleId::Rogue);
        oracle::hero_from_header(&mut w, &t);
        set_skill(&mut w, Skill::Dagger, SkillLevel::Basic);
        // Her kit: a short sword (wielded) and b daggers.
        let sword = carry(&mut w, K::SHORT_SWORD, Buc::Uncursed, 0, 1);
        let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 8);
        w.set_uwep(Some(sword));
        straw_golem(&mut w);
        w.attach_tape(engine_draws(&t));
        let (said, took) = throw(&mut w, daggers, None, Direction::East);
        assert_eq!(said, oracle::messages(&t), "{name}");
        assert!(took);
        assert_eq!(w.tape_left(), 0, "{name}");
        let moves = t.end["moves"].parse::<u64>().unwrap();
        assert_eq!(w.scheduler.turn, moves, "{name}");
    }
}

/// The trace's Ranger fires +2 arrows from a +1 bow at Basic, with the
/// Ranger's +1 volley. The engine has no Ranger: a Valkyrie at Skilled
/// gets the same volley, and Luck -2 takes back Skilled's +2 to hit (its
/// +1 damage moves no line's "." or "!").
#[test]
fn fire_arrows_trace_replays() {
    for i in 1..=3 {
        let name = format!("fire-arrows-{i:02}");
        let t = oracle::load(&name);
        let mut w = hero(RoleId::Valkyrie);
        oracle::hero_from_header(&mut w, &t);
        set_skill(&mut w, Skill::Bow, SkillLevel::Skilled);
        w.player_luck = -2;
        let bow = carry(&mut w, K::BOW, Buc::Uncursed, 1, 1);
        let arrows = carry(&mut w, K::ARROW, Buc::Uncursed, 2, 55);
        w.set_uwep(Some(bow));
        w.set_uquiver(Some(arrows));
        straw_golem(&mut w);
        w.attach_tape(engine_draws(&t));
        let (said, took) = act(&mut w, ActionAst::Fire(Direction::East));
        assert_eq!(said, oracle::messages(&t), "{name}");
        assert!(took);
        assert_eq!(w.tape_left(), 0, "{name}");
        let moves = t.end["moves"].parse::<u64>().unwrap();
        assert_eq!(w.scheduler.turn, moves, "{name}");
    }
}

/// The trace's dagger is not identified ("A dagger"): the test clears its
/// `known` and `bknown`, as the trace's game had them.
#[test]
fn throw_up_trace_replays() {
    for i in 1..=3 {
        let name = format!("throw-up-{i:02}");
        let t = oracle::load(&name);
        let mut w = hero(RoleId::Valkyrie);
        oracle::hero_from_header(&mut w, &t);
        let sword = carry(&mut w, K::LONG_SWORD, Buc::Uncursed, 1, 1);
        let spare = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
        let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
        w.arena.items[dagger].obj.known = false;
        w.arena.items[dagger].obj.bknown = false;
        w.set_uwep(Some(sword));
        w.set_uswapwep(Some(spare));
        w.attach_tape(oracle::draws(&t));
        let (said, took) = throw(&mut w, dagger, None, Direction::Up);
        assert_eq!(said, oracle::messages(&t), "{name}");
        assert!(took);
        assert_eq!(w.tape_left(), 0, "{name}");
        let hp = t.end["hp"].parse::<u32>().unwrap();
        assert_eq!(w.arena.actors[w.player_id].hp, hp, "{name}");
        let moves = t.end["moves"].parse::<u64>().unwrap();
        assert_eq!(w.scheduler.turn, moves, "{name}");
    }
}

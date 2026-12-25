//! Card Q1: the texts of `quest.lua` where the engine tells of the Quest (C quest.c, questpgr.c).

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::QuestProgress;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::oracle::Draw;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Alignment, BranchId, Coord, Direction};

use crate::elements_tests::lines;

#[path = "support/made.rs"]
mod made;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack.rs"]
mod pack;

/// A valkyrie whose Quest stands at `progress` kills `n` nemeses, one after the other: what she
/// is told, and where her Quest stands then.
fn nemeses_die(n: usize, progress: QuestProgress) -> (Vec<Vec<String>>, QuestProgress) {
    let mut w = SimulationWorld::new_with_seed(5);
    w.quest_state.progress = progress;
    let ptr = w.ruleset.monsters.iter();
    let ptr = { ptr }.position(|m| m.id == Some(M::LORD_SURTUR));
    let hero = w.arena.actors[w.player_id].coord;
    let one = |_| {
        let at = Coord::new_unchecked(hero.x + 1, hero.y);
        let mon = w.makemon(ptr, Some(at), MmFlags::NO_MINVENT, &mut Vec::new());
        let mut events = Vec::new();
        w.xkilled(mon.unwrap(), 0, &mut events);
        lines(&events)
    };
    let told = (0..n).map(one).collect();
    (told, w.quest_state.progress)
}

// C: quest.c nemdead: qt_pager("killed_nemesis"), once
#[test]
fn a_nemesis_dies_with_the_words_of_quest_lua_once() {
    let (told, _) = nemeses_die(2, QuestProgress::Assigned);
    let words = [
        "A look of surprise and horror appears on Lord Surtur's face.",
        "    \"No!!!  the Orb of Fate has lied to me!  I have been misled!\"",
        "Suddenly, Lord Surtur grasps his head and screams in agony, then dies.",
    ];
    let of_quest = |l: &&String| words.contains(&l.as_str());
    let first: Vec<_> = told[0].iter().filter(of_quest).collect();
    assert_eq!(first, words);
    assert_eq!(told[1].iter().filter(of_quest).count(), 0);
}

// C: quest.c nemdead sets killed_nemesis whatever the leader said; got_quest stays as it was
#[test]
fn a_nemesis_dies_once_for_a_hero_without_the_quest() {
    let (told, progress) = nemeses_die(2, QuestProgress::Unassigned);
    let dies = |l: &&String| l.ends_with("and screams in agony, then dies.");
    let times: Vec<_> = { told.iter() }
        .map(|t| t.iter().filter(dies).count())
        .collect();
    assert_eq!(times, [1, 0]);
    assert_eq!(progress, QuestProgress::Unassigned);
}

/// A valkyrie on the first level of the Quest.
fn at_home() -> SimulationWorld {
    let mut w = one_hero::new(777);
    w.role_id = Some(nethacked_data::RoleId::Valkyrie);
    made::stand_at(&mut w, "x-strt");
    w.unpack_or_generate_level(w.current_branch, w.depth);
    w
}

/// Her leader, the Norn.
fn leader(w: &SimulationWorld) -> ActorId {
    let mut all = w.arena.actors.iter();
    all.find_map(|(id, a)| (a.name == "Norn").then_some(id))
        .expect("the Norn")
}

// C: quest.c ok_to_quest: Qstat(killed_leader); do.c goto_level asks nothing else
#[test]
fn the_dead_leader_does_not_keep_her_from_the_stairs() {
    let mut w = at_home();
    let norn = leader(&w);
    w.xkilled(norn, 0, &mut Vec::new());
    w.dmonsfree();
    assert!(w.quest_state.killed_leader && w.alignment_record < 0);
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    w.arena.actors[hero].coord = w.level.stairs_down;
    let told = lines(&w.step_player_action(ActionAst::Descend));
    assert_eq!(
        (w.current_branch, w.depth),
        (BranchId::Quest, 2),
        "{told:?}"
    );
    let of_leader = |l: &String| l.contains("This will not do") || l.contains("Norn");
    assert!(!told.iter().any(of_leader), "{told:?}");
    assert_eq!(w.quest_state.progress, QuestProgress::Unassigned);
}

/// The hero stands next to `norn`; nobody else is on the level.
fn beside(w: &mut SimulationWorld, norn: ActorId) {
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero || id == norn);
    let at = w.arena.actors[norn].coord;
    let mut near = [
        Direction::East,
        Direction::West,
        Direction::North,
        Direction::South,
    ]
    .into_iter()
    .filter_map(|d| at.step(d));
    let near = near.find(|&c| w.level.is_passable(c)).unwrap();
    w.arena.actors[hero].coord = near;
}

/// The hero next to her leader until he has moved: what she is told.
fn beside_the_leader(w: &mut SimulationWorld) -> Vec<String> {
    let norn = leader(w);
    beside(w, norn);
    let first = w.step_player_action(ActionAst::Wait); // he has no movement yet
    let mut told = lines(&first);
    if w.current_branch == BranchId::Quest && w.arena.actors.contains_key(norn) {
        told.extend(lines(&w.step_player_action(ActionAst::Wait)));
    }
    told
}

/// She has killed her nemesis and held the Orb of Fate; `then` is what became of it. She comes
/// to her leader: whether that was the end of it.
fn ends_the_quest(then: impl Fn(&mut SimulationWorld, ItemId)) -> bool {
    let mut w = at_home();
    w.quest_state.progress = QuestProgress::Assigned;
    nethacked_core::attack_nemesis(&mut w.quest_state, 9999);
    let orb = pack::carry(&mut w, K::ART_ORB_OF_FATE, 1);
    then(&mut w, orb);
    let told = beside_the_leader(&mut w);
    let done = w.quest_state.progress == QuestProgress::Completed;
    assert_eq!(w.quest_state.qcompleted, done);
    let offered = "As you approach, the Norn rises and touches the Orb of Fate.";
    assert_eq!(told.iter().any(|l| l == offered), done, "{told:?}");
    done
}

// C: quest.c chat_with_leader (u.uhave.questart), invent.c freeinv_core, which clears it
#[test]
fn the_quest_is_done_only_with_its_artifact_in_her_pack() {
    assert!(ends_the_quest(|_, _| ()));
    assert!(!ends_the_quest(|w, orb| {
        w.arena.items[orb].location = ItemLocation::Floor(w.level.stairs_down);
    }));
    assert!(!ends_the_quest(|w, orb| {
        w.arena.items[orb].location = ItemLocation::CarriedBy(leader(w));
    }));
    assert!(!ends_the_quest(|w, orb| {
        let sack = pack::carry(w, K::SACK, 1);
        w.arena.items[orb].location = ItemLocation::InContainer(sack);
    }));
}

// C: monmove.c dochug, quest.c leader_speaks, chat_with_leader, expulsion
#[test]
fn the_leader_sends_a_beginner_back_through_the_portal() {
    let mut w = at_home();
    let told = beside_the_leader(&mut w);
    assert!(w.quest_state.met_leader);
    assert!(
        told.iter().any(|l| l.contains("This will not do")),
        "{told:?}"
    );
    assert_ne!(w.current_branch, BranchId::Quest, "{told:?}");
    assert_eq!(w.quest_state.progress, QuestProgress::Unassigned);
}

// C: quest.c is_pure: u.ualignbase[A_CURRENT] != original_alignment
#[test]
fn the_leader_banishes_a_convert() {
    let mut w = at_home();
    let hero = w.player_id;
    w.arena.actors[hero].level = 14;
    w.alignment_record = 30;
    w.gods.ualignbase[0] = match w.gods.ualignbase[1] {
        Alignment::Lawful => Alignment::Chaotic,
        _ => Alignment::Lawful,
    };
    let told = beside_the_leader(&mut w);
    assert!(w.quest_state.pissed_off, "{told:?}");
    assert_ne!(w.current_branch, BranchId::Quest, "{told:?}");
}

// C: quest.c leader_speaks: `!mtmp->mpeaceful`
#[test]
fn an_angry_leader_says_so_once() {
    let mut w = at_home();
    let norn = leader(&w);
    beside(&mut w, norn);
    w.arena.actors[norn].is_peaceful = false;
    let told = |w: &mut SimulationWorld| {
        let mut events = Vec::new();
        w.arena.actors[norn].mon.mstrategy |= 0x1000_0000; // STRAT_CLOSE
        w.dochugw(norn, true, &mut events);
        lines(&events)
    };
    assert!(!told(&mut w).is_empty());
    assert!(told(&mut w).iter().all(|l| !l.contains('"')));
    assert!(w.quest_state.pissed_off);
    assert!(w.quest_state.progress == QuestProgress::Unassigned && !w.quest_state.met_leader);
}

// C: quest.c nemesis_speaks, quest_stat_check
#[test]
fn a_nemesis_speaks_to_her_and_then_fights() {
    let mut w = pack::hero();
    let ptr = w.ruleset.monsters.iter();
    let ptr = { ptr }.position(|m| m.id == Some(M::LORD_SURTUR));
    let at = Coord::new_unchecked(pack::HERE.x + 5, pack::HERE.y);
    let mon = w.makemon(ptr, Some(at), MmFlags::NO_MINVENT, &mut Vec::new());
    let mon = mon.unwrap();
    let hero = w.player_id;
    (w.arena.actors[hero].hp, w.arena.actors[hero].max_hp) = (500, 500);
    pack::carry(&mut w, K::ART_ORB_OF_FATE, 1);
    let told = |w: &mut SimulationWorld| {
        let mut events = Vec::new();
        w.dochugw(mon, true, &mut events);
        lines(&events)
    };
    // it comes to her for the Orb (wizard.c tactics)
    let first = (0..20).map(|_| told(&mut w)).find(|l| !l.is_empty());
    let first = first.unwrap();
    assert!(
        w.quest_state.met_nemesis && first.iter().any(|l| l.contains('"')),
        "{first:?}"
    );
    told(&mut w);
    assert!(w.quest_state.in_battle);
}

// C: mon.c xkilled: artifact_exists(otmp, safe_oname(otmp), FALSE, ONAME_NO_FLAGS), then delobj
#[test]
fn an_artifact_too_big_for_the_dead_can_be_made_again() {
    let mut w = pack::hero();
    let ptr = w.ruleset.monsters.iter();
    let ptr = { ptr }.position(|m| m.id == Some(M::JACKAL));
    let at = Coord::new_unchecked(pack::HERE.x + 1, pack::HERE.y);
    let mon = w.makemon(ptr, Some(at), MmFlags::NO_MINVENT, &mut Vec::new());
    let class = nethacked_data::objclass_of(K::LONG_SWORD).class;
    let before = nethacked_data::ObjIdx::all().take_while(|&i| i != K::LONG_SWORD.obj_index());
    let of_class = before.filter(|&i| nethacked_data::objclass(i).class == class);
    let sword = of_class.map(|i| i64::from(w.oc_prob_at(i))).sum::<i64>() + 1;
    let draws = [
        ("rn2", 6, 0),   // a gift,
        ("rnd", 100, 1), // a weapon,
        ("rnd", 1002, sword),
        ("rnd", 2, 1),
        ("rn2", 11, 1),
        ("rn2", 10, 1),
        ("rn2", 10, 1),
        ("rn2", 20, 0), // an artifact
    ];
    let draw = |(func, arg, result): (&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "test mon.c:0".into(),
    };
    w.attach_open_tape(draws.map(draw).into());
    w.xkilled(mon.unwrap(), 0, &mut Vec::new());
    assert_eq!(w.tape_left(), 0);
    assert!(w.arena.items.values().all(|i| i.artifact_id.is_none()));
    assert!(w.arena.artiexist.is_empty());
}

// C: questpgr.c stinky_nemesis, quest.c nemesis_stinks
#[test]
fn the_body_of_an_archeologists_nemesis_gives_off_fumes() {
    let clouds = |role| {
        let mut w = pack::hero();
        w.role_id = Some(role);
        let ptr = w.ruleset.monsters.iter();
        let ptr = { ptr }.position(|m| m.id == Some(M::MINION_OF_HUHETOTL));
        let at = Coord::new_unchecked(pack::HERE.x + 5, pack::HERE.y);
        let mon = w.makemon(ptr, Some(at), MmFlags::NO_MINVENT, &mut Vec::new());
        w.xkilled(mon.unwrap(), 0, &mut Vec::new());
        w.shown_region(at).is_some()
    };
    assert!(clouds(nethacked_data::RoleId::Archaeologist));
    assert!(!clouds(nethacked_data::RoleId::Valkyrie));
}

// C: quest.c prisoner_speaks
#[test]
fn a_prisoner_beside_her_is_free() {
    let mut w = pack::hero();
    let ptr = w.ruleset.monsters.iter();
    let ptr = { ptr }.position(|m| m.id == Some(M::PRISONER));
    let at = Coord::new_unchecked(pack::HERE.x + 1, pack::HERE.y);
    let mon = w.makemon(ptr, Some(at), MmFlags::NO_MINVENT, &mut Vec::new());
    let mon = mon.unwrap();
    let m = &mut w.arena.actors[mon];
    m.is_peaceful = false;
    m.mon.mstrategy = 0x1000_0000; // STRAT_CLOSE
    let mut events = Vec::new();
    w.dochugw(mon, true, &mut events);
    let told = lines(&events);
    assert!(told.iter().any(|l| l.contains("finally free")), "{told:?}");
    let m = &w.arena.actors[mon];
    assert!(m.is_peaceful && m.mon.mstrategy == 0);
    assert_eq!(w.alignment_record, 3);
}

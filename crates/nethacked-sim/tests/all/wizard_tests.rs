//! The Wizard of Yendor and the covetous (M5b Y1; C wizard.c): the replays
//! of O8's traces and the world tests of each branch.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemLocation, MApType};
use nethacked_data::attack_tables::{RANDOM_INSULT, RANDOM_MALEDICTION};
use nethacked_data::mflags::{
    M3_WANTSAMUL, M3_WANTSARTI, M3_WANTSBELL, M3_WANTSBOOK, M3_WANTSCAND,
};
use nethacked_data::monster_tables::NASTIES;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask, WIZAPP};
use nethacked_sim::makemon::{
    STRAT_GOAL, STRAT_GROUND, STRAT_HEAL, STRAT_MONSTR, STRAT_NONE, STRAT_PLAYER, STRAT_STRATMASK,
    STRAT_WAITFORU,
};
use nethacked_sim::oracle::{self, replay_calls, CallOutcome, CallReport, CallRet, Draw};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{AttackType, BranchId, Coord, Tile};
use rand::SeedableRng;
use walk::{at, drop_at, give, grant, room, spawn, HERO};

#[path = "support/made.rs"]
mod support_made;

/// The calls of `function` in `trace`. The traces do not record
/// `svc.context.made_amulet`: the hero of `wizard-amulet` carries the
/// Amulet, so C made it (mkobj.c:1061-1062); in `wizard-dead` none is made.
fn replay(trace: &str, function: &str) -> CallReport {
    let made = trace == "wizard-amulet";
    replay_calls(&oracle::load(trace), function, |w, a| {
        w.attack.made_amulet = made;
        let mut ev = Vec::new();
        let r = match function {
            "strategy" => CallRet::Int(i64::from(w.strategy(a.mon.expect("the monster")))),
            "tactics" => CallRet::Int(i64::from(w.tactics(a.mon.expect("the monster"), &mut ev))),
            "intervene" => {
                w.intervene(&mut ev);
                CallRet::Void
            }
            _ => {
                w.resurrect(&mut ev);
                CallRet::Void
            }
        };
        CallOutcome::new(r, ev)
    })
}

fn assert_replays(trace: &str, calls: &[(&str, usize)]) {
    for &(f, n) in calls {
        let r = replay(trace, f);
        assert_eq!(r.calls, n, "{trace} {f}");
        assert!(
            r.differed.is_empty(),
            "{trace} {f}: {:#?}",
            r.differed.first()
        );
        // the other lanes' stubs: C1's rndcurse and monster_census, C2's
        // msummon, E1's expels
        let theirs = ["rndcurse", "monster_census", "msummon", "expels"];
        let ours: Vec<_> = r
            .entered
            .keys()
            .filter(|k| !theirs.contains(&k.as_str()))
            .collect();
        assert!(ours.is_empty(), "{trace} {f}: {ours:?}");
    }
}

/// O8's `wizard-amulet`: the Wizard goes for the Amulet the hero carries.
#[test]
fn wizard_amulet_replays() {
    assert_replays("wizard-amulet", &[("strategy", 48), ("tactics", 48)]);
}

/// O8's `wizard-dead`: the Wizard killed, the trouble that follows.
#[test]
fn wizard_dead_replays() {
    let calls = [
        ("strategy", 92),
        ("tactics", 92),
        ("intervene", 3),
        ("resurrect", 1),
    ];
    assert_replays("wizard-dead", &calls);
}

fn tape(text: &str) -> Vec<Draw> {
    oracle::draws(&oracle::parse(text).expect("tape"))
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn seeded(seed: u64) -> SimulationWorld {
    let mut w = room();
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    w
}

/// The Wizard, awake, with `hp` of 100, counted (C makemon.c:1369-1371).
fn wizard(w: &mut SimulationWorld, c: Coord, hp: u32) -> ActorId {
    let wiz = spawn(w, M::WIZARD_OF_YENDOR, c);
    let m = &mut w.arena.actors[wiz];
    (m.hp, m.max_hp, m.mon.iswiz) = (hp, 100, true);
    w.attack.no_of_wizards += 1;
    wiz
}

fn hero_takes_amulet(w: &mut SimulationWorld) -> nethacked_arena::ItemId {
    let pid = w.player_id;
    give(w, pid, K::AMULET_OF_YENDOR)
}

fn wizards(w: &SimulationWorld) -> Vec<ActorId> {
    let all = w.arena.actors.iter();
    all.filter(|(_, a)| a.mon.iswiz).map(|(id, _)| id).collect()
}

fn near_hero(w: &SimulationWorld, mon: ActorId) -> bool {
    w.arena.actors[mon].coord.chebyshev_distance(w.hero_coord()) <= 1
}

// C: wizard.c:95-99
#[test]
fn the_amulet_wakes_a_sleeping_wizard() {
    for (c, woke, said) in [
        (at(10, 10), "0", true),
        (at(21, 10), "0", false),
        (at(10, 10), "1", false),
    ] {
        let mut w = room();
        let wiz = wizard(&mut w, c, 100);
        w.arena.actors[wiz].mon.msleeping = true;
        hero_takes_amulet(&mut w); // carried, not worn: no rn2(15)
        w.attach_tape(tape(&format!("rng rn2(40)={woke} @amulet wizard.c:95\n")));
        let mut ev = Vec::new();
        w.amulet(&mut ev);
        assert_eq!(w.arena.actors[wiz].mon.msleeping, woke == "1");
        let creepy = "You get the creepy feeling that somebody noticed your taking the Amulet.";
        assert_eq!(
            lines(&ev),
            if said {
                vec![creepy.to_string()]
            } else {
                vec![]
            }
        );
        assert_eq!(w.tape_left(), 0);
    }
}

// C: wizard.c:72-89: worn, it feels for a portal one time in 15; no Wizard, no more
#[test]
fn the_worn_amulet_feels_for_a_portal() {
    let mut w = room();
    let amu = hero_takes_amulet(&mut w);
    w.setworn(Some(amu), WornMask::W_AMUL);
    w.attach_tape(tape("rng rn2(15)=0 @amulet wizard.c:73\n"));
    let mut ev = Vec::new();
    w.amulet(&mut ev);
    assert_eq!(w.tape_left(), 0);
    assert!(lines(&ev).is_empty(), "no portal on the level");
}

// C: wizard.c:283-299, 301-303, 245-254
#[test]
fn strategy_by_hit_points() {
    let mut w = room();
    let wiz = wizard(&mut w, at(10, 10), 100);
    for (hp, want) in [
        (30, STRAT_HEAL),
        (40, STRAT_HEAL),
        (70, STRAT_HEAL),
        (100, STRAT_NONE),
    ] {
        w.arena.actors[wiz].hp = hp;
        assert_eq!(w.strategy(wiz), want, "hp {hp}");
    }
    // case 1: the Wizard goes on to what he wants; another heals
    w.attack.made_amulet = true;
    hero_takes_amulet(&mut w);
    w.arena.actors[wiz].hp = 40;
    assert_eq!(w.strategy(wiz), STRAT_PLAYER | M3_WANTSAMUL);
    let goal = w.arena.actors[wiz].mon.mgoal;
    assert_eq!((goal.x as usize, goal.y as usize), HERO);
    let lich = spawn(&mut w, M::MASTER_LICH, at(12, 12));
    let m = &mut w.arena.actors[lich];
    (m.hp, m.max_hp) = (40, 100);
    let book = at(6, 6);
    drop_at(&mut w, book, K::SPE_BOOK_OF_THE_DEAD);
    assert_eq!(w.strategy(lich), STRAT_HEAL);
    w.arena.actors[lich].hp = 100;
    assert_eq!(w.strategy(lich), STRAT_GROUND | M3_WANTSBOOK);
    let jackal = spawn(&mut w, M::JACKAL, at(14, 14));
    assert_eq!(w.strategy(jackal), STRAT_NONE);
}

// C: wizard.c:378-407: no stairs and his Amulet keep him in place; far from her he heals
#[test]
fn tactics_heal_far_from_the_hero() {
    let mut w = room();
    let wiz = wizard(&mut w, at(5, 5), 10);
    give(&mut w, wiz, K::AMULET_OF_YENDOR);
    w.attach_tape(tape("rng rnd(8)=5 @tactics wizard.c:406\n"));
    let mut ev = Vec::new();
    assert_eq!(w.tactics(wiz, &mut ev), 1);
    let m = &w.arena.actors[wiz];
    assert_eq!((m.hp, m.mon.mavenge), (15, true));
    assert_eq!(m.mon.mstrategy & STRAT_STRATMASK, STRAT_HEAL);
    assert_eq!(w.tape_left(), 0);
}

// C: wizard.c:412-414
#[test]
fn tactics_harass() {
    for (fleeing, bound) in [(false, 5), (true, 33)] {
        let mut w = room();
        let wiz = wizard(&mut w, at(5, 5), 100);
        w.arena.actors[wiz].is_fleeing = fleeing;
        w.attach_tape(tape(&format!("rng rn2({bound})=1 @tactics wizard.c:413\n")));
        let mut ev = Vec::new();
        assert_eq!(w.tactics(wiz, &mut ev), 0);
        assert_eq!(w.arena.actors[wiz].coord, at(5, 5));
        assert_eq!(w.tape_left(), 0);
    }
}

// C: wizard.c:429-434: the hero has it; he comes next to her
#[test]
fn tactics_goal_is_the_hero() {
    let mut w = room();
    let wiz = wizard(&mut w, at(5, 5), 100);
    w.attack.made_amulet = true;
    hero_takes_amulet(&mut w);
    let mut ev = Vec::new();
    assert_eq!(w.tactics(wiz, &mut ev), 0);
    assert!(near_hero(&w, wiz));
    let strat = w.arena.actors[wiz].mon.mstrategy;
    assert_eq!(
        strat & (STRAT_STRATMASK | STRAT_GOAL),
        STRAT_PLAYER | M3_WANTSAMUL
    );
}

// C: wizard.c:436-449: on the floor, he goes there and picks it up
#[test]
fn tactics_ground_pick_up() {
    let mut w = room();
    let wiz = wizard(&mut w, at(25, 12), 100);
    w.attack.made_amulet = true;
    let amu = drop_at(&mut w, at(10, 10), K::AMULET_OF_YENDOR);
    let mut ev = Vec::new();
    assert_eq!(w.tactics(wiz, &mut ev), 1);
    assert_eq!(w.arena.actors[wiz].coord, at(10, 10));
    assert!(w.arena.items_carried_by(wiz).contains(&amu));
    let said = lines(&ev);
    assert!(
        said.iter()
            .any(|l| l.starts_with("The Wizard of Yendor picks up ")),
        "{said:?}"
    );
}

// C: wizard.c:450-455: a monster stands on it; trouble one time in 5
#[test]
fn tactics_ground_taken_by_another() {
    let mut w = room();
    let wiz = wizard(&mut w, at(25, 12), 100);
    w.attack.made_amulet = true;
    drop_at(&mut w, at(10, 10), K::AMULET_OF_YENDOR);
    spawn(&mut w, M::JACKAL, at(10, 10));
    w.attach_tape(tape("rng rn2(5)=1 @tactics wizard.c:453\n"));
    let mut ev = Vec::new();
    assert_eq!(w.tactics(wiz, &mut ev), 0);
    assert_eq!(w.arena.actors[wiz].coord, at(25, 12));
    assert_eq!(w.tape_left(), 0);
}

// C: wizard.c:243-263, 186-193; tactics wizard.c:457-462: another monster
// has it, and he comes beside it; one that has it wants no more (wizard.c:172-174)
#[test]
fn tactics_goal_held_by_another() {
    let mut w = room();
    let lich = spawn(&mut w, M::MASTER_LICH, at(25, 12));
    let jackal = spawn(&mut w, M::JACKAL, at(8, 8));
    give(&mut w, jackal, K::SPE_BOOK_OF_THE_DEAD);
    let mut ev = Vec::new();
    assert_eq!(w.tactics(lich, &mut ev), 0);
    let strat = w.arena.actors[lich].mon.mstrategy;
    assert_eq!(
        strat & (STRAT_STRATMASK | STRAT_GOAL),
        STRAT_MONSTR | M3_WANTSBOOK
    );
    let c = w.arena.actors[lich].coord;
    assert!(c.chebyshev_distance(at(8, 8)) <= 1, "{c:?}");
    give(&mut w, lich, K::SPE_BOOK_OF_THE_DEAD);
    drop_at(&mut w, at(20, 14), K::SPE_BOOK_OF_THE_DEAD);
    assert_eq!(w.strategy(lich), STRAT_NONE);
}

// C: wizard.c:255-259: seeking the Amulet, he leaves it to the Wizard
#[test]
fn strategy_leaves_the_amulet_to_the_wizard() {
    let mut w = room();
    w.attack.made_amulet = true;
    let seeker = wizard(&mut w, at(25, 12), 100);
    let holder = wizard(&mut w, at(8, 8), 100);
    give(&mut w, holder, K::AMULET_OF_YENDOR);
    assert_eq!(w.strategy(seeker), STRAT_NONE);
    w.arena.actors[holder].mon.iswiz = false;
    assert_eq!(w.strategy(seeker), STRAT_MONSTR | M3_WANTSAMUL);
}

// C: wizard.c:305-324: after the invocation the quest artifact comes first
#[test]
fn strategy_order_before_and_after_the_invocation() {
    let both = [K::SPE_BOOK_OF_THE_DEAD, K::ART_ORB_OF_DETECTION];
    for (invoked, kinds, want) in [
        (false, &both[..], M3_WANTSBOOK),
        (true, &both[..], M3_WANTSARTI),
        (false, &[K::BELL_OF_OPENING][..], M3_WANTSBELL),
        (true, &[K::BELL_OF_OPENING][..], M3_WANTSBELL),
        (false, &[K::CANDELABRUM_OF_INVOCATION][..], M3_WANTSCAND),
        (true, &[K::CANDELABRUM_OF_INVOCATION][..], M3_WANTSCAND),
        (false, &[K::ART_ORB_OF_DETECTION][..], M3_WANTSARTI),
    ] {
        let mut w = room();
        w.plight.uevent.invoked = invoked;
        let wiz = wizard(&mut w, at(25, 12), 100);
        for (i, &k) in kinds.iter().enumerate() {
            drop_at(&mut w, at(8 + i, 8), k);
        }
        assert_eq!(w.strategy(wiz), STRAT_GROUND | want, "{invoked} {kinds:?}");
    }
}

// C: wizard.c:424-428; mon.c noteleport_level: a demon lord keeps the
// others of Gehennom from teleporting, and one far from its goal waits
#[test]
fn tactics_in_the_demon_court() {
    let mut w = room();
    w.current_branch = BranchId::Gehennom;
    spawn(&mut w, M::JUIBLEX, at(28, 6));
    let lich = spawn(&mut w, M::MASTER_LICH, at(25, 12));
    drop_at(&mut w, at(8, 8), K::SPE_BOOK_OF_THE_DEAD);
    let mut ev = Vec::new();
    assert_eq!(w.tactics(lich, &mut ev), 0);
    assert_eq!(w.arena.actors[lich].coord, at(25, 12));
}

// C: wizard.c:116-129 mon_has_special; mon.c validvamp: Vlad, shifted, who
// carries one of the special items keeps to his own form
#[test]
fn vlad_with_a_special_item_keeps_his_form() {
    let specials = [
        K::AMULET_OF_YENDOR,
        K::ART_ORB_OF_DETECTION,
        K::BELL_OF_OPENING,
        K::CANDELABRUM_OF_INVOCATION,
        K::SPE_BOOK_OF_THE_DEAD,
    ];
    for k in specials {
        let mut w = room();
        let bat = spawn(&mut w, M::VAMPIRE_BAT, at(8, 8));
        let vlad = nethacked_arena::ActorSpecies::Vanilla(M::VLAD_THE_IMPALER.c_name().into());
        w.arena.actors[bat].mon.cham = Some(vlad);
        give(&mut w, bat, k);
        let index = |m: M| w.ruleset.monsters.iter().position(|d| d.id == Some(m));
        let (own, fog) = (index(M::VLAD_THE_IMPALER), index(M::FOG_CLOUD));
        let mut form = fog;
        assert!(w.validvamp(bat, &mut form, '\0'), "{k:?}");
        assert_eq!(form, own, "{k:?}");
    }
}

/// The level's two staircases: up at (6, 6), down at (29, 14).
fn stairs(w: &mut SimulationWorld) {
    let (up, down) = (at(6, 6), at(29, 14));
    support_made::stairs_at(w, up, true);
    support_made::stairs_at(w, down, false);
    (w.level.stairs_up, w.level.stairs_down) = (up, down);
}

// C: wizard.c:333-364, 385, 392-402: he heals on the stairs, down ones for an
// odd m_id in a dungeon that builds down, up ones for an even one or when
// there are none down
#[test]
fn tactics_heal_on_the_stairs() {
    for (m_id, want) in [(1, at(29, 14)), (2, at(6, 6)), (3, at(6, 6))] {
        let mut w = room();
        stairs(&mut w);
        if m_id == 3 {
            // C wizard.c:352-353: no down stairs, the other way
            w.level.set_tile(at(29, 14), Tile::Room);
            w.level.stairs.retain(|s| s.up);
        }
        let wiz = wizard(&mut w, at(15, 12), 10);
        w.arena.actors[wiz].mon.m_id = m_id;
        let mut ev = Vec::new();
        assert_eq!(w.tactics(wiz, &mut ev), 1, "far from her he heals");
        let m = &w.arena.actors[wiz];
        assert_eq!(m.coord, want, "m_id {m_id}");
        assert!((11..=18).contains(&m.hp), "rnd(8)");
    }
}

// C: wizard.c:387-391: no stairs and no Amulet, he teleports one time in 3 + hp/10
#[test]
fn tactics_heal_without_stairs() {
    let mut w = room();
    let wiz = wizard(&mut w, at(5, 5), 10);
    w.attach_tape(tape(
        "rng rn2(4)=1 @tactics wizard.c:390\nrng rnd(8)=5 @tactics wizard.c:406\n",
    ));
    let mut ev = Vec::new();
    assert_eq!(w.tactics(wiz, &mut ev), 1);
    assert_eq!(
        (w.arena.actors[wiz].coord, w.arena.actors[wiz].hp),
        (at(5, 5), 15)
    );
    assert_eq!(w.tape_left(), 0);
    let mut w = room();
    let wiz = wizard(&mut w, at(5, 5), 10);
    w.attach_open_tape(tape("rng rn2(4)=0 @tactics wizard.c:390\n"));
    w.tactics(wiz, &mut ev);
    assert_ne!(w.arena.actors[wiz].coord, at(5, 5), "rloc");
}

// C: wizard.c:474-491: one waiting for her, asleep or unable to move
#[test]
fn has_aggravatables_finds_the_waiting_and_the_helpless() {
    let mut w = room();
    let caster = spawn(&mut w, M::JACKAL, at(6, 6));
    let other = spawn(&mut w, M::JACKAL, at(8, 8));
    assert!(!w.has_aggravatables(caster));
    for i in 0..3 {
        let m = &mut w.arena.actors[other].mon;
        (m.msleeping, m.mcanmove, m.mstrategy) =
            (i == 0, i != 1, if i == 2 { STRAT_WAITFORU } else { 0 });
        assert!(w.has_aggravatables(caster), "case {i}");
    }
    w.arena.actors[other].hp = 0; // C DEADMONSTER
    assert!(!w.has_aggravatables(caster));
}

// C: wizard.c:516-533
#[test]
fn clonewiz_fake_amulet() {
    let fakes = |w: &SimulationWorld, m: ActorId| {
        let pack = w.arena.items_carried_by(m).into_iter();
        pack.filter(|&o| w.otyp(o) == Some(K::FAKE_AMULET_OF_YENDOR))
            .count()
    };
    let (mut with, mut without) = (0, 0);
    for seed in 0..24 {
        let mut w = seeded(seed);
        let has = seed % 2 == 0;
        if has {
            hero_takes_amulet(&mut w);
        }
        let mut ev = Vec::new();
        w.clonewiz(&mut ev);
        let [clone] = wizards(&w)[..] else {
            panic!("one clone")
        };
        let m = &w.arena.actors[clone];
        assert!(!m.mon.msleeping && !m.is_peaceful && !m.is_tame);
        assert_eq!(m.mon.m_ap_type, MApType::Monster);
        assert!(WIZAPP.iter().any(|pm| u32::from(pm.0) == m.mon.mappearance));
        assert_eq!(w.attack.no_of_wizards, 1);
        match (has, fakes(&w, clone)) {
            (true, n) => assert_eq!(n, 0, "she has the real one"),
            (false, 0) => without += 1,
            (false, _) => with += 1,
        }
    }
    assert!(
        with > 0 && without > 0,
        "rn2(2): {with} with, {without} without"
    );
}

fn mdat(w: &SimulationWorld, mon: ActorId) -> &nethacked_data::MonsterDef {
    w.ruleset
        .monster_for_actor(&w.arena.actors[mon])
        .expect("its species")
}

fn new_monsters(w: &SimulationWorld, before: &[ActorId]) -> Vec<ActorId> {
    let all = w.arena.actors.iter().map(|(id, _)| id);
    all.filter(|id| *id != w.player_id && !before.contains(id))
        .collect()
}

// C: wizard.c:615-700: a few nasties near the hero, hostile, their spells delayed
#[test]
fn nasty_count() {
    for seed in 0..8 {
        let mut w = seeded(seed);
        let before = new_monsters(&w, &[]);
        let mut ev = Vec::new();
        w.nasty(None, &mut ev);
        let made = new_monsters(&w, &before);
        assert!(!made.is_empty(), "seed {seed}");
        let delayed = made
            .iter()
            .filter(|&&m| (1..=4).contains(&w.arena.actors[m].mspec_used));
        assert!(delayed.count() >= 1, "seed {seed}: mspec_used = rnd(4)");
        assert!(
            made.iter().all(|&m| !w.arena.actors[m].is_peaceful),
            "seed {seed}"
        );
    }
}

// C: wizard.c:635-641: no spellcaster at or above the summoner's difficulty
#[test]
fn nasty_difcap_rejects_casters() {
    for seed in 0..8 {
        let mut w = seeded(seed);
        let lich = spawn(&mut w, M::MASTER_LICH, at(8, 8));
        let difcap = mdat(&w, lich).difficulty;
        let before = new_monsters(&w, &[]);
        let mut ev = Vec::new();
        w.nasty(Some(lich), &mut ev);
        for m in new_monsters(&w, &before) {
            let d = mdat(&w, m);
            let caster = d.attacks.iter().any(|a| a.at == AttackType::Magic);
            assert!(
                !(caster && d.difficulty >= difcap),
                "seed {seed}: {}",
                d.name
            );
        }
    }
}

/// The draws of `nasty` up to its first pick (wizard.c:607, 615, 643-644):
/// not in Gehennom, the hero's level 1, and NASTIES[`first`].
fn first_pick(first: M) -> String {
    let n = NASTIES.len();
    let i = NASTIES.iter().position(|&m| m == first).expect("a nasty");
    format!(
        "rng rn2(10)=5 @nasty wizard.c:607\nrng rnd(1)=1 @nasty wizard.c:615\n\
         rng rn2({n})={i} @pick_nasty wizard.c:543\n"
    )
}

// C: wizard.c:607-609: in Gehennom, one time in 10, it summons like the
// Wizard (minion.c msummon): here the first demon prince, alone
#[test]
fn nasty_in_gehennom_summons() {
    let mut w = room();
    w.current_branch = BranchId::Gehennom;
    let princes = M::DEMOGORGON.0 + 1 - M::ORCUS.0;
    w.attach_open_tape(tape(&format!(
        "rng rn2(10)=0 @nasty wizard.c:607\nrng rn2(20)=0 @msummon minion.c:86\n\
         rng rn2({princes})=0 @dprince minion.c:396\nrng rn2(4)=0 @msummon minion.c:89\n"
    )));
    let before = new_monsters(&w, &[]);
    let mut ev = Vec::new();
    assert_eq!(w.nasty(None, &mut ev), 1);
    let came = new_monsters(&w, &before);
    let species = |id: ActorId| w.ruleset.monster_for_actor(&w.arena.actors[id]);
    let orcus = came
        .iter()
        .filter(|&&id| species(id).and_then(|d| d.id) == Some(M::ORCUS));
    assert_eq!(orcus.count(), 1, "{:?}", lines(&ev));
}

// C: wizard.c:641-650: an Angel takes no devil; ten tries, then the next of 20
#[test]
fn nasty_gives_up_after_ten_tries() {
    let mut w = room();
    let angel = spawn(&mut w, M::ANGEL, at(8, 8));
    let devil = first_pick(M::HORNED_DEVIL);
    let again = devil.lines().last().expect("the pick").to_owned() + "\n";
    w.attach_tape(tape(&(devil + &again.repeat(20 * 10 - 1))));
    let before = new_monsters(&w, &[]);
    let mut ev = Vec::new();
    assert_eq!(w.nasty(Some(angel), &mut ev), 0);
    assert!(new_monsters(&w, &before).is_empty());
    assert_eq!(w.tape_left(), 0);
}

// C: wizard.c:545-551: on the Rogue level a lower-case pick is rolled again
#[test]
fn nasty_on_the_rogue_level() {
    let mut w = room();
    support_made::stand_at(&mut w, "rogue");
    let ettin = NASTIES
        .iter()
        .position(|&m| m == M::ETTIN)
        .expect("a nasty");
    let n = NASTIES.len();
    let again = format!("rng rn2({n})={ettin} @pick_nasty wizard.c:551\n");
    w.attach_open_tape(tape(&(first_pick(M::COCKATRICE) + &again)));
    let before = new_monsters(&w, &[]);
    let mut ev = Vec::new();
    w.nasty(None, &mut ev);
    let made = new_monsters(&w, &before);
    assert!(made.iter().any(|&m| mdat(&w, m).id == Some(M::ETTIN)));
}

// C: wizard.c:653-656: no room by the summoner's target, nothing comes
#[test]
fn nasty_without_room() {
    let mut w = room();
    let lich = spawn(&mut w, M::MASTER_LICH, at(HERO.0 + 1, HERO.1));
    for x in 5..=30 {
        for y in 5..=15 {
            if (x, y) != HERO && (x, y) != (HERO.0 + 1, HERO.1) {
                w.level.set_tile(at(x, y), Tile::Stone);
            }
        }
    }
    let before = new_monsters(&w, &[]);
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(2); // picks none that walks through stone
    let mut ev = Vec::new();
    let n = w.nasty(Some(lich), &mut ev);
    let came: Vec<_> = new_monsters(&w, &before)
        .iter()
        .map(|&m| mdat(&w, m).name.clone())
        .collect();
    assert_eq!((n, came), (0, vec![]));
    assert!(new_monsters(&w, &before).is_empty());
}

// C: wizard.c:659-679: for a genocided pick, a random monster instead
#[test]
fn nasty_substitutes_for_the_genocided() {
    let mut made = 0;
    for seed in 0..8 {
        let mut w = seeded(seed);
        let classes: Vec<char> = NASTIES.iter().map(|&m| species(&w, m).glyph).collect();
        let gone: Vec<String> = w
            .ruleset
            .monsters
            .iter()
            .filter(|d| classes.contains(&d.glyph))
            .map(|d| d.name.clone())
            .collect();
        for name in gone {
            w.genocide_by_name(&name);
        }
        let before = new_monsters(&w, &[]);
        let mut ev = Vec::new();
        w.nasty(None, &mut ev);
        for m in new_monsters(&w, &before) {
            assert!(!classes.contains(&mdat(&w, m).glyph), "seed {seed}");
            made += 1;
        }
    }
    assert!(made > 0, "substitutes came");
}

// C: wizard.c:682-693: after an arch-lich (G_HELL: in Gehennom), the rest
// are less difficult
#[test]
fn nasty_after_an_arch_lich() {
    for seed in 0..8 {
        let mut w = seeded(seed);
        w.current_branch = BranchId::Gehennom;
        w.attach_open_tape(tape(&first_pick(M::ARCH_LICH)));
        let before = new_monsters(&w, &[]);
        let mut ev = Vec::new();
        w.nasty(None, &mut ev);
        let made = new_monsters(&w, &before);
        let is_lich = |&&m: &&ActorId| mdat(&w, m).id == Some(M::ARCH_LICH);
        assert_eq!(made.iter().filter(is_lich).count(), 1, "seed {seed}");
        let lich = species(&w, M::ARCH_LICH).difficulty;
        let cap = lich.min(species(&w, M::ARCHON).difficulty);
        for m in made.iter().filter(|m| !is_lich(m)) {
            let d = mdat(&w, *m);
            let caster = d.attacks.iter().any(|a| a.at == AttackType::Magic);
            assert!(!(caster && d.difficulty >= cap), "seed {seed}: {}", d.name);
        }
    }
}

fn species(w: &SimulationWorld, m: M) -> &nethacked_data::MonsterDef {
    w.ruleset
        .monsters
        .iter()
        .find(|d| d.id == Some(m))
        .expect("in the bestiary")
}

// C: wizard.c:721-727, 762-778: none left, a new one, who boasts
#[test]
fn resurrect_without_a_wizard_makes_one() {
    let mut w = room();
    let mut ev = Vec::new();
    w.resurrect(&mut ev);
    let [wiz] = wizards(&w)[..] else {
        panic!("one Wizard")
    };
    assert!(w.arena.actors[wiz].mon.mrevived);
    assert_eq!(w.attack.no_of_wizards, 1);
    let boast = "\"So thou thought thou couldst kill me, fool.\"";
    let appears = "The Wizard of Yendor suddenly appears next to you!"; // makemon's (wizard.c:763 FIXME)
    assert_eq!(lines(&ev), [appears, "A voice booms out...", boast]);
}

/// The Wizard of `w` leaves for the level below (C MIGR_RANDOM, 0), and
/// `turns` go by.
fn wizard_away(w: &mut SimulationWorld, turns: u64) -> ActorId {
    let wiz = wizard(w, at(8, 8), 100);
    let mut ev = Vec::new();
    w.migrate_mon(wiz, (BranchId::DungeonsOfDoom, 2), 0, &mut ev);
    w.scheduler.turn += turns;
    wiz
}

// C: wizard.c:729-760: one who waits on migrating_mons comes back to her
#[test]
fn resurrect_brings_back_a_migrating_wizard() {
    let mut w = room();
    wizard_away(&mut w, 200);
    assert!(wizards(&w).is_empty() && w.migrating.len() == 1);
    let mut ev = Vec::new();
    w.resurrect(&mut ev);
    let [wiz] = wizards(&w)[..] else {
        panic!("he came back")
    };
    assert!(w.migrating.is_empty());
    assert!(!w.arena.actors[wiz].mon.mrevived);
    let boast = "\"So thou thought thou couldst elude me, fool.\"";
    assert_eq!(lines(&ev), ["A voice booms out...", boast]);
}

// C: wizard.c:735-736, 746: with the Amulet, or asleep, he stays away
#[test]
fn resurrect_leaves_a_wizard_who_cannot_come() {
    let mut w = room();
    let wiz = wizard_away(&mut w, 200);
    // migrate_mon drops the Amulet (mon.c mdrop_special_objs): he has it in his pack there
    let amu = give(&mut w, wiz, K::AMULET_OF_YENDOR);
    w.arena.items[amu].location = ItemLocation::Migrating;
    w.migrating[0].pack.push(amu);
    let mut ev = Vec::new();
    w.resurrect(&mut ev);
    assert!(wizards(&w).is_empty() && w.migrating.len() == 1);
    assert!(lines(&ev).is_empty());
    let mut w = room();
    wizard_away(&mut w, 200);
    // 200 turns away leave 50 of 250 (dog.c mon_catchup_elapsed_time)
    w.migrating[0].actor.mon.mcanmove = false;
    w.migrating[0].actor.mon.mfrozen = 250;
    w.resurrect(&mut ev);
    assert!(wizards(&w).is_empty() && w.migrating.len() == 1, "helpless");
    assert!(w.migrating[0].actor.mon.iswiz);
}

/// `intervene_with`'s `rest` for a tape whose rest is the world's.
const OPEN: &str = "open";

/// `intervene` with `which` drawn, then the draws of `rest`, or the world's.
fn intervene_with(w: &mut SimulationWorld, which: u32, rest: &str) -> Vec<GameEvent> {
    let first = format!("rng rn2(6)={which} @intervene wizard.c:787\n");
    let open = rest == OPEN;
    let draw = tape(&(first + if open { "" } else { rest }));
    if open {
        w.attach_open_tape(draw);
    } else {
        w.attach_tape(draw);
    }
    let mut ev = Vec::new();
    w.intervene(&mut ev);
    assert!(open || w.tape_left() == 0, "C's draws are all drawn");
    ev
}

// C: wizard.c:787-808
#[test]
fn intervene_each_of_six() {
    for which in [0, 1] {
        let mut w = room();
        assert_eq!(
            lines(&intervene_with(&mut w, which, "")),
            ["You feel vaguely nervous."]
        );
    }
    // 2: rndcurse, of an empty pack (sit.c:585, 593)
    let curse = "rng rnd(6)=3 @rndcurse sit.c:593\n";
    let mut w = room();
    let glow = "You notice a black glow surrounding you.";
    let aura = "You feel a malignant aura surround you.";
    assert_eq!(lines(&intervene_with(&mut w, 2, curse)), [glow, aura]);
    let mut w = room();
    grant(&mut w, Prop::Blinded);
    assert_eq!(lines(&intervene_with(&mut w, 2, curse)), [aura], "blind");
    // 3: aggravate wakes the sleeper and frees one that cannot move
    let mut w = room();
    let sleeper = spawn(&mut w, M::JACKAL, at(6, 6));
    w.arena.actors[sleeper].mon.msleeping = true;
    let frozen = spawn(&mut w, M::JACKAL, at(7, 7));
    w.arena.actors[frozen].mon.mcanmove = false;
    w.attach_tape(tape(
        "rng rn2(6)=3 @intervene wizard.c:787\nrng rn2(5)=0 @aggravate wizard.c:507\n",
    ));
    let mut ev = Vec::new();
    w.intervene(&mut ev);
    assert!(!w.arena.actors[sleeper].mon.msleeping && w.arena.actors[frozen].mon.mcanmove);
    // 4: nasties
    let mut w = room();
    intervene_with(&mut w, 4, OPEN);
    assert!(w.arena.actors.iter().count() > 1, "nasties came");
    // 5: he is back
    let mut w = room();
    intervene_with(&mut w, 5, OPEN);
    assert_eq!(wizards(&w).len(), 1);
}

// C: wizard.c:787: on the Astral Plane rnd(4), neither nerves nor his return
#[test]
fn intervene_on_the_astral_plane() {
    let mut w = room();
    (w.current_branch, w.depth) = (BranchId::ElementalPlanes, 1);
    w.attach_tape(tape(
        "rng rnd(4)=2 @intervene wizard.c:787\nrng rnd(6)=1 @rndcurse sit.c:593\n",
    ));
    let mut ev = Vec::new();
    w.intervene(&mut ev);
    let aura = "You feel a malignant aura surround you.";
    assert_eq!(
        lines(&ev),
        ["You notice a black glow surrounding you.", aura]
    );
    assert_eq!(w.tape_left(), 0);
}

// C: wizard.c:815-822
#[test]
fn wizdeadorgone_makes_a_demigod_once() {
    let mut w = room();
    w.attack.no_of_wizards = 2;
    w.attach_tape(tape("rng rn2(250)=10 @wizdeadorgone wizard.c:820\n"));
    w.wizdeadorgone();
    assert_eq!(w.attack.no_of_wizards, 1);
    assert!(w.plight.uevent.udemigod);
    assert_eq!(w.plight.udg_cnt, 60);
    w.wizdeadorgone(); // the tape has no draw left
    assert_eq!((w.attack.no_of_wizards, w.plight.udg_cnt), (0, 60));
}

fn cuss_with(w: &mut SimulationWorld, mon: ActorId, draws: &[(&str, u32, u32)]) -> Vec<String> {
    let text: String = draws
        .iter()
        .map(|(f, n, r)| format!("rng {f}({n})={r} @cuss wizard.c:851\n"))
        .collect();
    w.attach_tape(tape(&text));
    let mut ev = Vec::new();
    w.cuss(mon, &mut ev);
    assert_eq!(w.tape_left(), 0);
    lines(&ev)
}

// C: wizard.c:848-869
#[test]
fn cuss_of_the_wizard() {
    let ins = RANDOM_INSULT.len() as u32;
    let mut w = room();
    let wiz = wizard(&mut w, at(15, 10), 100);
    assert_eq!(
        cuss_with(&mut w, wiz, &[("rn2", 5, 0)]),
        ["The Wizard of Yendor laughs fiendishly."]
    );
    let mal = RANDOM_MALEDICTION.len() as u32;
    let said = cuss_with(
        &mut w,
        wiz,
        &[("rn2", 5, 1), ("rn2", mal, 2), ("rn2", ins, 4)],
    );
    assert_eq!(
        said,
        [format!(
            "\"{} {}!\"",
            RANDOM_MALEDICTION[2], RANDOM_INSULT[4]
        )]
    );
    // Parthian shot
    w.arena.actors[wiz].hp = 3;
    let said = cuss_with(&mut w, wiz, &[("rn2", 5, 1), ("rn2", 2, 0), ("rn2", 2, 1)]);
    assert_eq!(said, ["\"I shall return.\""]);
    // Panic
    let pid = w.player_id;
    w.arena.actors[pid].hp = 3;
    let said = cuss_with(
        &mut w,
        wiz,
        &[("rn2", 5, 1), ("rn2", 2, 0), ("rn2", 2, 0), ("rn2", ins, 5)],
    );
    assert_eq!(
        said,
        [format!(
            "\"Savor thy breath, {}, it be thy last!\"",
            RANDOM_INSULT[5]
        )]
    );
    hero_takes_amulet(&mut w);
    let said = cuss_with(
        &mut w,
        wiz,
        &[("rn2", 5, 1), ("rn2", ins, 0), ("rn2", ins, 3)],
    );
    assert_eq!(
        said,
        [format!("\"Relinquish the amulet, {}!\"", RANDOM_INSULT[3])]
    );
    grant(&mut w, Prop::Deaf);
    assert!(cuss_with(&mut w, wiz, &[]).is_empty(), "deaf");
}

/// The lines of the array `name` in the `common` texts of `quest.lua`.
fn common_lines(name: &str) -> Vec<String> {
    let files = nethacked_data::level_files::LEVEL_FILES;
    let (_, text) = files.iter().find(|(f, _)| *f == "quest.lua").unwrap();
    let head = format!("\n      {name} = {{\n");
    let from = &text[text.find(&head).unwrap() + head.len()..];
    let lines = from.lines().take_while(|l| *l != "      },");
    let bare = |l: &str| l.trim().trim_end_matches(',').replace("\\\"", "\0");
    let lines = lines.map(|l| {
        bare(l)
            .replace('"', "")
            .replace('\0', "\"")
            .replace("\\'", "'")
    });
    lines.collect()
}

// C: wizard.c:870-881; questpgr.c:565 rn2(nelems) + 1, convert_arg %p and %D
#[test]
fn cuss_of_minions_and_demons() {
    // nhlib.lua's shuffle of `align`, then the text (questpgr.c com_pager_core)
    let pager = |n, i| [("rn2", 3, 0), ("rn2", 2, 0), ("rn2", n, i)];
    let mut w = room();
    let angel = spawn(&mut w, M::ANGEL, at(15, 10));
    let angel_cuss = common_lines("angel_cuss");
    let n = angel_cuss.len() as u32;
    assert_eq!(
        cuss_with(&mut w, angel, &pager(n, 0)),
        [angel_cuss[0].as_str()]
    );
    let name = w.arena.actors[w.player_id].name.clone();
    let said = cuss_with(&mut w, angel, &pager(n, 10));
    assert_eq!(said, [angel_cuss[10].replace("%p", &name)]);
    // a Valkyrie's lawful god (role.c:503)
    let said = cuss_with(&mut w, angel, &pager(n, 3));
    assert_eq!(said, [angel_cuss[3].replace("%D", "Tyr")]);
    // a renegade minion casts aspersions one time in 100
    let m = &mut w.arena.actors[angel].mon;
    m.isminion = true;
    m.emin = Some(nethacked_arena::Emin {
        parentmid: 0,
        min_align: 1,
        renegade: true,
    });
    let aspersions = "The renegade Angel of Tyr casts aspersions on your ancestry.";
    assert_eq!(cuss_with(&mut w, angel, &[("rn2", 100, 0)]), [aspersions]);
    let imp = spawn(&mut w, M::IMP, at(16, 10));
    assert_eq!(
        cuss_with(&mut w, imp, &[("rn2", 5, 0)]),
        ["The imp casts aspersions on your ancestry."]
    );
    let demon_cuss = common_lines("demon_cuss");
    let d = demon_cuss.len() as u32;
    let mut draws = vec![("rn2", 5, 1)];
    draws.extend(pager(d, 1));
    assert_eq!(cuss_with(&mut w, imp, &draws), [demon_cuss[1].as_str()]);
}

// C: monmove.c:966-985: one done moving does not attack, but may still insult
#[test]
fn cuss_at_her_after_mmove_done() {
    let angel_cuss = common_lines("angel_cuss");
    let mut cussed = 0;
    for seed in 0..40 {
        let mut w = seeded(seed);
        let (x, y) = (HERO.0 - 2, HERO.1);
        let angel = spawn(&mut w, M::ANGEL, at(x, y));
        // a sword wherever it steps: it picks it up (monmove.c m_move's mpickstuff)
        for (dx, dy) in [
            (0, 1),
            (1, 1),
            (1, 0),
            (1, 2),
            (0, 2),
            (2, 0),
            (2, 1),
            (2, 2),
        ] {
            drop_at(&mut w, at(x + dx - 1, y + dy - 1), K::LONG_SWORD);
        }
        let mut ev = Vec::new();
        w.dochugw(angel, true, &mut ev);
        if w.arena.items_carried_by(angel).is_empty() {
            continue; // it did not pick one up: not MMOVE_DONE
        }
        let attacked = ev.iter().any(|e| {
            matches!(
                e,
                GameEvent::AttackLanded { .. } | GameEvent::AttackMissed { .. }
            )
        });
        assert!(!attacked, "seed {seed}: no attack after MMOVE_DONE");
        let said = lines(&ev);
        cussed += usize::from(
            said.iter()
                .any(|l| angel_cuss.iter().any(|c| l.starts_with(&c[..8]))),
        );
    }
    assert!(cussed > 0, "never cussed after MMOVE_DONE");
}

//! W1: lycanthropes (C were.c `were_change`, `new_were`, `were_summon`,
//! `counter_were`, `were_beastie`, `set_ulycn`; uhitm.c `mhitm_ad_were`;
//! mon.c `usmellmon`). The replays of the traces come first, then the
//! lines of C no trace reaches.

use std::collections::BTreeSet;

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, RaceId};
use nethacked_sim::mdeath::NC_SHOW_MSG;
use nethacked_sim::mhitm_ad::MhitmData;
use nethacked_sim::oracle::{
    self, load_mhitm_table, replay_mhitm, CallArgs, CallOutcome, CallRet, Draw, TraceEvent,
};
use nethacked_sim::{Buc, Coord, SimulationWorld};
use nethacked_types::{Attack, AttackType, DamageType, PolymorphForm};

#[path = "support/gear.rs"]
mod gear;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/replay.rs"]
mod replay;
use gear::{blind_hero, said, tape};
use pack_hero::{hero, new_object};

use super::mattacku_tests::replay_mattacku;

/// The index of species `pm` among the ruleset's (C `monsndx`).
fn mndx(w: &SimulationWorld, pm: M) -> usize {
    let at = w.ruleset.monsters.iter().position(|d| d.id == Some(pm));
    at.expect("a species of C")
}

/// The species of `mon` now.
fn form(w: &SimulationWorld, mon: ActorId) -> Option<M> {
    w.ruleset.monster_for_actor(&w.arena.actors[mon])?.id
}

/// A monster of species `pm` at (`x`, 5), next to the hero at (10, 5)
/// when `x` is 11; it takes the hero's square for hers.
fn were(w: &mut SimulationWorld, pm: M, x: usize) -> ActorId {
    let mon = w.spawn_monster_near(pm, Coord::new_unchecked(x, 5));
    let mon = mon.expect("a free square");
    let a = &mut w.arena.actors[mon];
    (a.hp, a.max_hp) = (20, 20);
    (a.mon.mux, a.mon.muy) = (10, 5);
    mon
}

/// The Rust side of C `were_change`.
fn changes(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut events = Vec::new();
    w.were_change(a.mon.expect("were_change's monster"), &mut events);
    CallOutcome::new(CallRet::Void, events)
}

/// The Rust side of C `new_were`.
fn news(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut events = Vec::new();
    w.new_were(a.mon.expect("new_were's monster"), &mut events);
    CallOutcome::new(CallRet::Void, events)
}

/// The Rust side of C `were_summon`: its total, and `*visible`.
fn summons(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let mut events = Vec::new();
    let ptr = usize::try_from(a.int("ptr")).expect("a species");
    let (total, visible, _) = w.were_summon(ptr, a.int("yours") != 0, &mut events);
    let mut out = CallOutcome::new(CallRet::Int(total.into()), events);
    out.results.insert("visible".into(), visible.into());
    out
}

/// A bite of a lycanthrope, C's `AT_BITE` `AD_WERE` 1d4.
fn bite() -> Attack {
    Attack {
        at: AttackType::Bite,
        ad: DamageType::Lycanthropy,
        n: 1,
        d: 4,
    }
}

/// `magr` bites the hero: the lines said.
fn bitten(w: &mut SimulationWorld, magr: ActorId) -> Vec<String> {
    let hero = w.player_id;
    let mut mhm = MhitmData {
        damage: 3,
        ..Default::default()
    };
    said(w, |w, ev| {
        w.mhitm_ad_were(magr, &bite(), hero, &mut mhm, ev)
    })
}

fn draw(func: &str, args: Vec<i64>, result: i64) -> Draw {
    Draw {
        func: func.into(),
        args,
        result,
        site: String::new(),
    }
}

// C: uhitm.c mhitm_ad_were
#[test]
fn the_rows_of_mhitm_ad_were_agree_in_its_three_branches() {
    let rows: Vec<_> = load_mhitm_table()
        .into_iter()
        .filter(|r| r.handler == "were")
        .collect();
    let branches: BTreeSet<&str> = rows.iter().map(|r| r.branch.as_str()).collect();
    assert_eq!(branches, BTreeSet::from(["hvm", "mvh", "mvm"]));
    for row in &rows {
        let report = replay_mhitm(row, |w, r| {
            let (magr, mdef) = (r.magr_in(w), r.mdef_in(w));
            let mut mhm = r.mhm_before();
            let mut events = Vec::new();
            let attack = r.attack(DamageType::Lycanthropy);
            w.mhitm_adtyping(magr, &attack, mdef, &mut mhm, &mut events);
            (mhm, events)
        });
        let summary = report.summary();
        assert_eq!(report.agreed, report.calls, "case {}: {summary}", row.case);
    }
}

/// The draws of `were_change` in a trace, in its order.
fn were_change_draws(name: &str) -> Vec<Draw> {
    let t = oracle::load(name);
    let of_it = |e: &TraceEvent| match e {
        TraceEvent::Rng(d) if d.site.starts_with("were_change ") => Some(d.clone()),
        _ => None,
    };
    t.events.iter().filter_map(of_it).collect()
}

// C: were.c were_change
#[test]
fn the_were_change_draws_of_hit_were_agree() {
    // the turn replay passes the first draw of were_change; it stops later
    // at the movement of the hit traces' monster, which no W1 code moves
    let r = oracle::replay_turns(&oracle::load("hit-were"));
    let at_were = r
        .difference
        .as_ref()
        .is_some_and(|d| d.text.contains("were"));
    assert!(!at_were, "{}", r.summary());
    // each draw, by day as hit-were was recorded, on a werejackal of the form
    // its line gives (were.c:17 the human, were.c:41 the beast)
    let draws = were_change_draws("hit-were");
    assert!(draws.iter().any(|d| d.site.ends_with("were.c:17")));
    assert!(draws.iter().any(|d| d.site.ends_with("were.c:41")));
    for d in draws {
        let human = d.site.ends_with("were.c:17");
        let mut w = hero();
        let pm = if human {
            M::HUMAN_WEREJACKAL
        } else {
            M::WEREJACKAL
        };
        let mon = were(&mut w, pm, 11);
        w.attach_tape(vec![d.clone()]);
        w.were_change(mon, &mut Vec::new());
        assert_eq!(w.tape_left(), 0, "{d:?}");
        let changed = form(&w, mon) != Some(pm);
        assert_eq!(changed, d.result == 0, "{d:?}");
    }
}

// C: were.c were_summon (were.c:155, were.c:166), mhitu.c summonmu
#[test]
fn the_were_summon_draws_of_hit_were_agree_through_summonmu() {
    // hit-were draws were_summon inside summonmu, which C2 ported: each
    // mattacku call that holds one agrees whole, with no stub entered
    let t = oracle::load("hit-were");
    let (mut call, mut holding) = (None, BTreeSet::new());
    for (i, e) in t.events.iter().enumerate() {
        match e {
            TraceEvent::State { tag, text } if tag == "call" && text.starts_with("mattacku ") => {
                call = Some(i);
            }
            TraceEvent::Rng(d) if d.site.starts_with("were_summon ") => {
                holding.extend(call);
            }
            _ => {}
        }
    }
    assert!(!holding.is_empty(), "hit-were summons");
    let r = replay_mattacku("hit-were");
    let differed: BTreeSet<usize> = r.differed.iter().map(|d| d.event).collect();
    assert!(
        holding.is_disjoint(&differed),
        "{holding:?}: {}",
        r.summary()
    );
    assert!(r.entered.is_empty(), "{}", r.summary());
}

// C: were.c were_change, new_were, were_summon
#[test]
fn every_were_call_of_were_jackal_agrees_but_for_the_night() {
    // were-jackal was recorded at 23:00 (its `# now`): C's night() draws
    // rn2(30) for a human form, the engine's clock is always day (rn2(50))
    let r = replay::replay_with("were_change", &["were-jackal"], changes);
    let by_night = |d: &String| d.contains("Rust drew rn2(50)") && d.contains("C: rn2([30])");
    assert!(r.differed.iter().all(by_night), "{:?}", r.differed);
    assert!(r.held_back.is_empty() && r.agreed > r.differed.len());
    replay::replay_with("new_were", &["were-jackal"], news).agrees_but_for(&[]);
    replay::replay_with("were_summon", &["were-jackal"], summons).agrees_but_for(&[]);
}

// C: uhitm.c mhitm_ad_were (uhitm.c:4278-4285)
#[test]
fn a_werejackal_bite_sets_lycanthropy() {
    let mut w = hero();
    let jackal = were(&mut w, M::WEREJACKAL, 11);
    // one bite in four: rn2(4) first, then the negation's rn2(10)
    tape(&mut w, &[("rn2", 4, 1)]);
    assert_eq!(bitten(&mut w, jackal).len(), 1, "the hit message alone");
    assert_eq!((w.tape_left(), w.plight.ulycn), (0, None));
    // a cancelled biter is negated before any draw of the negation
    w.arena.actors[jackal].is_cancelled = true;
    tape(&mut w, &[("rn2", 4, 0)]);
    assert_eq!(bitten(&mut w, jackal).len(), 1);
    assert_eq!((w.tape_left(), w.plight.ulycn), (0, None));
    w.arena.actors[jackal].is_cancelled = false;
    // the bite takes: exercise(A_CON, FALSE) draws on the world's own
    w.attach_open_tape(vec![draw("rn2", vec![4], 0), draw("rn2", vec![10], 9)]);
    let lines = bitten(&mut w, jackal);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[1], "You feel feverish.");
    assert_eq!(w.plight.ulycn, Some(mndx(&w, M::WEREJACKAL)));
    // a second bite: ulycn is set, the test stops after rn2(4)
    tape(&mut w, &[("rn2", 4, 0)]);
    assert_eq!(bitten(&mut w, jackal).len(), 1);
    assert_eq!(
        (w.tape_left(), w.plight.ulycn),
        (0, Some(mndx(&w, M::WEREJACKAL)))
    );
}

// C: uhitm.c mhitm_ad_were (Protection_from_shape_changers, uhitm.c:4279)
#[test]
fn a_bite_on_a_hero_with_shape_changer_protection_sets_nothing() {
    let mut w = hero();
    w.set_intrinsic(Prop::ProtFromShapeChangers, FROMOUTSIDE);
    let rat = were(&mut w, M::WERERAT, 11);
    tape(&mut w, &[("rn2", 4, 0)]);
    assert_eq!(bitten(&mut w, rat).len(), 1);
    assert_eq!((w.tape_left(), w.plight.ulycn), (0, None));
}

// C: uhitm.c mhitm_ad_were (uhitm.c:4287-4291)
#[test]
fn a_bite_between_monsters_is_a_plain_hit() {
    let mut w = hero();
    let jackal = were(&mut w, M::WEREJACKAL, 11);
    let newt = were(&mut w, M::NEWT, 12);
    let mut mhm = MhitmData {
        damage: 3,
        ..Default::default()
    };
    tape(&mut w, &[]);
    w.mhitm_ad_were(jackal, &bite(), newt, &mut mhm, &mut Vec::new());
    assert_eq!((mhm.damage, w.plight.ulycn, w.tape_left()), (3, None, 0));
}

// C: were.c were_change (were.c:14-19)
#[test]
fn a_human_form_changes_by_day_with_one_in_fifty() {
    let mut w = hero();
    let mon = were(&mut w, M::HUMAN_WEREJACKAL, 11);
    tape(&mut w, &[("rn2", 50, 1)]);
    w.were_change(mon, &mut Vec::new());
    assert_eq!(
        (form(&w, mon), w.attack.were_changes),
        (Some(M::HUMAN_WEREJACKAL), 0)
    );
    tape(&mut w, &[("rn2", 50, 0)]);
    let lines = said(&mut w, |w, ev| w.were_change(mon, ev));
    assert_eq!(lines, ["The werejackal changes into a jackal."]);
    assert_eq!(
        (form(&w, mon), w.attack.were_changes),
        (Some(M::WEREJACKAL), 1)
    );
    // under protection a human form draws nothing and stays
    let mut w = hero();
    let mon = were(&mut w, M::HUMAN_WEREWOLF, 11);
    w.set_intrinsic(Prop::ProtFromShapeChangers, FROMOUTSIDE);
    tape(&mut w, &[]);
    w.were_change(mon, &mut Vec::new());
    assert_eq!(form(&w, mon), Some(M::HUMAN_WEREWOLF));
    // any other species: nothing
    let newt = were(&mut w, M::NEWT, 12);
    w.were_change(newt, &mut Vec::new());
    assert_eq!(w.tape_left(), 0);
}

// C: were.c were_change (were.c:41-44)
#[test]
fn a_beast_changes_back_with_one_in_thirty_and_always_under_protection() {
    let mut w = hero();
    let mon = were(&mut w, M::WERERAT, 11);
    tape(&mut w, &[("rn2", 30, 1)]);
    w.were_change(mon, &mut Vec::new());
    assert_eq!(form(&w, mon), Some(M::WERERAT));
    tape(&mut w, &[("rn2", 30, 0)]);
    let lines = said(&mut w, |w, ev| w.were_change(mon, ev));
    assert_eq!(lines, ["The wererat changes into a human."]);
    assert_eq!(
        (form(&w, mon), w.attack.were_changes),
        (Some(M::HUMAN_WERERAT), 1)
    );
    // protection: the draw first, then the change whatever it gave
    let mut w = hero();
    let mon = were(&mut w, M::WEREWOLF, 11);
    w.set_intrinsic(Prop::ProtFromShapeChangers, FROMOUTSIDE);
    tape(&mut w, &[("rn2", 30, 17)]);
    w.were_change(mon, &mut Vec::new());
    assert_eq!((form(&w, mon), w.tape_left()), (Some(M::HUMAN_WEREWOLF), 0));
}

/// A sleeping newt at (`x`, `y`).
fn sleeper(w: &mut SimulationWorld, x: usize, y: usize) -> ActorId {
    let newt = w.spawn_monster_near(M::NEWT, Coord::new_unchecked(x, y));
    let newt = newt.expect("a free square");
    w.arena.actors[newt].mon.msleeping = true;
    newt
}

// C: were.c were_change (were.c:20-38)
#[test]
fn an_unseen_werewolf_is_heard_howling_and_wakes_the_near() {
    for (pm, heard) in [
        (
            M::HUMAN_WEREWOLF,
            Some("You hear a wolf howling at the moon."),
        ),
        (
            M::HUMAN_WEREJACKAL,
            Some("You hear a jackal howling at the moon."),
        ),
        (M::HUMAN_WERERAT, None),
    ] {
        let mut w = hero();
        blind_hero(&mut w);
        let mon = were(&mut w, pm, 12);
        let near = sleeper(&mut w, 12, 7); // dist2 4: within 4 * 4
        let far = sleeper(&mut w, 8, 3); // dist2 20
        tape(&mut w, &[("rn2", 50, 0)]);
        let lines = said(&mut w, |w, ev| w.were_change(mon, ev));
        assert_eq!(lines, heard.into_iter().collect::<Vec<_>>(), "{pm:?}");
        let asleep = |w: &SimulationWorld, m: ActorId| w.arena.actors[m].mon.msleeping;
        assert_eq!(
            (asleep(&w, near), asleep(&w, far)),
            (heard.is_none(), true),
            "{pm:?}"
        );
    }
    // a seen one howls unheard: its change is told instead
    let mut w = hero();
    let mon = were(&mut w, M::HUMAN_WEREWOLF, 12);
    tape(&mut w, &[("rn2", 50, 0)]);
    let lines = said(&mut w, |w, ev| w.were_change(mon, ev));
    assert_eq!(lines, ["The werewolf changes into a wolf."]);
}

// C: were.c new_were (were.c:113-117)
#[test]
fn new_were_names_the_new_form_when_seen() {
    for (pm, line) in [
        (M::HUMAN_WERERAT, "The wererat changes into a rat."),
        (M::HUMAN_WEREJACKAL, "The werejackal changes into a jackal."),
        (M::WEREWOLF, "The werewolf changes into a human."),
    ] {
        let mut w = hero();
        let mon = were(&mut w, pm, 11);
        assert_eq!(said(&mut w, |w, ev| w.new_were(mon, ev)), [line]);
    }
    // blind or hallucinating, the hero is told nothing
    let mut w = hero();
    let mon = were(&mut w, M::WERERAT, 11);
    blind_hero(&mut w);
    assert!(said(&mut w, |w, ev| w.new_were(mon, ev)).is_empty());
    w.hero.afflictions.transient.blinded = 0;
    w.hero.afflictions.transient.hallucinating = 10;
    assert!(said(&mut w, |w, ev| w.new_were(mon, ev)).is_empty());
    assert_eq!(form(&w, mon), Some(M::WERERAT), "changed twice");
    // a human form under protection does not change; any other species is
    // C's impossible(), and nothing changes
    w.set_intrinsic(Prop::ProtFromShapeChangers, FROMOUTSIDE);
    let human = were(&mut w, M::HUMAN_WEREJACKAL, 12);
    w.new_were(human, &mut Vec::new());
    let newt = were(&mut w, M::NEWT, 9);
    w.new_were(newt, &mut Vec::new());
    assert_eq!(
        (form(&w, human), form(&w, newt)),
        (Some(M::HUMAN_WEREJACKAL), Some(M::NEWT))
    );
}

// C: were.c new_were (were.c:120-127)
#[test]
fn new_were_wakes_and_heals_a_quarter_of_the_lost_points() {
    let mut w = hero();
    let mon = were(&mut w, M::WEREJACKAL, 11);
    let a = &mut w.arena.actors[mon];
    (a.hp, a.max_hp) = (2, 13);
    (a.mon.msleeping, a.mon.mcanmove, a.mon.mfrozen) = (true, false, 5);
    tape(&mut w, &[]);
    w.new_were(mon, &mut Vec::new());
    let a = &w.arena.actors[mon];
    assert_eq!(
        (a.mon.msleeping, a.mon.mcanmove, a.mon.mfrozen),
        (false, true, 0)
    );
    assert_eq!((a.hp, w.tape_left()), (2 + 11 / 4, 0));
}

// C: were.c new_were (were.c:134-137)
#[test]
fn a_new_beast_flees_a_scary_square_on_its_own_move() {
    let scared = |mon_moving: bool, peaceful: bool, draws: &[(&str, i64, i64)]| {
        let mut w = hero();
        let at = ItemLocation::Floor(Coord::new_unchecked(10, 5));
        new_object(&mut w, K::SCR_SCARE_MONSTER, at, Buc::Uncursed, 0);
        let mon = were(&mut w, M::HUMAN_WEREJACKAL, 11);
        w.arena.actors[mon].is_peaceful = peaceful;
        w.attack.mon_moving = mon_moving;
        tape(&mut w, draws);
        w.new_were(mon, &mut Vec::new());
        assert_eq!(w.tape_left(), 0);
        let m = &w.arena.actors[mon];
        (m.is_fleeing, m.mon.mfleetim)
    };
    // rn1(9, 2): 2 to 10 turns
    assert_eq!(scared(true, false, &[("rn2", 9, 3)]), (true, 5));
    assert_eq!(scared(false, false, &[]), (false, 0), "on the hero's move");
    assert_eq!(scared(true, true, &[]), (false, 0), "a peaceful one");
}

/// `were_summon` of `pm` with the draws `first`, then the world's own: what
/// it gives and the species of the helpers made.
fn summon(pm: M, yours: bool, first: Vec<Draw>) -> ((i32, i32, String), Vec<Option<M>>) {
    let mut w = hero();
    let before: Vec<ActorId> = w.arena.actors.iter().map(|(id, _)| id).collect();
    w.attach_open_tape(first);
    let ptr = mndx(&w, pm);
    let got = w.were_summon(ptr, yours, &mut Vec::new());
    let made = w.arena.actors.iter().map(|(id, _)| id);
    let made: Vec<ActorId> = made.filter(|id| !before.contains(id)).collect();
    if yours {
        assert!(made.iter().all(|&h| w.arena.actors[h].is_tame), "tame");
    }
    (got, made.iter().map(|&h| form(&w, h)).collect())
}

// C: were.c were_summon (were.c:155-176)
#[test]
fn were_summon_draws_c_s_helpers_for_each_species() {
    let one = |pm: M, choice: &[(i64, i64)]| {
        let mut first = vec![draw("rnd", vec![5], 1)];
        first.extend(choice.iter().map(|&(n, r)| draw("rn2", vec![n], r)));
        let ((total, visible, genbuf), made) = summon(pm, false, first);
        assert_eq!((total, visible), (1, 1), "{pm:?} {choice:?}");
        (genbuf, made[0].expect("a species"))
    };
    let rat = |c: &[(i64, i64)]| one(M::WERERAT, c);
    assert_eq!(rat(&[(3, 1)]), ("rat".into(), M::SEWER_RAT));
    assert_eq!(rat(&[(3, 0), (3, 2)]), ("rat".into(), M::GIANT_RAT));
    assert_eq!(rat(&[(3, 0), (3, 0)]), ("rat".into(), M::RABID_RAT));
    let jackal = |c: &[(i64, i64)]| one(M::HUMAN_WEREJACKAL, c);
    assert_eq!(jackal(&[(7, 6)]), ("jackal".into(), M::JACKAL));
    assert_eq!(jackal(&[(7, 0), (3, 1)]), ("jackal".into(), M::COYOTE));
    assert_eq!(jackal(&[(7, 0), (3, 0)]), ("jackal".into(), M::FOX));
    let wolf = |c: &[(i64, i64)]| one(M::WEREWOLF, c);
    assert_eq!(wolf(&[(5, 4)]), ("wolf".into(), M::WOLF));
    assert_eq!(wolf(&[(5, 0), (2, 1)]), ("wolf".into(), M::WARG));
    assert_eq!(wolf(&[(5, 0), (2, 0)]), ("wolf".into(), M::WINTER_WOLF));
    // any other species: rnd(5) and nothing more, genbuf untouched
    let none = summon(M::JACKAL, false, vec![draw("rnd", vec![5], 3)]);
    assert_eq!(none, ((0, 0, String::new()), vec![]));
}

// C: were.c were_summon (were.c:153, were.c:185-186)
#[test]
fn a_hero_s_summons_are_tame() {
    // two wolves: the first by the tape, the second by the world's own draws
    let first = vec![draw("rnd", vec![5], 2), draw("rn2", vec![5], 1)];
    let ((total, _, genbuf), made) = summon(M::HUMAN_WEREWOLF, true, first);
    assert_eq!((total, genbuf.as_str(), made.len()), (2, "wolf", 2));
    // protection keeps a monster's summons away before any draw, not hers
    let mut w = hero();
    w.set_intrinsic(Prop::ProtFromShapeChangers, FROMOUTSIDE);
    tape(&mut w, &[]);
    let ptr = mndx(&w, M::WERERAT);
    assert_eq!(
        w.were_summon(ptr, false, &mut Vec::new()),
        (0, 0, String::new())
    );
    w.attach_open_tape(vec![draw("rnd", vec![5], 1), draw("rn2", vec![3], 1)]);
    assert_eq!(w.were_summon(ptr, true, &mut Vec::new()).0, 1);
}

// C: were.c counter_were, were_beastie
#[test]
fn counter_were_and_were_beastie_tables() {
    let w = hero();
    let pairs = [
        (M::WEREWOLF, M::HUMAN_WEREWOLF),
        (M::WEREJACKAL, M::HUMAN_WEREJACKAL),
        (M::WERERAT, M::HUMAN_WERERAT),
    ];
    for (beast, human) in pairs {
        assert_eq!(w.counter_were(beast), Some(human));
        assert_eq!(w.counter_were(human), Some(beast));
    }
    let beasties = [
        (
            M::WERERAT,
            [M::WERERAT, M::SEWER_RAT, M::GIANT_RAT, M::RABID_RAT].as_slice(),
        ),
        (
            M::WEREJACKAL,
            &[M::WEREJACKAL, M::JACKAL, M::FOX, M::COYOTE],
        ),
        (
            M::WEREWOLF,
            &[
                M::WEREWOLF,
                M::WOLF,
                M::WARG,
                M::WINTER_WOLF,
                M::WINTER_WOLF_CUB,
            ],
        ),
    ];
    for (were, kin) in beasties {
        for &pm in kin {
            assert_eq!(w.were_beastie(pm), Some(were), "{pm:?}");
        }
    }
    // any other species is NON_PM; a human were form is no beastie
    let named: Vec<M> = beasties
        .iter()
        .flat_map(|(_, k)| k.iter().copied())
        .collect();
    let in_pairs = |pm: M| pairs.iter().any(|&(b, h)| pm == b || pm == h);
    for pm in w.ruleset.monsters.iter().filter_map(|d| d.id) {
        if !in_pairs(pm) {
            assert_eq!(w.counter_were(pm), None, "{pm:?}");
        }
        if !named.contains(&pm) {
            assert_eq!(w.were_beastie(pm), None, "{pm:?}");
        }
    }
}

/// What the hero smells of species `pm`.
fn smells(w: &mut SimulationWorld, pm: M) -> Vec<String> {
    let mdat = Some(mndx(w, pm));
    let mut told = false;
    let lines = said(w, |w, ev| told = w.usmellmon(mdat, ev));
    assert_eq!(told, !lines.is_empty(), "{pm:?}");
    lines
}

/// The hero takes the form of `pm`.
fn polymorph(w: &mut SimulationWorld, pm: M) {
    w.hero.polymorph = Some(PolymorphForm {
        monster_id: usize::from(pm.0),
        hp: 10,
        max_hp: 10,
        duration: 100,
    });
}

// C: mon.c usmellmon
#[test]
fn usmellmon_says_each_smell() {
    let mut w = hero();
    let bovine = "You notice a bovine smell.";
    let body = "You smell body odor.";
    let den = "You detect an odor reminiscent of an animal's den.";
    let table = [
        (M::ROTHE, Some(bovine)),
        (M::MINOTAUR, Some(bovine)),
        (M::CAVE_DWELLER, Some(body)),
        (M::BARBARIAN, Some(body)),
        (M::NEANDERTHAL, Some(body)),
        (M::HORNED_DEVIL, None),
        (M::BALROG, None),
        (M::ASMODEUS, None),
        (M::DISPATER, None),
        (M::YEENOGHU, None),
        (M::ORCUS, None),
        (M::HUMAN_WEREJACKAL, Some(den)),
        (M::HUMAN_WERERAT, Some(den)),
        (M::HUMAN_WEREWOLF, Some(den)),
        (M::WEREJACKAL, Some(den)),
        (M::WERERAT, Some(den)),
        (M::WEREWOLF, Some(den)),
        (M::OWLBEAR, Some(den)),
        (M::STEAM_VORTEX, Some("You smell steam.")),
        (M::GREEN_SLIME, Some("Something stinks.")),
        (M::VIOLET_FUNGUS, Some("You smell mushrooms.")),
        (M::SHRIEKER, Some("You smell mushrooms.")),
        (M::WHITE_UNICORN, None),
        (M::GRAY_UNICORN, None),
        (M::BLACK_UNICORN, None),
        (M::JELLYFISH, None),
        // the classes of the species not named
        (M::JACKAL, Some("You notice a dog smell.")),
        (M::RED_DRAGON, Some("You smell a dragon!")),
        (M::LICHEN, Some("Something smells moldy.")),
        (M::PONY, Some("You detect an odor reminiscent of a stable.")),
        (
            M::HORSE,
            Some("You detect a strong odor reminiscent of a stable."),
        ),
        (M::KOBOLD_ZOMBIE, Some("You smell rotting flesh.")),
        (M::GIANT_EEL, Some("You smell fish.")),
        (
            M::HILL_ORC,
            Some("A foul stench makes you feel a little nauseated."),
        ),
        (M::NEWT, None),
    ];
    for (pm, line) in table {
        assert_eq!(
            smells(&mut w, pm),
            line.into_iter().collect::<Vec<_>>(),
            "{pm:?}"
        );
    }
    // an orc smells attractive to an orcish hero, by her race or her form
    let attractive = ["You notice an attractive smell."];
    w.hero_race = RaceId::Orc;
    assert_eq!(smells(&mut w, M::HILL_ORC), attractive);
    polymorph(&mut w, M::GNOME);
    assert_eq!(smells(&mut w, M::HILL_ORC).len(), 1);
    assert_ne!(
        smells(&mut w, M::HILL_ORC),
        attractive,
        "her form is no orc"
    );
    w.hero_race = RaceId::Human;
    polymorph(&mut w, M::MORDOR_ORC);
    assert_eq!(smells(&mut w, M::HILL_ORC), attractive);
    // a form without a sense of smell smells nothing
    for pm in [M::LICHEN, M::STONE_GOLEM, M::FLAMING_SPHERE, M::FOG_CLOUD] {
        polymorph(&mut w, pm);
        assert!(smells(&mut w, M::ROTHE).is_empty(), "{pm:?}");
    }
}

// C: mon.c newcham (mon.c:5461-5465)
#[test]
fn a_shapechange_out_of_sight_smells_the_new_form() {
    let mut w = hero();
    blind_hero(&mut w);
    let jackal = were(&mut w, M::JACKAL, 11);
    let to = Some(mndx(&w, M::WEREJACKAL));
    let lines = said(&mut w, |w, ev| {
        assert!(w.newcham(jackal, to, NC_SHOW_MSG, false, ev));
    });
    let den = "You detect an odor reminiscent of an animal's den.";
    assert_eq!(lines, [den]);
}

// C: were.c set_ulycn (were.c:232-237), polyself.c set_uasmon (polyself.c:77),
// mondata.c resists_drli: a lycanthrope resists drain in her own form too.
#[test]
fn lycanthropy_gives_drain_resistance_and_its_cure_takes_it() {
    let mut w = hero();
    let wolf = w
        .ruleset
        .monsters
        .iter()
        .position(|d| d.id == Some(M::WEREWOLF));
    assert!(!w.drain_resistance());
    w.set_ulycn(wolf);
    assert!(w.drain_resistance());
    w.set_ulycn(None);
    assert!(!w.drain_resistance());
}

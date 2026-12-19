//! Gate 1 of M5b: the traces of the five attack lanes replayed together, and
//! what the lanes do in one fight. A lane's own test replays its own traces;
//! here the calls of `mattacku`, `hitmu`, `mattackm`, `mdamagem` (every wave 1
//! trace), `steal` (every wave 1 trace) and `zhitu` (the `ray-*` traces) are
//! replayed by the function that ports them, whichever lane recorded the
//! trace. The lanes' own tests replay the rest: `dobuzz` (`ray_tests`),
//! `erode_obj` and `destroy_items` (`elements_tests`), `thitu` and `m_throw`
//! (`missile_tests`), `mhitm_knockback` (`missile_tests`, `oracle_attacks`).

#[path = "support/gear.rs"]
mod gear;
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)] // only what gear takes from it is used here
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::oracle::{self, replay_calls, CallOutcome, CallRet};
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use nethacked_types::AttackType;
use rand::SeedableRng;
use walk::at;

use super::mattackm_tests::{replay_mattackm, replay_mdamagem};
use super::mattacku_tests::{hitmu_alone_gap, replay_hitmu, replay_mattacku};

/// The traces of the lanes of wave 1: `hit-` (H1), `mm-` (H2), `ray-` (R1, R2),
/// `throw-` (M1) and `steal-` (G1).
fn wave_one_traces() -> Vec<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("the traces")
        .filter_map(|e| {
            let name = e.ok()?.file_name().to_string_lossy().into_owned();
            let stem = name.strip_suffix(".trace")?.to_string();
            ["hit-", "mm-", "ray-", "throw-", "steal-"]
                .iter()
                .any(|p| stem.starts_with(p))
                .then_some(stem)
        })
        .collect();
    names.sort();
    names
}

/// The calls of a trace by function.
fn called(name: &str) -> std::collections::BTreeSet<String> {
    let text = std::fs::read_to_string(format!(
        "{}/../../tests/oracle/traces/{name}.trace",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("a trace");
    let words = text.lines().filter_map(|l| l.strip_prefix("call "));
    words
        .filter_map(|l| l.split(' ').next())
        .map(String::from)
        .collect()
}

// C: mhitu.c mattacku, hitmu; mhitm.c mattackm, mdamagem
#[test]
fn every_attack_call_of_every_wave_one_trace_agrees() {
    let (mut calls, mut agreed) = (0, 0);
    for name in wave_one_traces() {
        // whole: no call enters a stub of wave two
        for r in [
            replay_mattacku(&name),
            replay_hitmu(&name),
            replay_mattackm(&name),
            replay_mdamagem(&name),
        ] {
            let mut odd = r
                .differed
                .iter()
                .filter(|d| hitmu_alone_gap(&name, d).is_none());
            assert!(odd.next().is_none(), "{name}: {}", r.summary());
            assert!(r.entered.is_empty(), "{name}: {}", r.summary());
            calls += r.calls;
            agreed += r.agreed;
        }
    }
    assert!(calls > 0 && agreed > 0, "{calls} calls, {agreed} agreed");
}

// C: steal.c steal
#[test]
fn the_steals_of_every_wave_one_trace_agree_with_c() {
    let mut steals = 0;
    for name in wave_one_traces() {
        let t = oracle::load(&name);
        let r = replay_calls(&t, "steal", |w, a| {
            let (mut events, mut buf) = (Vec::new(), String::new());
            let n = w.steal(a.mon.expect("the thief"), Some(&mut buf), &mut events);
            CallOutcome::new(CallRet::Int(i64::from(n)), events)
        });
        assert_eq!(r.agreed, r.calls, "{name}: {}", r.summary());
        steals += r.calls;
    }
    assert!(steals > 0);
}

// C: zap.c zhitu
#[test]
fn the_zhitu_of_the_ray_traces_agree_with_c_up_to_the_stubs_it_calls() {
    let stubs = [
        "burnarmor",
        "destroy_items",
        "erode_obj",
        "death_inflicted_by",
    ];
    let mut agreed = 0;
    for name in wave_one_traces().iter().filter(|n| n.starts_with("ray-")) {
        let t = oracle::load(name);
        let r = replay_calls(&t, "zhitu", |w, a| {
            let mut events = Vec::new();
            let at = at(a.int("sx") as usize, a.int("sy") as usize);
            let fltxt = a.fields["fltxt"].as_str().expect("fltxt");
            w.zhitu(
                a.int("type") as i32,
                a.int("nd") as i32,
                fltxt,
                at,
                &mut events,
            );
            CallOutcome::new(CallRet::Void, events)
        });
        agreed += r.agreed;
        assert!(r.differed.is_empty(), "{name}: {}", r.summary());
        assert!(
            r.entered.keys().all(|k| stubs.contains(&k.as_str())),
            "{name}: {}",
            r.summary()
        );
    }
    assert!(agreed > 0);
}

/// A list of the functions the traces call, written by hand: each is replayed
/// by a test of this file or of its lane (the module doc says which). A trace
/// that calls a function not in the list has no replay named here yet; the list
/// does not read the tests, so a replay that is deleted does not shorten it.
#[test]
fn every_function_the_wave_one_traces_call_is_in_the_hand_written_replay_list() {
    let replayed = [
        "mattacku",
        "hitmu",
        "mattackm",
        "mdamagem",
        "mhitm_knockback",
        "erode_obj",
        "zhitu",
        "dobuzz",
        "destroy_items",
        "thitu",
        "m_throw",
        "steal",
        "doseduce", // replayed by minion_tests (C2)
    ];
    for name in wave_one_traces() {
        for f in called(&name) {
            assert!(replayed.contains(&f.as_str()), "{name} calls {f}");
        }
    }
}

// --- what the lanes do together ---------------------------------------------

/// A hero who is hit by what comes at her and has hit points to spare.
pub(crate) fn target(w: &mut SimulationWorld) {
    let hero = &mut w.arena.actors[w.player_id];
    (hero.ac, hero.hp, hero.max_hp) = (40, 10_000, 10_000);
}

pub(crate) fn seeded(seed: u64) -> SimulationWorld {
    let mut w = walk::room();
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
    target(&mut w);
    w
}

pub(crate) fn pack(w: &mut SimulationWorld, kind: K, quantity: u32) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let id = pack_hero::new_object(w, kind, at, Buc::Uncursed, 0);
    w.arena.items[id].quantity = quantity;
    id
}

pub(crate) fn species(
    w: &SimulationWorld,
    mon: ActorId,
    at_type: AttackType,
) -> nethacked_types::Attack {
    let def = w
        .ruleset
        .monster_for_actor(&w.arena.actors[mon])
        .expect("its data");
    *def.attacks
        .iter()
        .find(|a| a.at == at_type)
        .expect("the attack")
}

// C: mthrowu.c breamu, zap.c dobuzz, zhitu, zap.c burnarmor; trap.c destroy_items
#[test]
fn a_dragons_breath_burns_the_scrolls_in_her_pack() {
    for seed in 0..200 {
        let mut w = seeded(seed);
        let scrolls = pack(&mut w, K::SCR_ENCHANT_ARMOR, 20);
        let dragon = walk::spawn(&mut w, M::RED_DRAGON, at(24, 10));
        let breath = species(&w, dragon, AttackType::Breath);
        let lines = gear::said(&mut w, |w, e| {
            w.breamu(dragon, &breath, e);
        });
        let burnt = lines
            .iter()
            .any(|l| l.contains("catch") && l.contains("fire"));
        if burnt {
            let left = w.arena.items.get(scrolls).map_or(0, |i| i.quantity);
            assert!(left < 20, "{lines:?}");
            return;
        }
    }
    panic!("no breath burnt a scroll");
}

// C: mthrowu.c thrwmu, m_throw, thitu; attrib.c poisoned
#[test]
fn a_soldiers_poisoned_arrow_poisons_her() {
    for seed in 0..200 {
        let mut w = seeded(seed);
        w.hero.afflictions.transient.confused = 1000; // she catches nothing
        let soldier = walk::spawn(&mut w, M::SOLDIER, at(25, 10));
        for id in w.minvent(soldier) {
            w.arena.destroy_item(id);
        }
        let bow = gear::give(&mut w, soldier, K::BOW, Buc::Uncursed, 0);
        w.arena.items[bow].obj.owornmask = nethacked_data::WornMask::W_WEP.bits();
        let here = w.hero_coord();
        let m = &mut w.arena.actors[soldier].mon;
        (m.mw, m.weapon_check) = (Some(bow), nethacked_sim::mgear::NO_WEAPON_WANTED);
        (m.mux, m.muy) = (here.x as i16, here.y as i16);
        let arrows = gear::give(&mut w, soldier, K::ARROW, Buc::Uncursed, 0);
        (
            w.arena.items[arrows].quantity,
            w.arena.items[arrows].poisoned,
        ) = (5, true);
        let lines = gear::said(&mut w, |w, e| w.thrwmu(soldier, e));
        // the arrow's own name says "poisoned", so C's poisoned() adds no line of its own
        if lines.iter().any(|l| l.contains("hit by a poisoned arrow"))
            && lines.iter().any(|l| l.contains("You feel weaker"))
        {
            return;
        }
    }
    panic!("no poisoned arrow hit her");
}

// C: steal.c steal, uhitm.c mhitm_knockback, dothrow.c hurtle
#[test]
fn a_nymphs_theft_and_a_giants_knockback_in_one_fight() {
    for seed in 0..400 {
        let mut w = seeded(seed);
        let loot = pack(&mut w, K::DAGGER, 1);
        let here = w.hero_coord();
        let giant = walk::spawn(&mut w, M::HILL_GIANT, at(here.x + 1, here.y));
        let nymph = walk::spawn(&mut w, M::WOOD_NYMPH, at(here.x - 1, here.y - 1));
        let mut events: Vec<GameEvent> = Vec::new();
        w.mattacku(giant, &mut events);
        let pushed = w.hero_coord() != here;
        w.arena.actors[nymph].mon.mux = w.hero_coord().x as i16;
        w.arena.actors[nymph].mon.muy = w.hero_coord().y as i16;
        w.mattacku(nymph, &mut events);
        let said = pack_hero::lines(&events);
        let stolen = w
            .arena
            .items
            .get(loot)
            .is_some_and(|i| i.location == ItemLocation::CarriedBy(nymph));
        if pushed && stolen && said.iter().any(|l| l.contains("knocks you back")) {
            assert!(said.iter().any(|l| l.contains("stole")), "{said:?}");
            return;
        }
    }
    panic!("the knockback and the theft never came in one fight");
}

// C: mhitu.c hitmu (permdmg), uhitm.c mhitm_ad_deth (F44)
#[test]
fn deaths_touch_lowers_her_maximum_hit_points_for_good() {
    for seed in 0..200 {
        let mut w = seeded(seed);
        let here = w.hero_coord();
        let death = walk::spawn(&mut w, M::DEATH, at(here.x + 1, here.y));
        let before = w.arena.actors[w.player_id].max_hp;
        let lines = gear::said(&mut w, |w, e| {
            w.mattacku(death, e);
        });
        if !lines.iter().any(|l| l.contains("life force draining away")) {
            continue;
        }
        let hero = &mut w.arena.actors[w.player_id];
        assert!(hero.max_hp < before, "{lines:?}");
        hero.hp = hero.max_hp; // rest: the maximum stays lowered
        let kept = hero.max_hp;
        w.step_player_action(nethacked_sim::ActionAst::Wait);
        assert!(w.arena.actors[w.player_id].max_hp <= kept);
        return;
    }
    panic!("Death never drained her");
}

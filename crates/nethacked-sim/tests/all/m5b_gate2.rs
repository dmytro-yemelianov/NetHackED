//! Gate 2 of M5b: the attack calls of every trace that has them, wave 1's
//! and wave 2's, replayed whole by the function that ports them: no call
//! enters a stub, and each differs from C only by a gap that names its owner.

use nethacked_arena::ItemLocation;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::oracle::CallDiff;
use nethacked_sim::Buc;
use nethacked_types::{AttackType, TrapType};

use super::engulf_tests::known_gap;
use super::m5b_gate1::{pack, seeded, species};
use super::mattackm_tests::{replay_mattackm, replay_mdamagem};
use super::mattacku_tests::{hitmu_alone_gap, replay_hitmu, replay_mattacku};

/// Every trace that has a `call <function>` line.
fn traces_calling(function: &str) -> Vec<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let want = format!("call {function} ");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("the traces")
        .filter_map(|e| {
            let path = e.ok()?.path();
            let stem = path.file_stem()?.to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).ok()?;
            text.lines().any(|l| l.starts_with(&want)).then_some(stem)
        })
        .collect();
    names.sort();
    names
}

/// A difference that is a gap, with its owner: the gaps of the engulf
/// replays (`engulf_tests::known_gap`), of a `hitmu` alone
/// (`hitmu_alone_gap`), and the one the loader leaves.
fn gap(name: &str, d: &CallDiff) -> Option<&'static str> {
    let each = |x: &nethacked_sim::oracle::Diff| {
        // C's find_ac of the next command (allmain.c:453) is already in the
        // hero line the trace shows at the end of the call; the engine does
        // it at its next input too (actions/mod.rs)
        x.text == "hero ac"
            // a `hitmu` alone has no `mattacku` before it: hitmsg's " again"
            || x.text.contains(" again!")
            // ignite_items lights the lamp a fiery gaze reaches (M7)
            || x.text.starts_with("hero pack[")
            // the fog cloud's vapor on <9,4> (the trace's `sq region`) hides
            // the pyrolisk from the hero; the loader skips `sq region`, so no
            // cloud blocks her sight (oracle/level.rs `sq_line`, F182)
            || (name == "engulf-mm" && x.text.contains("misses it."))
    };
    if d.diffs.iter().all(each) {
        return Some("a gap of the traces' state or of M7's ignite_items");
    }
    known_gap(d).or_else(|| hitmu_alone_gap(name, d))
}

// C: mhitu.c mattacku, hitmu; mhitm.c mattackm, mdamagem
#[test]
fn every_attack_call_of_every_trace_agrees_whole() {
    let (mut calls, mut bad) = (0, Vec::new());
    for (function, replay) in [
        ("mattacku", replay_mattacku as fn(&str) -> _),
        ("mattackm", replay_mattackm),
        ("mdamagem", replay_mdamagem),
        ("hitmu", replay_hitmu),
    ] {
        for name in traces_calling(function) {
            let r = replay(&name);
            let odd = r
                .differed
                .iter()
                .filter(|d| gap(&name, d).is_none())
                .count();
            println!("{name} {function}: {}", r.summary());
            calls += r.calls;
            if odd > 0 || !r.entered.is_empty() {
                bad.push(format!("{name} {function}: {}", r.summary()));
                for d in r.differed.iter().filter(|d| gap(&name, d).is_none()) {
                    let t: Vec<_> = d.diffs.iter().map(|x| x.text.as_str()).collect();
                    bad.push(format!("  call {}: {t:?}", d.call));
                }
            }
        }
    }
    assert!(calls > 0);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// --- what the lanes of wave 2 do together -----------------------------------

#[path = "support/gear.rs"]
mod gear;
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)] // only what gear takes from it is used here
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/walk.rs"]
mod walk;
use walk::at;

// C: mhitu.c mattacku, mcastu.c castmu, mcast_psi_bolt
#[test]
fn a_kobold_shamans_psi_bolt_reaches_her_through_mattacku() {
    for seed in 0..300 {
        let mut w = seeded(seed);
        let here = w.hero_coord();
        let shaman = walk::spawn(&mut w, M::KOBOLD_SHAMAN, at(here.x + 1, here.y));
        let before = w.arena.actors[w.player_id].hp;
        // a level 2 caster always fumbles (rn2(ml * 10) < 20, mcastu.c:208)
        w.arena.actors[shaman].level = 10;
        (
            w.arena.actors[shaman].mon.mux,
            w.arena.actors[shaman].mon.muy,
        ) = (here.x as i16, here.y as i16);
        let lines = gear::said(&mut w, |w, e| {
            w.mattacku(shaman, e);
        });

        if lines.iter().any(|l| l.contains("head suddenly aches")) {
            assert!(w.arena.actors[w.player_id].hp < before, "{lines:?}");
            return;
        }
    }
    panic!("no psi bolt reached her");
}

// C: mhitu.c mattacku, steal.c steal, muse.c find_defensive, use_defensive
#[test]
fn a_hurt_nymph_with_a_wand_of_digging_robs_her_and_is_gone() {
    for seed in 0..400 {
        let mut w = seeded(seed);
        let loot = pack(&mut w, K::DAGGER, 1);
        let here = w.hero_coord();
        let nymph = walk::spawn(&mut w, M::WOOD_NYMPH, at(here.x + 1, here.y));
        let wand = gear::give(&mut w, nymph, K::WAN_DIGGING, Buc::Uncursed, 3);
        w.arena.actors[nymph].hp = 2;
        let mut events = Vec::new();
        w.mattacku(nymph, &mut events);
        let robbed = w
            .arena
            .items
            .get(loot)
            .is_some_and(|i| i.location == ItemLocation::CarriedBy(nymph));
        if !robbed {
            continue;
        }
        w.take_entered_stubs();
        w.dochugw(nymph, true, &mut events);
        // she is away from her, with the loot and the wand, or in the hole
        // the wand made
        let away = w.arena.actors[nymph].coord;
        let dug = w
            .level
            .traps
            .get(&away)
            .is_some_and(|t| t.trap_type == TrapType::Hole);
        let kept = w
            .arena
            .items
            .get(loot)
            .is_some_and(|i| i.location == ItemLocation::CarriedBy(nymph));
        let used = w.arena.items.get(wand).is_none_or(|i| i.enchantment < 3);
        assert!(kept && (away.x.abs_diff(here.x) > 1 || dug || used));
        return;
    }
    panic!("the nymph never robbed her");
}

// C: mthrowu.c breamu, muse.c find_defensive, use_defensive, potion.c peffects
#[test]
fn a_hurt_nazgul_quaffs_healing_after_her_breath() {
    for seed in 0..200 {
        let mut w = seeded(seed);
        let here = w.hero_coord();
        let nazgul = walk::spawn(&mut w, M::NAZGUL, at(here.x + 4, here.y));
        let potion = gear::give(&mut w, nazgul, K::POT_HEALING, Buc::Uncursed, 0);
        let breath = species(&w, nazgul, AttackType::Breath);
        gear::said(&mut w, |w, e| {
            w.breamu(nazgul, &breath, e);
        });
        let max = w.arena.actors[nazgul].max_hp;
        w.arena.actors[nazgul].hp = 2.min(max);
        let hurt = w.arena.actors[nazgul].hp;
        if !w.find_defensive(nazgul, false) {
            continue;
        }
        let lines = gear::said(&mut w, |w, e| {
            w.use_defensive(nazgul, e);
        });
        assert!(w.arena.actors[nazgul].hp > hurt, "{lines:?}");
        assert!(w.arena.items.get(potion).is_none(), "the potion is used up");
        return;
    }
    panic!("the Nazgul never found its potion");
}

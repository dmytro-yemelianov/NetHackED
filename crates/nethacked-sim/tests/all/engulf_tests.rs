//! E1: engulfing, gazes and passive responses (C mhitu.c `gulpmu`,
//! `expels`, `gazemu`, `passiveum`; mhitm.c `gulpmm`, `gazemm`,
//! `passivemm`; uhitm.c `passive`, `mhitm_ad_dgst`, `mhitm_ad_stck`,
//! `mhitm_ad_wrap`), against the `engulf-*` traces and C's lines.

#[path = "support/c_attack.rs"]
mod c_attack;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::mon_types::{DoorTools, MAttk, MMove};
use nethacked_sim::oracle::{self, load_mhitm_table, replay_calls, replay_mhitm};
use nethacked_sim::oracle::{CallArgs, CallDiff, CallOutcome, CallReport, CallRet};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::{Attack, AttackType, Coord, DamageType};

use c_attack::{c_at, call_attack};
use walk::{at, give, grant, room, spawn, HERO};

fn lines(events: &[GameEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::LogMessage { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn said(events: &[GameEvent], line: &str) -> bool {
    lines(events).iter().any(|l| l == line)
}

/// The object of the `name` argument: C's `o_id`, `None` for 0.
fn obj(w: &SimulationWorld, a: &CallArgs, name: &str) -> Option<nethacked_arena::ItemId> {
    let o_id = a.int(name) as u32;
    let found = w.arena.items.iter().find(|(_, i)| i.obj.o_id == o_id);
    found.map(|(id, _)| id).filter(|_| o_id != 0)
}

fn replay(name: &str, function: &str) -> CallReport {
    let t = oracle::load(name);
    replay_calls(&t, function, |w, a| {
        let mon = a.mon.expect("the monster");
        let mut events = Vec::new();
        let ret = match function {
            "gulpmu" => CallRet::Int(i64::from(w.gulpmu(mon, &call_attack(a), &mut events).0)),
            "gazemu" => CallRet::Int(i64::from(w.gazemu(mon, &call_attack(a), &mut events).0)),
            "expels" => {
                let mdat = a.mndx(w, "mdat");
                w.expels(mon, mdat, a.flag("message"), &mut events);
                CallRet::Void
            }
            "passive" => {
                let weapon = obj(w, a, "weapon");
                let (hit, alive) = (a.flag("mhitb"), a.flag("maliveb"));
                let (at, gone) = (c_at(a.int("aatyp")), a.flag("wep_was_destroyed"));
                let r = w.passive(mon, weapon, hit, alive, at, gone, &mut events);
                CallRet::Int(i64::from(r))
            }
            "gulpmm" | "gazemm" => {
                let mdef = a.actor(w, "mdef").expect("the defender");
                // the trace records no gv.vis: mattackm sets it (mhitm.c:358)
                w.attack.vis = w.mattackm_vis(mon, mdef);
                let mattk = call_attack(a);
                let r = match function {
                    "gulpmm" => w.gulpmm(mon, &mattk, mdef, &mut events),
                    _ => w.gazemm(mon, &mattk, mdef, &mut events),
                };
                CallRet::Int(i64::from(r.0))
            }
            _ => unreachable!("{function}"),
        };
        CallOutcome::new(ret, events)
    })
}

/// Why a call that differs from C does, when it is a gap of another card
/// or of the traces.
pub(crate) fn known_gap(d: &CallDiff) -> Option<&'static str> {
    let texts: Vec<&str> = d.diffs.iter().map(|x| x.text.as_str()).collect();
    let any = |s: &str| texts.iter().any(|t| t.contains(s));
    if any("OK, so you don't die.") {
        // the traces are played in wizard mode, whose done() asks "Die?"
        return Some("the wizard mode's `Die?` answered no (end.c:1112): C's hero lives on, the engine's game ends (F188, later M8)");
    }
    if texts == ["hero uswldtim"] {
        // end.c:1093 adjattrib(A_CON, -1), and gulpmu's uswldtim reads
        // ACURR(A_CON) (mhitu.c:1385): the replay keeps the Con it began with
        return Some("the Con the life saving took, which the kit does not write (oraclestate.h orc_hero_text writes no Con)");
    }
    if any("catches light!") || texts.iter().all(|t| t.starts_with("hero pack[")) {
        return Some("ignite_items, the lamp a fiery gaze lights (M7), and its timer");
    }
    None
}

/// Every call of `function` in the traces agrees with C, the stubs of
/// other cards and the known gaps aside.
fn agrees(function: &str, traces: &[&str], stubs: &[&str]) -> usize {
    let mut calls = 0;
    for name in traces {
        let r = replay(name, function);
        println!("{name} {function}: {}", r.summary());
        calls += r.calls;
        for d in &r.differed {
            let gap = known_gap(d);
            println!("  call {}: {gap:?}", d.call);
            assert!(gap.is_some(), "{name} {function}: {}", r.summary());
        }
        let others = r.entered.keys().all(|k| stubs.contains(&k.as_str()));
        assert!(others, "{name} {function}: {}", r.summary());
    }
    calls
}

// C: mhitu.c gulpmu, expels
#[test]
fn every_gulpmu_and_expels_of_the_engulf_traces_agrees_with_c() {
    let traces = ["engulf-fog", "engulf-ochre", "engulf-worm"];
    assert!(agrees("gulpmu", &traces, &[]) > 0);
    assert!(agrees("expels", &traces, &[]) > 0);
}

// C: mhitu.c gazemu
#[test]
fn every_gazemu_of_the_gaze_traces_agrees_with_c() {
    // make_confused is X5's stub (afflict/branches.rs)
    let traces = ["engulf-gaze", "engulf-medusa"];
    assert!(agrees("gazemu", &traces, &["make_confused"]) > 0);
}

// C: mhitm.c gulpmm, gazemm
#[test]
fn the_gulpmm_and_gazemm_of_the_mm_trace_agree_with_c() {
    assert!(agrees("gulpmm", &["engulf-mm"], &[]) > 0);
    assert!(agrees("gazemm", &["engulf-mm"], &[]) > 0);
}

// C: uhitm.c passive
#[test]
fn every_passive_of_the_engulf_traces_agrees_with_c() {
    let traces = ["engulf-acid", "engulf-cube", "engulf-eye", "engulf-ochre"];
    assert!(agrees("passive", &traces, &["erode_obj"]) > 0);
}

/// The `mattacku` of the engulf traces, through `gulpmu`, `gazemu` and
/// `passiveum`.
// C: mhitu.c mattacku
#[test]
fn every_mattacku_of_the_engulf_traces_agrees_with_c() {
    let traces = [
        "engulf-cube",
        "engulf-fog",
        "engulf-gaze",
        "engulf-medusa",
        "engulf-ochre",
    ];
    for name in traces.into_iter().chain(["engulf-worm"]) {
        let r = crate::mattacku_tests::replay_mattacku(name);
        println!("{name} mattacku: {}", r.summary());
        assert!(
            r.calls > 0 && r.differed.iter().all(|d| known_gap(d).is_some()),
            "{name}: {}",
            r.summary()
        );
    }
}

/// The 36 rows of C's three handlers: uhitm, mhitu and mhitm, each with
/// and without magic cancellation.
// C: uhitm.c mhitm_ad_dgst, mhitm_ad_stck, mhitm_ad_wrap
#[test]
fn the_mhitm_rows_of_dgst_stck_and_wrap_agree_with_c() {
    let rows = load_mhitm_table();
    let ad = |h: &str| match h {
        "dgst" => Some(DamageType::Digest),
        "stck" => Some(DamageType::Sticky),
        "wrap" => Some(DamageType::Wrap),
        _ => None,
    };
    let (mut replayed, mut bad) = (std::collections::BTreeSet::new(), Vec::new());
    for (i, row) in rows.iter().enumerate() {
        let Some(ad) = ad(&row.handler) else {
            continue;
        };
        let what = format!("{} {} {i}", row.handler, row.branch);
        if !crate::theft_tests::staged_as_c_left_it(&rows, i) {
            println!("{what}: staged before the last row's change, not compared");
            continue;
        }
        let mut row = row.clone();
        for d in &mut row.draws {
            d.func = d.func.rsplit(' ').next().unwrap_or_default().to_string();
        }
        let report = replay_mhitm(&row, |w, r| {
            let (magr, mdef) = (r.magr_in(w), r.mdef_in(w));
            let mut mhm = r.mhm_before();
            let mut events = Vec::new();
            w.mhitm_adtyping(magr, &r.attack(ad), mdef, &mut mhm, &mut events);
            (mhm, events)
        });
        if report.agreed != report.calls {
            bad.push(format!("{what}: {}", report.summary()));
        }
        replayed.insert(format!("{} {}", row.handler, row.branch));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
    // each handler's three branches: uhitm, mhitu and mhitm
    assert_eq!(replayed.len(), 9, "{replayed:?}");
}

/// The species' index in the ruleset (C `monsndx`).
fn mndx(w: &SimulationWorld, id: M) -> Option<usize> {
    w.ruleset.monsters.iter().position(|d| d.id == Some(id))
}

fn attack(at: AttackType, ad: DamageType, n: u8, d: u8) -> Attack {
    Attack { at, ad, n, d }
}

fn east() -> Coord {
    at(HERO.0 + 1, HERO.1)
}

/// The lit room of `walk`, seen.
fn lit_room() -> SimulationWorld {
    let mut w = room();
    w.vision_recalc();
    w
}

/// Engulfs the hero with `mon`'s engulfing attack until it holds her
/// (C gulpmu's `engulf_target` and `failed_grab` may let her go).
fn swallowed_by(w: &mut SimulationWorld, mon: ActorId, mattk: &Attack) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..20 {
        events.clear();
        w.gulpmu(mon, mattk, &mut events);
        if w.plight.uswallow {
            break;
        }
    }
    assert!(w.plight.uswallow, "{events:?}");
    events
}

/// C mhitu.c:1351, 1387-1395: a fog cloud engulfs the hero, who stands on
/// its square, inside it for at least two turns.
#[test]
fn a_fog_cloud_engulfs_the_hero_and_expels_her_after_the_time_it_drew() {
    let mut w = lit_room();
    let fog = spawn(&mut w, M::FOG_CLOUD, east());
    let mattk = attack(AttackType::Engulf, DamageType::Phys, 1, 6);
    let events = swallowed_by(&mut w, fog, &mattk);
    assert!(said(&events, "The fog cloud engulfs you!"), "{events:?}");
    assert_eq!(w.plight.ustuck, Some(fog));
    assert_eq!(w.arena.actors[fog].coord, w.hero_coord());
    assert!(w.plight.uswldtim >= 2);
    let mut events = Vec::new();
    w.expels(fog, mndx(&w, M::FOG_CLOUD), true, &mut events);
    assert!(
        said(&events, "You get expelled from the fog cloud!"),
        "{events:?}"
    );
    assert!(!w.plight.uswallow && w.plight.ustuck.is_none());
    assert_eq!(w.plight.uswldtim, 0);
    assert_ne!(w.arena.actors[fog].coord, w.hero_coord());
}

/// C mhitu.c:1409-1425: a purple worm digests a hero whose time is up,
/// unless she has slow digestion, which it does not like.
#[test]
fn slow_digestion_makes_the_worm_regurgitate_her() {
    let mut w = lit_room();
    let worm = spawn(&mut w, M::PURPLE_WORM, east());
    let mattk = attack(AttackType::Engulf, DamageType::Digest, 1, 10);
    swallowed_by(&mut w, worm, &mattk);
    grant(&mut w, Prop::SlowDigestion);
    w.plight.uswldtim = 0;
    let mut events = Vec::new();
    w.gulpmu(worm, &mattk, &mut events);
    assert!(said(&events, "You get regurgitated!"), "{events:?}");
    let taste = "Obviously the purple worm doesn't like your taste.";
    assert!(said(&events, taste), "{events:?}");
    assert!(!w.plight.uswallow);
}

/// C mhitu.c:1427-1433: inside a purple worm whose time is up, the hero is
/// digested.
#[test]
fn a_purple_worm_digests_the_hero_when_the_time_runs_out() {
    let mut w = lit_room();
    let worm = spawn(&mut w, M::PURPLE_WORM, east());
    let mattk = attack(AttackType::Engulf, DamageType::Digest, 1, 10);
    swallowed_by(&mut w, worm, &mattk);
    w.plight.uswldtim = 0;
    let mut events = Vec::new();
    w.gulpmu(worm, &mattk, &mut events);
    assert!(
        said(&events, "The purple worm totally digests you!"),
        "{events:?}"
    );
    assert!(w.ending.game.is_some(), "she is digested");
}

/// The hero wears an amulet of life saving.
fn wear_lifesaver(w: &mut SimulationWorld) {
    let amulet = give(w, w.player_id, K::AMULET_OF_LIFE_SAVING);
    w.setworn(Some(amulet), nethacked_sim::WornMask::W_AMUL);
    assert!(w.lifesaved());
}

/// C end.c:746-748 savelife: a swallowed hero whose amulet saves her is
/// expelled at once, whatever time the engulfer had left (u.uswldtim), so
/// gulpmu's end finds her out (mhitu.c:1564, "life-saving has already
/// expelled swallowed hero").
#[test]
fn a_life_saved_hero_is_expelled_from_her_engulfer() {
    let mut w = lit_room();
    let worm = spawn(&mut w, M::PURPLE_WORM, east());
    let mattk = attack(AttackType::Engulf, DamageType::Digest, 1, 10);
    swallowed_by(&mut w, worm, &mattk);
    wear_lifesaver(&mut w);
    w.plight.uswldtim = 5;
    let events = w.end_game(
        nethacked_sim::EndHow::Died,
        nethacked_sim::Killer::an("purple worm"),
    );
    let l = lines(&events);
    assert_eq!(
        l[l.len() - 2..],
        ["The medallion crumbles to dust!", "You get regurgitated!"],
        "{l:?}"
    );
    assert!(w.ending.game.is_none());
    assert!(!w.plight.uswallow && w.plight.ustuck.is_none());
    assert_ne!(w.arena.actors[worm].coord, w.hero_coord());
    assert_eq!(w.multi_reason(), Some("attempting to cheat Death"));
}

/// C end.c:749-754 savelife: a held hero whose amulet saves her is let go,
/// "%s releases you.", and the holder waits before it grabs again (mon.c
/// unstuck).
#[test]
fn a_life_saved_hero_is_released_by_her_holder() {
    let mut w = lit_room();
    let owlbear = spawn(&mut w, M::OWLBEAR, east());
    w.set_ustuck(Some(owlbear));
    wear_lifesaver(&mut w);
    let events = w.end_game(
        nethacked_sim::EndHow::Died,
        nethacked_sim::Killer::an("owlbear"),
    );
    let l = lines(&events);
    assert_eq!(
        l.last().map(String::as_str),
        Some("The owlbear releases you."),
        "{l:?}"
    );
    assert!(w.ending.game.is_none());
    assert!(w.plight.ustuck.is_none());
    assert!((1..=2).contains(&w.arena.actors[owlbear].mspec_used));
}

/// C end.c:724-742 savelife: a sickness with one turn left is cured (one
/// with more is not), a lava trap is let go and HUnchanging is cleared.
#[test]
fn life_saving_cures_a_last_turn_sickness_and_lets_go_of_lava() {
    for (left, cured) in [(1, true), (2, false)] {
        let mut w = lit_room();
        let mut events = Vec::new();
        w.make_sick(left, None, false, 2, &mut events); // C SICK_NONVOMITABLE
        w.plight.utrap = 3;
        w.plight.utraptype = nethacked_sim::sight::UTrapType::Lava;
        w.hero_props.get_mut(Prop::Unchanging).intrinsic = 7;
        wear_lifesaver(&mut w);
        w.end_game(
            nethacked_sim::EndHow::Died,
            nethacked_sim::Killer::an("illness"),
        );
        assert!(w.ending.game.is_none());
        let sick = w.hero_props.get(Prop::Sick).intrinsic;
        assert_eq!(sick == 0 && w.plight.usick_type == 0, cured, "{left}");
        assert_eq!(w.plight.utrap, 0);
        assert_eq!(w.plight.utraptype, nethacked_sim::sight::UTrapType::None);
        assert_eq!(w.hero_props.get(Prop::Unchanging).intrinsic, 0);
    }
}

/// C monmove.c:1649-1654: an engulfer that moves carries the hero inside.
#[test]
fn an_engulfer_that_moves_carries_the_hero_with_it() {
    let mut w = lit_room();
    let fog = spawn(&mut w, M::FOG_CLOUD, east());
    let mattk = attack(AttackType::Engulf, DamageType::Phys, 1, 6);
    swallowed_by(&mut w, fog, &mattk);
    let to = at(HERO.0 + 3, HERO.1);
    let from = w.arena.actors[fog].coord;
    w.arena.actors[fog].coord = to;
    let mut events = Vec::new();
    let can = DoorTools {
        tunnel: false,
        unlock: false,
        open: false,
    };
    w.postmov(fog, from, MMove::Moved, 0, can, &mut events);
    assert_eq!(w.hero_coord(), to);
}

/// C mhitu.c:1361-1368: a trapped hero is freed when she is engulfed.
#[test]
fn a_trapped_hero_is_freed_when_swallowed() {
    let mut w = lit_room();
    w.plight.utrap = 4;
    let fog = spawn(&mut w, M::FOG_CLOUD, east());
    let mattk = attack(AttackType::Engulf, DamageType::Phys, 1, 6);
    let events = swallowed_by(&mut w, fog, &mattk);
    assert!(
        said(&events, "You are released from the trap!"),
        "{events:?}"
    );
    assert_eq!(w.plight.utrap, 0);
}

/// C mhitu.c gulp_blnd_check (do_wear.c:1526): inside a dust vortex, a
/// hero who can see again is blinded at once by its engulfing attack, which
/// takes none of her time inside.
#[test]
fn a_blindfold_removed_inside_a_blinding_engulfer_reblinds_her() {
    let mut w = lit_room();
    let at = ItemLocation::CarriedBy(w.player_id);
    let item = w
        .ruleset
        .create_item_record_by_id(K::BLINDFOLD, at, Buc::Uncursed)
        .unwrap();
    let fold = w.arena.spawn_item(item);
    let index = |w: &SimulationWorld| {
        let carried = w.arena.items_carried_by(w.player_id);
        carried.iter().position(|c| *c == fold).unwrap()
    };
    w.step_player_action(ActionAst::PutOn {
        item: index(&w),
        hand: None,
    });
    assert!(w.blind());
    let vortex = spawn(&mut w, M::DUST_VORTEX, east());
    w.arena.actors[vortex].coord = w.hero_coord();
    w.set_ustuck(Some(vortex));
    w.plight.uswallow = true;
    w.plight.uswldtim = 5;
    let events = w.step_player_action(ActionAst::Remove(index(&w)));
    // C gulpmu's AD_BLND, mhitu.c:1477
    assert!(
        said(&events, "You can't see in here!"),
        "{:?}",
        lines(&events)
    );
    assert_eq!(w.plight.uswldtim, 5, "C ++u.uswldtim before gulpmu's --");
    let mut w = lit_room();
    let mut events = Vec::new();
    assert!(!w.gulp_blnd_check(&mut events), "not engulfed");
}

/// An engulfed hero is saved inside her engulfer.
#[test]
fn an_engulfed_hero_survives_save_and_load() {
    let mut w = lit_room();
    let fog = spawn(&mut w, M::FOG_CLOUD, east());
    let mattk = attack(AttackType::Engulf, DamageType::Phys, 1, 6);
    swallowed_by(&mut w, fog, &mattk);
    let tim = w.plight.uswldtim;
    let json = serde_json::to_string(&w).expect("serialize");
    let back: SimulationWorld = serde_json::from_str(&json).expect("deserialize");
    assert!(back.plight.uswallow);
    assert_eq!(back.plight.ustuck, Some(fog));
    assert_eq!(back.plight.uswldtim, tim);
}

/// C mon.c:5411-5440: an engulfer that turns into a solid form without an
/// engulfing attack; she breaks out of it, which is left almost dead.
#[test]
fn a_swallower_that_changes_shape_expels_her() {
    let mut w = lit_room();
    let fog = spawn(&mut w, M::FOG_CLOUD, east());
    let mattk = attack(AttackType::Engulf, DamageType::Phys, 1, 6);
    swallowed_by(&mut w, fog, &mattk);
    let mut events = Vec::new();
    assert!(w.newcham(fog, mndx(&w, M::NEWT), 0, false, &mut events));
    assert!(
        said(&events, "You emerge from the fog cloud!"),
        "{events:?}"
    );
    assert!(!w.plight.uswallow);
    assert_eq!(w.arena.actors[fog].hp, 1);
}

/// C mhitm.c:878-905, 950-960 (F168): a fog cloud swallows a newt that
/// lives; both are put back where they were, "The newt is expelled!".
#[test]
fn a_fog_cloud_swallows_a_monster_and_puts_it_back() {
    let mut w = lit_room();
    let (from, to) = (at(HERO.0 + 2, HERO.1), at(HERO.0 + 3, HERO.1));
    let fog = spawn(&mut w, M::FOG_CLOUD, from);
    let newt = spawn(&mut w, M::NEWT, to);
    (w.arena.actors[newt].hp, w.arena.actors[newt].max_hp) = (100, 100);
    w.attack.vis = true;
    let mut events = Vec::new();
    let engulf = attack(AttackType::Engulf, DamageType::Phys, 1, 6);
    let r = w.gulpmm(fog, &engulf, newt, &mut events);
    assert!(
        said(&events, "The fog cloud engulfs the newt."),
        "{events:?}"
    );
    assert!(said(&events, "The newt is expelled!"), "{events:?}");
    assert!(!r.contains(MAttk::DEF_DIED));
    assert!(w.attack.off_map.is_none());
    assert_eq!(w.arena.actors[fog].coord, from);
    assert_eq!(w.arena.actors[newt].coord, to);
}

/// C mhitm.c:913-946: a swallowed monster that dies leaves its engulfer
/// on its square.
#[test]
fn a_swallowed_monster_that_dies_leaves_the_engulfer_on_its_square() {
    let mut w = lit_room();
    let to = at(HERO.0 + 3, HERO.1);
    let fog = spawn(&mut w, M::FOG_CLOUD, at(HERO.0 + 2, HERO.1));
    let newt = spawn(&mut w, M::NEWT, to);
    w.arena.actors[newt].hp = 1;
    w.attack.vis = true;
    let mut events = Vec::new();
    let engulf = attack(AttackType::Engulf, DamageType::Phys, 1, 6);
    let r = w.gulpmm(fog, &engulf, newt, &mut events);
    assert!(r.contains(MAttk::DEF_DIED), "{events:?}");
    assert_eq!(w.arena.actors[fog].coord, to);
    assert_eq!(w.actor_at(to), Some(fog));
}

/// C uhitm.c:4530-4580: a tame purple worm swallows a newt whole, burps,
/// and is fed by its corpse.
#[test]
fn a_purple_worm_swallows_a_monster_whole() {
    let mut w = lit_room();
    let worm = spawn(&mut w, M::PURPLE_WORM, at(HERO.0 + 2, HERO.1));
    w.newedog(worm);
    w.initedog(worm, true);
    let newt = spawn(&mut w, M::NEWT, at(HERO.0 + 3, HERO.1));
    let before = w.arena.actors[worm].mon.edog.as_ref().unwrap().hungrytime;
    w.attack.vis = true;
    let mut fed = false;
    let mut events = Vec::new();
    for _ in 0..40 {
        let mut mhm = nethacked_sim::mhitm_ad::MhitmData::default();
        let dgst = attack(AttackType::Engulf, DamageType::Digest, 1, 10);
        w.mhitm_ad_dgst(worm, &dgst, newt, &mut mhm, &mut events);
        assert_eq!(
            mhm.damage, w.arena.actors[newt].hp as i32,
            "all its hit points"
        );
        let after = w.arena.actors[worm].mon.edog.as_ref().unwrap().hungrytime;
        if after > before {
            fed = true;
            break;
        }
    }
    assert!(said(&events, "\"Burrrrp!\""), "{events:?}");
    assert!(fed, "corpse_chance gave it a corpse to eat");
}

/// C mon.c:3792-3793: a vampire that rises from its fog cloud lets the hero
/// out of it.
#[test]
fn a_vampire_that_rises_from_a_fog_cloud_expels_her() {
    let mut w = lit_room();
    let fog = spawn(&mut w, M::FOG_CLOUD, east());
    let vampire = nethacked_arena::ActorSpecies::Vanilla("VAMPIRE".into());
    w.arena.actors[fog].mon.cham = Some(vampire);
    let mattk = attack(AttackType::Engulf, DamageType::Phys, 1, 6);
    swallowed_by(&mut w, fog, &mattk);
    let mut events = Vec::new();
    assert!(w.vamprises(fog, &mut events), "{events:?}");
    assert!(!w.plight.uswallow);
    assert_eq!(w.plight.ustuck, None);
    let form = w.ruleset.monster_for_actor(&w.arena.actors[fog]);
    assert_eq!(form.and_then(|d| d.id), Some(M::VAMPIRE));
}

/// C mon.c:5441-5450: a holder changed into a form that does not stick lets
/// the hero go.
#[test]
fn a_holder_that_is_changed_into_something_that_does_not_stick_lets_go() {
    let mut w = lit_room();
    let mimic = spawn(&mut w, M::LARGE_MIMIC, east());
    w.set_ustuck(Some(mimic));
    let mut events = Vec::new();
    assert!(w.newcham(mimic, mndx(&w, M::NEWT), 0, false, &mut events));
    assert_eq!(w.plight.ustuck, None, "{events:?}");
}

/// C mhitu.c:1573-1584: a hero in a huge form is let out at once; the
/// engine has no form of the hero before M7.
#[test]
#[ignore = "needs M7's forms"]
fn a_hero_in_a_huge_form_is_expelled_at_once() {}

/// The turns of the traces whose pets fought a monster with a passive
/// response play whole: `passivemm` (mhitm.c) answers the pet's blow.
#[test]
fn the_traces_of_a_pet_that_fights_play_whole() {
    for name in ["pet-swap", "pet-tame"] {
        let r = oracle::replay_turns(&oracle::load(name));
        assert!(r.difference.is_none(), "{name}: {:?}", r.difference);
        assert!(r.agreed > 0, "{name}");
    }
}

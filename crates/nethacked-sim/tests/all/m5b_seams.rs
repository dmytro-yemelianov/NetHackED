//! M5b's seams (card X1): the state the attacks of monsters need, and the
//! dispatch of `mhitm_adtyping` to the 39 handlers.

use nethacked_arena::ActorId;
use nethacked_data::{create_monster_record, MonsterSpeciesId};
use nethacked_sim::attack_state::PlnMsg;
use nethacked_sim::mhitm_ad::MhitmData;
use nethacked_sim::mon_types::MAttk;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Attack, AttackType, Coord, DamageType as D};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    one_hero::new(11)
}

fn spawn(sim: &mut SimulationWorld, c: Coord) -> ActorId {
    let rec = create_monster_record(MonsterSpeciesId::JACKAL, c, &mut sim.rng.clone());
    sim.arena.spawn_actor(rec)
}

fn reload(w: &SimulationWorld) -> SimulationWorld {
    let json = w.to_save_json().unwrap();
    SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap()
}

#[test]
fn a_new_hero_is_neither_held_nor_swallowed() {
    let w = world();
    assert!(w.plight.ustuck.is_none() && !w.plight.uswallow);
    assert_eq!(w.plight.uswldtim, 0);
    assert!(w.plight.ulycn.is_none());
    assert!(!w.plight.uevent.udemigod && w.plight.udg_cnt == 0);
    assert_eq!(w.attack, Default::default());
}

#[test]
fn a_long_worm_table_survives_save_and_level_change() {
    let mut w = world();
    assert_eq!(w.worms.segments.len(), 32);
    w.worms.segments[3] = vec![Coord::new_unchecked(4, 5), Coord::new_unchecked(5, 5)];
    w.worms.growtime[3] = 77;
    let mut back = reload(&w);
    assert_eq!(back.worms, w.worms);
    // the stairs down and up again keep the table of this level
    let down = back.level.stairs_down;
    back.arena.actors.get_mut(back.player_id).unwrap().coord = down;
    back.step_player_action(ActionAst::Descend);
    assert_eq!(back.depth, 2);
    // the level below has its own table (GR9-4)
    assert!(back.worms.segments[3].is_empty());
    back.step_player_action(ActionAst::Ascend);
    assert_eq!(back.worms.segments[3].len(), 2);
    assert_eq!(back.worms.growtime[3], 77);
}

#[test]
fn seen_resistance_survives_save() {
    let mut w = world();
    let id = spawn(&mut w, Coord::new_unchecked(10, 10));
    w.arena.actors[id].mon.seen_resistance = 0x5;
    w.arena.actors[id].mon.wormno = 2;
    let back = reload(&w);
    let m = &back.arena.actors[id].mon;
    assert_eq!((m.seen_resistance, m.wormno), (0x5, 2));
}

#[test]
fn every_damage_type_reaches_its_handler() {
    let mut w = world();
    let a = spawn(&mut w, Coord::new_unchecked(10, 10));
    let b = spawn(&mut w, Coord::new_unchecked(11, 10));
    let table = [
        (D::Fire, "mhitm_ad_fire"),
        (D::Cold, "mhitm_ad_cold"),
        (D::Elec, "mhitm_ad_elec"),
        (D::Acid, "mhitm_ad_acid"),
        (D::Rust, "mhitm_ad_rust"),
        (D::Corrode, "mhitm_ad_corr"),
        (D::Decay, "mhitm_ad_dcay"),
        (D::Disenchant, "mhitm_ad_ench"),
        (D::DrainEnergy, "mhitm_ad_dren"),
        (D::DrainStr, "mhitm_ad_drst"),
        (D::DrainDex, "mhitm_ad_drst"),
        (D::DrainCon, "mhitm_ad_drst"),
        (D::DrainLife, "mhitm_ad_drli"),
        (D::Stone, "mhitm_ad_ston"),
        (D::Sleep, "mhitm_ad_slee"),
        (D::Paralyze, "mhitm_ad_plys"),
        (D::Slow, "mhitm_ad_slow"),
        (D::Confuse, "mhitm_ad_conf"),
        (D::Stun, "mhitm_ad_stun"),
        (D::Blind, "mhitm_ad_blnd"),
        (D::Slime, "mhitm_ad_slim"),
        (D::Death, "mhitm_ad_deth"),
        // C mhitm_ad_heal and mhitm_ad_legs on a monster: mhitm_ad_phys
        (D::Heal, "mhitm_ad_phys"),
        (D::Legs, "mhitm_ad_phys"),
        (D::Digest, "mhitm_ad_dgst"),
        (D::Sticky, "mhitm_ad_stck"),
        (D::Wrap, "mhitm_ad_wrap"),
        (D::Lycanthropy, "mhitm_ad_were"),
    ];
    for (ad, name) in table {
        w.take_entered_stubs();
        let attack = Attack {
            at: AttackType::Claw,
            ad,
            n: 1,
            d: 4,
        };
        let mut mhm = MhitmData {
            damage: 7,
            ..Default::default()
        };
        w.mhitm_adtyping(a, &attack, b, &mut mhm, &mut Vec::new());
        let entered = w.take_entered_stubs();
        let handlers: Vec<_> = entered
            .iter()
            .filter(|s| s.starts_with("mhitm_ad_"))
            .collect();
        if !handlers.contains(&&name) {
            // ported: the handler is no stub now (it may enter one C calls, as
            // mhitm_ad_stun calls mhitm_ad_phys), and its card's tests replay
            // its C rows through this dispatch (elements_tests, afflictions_tests)
            continue;
        }
        assert_eq!(handlers, [&name], "{ad:?}");
        assert_eq!(mhm.damage, 7, "{ad:?}: a monster defender keeps its damage");
    }
    // H1 ported mhitm_ad_phys: a bare claw on a monster keeps its damage
    w.take_entered_stubs();
    let claw = Attack {
        at: AttackType::Claw,
        ad: D::Phys,
        n: 1,
        d: 4,
    };
    let mut mhm = MhitmData {
        damage: 7,
        ..Default::default()
    };
    w.mhitm_adtyping(a, &claw, b, &mut mhm, &mut Vec::new());
    assert!(w.take_entered_stubs().is_empty());
    assert_eq!(mhm.damage, 7);
    // C's default: no handler, damage 0
    for ad in [
        D::Clerical,
        D::Spell,
        D::MagicMissile,
        D::Disintegrate,
        D::RandomBreath,
        D::Cancel,
    ] {
        w.take_entered_stubs();
        let attack = Attack {
            at: AttackType::Claw,
            ad,
            n: 1,
            d: 4,
        };
        let mut mhm = MhitmData {
            damage: 7,
            ..Default::default()
        };
        w.mhitm_adtyping(a, &attack, b, &mut mhm, &mut Vec::new());
        assert!(w.take_entered_stubs().is_empty(), "{ad:?}");
        assert_eq!(mhm.damage, 0, "{ad:?}");
    }
}

#[test]
fn a_bare_claw_on_the_hero_keeps_its_damage_and_hits() {
    let mut w = world();
    let a = spawn(&mut w, Coord::new_unchecked(10, 10));
    let hero = w.player_id;
    let attack = Attack {
        at: AttackType::Claw,
        ad: D::Phys,
        n: 1,
        d: 4,
    };
    let mut mhm = MhitmData {
        damage: 5,
        ..Default::default()
    };
    w.take_entered_stubs();
    w.mhitm_adtyping(a, &attack, hero, &mut mhm, &mut Vec::new());
    assert!(w.take_entered_stubs().is_empty(), "H1 ported mhitm_ad_phys");
    assert_eq!((mhm.damage, mhm.done), (5, false));
    assert!(mhm.hitflags.contains(MAttk::HIT));
}

#[test]
fn last_msg_survives_a_command() {
    let mut w = world();
    assert_eq!(w.attack.last_msg, PlnMsg::Unknown);
    w.attack.last_msg = PlnMsg::TowerOfFlame;
    w.step_player_action(ActionAst::Wait);
    assert_eq!(w.attack.last_msg, PlnMsg::TowerOfFlame);
    assert_eq!(reload(&w).attack.last_msg, PlnMsg::TowerOfFlame);
}

// C: rm.h m_at; X5: `attack.off_map` is saved (m_at's skip is tested in monmove/reach.rs)
#[test]
fn off_map_survives_a_save() {
    let mut w = world();
    let c = Coord::new_unchecked(10, 10);
    let m = spawn(&mut w, c);
    assert_eq!(w.attack.off_map, None);
    w.attack.off_map = Some(m);
    assert_eq!(reload(&w).attack.off_map, Some(m));
}

// C: wizard.c wizapp[]
#[test]
fn wizapp_runs_from_human_to_trapper() {
    use nethacked_data::{MonsterSpeciesId as M, WIZAPP};
    assert_eq!(
        (WIZAPP.len(), WIZAPP[0], WIZAPP[11]),
        (12, M::HUMAN, M::TRAPPER)
    );
}

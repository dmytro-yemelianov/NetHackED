//! H1: a monster's attacks on the hero (C mhitu.c `mattacku`, `hitmu`, and
//! uhitm.c `mhitm_ad_phys`), against the `hit-*` traces, the `mhitm` table and
//! the rules C keeps in `mattacku`.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use std::collections::BTreeSet;

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::oracle::{
    self, load_mhitm_table, replay_calls, replay_mhitm, CallArgs, CallOutcome, CallReport, CallRet,
};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Attack, AttackType, DamageType};
use walk::{at, give, grant, room, spawn, HERO};

/// C `AT_*` (monattk.h) as the engine's type.
fn c_at(n: i64) -> AttackType {
    use AttackType as A;
    match n {
        0 => A::Passive,
        1 => A::Claw,
        2 => A::Bite,
        3 => A::Kick,
        4 => A::Butt,
        5 => A::Touch,
        6 => A::Sting,
        7 => A::Hug,
        10 => A::Spit,
        11 => A::Engulf,
        12 => A::Breath,
        13 => A::Explode,
        14 => A::Boom,
        15 => A::Gaze,
        16 => A::Tentacle,
        254 => A::Weapon,
        255 => A::Magic,
        other => panic!("not an AT_ number: {other}"),
    }
}

/// C `AD_*` (monattk.h) as the engine's type.
fn c_ad(n: i64) -> DamageType {
    use DamageType as D;
    const ADS: [D; 44] = [
        D::Phys,
        D::MagicMissile,
        D::Fire,
        D::Cold,
        D::Sleep,
        D::Disintegrate,
        D::Elec,
        D::DrainStr,
        D::Acid,
        D::Phys,
        D::Phys,
        D::Blind,
        D::Stun,
        D::Slow,
        D::Paralyze,
        D::DrainLife,
        D::DrainEnergy,
        D::Legs,
        D::Stone,
        D::Sticky,
        D::StealGold,
        D::StealItem,
        D::Seduce,
        D::Teleport,
        D::Rust,
        D::Confuse,
        D::Digest,
        D::Heal,
        D::Wrap,
        D::Lycanthropy,
        D::DrainDex,
        D::DrainCon,
        D::DrainInt,
        D::Disease,
        D::Decay,
        D::SeduceSex,
        D::Hallucinate,
        D::Death,
        D::Pestilence,
        D::Famine,
        D::Slime,
        D::Disenchant,
        D::Corrode,
        D::Polymorph,
    ];
    match n {
        240 => D::Clerical,
        241 => D::Spell,
        242 => D::RandomBreath,
        252 => D::StealAmulet,
        253 => D::Curse,
        n => ADS[n as usize],
    }
}

/// The attack of a `call hitmu` line.
fn call_attack(a: &CallArgs) -> Attack {
    Attack {
        at: c_at(a.int("aatyp")),
        ad: c_ad(a.int("adtyp")),
        n: a.int("damn") as u8,
        d: a.int("damd") as u8,
    }
}

const HIT_TRACES: [&str; 17] = [
    "hit-corr", "hit-dcay", "hit-drli", "hit-drst", "hit-ench", "hit-fire", "hit-heal", "hit-legs",
    "hit-phys", "hit-plys", "hit-rust", "hit-sgld", "hit-slee", "hit-slim", "hit-stck", "hit-ston",
    "hit-were",
];

fn replay_mattacku(name: &str) -> CallReport {
    replay_calls(&oracle::load(name), "mattacku", |w, a| {
        let mut events = Vec::new();
        let gone = w.mattacku(a.mon.expect("the attacker"), &mut events);
        CallOutcome::new(CallRet::Int(i64::from(gone)), events)
    })
}

fn replay_hitmu(name: &str) -> CallReport {
    replay_calls(&oracle::load(name), "hitmu", |w, a| {
        let mut events = Vec::new();
        let r = w.hitmu(a.mon.expect("the attacker"), &call_attack(a), &mut events);
        CallOutcome::new(CallRet::Int(i64::from(r.0)), events)
    })
}

// C: mhitu.c mattacku, hitmu
#[test]
fn every_mattacku_and_hitmu_call_of_the_hit_traces_agrees_up_to_its_first_stub() {
    let mut agreed = 0;
    for name in HIT_TRACES {
        for r in [replay_mattacku(name), replay_hitmu(name)] {
            assert!(r.calls > 0, "{name}: {}", r.summary());
            assert!(r.differed.is_empty(), "{name}: {}", r.summary());
            agreed += r.agreed;
        }
    }
    assert!(
        agreed > 0,
        "the calls that enter no stub agree in everything"
    );
}

// C: uhitm.c mhitm_ad_phys
#[test]
fn the_rows_of_mhitm_ad_phys_agree_in_its_three_branches() {
    let rows: Vec<_> = load_mhitm_table()
        .into_iter()
        .filter(|r| r.handler == "phys")
        .collect();
    let branches: BTreeSet<&str> = rows.iter().map(|r| r.branch.as_str()).collect();
    assert_eq!(branches, BTreeSet::from(["hvm", "mvh", "mvm"]));
    for row in &rows {
        let report = replay_mhitm(row, |w, r| {
            let (magr, mdef) = (r.magr_in(w), r.mdef_in(w));
            let mut mhm = r.mhm_before();
            let mut events = Vec::new();
            w.mhitm_adtyping(
                magr,
                &r.attack(DamageType::Phys),
                mdef,
                &mut mhm,
                &mut events,
            );
            (mhm, events)
        });
        assert_eq!(
            report.agreed,
            report.calls,
            "case {}: {}",
            row.case,
            report.summary()
        );
    }
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// A room whose hero has hit points to spare and no armor.
fn arena() -> SimulationWorld {
    let mut w = room();
    let p = &mut w.arena.actors[w.player_id];
    (p.hp, p.max_hp, p.ac) = (10_000, 10_000, 10);
    w
}

/// A monster beside the hero that takes her to be at `guess`.
fn guessing(w: &mut SimulationWorld, species: M, guess: (usize, usize)) -> ActorId {
    let mon = spawn(w, species, at(HERO.0 + 1, HERO.1));
    let m = &mut w.arena.actors[mon];
    (m.mon.mux, m.mon.muy) = (guess.0 as i16, guess.1 as i16);
    mon
}

/// One round of `mon`'s attacks, as lines.
fn round(w: &mut SimulationWorld, mon: ActorId) -> Vec<String> {
    let mut events = Vec::new();
    w.mattacku(mon, &mut events);
    lines(&events)
}

// C: mhitu.c wildmiss (mhitu.c: the monster sees the hero displaced)
#[test]
fn a_displaced_hero_is_missed_at_her_image() {
    let mut w = arena();
    grant(&mut w, Prop::Displaced);
    let jackal = guessing(&mut w, M::JACKAL, (HERO.0 + 2, HERO.1 + 1));
    assert_eq!(
        round(&mut w, jackal),
        ["The jackal strikes at your displaced image and misses you!"]
    );
    assert_eq!(w.arena.actors[w.player_id].hp, 10_000);
}

// C: mhitu.c wildmiss (a monster that cannot see her)
#[test]
fn an_unseeing_monster_aims_where_it_guesses() {
    let mut w = arena();
    let jackal = guessing(&mut w, M::JACKAL, (HERO.0 + 2, HERO.1 + 1));
    w.arena.actors[jackal].mon.mcansee = false;
    let guesses = [
        "The jackal snaps wildly and misses!",
        "The jackal attacks a spot beside you.",
        "The jackal strikes at thin air!",
    ];
    let mut seen = BTreeSet::new();
    for _ in 0..40 {
        let said = round(&mut w, jackal);
        assert!(
            said.len() == 1 && guesses.contains(&said[0].as_str()),
            "{said:?}"
        );
        seen.insert(said[0].clone());
    }
    assert_eq!(seen.len(), guesses.len(), "each guess comes up");
    assert_eq!(w.arena.actors[w.player_id].hp, 10_000);
}

// C: mhitu.c mattacku AT_HUGS, uhitm.c mhitm_ad_phys
#[test]
fn a_hug_needs_the_two_attacks_before_it() {
    let mut w = arena();
    w.arena.actors[w.player_id].ac = 0;
    let owlbear = guessing(&mut w, M::OWLBEAR, HERO);
    let (mut grabbed, mut held_off) = (false, false);
    for _ in 0..60 {
        w.set_ustuck(None);
        let said = round(&mut w, owlbear);
        let claws_hit = said.len() >= 2 && !said[..2].iter().any(|l| l.contains("misses"));
        if said.iter().any(|l| l == "The owlbear grabs you!") {
            assert!(claws_hit, "a hug after a miss: {said:?}");
            grabbed = true;
        }
        held_off |= !claws_hit;
    }
    assert!(grabbed && held_off);
    // once it holds her, it squeezes whatever its claws did
    w.set_ustuck(Some(owlbear));
    for _ in 0..10 {
        let said = round(&mut w, owlbear);
        assert_eq!(
            said.last().map(String::as_str),
            Some("You are being crushed."),
            "{said:?}"
        );
    }
}

// C: mhitu.c mswings
#[test]
fn a_weapon_in_the_hand_is_named_when_seen() {
    let mut w = arena();
    let orc = guessing(&mut w, M::HILL_ORC, HERO);
    let sword = give(&mut w, orc, K::SCIMITAR);
    let m = &mut w.arena.actors[orc];
    (m.mon.mw, m.mon.weapon_check) = (Some(sword), 0);
    let said = round(&mut w, orc);
    let name = w.xname(sword);
    let swing = ["his", "her"].map(|his| format!("The hill orc swings {his} {name}."));
    assert!(swing.contains(&said[0]), "{said:?}");
    assert!(said[1].starts_with("The hill orc "), "{said:?}");
    // a blind hero hears the blow and sees no swing
    w.hero.afflictions.transient.blinded = 100;
    let said = round(&mut w, orc);
    assert!(said.iter().all(|l| !l.contains("swings")), "{said:?}");
}

// C: mhitu.c hitmsg (mhitu.c:73-80)
#[test]
fn a_second_attack_of_the_same_kind_hits_again_unless_the_form_changed() {
    let mut w = arena();
    let jackal = guessing(&mut w, M::JACKAL, HERO);
    w.arena.actors[jackal].level = 30; // it always hits
    assert_eq!(round(&mut w, jackal), ["The jackal bites!"]);
    // a red dragon's bite follows its breath, which it keeps at range:
    // the bite is the slot after the jackal's, of another form
    let dragon = w
        .ruleset
        .monsters
        .iter()
        .position(|d| d.id == Some(M::RED_DRAGON));
    assert!(w.newcham(jackal, dragon, 0, false, &mut Vec::new()));
    w.arena.actors[jackal].level = 30;
    let said = round(&mut w, jackal);
    assert!(said.iter().all(|l| !l.contains("bites again")), "{said:?}");
    assert_eq!(
        said.last().map(String::as_str),
        Some("The red dragon hits again!"),
        "{said:?}"
    );
}

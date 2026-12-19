//! H1: a monster's attacks on the hero (C mhitu.c `mattacku`, `hitmu`, and
//! uhitm.c `mhitm_ad_phys`), against the `hit-*` traces, the `mhitm` table and
//! the rules C keeps in `mattacku`.

#[path = "support/c_attack.rs"]
mod c_attack;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use std::collections::BTreeSet;

use c_attack::call_attack;
use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::oracle::{
    self, load_mhitm_table, replay_calls, replay_mhitm, CallDiff, CallOutcome, CallReport, CallRet,
};
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Attack, AttackType, DamageType};
use walk::{at, give, grant, room, spawn, HERO};

const HIT_TRACES: [&str; 17] = [
    "hit-corr", "hit-dcay", "hit-drli", "hit-drst", "hit-ench", "hit-fire", "hit-heal", "hit-legs",
    "hit-phys", "hit-plys", "hit-rust", "hit-sgld", "hit-slee", "hit-slim", "hit-stck", "hit-ston",
    "hit-were",
];

/// The traces record no `gm.multi`: C's hero stays helpless for the turns
/// a call's `nomul(-rnd(10))` or `fall_asleep(-rnd(10))` gave her (uhitm.c:3456,
/// 3502), and her later calls test it (`gm.multi >= 0`, uhitm.c:3446, 3495;
/// mattacku's `tmp += 4`). The replay carries the helplessness its own calls
/// left, to the turn it ends.
#[derive(Default)]
struct Helpless(Option<u64>);

impl Helpless {
    fn stage(&self, w: &mut SimulationWorld) {
        let now = w.scheduler.turn;
        if let Some(left) = self.0.and_then(|until| until.checked_sub(now)) {
            w.hero.afflictions.transient.helpless = left as u32;
        }
    }

    fn keep(&mut self, w: &SimulationWorld) {
        let left = w.hero.afflictions.transient.helpless;
        if left > 0 {
            self.0 = Some(w.scheduler.turn + u64::from(left));
        }
    }
}

pub(crate) fn replay_mattacku(name: &str) -> CallReport {
    let mut helpless = Helpless::default();
    replay_calls(&oracle::load(name), "mattacku", |w, a| {
        helpless.stage(w);
        let mut events = Vec::new();
        let gone = w.mattacku(a.mon.expect("the attacker"), &mut events);
        helpless.keep(w);
        CallOutcome::new(CallRet::Int(i64::from(gone)), events)
    })
}

/// Why a `hitmu` call replayed alone differs from C, when neither the
/// harness nor the loader gives it what C had. `hitmu`'s `passiveum`
/// (mhitu.c:1262) was a stub until E1, and its calls were not compared.
pub(crate) fn hitmu_alone_gap(name: &str, d: &CallDiff) -> Option<&'static str> {
    let texts: Vec<&str> = d.diffs.iter().map(|x| x.text.as_str()).collect();
    let all = |f: &dyn Fn(&str) -> bool| texts.iter().all(|t| f(t));
    let drained = ["hero hp", "hero hpmax", "hero uen", "hero uenmax"];
    if name == "hit-drli" && all(&|t| drained.contains(&t)) {
        // exper.c:251, 269
        return Some(
            "losexp takes the level's u.uhpinc[], u.ueninc[], which the traces do not record",
        );
    }
    if all(&|t| t.contains(" again!")) {
        // mhitu.c:73-80
        return Some(
            "hitmsg's \" again\": a hitmu alone has no gh.hitmsg_prev of mattacku's last slot",
        );
    }
    if name == "hit-slim" && all(&|t| t.contains("Yuck!") || t == "hero props[22]") {
        return Some("Slimed (props[22]), which the loader does not stage on the hero");
    }
    if name == "hit-sgld" && all(&|t| t.starts_with("mon ") || t.starts_with("hero ")) {
        // steal.c stealgold: the hero's coins stay 100 (C 5), the thief's
        // keep o_id 50 (C 56), the next ident is 55 (C 57)
        return Some("stealgold's coins and their o_id (G1)");
    }
    None
}

pub(crate) fn replay_hitmu(name: &str) -> CallReport {
    let mut helpless = Helpless::default();
    replay_calls(&oracle::load(name), "hitmu", |w, a| {
        helpless.stage(w);
        let mut events = Vec::new();
        let r = w.hitmu(a.mon.expect("the attacker"), &call_attack(a), &mut events);
        helpless.keep(w);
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
            let mut odd = r
                .differed
                .iter()
                .filter(|d| hitmu_alone_gap(name, d).is_none());
            assert!(odd.next().is_none(), "{name}: {}", r.summary());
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

// C: mhitu.c mattacku (GR10-8: a stub excuses only what follows it)
#[test]
fn a_mattacku_that_attacks_twice_differs_though_it_enters_a_stub() {
    for name in ["hit-phys", "hit-fire", "hit-legs"] {
        let r = replay_calls(&oracle::load(name), "mattacku", |w, a| {
            let mon = a.mon.expect("the attacker");
            let mut events = Vec::new();
            w.mattacku(mon, &mut events);
            let gone = w.mattacku(mon, &mut events);
            CallOutcome::new(CallRet::Int(i64::from(gone)), events)
        });
        assert!(
            r.calls > 0 && r.differed.len() == r.calls,
            "{name}: {}",
            r.summary()
        );
    }
}

// C: mhitu.c hitmu (mhitu.c:1209-1212)
#[test]
fn a_negative_armor_class_takes_one_to_its_size_off_each_blow_but_leaves_one() {
    let mut w = arena();
    w.arena.actors[w.player_id].ac = -30;
    let jackal = guessing(&mut w, M::JACKAL, HERO);
    // d(10, 1) is 10 whatever the draws
    let claw = Attack {
        at: AttackType::Claw,
        ad: DamageType::Phys,
        n: 10,
        d: 1,
    };
    let mut lost = BTreeSet::new();
    for _ in 0..60 {
        let before = w.arena.actors[w.player_id].hp;
        w.hitmu(jackal, &claw, &mut Vec::new());
        lost.insert(before - w.arena.actors[w.player_id].hp);
    }
    // 10 - rnd(30), and never less than 1
    assert_eq!(lost.first(), Some(&1), "{lost:?}");
    assert!(
        lost.len() > 1 && lost.iter().all(|n| (1..=9).contains(n)),
        "{lost:?}"
    );
    w.arena.actors[w.player_id].ac = 0;
    let before = w.arena.actors[w.player_id].hp;
    w.hitmu(jackal, &claw, &mut Vec::new());
    assert_eq!(before - w.arena.actors[w.player_id].hp, 10);
}

// C: mhitu.c mdamageu (mhitu.c:1924), end.c done: a death that is not
// life-saved does not return, so no later slot of the round runs.
#[test]
fn the_round_stops_when_the_hero_dies() {
    let mut w = room();
    let ape = guessing(&mut w, M::APE, HERO);
    for _ in 0..200 {
        let p = &mut w.arena.actors[w.player_id];
        (p.hp, p.max_hp, p.ac) = (1, 1, 10);
        let mut events = Vec::new();
        w.mattacku(ape, &mut events);
        if w.ending.game.is_none() {
            continue;
        }
        let said = lines(&events);
        let died = said
            .iter()
            .position(|l| l == "You die...")
            .expect("the death line");
        assert!(!said[died..].iter().any(|l| l.contains("ape")), "{said:?}");
        let blows = events
            .iter()
            .filter(|e| matches!(e, GameEvent::AttackLanded { .. }));
        assert_eq!(blows.count(), 1, "{said:?}");
        return;
    }
    panic!("the ape never hit");
}

//! F-B1PRE-12 (action-only draws through `zap_working` + `backfire_working`
//! against a cloned RNG oracle) and F-B1PRE-16 (the tail's error contract).

use super::*;
use crate::{billing::WholeDisposal, progress::A_STR};
use nethacked_data::CharacterConfig;
use nethacked_data::ItemKindId;
use nethacked_types::{Buc, Locale, PolymorphForm, Tile};
use rand::{Rng, SeedableRng};

fn world() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_character(33, CharacterConfig::default());
    let pid = w.player_id;
    w.locale = Locale::En;
    w.set_oc_name_known(nethacked_data::ItemKindId::WAN_FIRE, true);
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, crate::worn::ALL_WORN);
    w.arena.items.clear();
    w.unpaid_items.clear();
    w.billing = Default::default();
    w.object_timers = Default::default();
    w.hero.polymorph = None;
    w.level = DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = Coord::new_unchecked(20, 10);
    set_hp(&mut w, 1000, 1000);
    w.scheduler.turn = 1;
    w.scheduler.hero_energy = 12;
    w.scheduler.hero_speed = 12;
    // C attrib.c AVAL: at the cap weffects' exercise(A_WIS) draws nothing
    w.progress.attr_exercise[crate::progress::A_WIS] = 50;
    w
}

fn set_hp(w: &mut SimulationWorld, hp: i32, max_hp: i32) {
    let pid = w.player_id;
    w.hero.base_hp = hp;
    w.hero.base_max_hp = max_hp;
    w.arena.actors[pid].hp = hp as u32;
    w.arena.actors[pid].max_hp = max_hp as u32;
}

fn wand(w: &mut SimulationWorld, buc: Buc, spe: i8) -> ItemId {
    let mut object = w
        .ruleset
        .create_item_record_by_id(
            ItemKindId::WAN_FIRE,
            ItemLocation::CarriedBy(w.player_id),
            buc,
        )
        .unwrap();
    object.enchantment = spe;
    let id = w.arena.spawn_item(object);
    w.xname_observe(id); // the hero has seen it
    id
}

/// First seed whose gate draw is (or is not) the backfire roll.
fn gate_seed(backfire: bool) -> ChaCha8Rng {
    (0u64..10_000)
        .map(ChaCha8Rng::seed_from_u64)
        .find(|rng| (WandDraw::Below(100).sample(&mut rng.clone()) == 0) == backfire)
        .expect("bounded seed search")
}

/// `rng` advanced by the action-owned draws: optional gate, `dice`
/// SignedDie(6), optional exercise rn2(2).
fn oracle(rng: &ChaCha8Rng, gate: bool, dice: usize, exercise: bool) -> ChaCha8Rng {
    let mut rng = rng.clone();
    if gate {
        WandDraw::Below(100).sample(&mut rng);
    }
    for _ in 0..dice {
        WandDraw::SignedDie(6).sample(&mut rng);
    }
    if exercise {
        let _ = rng.random_range(0..2u32);
    }
    rng
}

/// Runs the algorithm and, on a backfire, the tail; returns both results.
fn run(
    w: &mut SimulationWorld,
) -> (
    wand::WandOutcome,
    Option<Result<BackfireEnd, BackfireError>>,
) {
    let mut outcome = zap_world(
        w,
        wand::Selection::First,
        Direction::East,
        6,
        &mut Vec::new(),
    );
    let tail = outcome.backfire.map(|backfire| {
        let mut events = std::mem::take(&mut outcome.events);
        let result = backfire_world(w, backfire, &mut events);
        outcome.events = events;
        result
    });
    (outcome, tail)
}

fn explosion() -> GameEvent {
    GameEvent::LogMessage {
        text: "The wand of fire suddenly explodes!".into(),
    }
}

#[test]
fn f_b1_pre_12_positive_backfire_draws_exactly() {
    // positive2 [100,6,6,6,2]; positive1 [100,6,6,2]; spe127 n=128.
    for (spe, dice) in [(2i8, 3usize), (1, 2), (127, 128)] {
        let mut w = world();
        let id = wand(&mut w, Buc::Cursed, spe);
        w.rng = gate_seed(true);
        let expected = oracle(&w.rng, true, dice, true);
        let (outcome, tail) = run(&mut w);
        assert_eq!(
            outcome.backfire,
            Some(wand::Backfire {
                wand: id,
                post_charge: spe - 1
            }),
            "spe {spe}"
        );
        assert_eq!(outcome.survivor, None);
        assert_eq!(outcome.refusal, None);
        let Some(Ok(BackfireEnd::Returned {
            outcome: LoseHpOutcome::Survived,
            disposal: WholeDisposal::Unbilled { origin },
            exercise: StrExerciseOutcome::Drawn { .. },
        })) = tail
        else {
            panic!("spe {spe}: {tail:?}");
        };
        assert_eq!(origin, id);
        assert_eq!(outcome.events[0], explosion());
        assert!(w.arena.items.get(id).is_none());
        assert_eq!(w.rng, expected, "spe {spe}: action-only draws");
    }
}

#[test]
fn f_b1_pre_12_terminal_and_polymorphed_skip_the_exercise_draw() {
    // Died: HP 2, spe1 -> d(2,6) >= 2.
    let mut w = world();
    set_hp(&mut w, 2, 50);
    let id = wand(&mut w, Buc::Cursed, 1);
    w.rng = gate_seed(true);
    let expected = oracle(&w.rng, true, 2, false);
    let scheduler = w.scheduler;
    let (outcome, tail) = run(&mut w);
    assert!(matches!(
        tail,
        Some(Ok(BackfireEnd::Terminal(LoseHpOutcome::Died { .. })))
    ));
    assert_eq!(
        outcome.events,
        vec![
            explosion(),
            GameEvent::LogMessage {
                text: "You die...".into()
            }
        ]
    );
    assert_eq!(w.arena.items[id].enchantment, 0);
    assert_eq!(w.progress.attr_exercise[A_STR], 0);
    assert_eq!(w.scheduler, scheduler);
    assert_eq!(w.rng, expected);

    // Polymorphed: form absorbs, exercise returns before its draw.
    let mut w = world();
    w.hero.polymorph = Some(PolymorphForm {
        monster_id: usize::from(nethacked_data::MonsterSpeciesId::GOBLIN.0),
        hp: 30,
        max_hp: 30,
        duration: 100,
    });
    w.arena.actors[w.player_id].hp = 30;
    w.arena.actors[w.player_id].max_hp = 30;
    wand(&mut w, Buc::Cursed, 1);
    w.rng = gate_seed(true);
    let expected = oracle(&w.rng, true, 2, false);
    let (_, tail) = run(&mut w);
    assert!(matches!(
        tail,
        Some(Ok(BackfireEnd::Returned {
            outcome: LoseHpOutcome::Survived,
            exercise: StrExerciseOutcome::Polymorphed,
            ..
        }))
    ));
    assert_eq!(w.rng, expected);
}

#[test]
fn f_b1_pre_12_non_backfire_and_noncursed_draws() {
    // Cursed, gate roll != 0: exactly one Below(100), then the beam.
    let mut w = world();
    let id = wand(&mut w, Buc::Cursed, 2);
    w.rng = gate_seed(false);
    let expected = oracle(&w.rng, true, 0, false);
    let (outcome, tail) = run(&mut w);
    assert!(outcome.backfire.is_none() && tail.is_none());
    assert_eq!(outcome.survivor, Some(id));
    assert!(matches!(
        outcome.events[0],
        GameEvent::BeamPropagated { .. }
    ));
    assert_eq!(w.rng, expected);

    // Uncursed and blessed: no action-owned draw.
    for buc in [Buc::Uncursed, Buc::Blessed] {
        let mut w = world();
        wand(&mut w, buc, 2);
        w.rng = gate_seed(true);
        let expected = w.rng.clone();
        let (outcome, tail) = run(&mut w);
        assert!(outcome.backfire.is_none() && tail.is_none(), "{buc:?}");
        assert_eq!(w.rng, expected, "{buc:?}");
    }
}

#[test]
fn f_b1_pre_12_refusal_draws_nothing() {
    // Duplicate unpaid tuple (DuplicateLedger, billing.rs:165-173) and a
    // definition-less unknown-name wand (InvalidDefinition, :126-130).
    for (duplicate, error) in [
        (true, BillError::DuplicateLedger),
        (false, BillError::InvalidDefinition),
    ] {
        let mut w = world();
        let id = wand(&mut w, Buc::Cursed, 2);
        if duplicate {
            w.unpaid_items.push((id, 30));
            w.unpaid_items.push((id, 30));
        } else {
            w.arena.items[id].definition = None;
            w.arena.items[id].name = "wand of unknown provenance".into();
            assert!(w.ruleset.item("wand of unknown provenance").is_none());
        }
        w.rng = gate_seed(true);
        let before = serde_json::to_vec(&w).unwrap();
        let (outcome, tail) = run(&mut w);
        assert_eq!(
            outcome.refusal,
            Some(wand::WandRefusal::BackfireRetirement(error.clone())),
            "{error:?}"
        );
        assert!(outcome.backfire.is_none() && outcome.survivor.is_none() && tail.is_none());
        assert_eq!(
            outcome.events,
            vec![GameEvent::LogMessage {
                text: "You cannot zap that wand: its accounting is inconsistent.".into()
            }]
        );
        assert_eq!(serde_json::to_vec(&w).unwrap(), before, "{error:?}");
    }
}

fn retirement_bytes(w: &SimulationWorld) -> Vec<u8> {
    serde_json::to_vec(&(
        &w.arena.items,
        &w.billing,
        &w.unpaid_items,
        &w.worn,
        &w.object_timers,
    ))
    .unwrap()
}

#[test]
fn f_b1_pre_16_post_damage_retirement_error_contract() {
    let mut w = world();
    let id = wand(&mut w, Buc::Cursed, 2);
    w.unpaid_items.push((id, 30));
    w.set_uwep(Some(id));
    w.set_uquiver(Some(id));
    w.start_object_timer(ObjectTimerTarget::Active(id), ObjectTimerKind::RotCorpse, 9)
        .unwrap();
    w.rng = gate_seed(true);
    // The algorithm's preflight passes and the gate fires.
    let mut outcome = zap_world(
        &mut w,
        wand::Selection::First,
        Direction::East,
        6,
        &mut Vec::new(),
    );
    let backfire = outcome.backfire.take().expect("backfire");
    assert!(outcome.refusal.is_none());
    // Ledger corrupted between the preflight and the retirement.
    w.unpaid_items.push((id, 30));
    let before = retirement_bytes(&w);
    let scheduler = w.scheduler;
    let aexe = w.progress.attr_exercise;
    let expected = oracle(&w.rng, false, 3, false);
    let mut events = Vec::new();
    assert_eq!(
        backfire_world(&mut w, backfire, &mut events),
        Err(BackfireError::RetirementInconsistent(
            BillError::DuplicateLedger
        ))
    );
    assert_eq!(retirement_bytes(&w), before);
    assert_eq!(w.rng, expected, "dice only, no rn2(2)");
    assert_eq!(w.scheduler, scheduler);
    assert_eq!(w.progress.attr_exercise, aexe);
    // Documented tail contract: explosion and damage remain applied.
    assert_eq!(events, vec![explosion()]);
    assert!(w.arena.actors[w.player_id].hp < 1000);

    // Sub-case: missing player record -> refused before any tail edit.
    let mut w = world();
    wand(&mut w, Buc::Cursed, 2);
    w.rng = gate_seed(true);
    let mut outcome = zap_world(
        &mut w,
        wand::Selection::First,
        Direction::East,
        6,
        &mut Vec::new(),
    );
    let backfire = outcome.backfire.take().expect("backfire");
    let pid = w.player_id;
    w.arena.actors.remove(pid);
    let before = serde_json::to_vec(&w).unwrap();
    let mut events = Vec::new();
    assert_eq!(
        backfire_world(&mut w, backfire, &mut events),
        Err(BackfireError::MissingPlayer)
    );
    assert!(events.is_empty());
    assert_eq!(serde_json::to_vec(&w).unwrap(), before);
}

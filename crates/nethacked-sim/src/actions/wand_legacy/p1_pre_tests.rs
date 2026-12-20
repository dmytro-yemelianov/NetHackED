//! F-PRE-02 and F-PRE-04 (P11a-P1-PRE-API1): the capacity refusal and the
//! usage-fee path draw exactly what C draws, through `zap_world` (and
//! `backfire_world`) against a cloned RNG oracle.

use super::*;
use crate::billing::UsageDebit;
use crate::progress::{A_CON, A_STR, A_WIS};
use nethacked_data::ItemKindId;
use nethacked_data::{CharacterConfig, MonsterSpeciesId};
use nethacked_dungeon::room::{Rect, Room};
use nethacked_dungeon::RoomType;
use nethacked_types::{Buc, Tile};
use rand::{Rng, SeedableRng};

/// Hero at (20,10) inside a shop (15,5)-(27,15) whose live shopkeeper
/// stands at (17,10); Str/Con 16, Wis 10, AEXE 0, 1000 HP.
fn world() -> (SimulationWorld, ActorId) {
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
    w.level
        .rooms
        .push(Room::new(Rect::new(15, 5, 12, 10), RoomType::Shop));
    w.arena.actors[pid].coord = Coord::new_unchecked(20, 10);
    w.hero.base_hp = 1000;
    w.hero.base_max_hp = 1000;
    w.arena.actors[pid].hp = 1000;
    w.arena.actors[pid].max_hp = 1000;
    w.progress.attr_base[A_STR] = 16;
    w.progress.attr_base[A_CON] = 16;
    w.progress.attr_base[A_WIS] = 10;
    w.progress.attr_exercise = [0; 6];
    w.scheduler.turn = 1;
    let keeper = w
        .ruleset
        .create_monster_record_by_id(
            MonsterSpeciesId::SHOPKEEPER,
            Coord::new_unchecked(17, 10),
            &mut w.rng,
        )
        .unwrap();
    let keeper = w.arena.spawn_actor(keeper);
    assert_eq!(w.arena.actors[keeper].name, "shopkeeper");
    (w, keeper)
}

/// An unpaid wand of fire at its catalog base cost (world.rs:435-437).
fn unpaid_wand(w: &mut SimulationWorld, buc: Buc, spe: i8) -> ItemId {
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
    let base = w.ruleset.item_by_id(ItemKindId::WAN_FIRE).unwrap().cost;
    w.unpaid_items.push((id, base));
    id
}

/// `rng` advanced by `Below(n)` for each `n`.
fn oracle(rng: &ChaCha8Rng, draws: &[u32]) -> ChaCha8Rng {
    let mut rng = rng.clone();
    for &n in draws {
        WandDraw::Below(n).sample(&mut rng);
    }
    rng
}

/// `rng` after the fee path's `draws` and weffects' own `exercise(A_WIS,
/// TRUE)` (zap.c:3436), with the AEXE they leave a hero of Wis 10: each one
/// rolls `rn2(19) > ACURR(A_WIS)` below attrib.c's AVAL.
fn with_exercise(rng: &ChaCha8Rng, draws: &[u32], aexe: i8) -> (ChaCha8Rng, i8) {
    let (mut rng, mut aexe) = (rng.clone(), aexe);
    for &n in draws {
        let roll = WandDraw::Below(n).sample(&mut rng);
        aexe += i8::from(n == 19 && roll > 10);
    }
    if aexe.abs() < 50 {
        aexe += i8::from(WandDraw::Below(19).sample(&mut rng) > 10);
    }
    (rng, aexe)
}

/// First seed whose roll after `prefix` is (or is not) the backfire roll.
fn seed(prefix: &[u32], backfire: bool) -> ChaCha8Rng {
    (0u64..10_000)
        .map(ChaCha8Rng::seed_from_u64)
        .find(|rng| {
            let mut rng = oracle(rng, prefix);
            (WandDraw::Below(100).sample(&mut rng) == 0) == backfire
        })
        .expect("bounded seed search")
}

#[test]
fn f_pre_04_fee_path_draws_exactly() {
    let line = |events: &[GameEvent]| {
        matches!(&events[0], GameEvent::LogMessage { text }
            if text.starts_with('"') && text.ends_with("Usage fee, 233 zorkmids.\""))
    };
    for (buc, aexe, draws) in [
        (Buc::Uncursed, 0i8, &[3u32, 3, 19][..]),
        (Buc::Uncursed, 49, &[3, 3, 19]),
        (Buc::Uncursed, 50, &[3, 3]),
        (Buc::Uncursed, -50, &[3, 3]),
        (Buc::Blessed, 0, &[3, 3, 19]),
        (Buc::Cursed, 0, &[3, 3, 19, 100]),
        (Buc::Cursed, 50, &[3, 3, 100]),
    ] {
        let (mut w, keeper) = world();
        let id = unpaid_wand(&mut w, buc, 1);
        w.progress.attr_exercise[A_WIS] = aexe;
        let prefix: Vec<u32> = draws.iter().copied().filter(|&n| n != 100).collect();
        w.rng = seed(&prefix, false);
        let rng = w.rng.clone();
        let fee = w.get_unpaid_cost(id).unwrap();
        assert_eq!(fee, 233);
        let outcome = zap_world(
            &mut w,
            wand::Selection::First,
            Direction::North,
            6,
            &mut Vec::new(),
        );
        assert!(outcome.backfire.is_none() && outcome.refusal.is_none());
        assert_eq!(outcome.survivor, Some(id));
        assert!(
            line(&outcome.events),
            "{buc:?} {aexe}: {:?}",
            outcome.events
        );
        // attrib.c:509: `rn2(19) > ACURR(A_WIS)` with Wis 10.
        let (after, gained) = with_exercise(&rng, draws, aexe);
        assert_eq!(w.rng, after, "{buc:?} {aexe}: fee-path draws");
        assert_eq!(w.progress.attr_exercise[A_WIS], gained);
        assert_eq!(
            w.billing.usage_debits,
            vec![UsageDebit {
                creditor: BillCreditor {
                    branch: w.current_branch,
                    depth: w.depth,
                    shopkeeper: keeper,
                },
                amount: u64::from(fee),
            }]
        );
        assert_eq!(w.arena.items[id].enchantment, 0);
        assert!(w.billing.live_terms.is_empty() && w.billing.consumed.is_empty());
    }
}

#[test]
fn f_pre_04_hallucinated_fee_path_draws_exactly() {
    // shk.c:5721, 5723, then `currency` inside `verbalize` (shk.c:5729,
    // invent.c:1550: rn2(21)), then the Wis exercise (shk.c:5730).
    for (buc, aexe, draws) in [
        (Buc::Uncursed, 0i8, &[3u32, 3, 21, 19][..]),
        (Buc::Uncursed, 50, &[3, 3, 21]),
        (Buc::Cursed, 0, &[3, 3, 21, 19, 100]),
    ] {
        let (mut w, _) = world();
        unpaid_wand(&mut w, buc, 1);
        w.hero.afflictions.transient.hallucinating = 7;
        w.progress.attr_exercise[A_WIS] = aexe;
        let prefix: Vec<u32> = draws.iter().copied().filter(|&n| n != 100).collect();
        w.rng = seed(&prefix, false);
        let rng = w.rng.clone();
        let outcome = zap_world(
            &mut w,
            wand::Selection::First,
            Direction::North,
            6,
            &mut Vec::new(),
        );
        assert!(outcome.backfire.is_none() && outcome.refusal.is_none());
        let (after, gained) = with_exercise(&rng, draws, aexe);
        assert_eq!(w.rng, after, "{buc:?} {aexe}");
        assert_eq!(w.progress.attr_exercise[A_WIS], gained);
        assert_eq!(w.billing.usage_debits.len(), 1);
    }
}

#[test]
fn f_pre_04_debit_survives_the_backfire_retirement() {
    let (mut w, keeper) = world();
    let id = unpaid_wand(&mut w, Buc::Cursed, 1);
    w.rng = seed(&[3, 3, 19], true);
    // [3, 3, 19, 100], then d(0 + 2, 6) and the STR exercise rn2(2).
    let mut expected = oracle(&w.rng, &[3, 3, 19, 100]);
    for _ in 0..2 {
        WandDraw::SignedDie(6).sample(&mut expected);
    }
    let _ = expected.random_range(0..2u32);
    let mut outcome = zap_world(
        &mut w,
        wand::Selection::First,
        Direction::North,
        6,
        &mut Vec::new(),
    );
    let backfire = outcome.backfire.take().expect("backfire");
    let mut events = std::mem::take(&mut outcome.events);
    let end = backfire_world(&mut w, backfire, &mut events).unwrap();
    assert!(matches!(
        end,
        BackfireEnd::Returned {
            disposal: WholeDisposal::RetainedBilled { origin },
            ..
        } if origin == id
    ));
    assert_eq!(
        events[1],
        GameEvent::LogMessage {
            text: "The wand of fire suddenly explodes!".into()
        }
    );
    assert_eq!(w.rng, expected);
    assert_eq!(w.billing.consumed.len(), 1);
    assert_eq!(
        w.billing.usage_debits,
        vec![UsageDebit {
            creditor: BillCreditor {
                branch: w.current_branch,
                depth: w.depth,
                shopkeeper: keeper,
            },
            amount: 233,
        }]
    );
}

#[test]
fn f_pre_02_capacity_refusal_draws_nothing_and_leaves_the_world() {
    use nethacked_core::inventory::EncumbranceTier;
    for (num, den, tier) in [
        (11u32, 4u32, EncumbranceTier::Overtaxed),
        (4, 1, EncumbranceTier::Overloaded),
    ] {
        let (mut w, _) = world();
        unpaid_wand(&mut w, Buc::Cursed, 2);
        let mut load = w
            .ruleset
            .create_item_record_by_id(
                ItemKindId::DAGGER,
                ItemLocation::CarriedBy(w.player_id),
                Buc::Uncursed,
            )
            .unwrap();
        load.weight = w.hero_weight_capacity() * num / den;
        w.arena.spawn_item(load);
        assert_eq!(w.hero_encumbrance(), tier);
        w.rng = seed(&[3, 3, 19], true);
        let before = serde_json::to_vec(&w).unwrap();
        for selection in [
            wand::Selection::First,
            wand::Selection::Selected {
                index: u32::MAX,
                expected: None,
            },
        ] {
            let outcome = zap_world(&mut w, selection, Direction::North, 6, &mut Vec::new());
            assert_eq!(
                outcome.events,
                vec![GameEvent::LogMessage {
                    text: "You can't do that while carrying so much stuff.".into()
                }]
            );
            assert!(outcome.survivor.is_none());
            assert!(outcome.backfire.is_none() && outcome.refusal.is_none());
            assert_eq!(serde_json::to_vec(&w).unwrap(), before, "{tier:?}");
        }
    }
}

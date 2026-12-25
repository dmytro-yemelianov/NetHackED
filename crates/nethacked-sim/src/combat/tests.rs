//! Unit tests of `combat.rs` that need its private items.
use super::*;
use nethacked_types::{Alignment, Coord, Intrinsics};
use rand::Rng;

/// A hero melee miss draws only the to-hit `rnd(20)` (uhitm.c:780); the
/// weapon damage roll (`dmgval`, uhitm.c:944) is drawn only on a hit.
#[test]
fn hero_miss_does_not_draw_the_damage_roll() {
    let mut sim = SimulationWorld::new_with_seed(77);
    let pid = sim.player_id;
    sim.arena.actors.retain(|id, _| id == pid);
    let at = {
        let p = &sim.arena.actors[pid];
        Coord::new_unchecked(p.coord.x + 1, p.coord.y)
    };
    // AC -60: find_roll_to_hit `tmp` is far below 1, so every rnd(20) misses.
    let dummy = sim.arena.spawn_actor(ActorRecord {
        sex: None,
        species: None,
        name: "training dummy".into(),
        coord: at,
        hp: 50,
        max_hp: 50,
        ac: -60,
        level: 0,
        speed: 12,
        movement: 0,
        alignment: Alignment::Neutral,
        intrinsics: Intrinsics::default(),
        is_player: false,
        is_unique: false,
        is_dead: false,
        is_tame: false,
        tameness: 0,
        abilities: Vec::new(),
        is_peaceful: false,
        mspec_used: 0,
        malign: 0,
        is_fleeing: false,
        is_cancelled: false,
        mon: Default::default(),
    });
    for _ in 0..20 {
        let mut expected = sim.rng.clone();
        let _d20: u32 = expected.random_range(1..=20u32);
        let mut events = Vec::new();
        sim.hero_attacks(dummy, false, &mut events);
        assert!(events
            .iter()
            .any(|e| matches!(e, GameEvent::AttackMissed { .. })));
        assert_eq!(sim.rng, expected, "a miss draws only the rnd(20)");
    }
}

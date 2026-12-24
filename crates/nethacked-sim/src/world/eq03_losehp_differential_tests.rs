use super::*;
use nethacked_arena::ItemLocation;
use nethacked_data::MonsterSpeciesId;
use nethacked_types::Locale;

/// `form` is the polymorphed `(hp, max_hp)`; the player actor mirrors the
/// current form as everywhere else in the sim.
fn world_with(form: Option<(i32, i32)>, base_hp: i32, base_max_hp: i32) -> SimulationWorld {
    let mut world = SimulationWorld::new_with_seed(7);
    world.locale = Locale::En;
    world.hero.base_hp = base_hp;
    world.hero.base_max_hp = base_max_hp;
    world.hero.end_form();
    if let Some((hp, max_hp)) = form {
        // MonsterSpeciesId::GOBLIN: has eyes (S5 guard M1c).
        let goblin = usize::from(MonsterSpeciesId::GOBLIN.0);
        world.hero.set_form(goblin, max_hp, 100);
        world.hero.mh = hp;
    }
    world.hero.afflictions.transient.blinded = 0;
    let (hp, max_hp) = form.unwrap_or((base_hp, base_max_hp));
    let actor = world.arena.actors.get_mut(world.player_id).unwrap();
    actor.hp = hp as u32;
    actor.max_hp = max_hp as u32;
    world
}

/// S5 guard by construction: nothing carried, worn or wielded; not riding.
fn guarded(mut world: SimulationWorld) -> SimulationWorld {
    for id in world.arena.items_carried_by(world.player_id) {
        world.arena.items[id].location = ItemLocation::Limbo;
    }
    world.setworn(None, crate::worn::ALL_WORN);
    world.hero.mount = None;
    world
}

fn differential(world: SimulationWorld, raw: i32, half: bool) -> LoseHpOutcome {
    let pid = world.player_id;
    let mut seam = world.clone();
    let mut reference = world;
    let mut seam_events = Vec::new();
    let actor = seam.arena.actors.get_mut(pid).unwrap();
    let outcome = exploding_wand_losehp(
        &mut seam.hero,
        actor,
        raw,
        half,
        Locale::En,
        &mut seam_events,
    );
    let mut reference_events = Vec::new();
    let reference_dead = reference.damage_hero(maybe_half_phys(raw, half), &mut reference_events);

    assert_eq!(seam.hero, reference.hero);
    assert_eq!(seam.arena.actors.get(pid), reference.arena.actors.get(pid));
    assert_eq!(seam.rng, reference.rng);
    assert_eq!(
        reference_dead,
        matches!(
            outcome,
            LoseHpOutcome::Died { .. } | LoseHpOutcome::HeldUnhealthyForm
        )
    );
    if matches!(outcome, LoseHpOutcome::Died { .. }) {
        assert_eq!(
            seam_events.pop(),
            Some(GameEvent::LogMessage {
                text: "You die...".into()
            })
        );
    }
    assert_eq!(seam_events, reference_events);
    outcome
}

#[test]
fn f_eq03_14_losehp_seam_matches_damage_hero() {
    let died = LoseHpOutcome::Died {
        killer: "exploding wand".into(),
        format: KillerFormat::KilledByAn,
    };
    // Unpolymorphed: HP 20 n 5; HP 5 n 5; HP 5 n 9.
    assert_eq!(
        differential(world_with(None, 20, 20), 5, false),
        LoseHpOutcome::Survived
    );
    assert_eq!(differential(world_with(None, 5, 20), 5, false), died);
    assert_eq!(differential(world_with(None, 5, 20), 9, false), died);
    // Half-physical: seam(raw, true) vs damage_hero(Maybe_Half_Phys(raw)).
    assert_eq!(differential(world_with(None, 5, 20), 9, true), died);
    assert_eq!(
        differential(world_with(None, 5, 20), 8, true),
        LoseHpOutcome::Survived
    );
    // Polymorphed: form 10 n 4 absorbed.
    assert_eq!(
        differential(world_with(Some((10, 10)), 20, 20), 4, false),
        LoseHpOutcome::Survived
    );
    // Form 3 n 5 under the S5 guard: rehumanize with base HP untouched.
    assert_eq!(
        differential(guarded(world_with(Some((3, 10)), 20, 20)), 5, false),
        LoseHpOutcome::Rehumanized
    );
    // Form 3 n 5 with base HP 0: HE07-held unhealthy-form edge.
    assert_eq!(
        differential(world_with(Some((3, 10)), 0, 20), 5, false),
        LoseHpOutcome::HeldUnhealthyForm
    );
}

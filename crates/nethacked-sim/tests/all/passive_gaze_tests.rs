//! E1: the gazes and the passive responses no trace reaches (C mhitu.c
//! `gazemu`, mhitm.c `gazemm`, `passivemm`, uhitm.c `passive`).

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ActorId;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::mon_types::MAttk;
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Attack, AttackType, Coord, DamageType};

use walk::{at, give, grant, room, spawn, HERO};

fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

fn said(events: &[GameEvent], line: &str) -> bool {
    lines(events).iter().any(|l| l == line)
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

/// C mhitu.c:1700-1758: the hero who sees Medusa's gaze turns to stone.
#[test]
fn medusas_gaze_stones_the_hero_who_sees_her() {
    let mut w = lit_room();
    let medusa = spawn(&mut w, M::MEDUSA, east());
    let mut events = Vec::new();
    w.gazemu(
        medusa,
        &attack(AttackType::Gaze, DamageType::Stone, 0, 0),
        &mut events,
    );
    assert!(said(&events, "You meet Medusa's gaze."), "{events:?}");
    assert!(said(&events, "You turn to stone..."), "{events:?}");
    assert!(w.ending.game.is_some());
}

/// C mhitu.c:1747: a blind hero does not meet the gaze.
#[test]
fn a_blind_hero_meets_no_gaze() {
    let mut w = lit_room();
    let medusa = spawn(&mut w, M::MEDUSA, east());
    grant(&mut w, Prop::Blinded);
    let mut events = Vec::new();
    w.gazemu(
        medusa,
        &attack(AttackType::Gaze, DamageType::Stone, 0, 0),
        &mut events,
    );
    assert!(lines(&events).is_empty(), "{events:?}");
    assert!(w.ending.game.is_none());
}

/// C mhitu.c:1721-1745: a reflecting hero turns Medusa to stone.
#[test]
fn reflection_turns_medusas_gaze_back_on_her() {
    let mut w = lit_room();
    let medusa = spawn(&mut w, M::MEDUSA, east());
    grant(&mut w, Prop::Reflecting);
    let mut events = Vec::new();
    let r = w.gazemu(
        medusa,
        &attack(AttackType::Gaze, DamageType::Stone, 0, 0),
        &mut events,
    );
    assert!(said(&events, "Medusa is turned to stone!"), "{events:?}");
    assert_eq!(r, MAttk::AGR_DIED);
    assert!(w.ending.game.is_none());
}

/// C mhitu.c:1793-1820: an archon's radiance blinds the hero.
#[test]
fn the_archons_gaze_blinds_and_stuns() {
    let mut w = lit_room();
    let archon = spawn(&mut w, M::ARCHON, east());
    let mut events = Vec::new();
    w.gazemu(
        archon,
        &attack(AttackType::Gaze, DamageType::Blind, 2, 6),
        &mut events,
    );
    assert!(
        said(&events, "You are blinded by the Archon's radiance!"),
        "{events:?}"
    );
    // blinded, the hero is stunned too (mhitu.c:1812-1819, potion.c
    // make_stunned)
    assert!(said(&events, "You stagger..."), "{events:?}");
    assert!(!said(&events, "Your vision quickly clears."), "{events:?}");
    assert!(w.blind() && w.hero.afflictions.transient.stunned > 0);
}

/// C mhitu.c:1824-1852: a pyrolisk's fiery gaze; a fire resistant hero is
/// not hurt.
#[test]
fn a_pyrolisks_gaze_burns_and_may_burn_her_armor() {
    let mut w = lit_room();
    let pyro = spawn(&mut w, M::PYROLISK, east());
    grant(&mut w, Prop::FireRes);
    let hp = w.arena.actors[w.player_id].hp;
    let gaze = attack(AttackType::Gaze, DamageType::Fire, 2, 6);
    let mut events = Vec::new();
    for _ in 0..10 {
        w.arena.actors[pyro].mspec_used = 0;
        w.gazemu(pyro, &gaze, &mut events);
    }
    assert!(
        said(&events, "The pyrolisk attacks you with a fiery gaze!"),
        "{events:?}"
    );
    assert!(said(&events, "The fire doesn't feel hot!"), "{events:?}");
    assert_eq!(w.arena.actors[w.player_id].hp, hp);
}

/// C mhitu.c:1698-1699, 1778-1790: a cancelled umber hulk only looks stunned.
#[test]
fn a_cancelled_gazer_only_looks_confused() {
    let mut w = lit_room();
    let hulk = spawn(&mut w, M::UMBER_HULK, east());
    w.arena.actors[hulk].is_cancelled = true;
    let gaze = attack(AttackType::Gaze, DamageType::Confuse, 0, 0);
    let mut events = Vec::new();
    for _ in 0..10 {
        w.gazemu(hulk, &gaze, &mut events);
    }
    assert_eq!(w.hero.afflictions.transient.confused, 0);
    assert!(
        lines(&events).iter().any(|l| l.ends_with("confused.")),
        "{events:?}"
    );
}

/// C uhitm.c:6000-6046: hitting a floating eye the hero sees freezes her.
#[test]
fn a_floating_eye_freezes_the_hero_who_sees_it() {
    let mut w = lit_room();
    let eye = spawn(&mut w, M::FLOATING_EYE, east());
    let mut events = Vec::new();
    let mut frozen = false;
    for _ in 0..20 {
        w.passive(
            eye,
            None,
            true,
            true,
            AttackType::Weapon,
            false,
            &mut events,
        );
        if w.hero.afflictions.transient.helpless > 0 {
            frozen = true;
            break;
        }
    }
    assert!(frozen, "{events:?}");
    assert!(
        said(&events, "You are frozen by the floating eye's gaze!"),
        "{events:?}"
    );
    // uhitm.c:6045 dynamic_multi_reason(mon, "frozen", TRUE)
    let why = Some("frozen by a floating eye's gaze");
    assert_eq!(w.multi_reason(), why);
}

/// C uhitm.c:6050-6063: a gelatinous cube's passive freezes the hero and
/// names itself the reason.
#[test]
fn a_gelatinous_cube_freezes_the_hero_and_is_her_reason() {
    let mut w = lit_room();
    let cube = spawn(&mut w, M::GELATINOUS_CUBE, east());
    let mut events = Vec::new();
    for _ in 0..40 {
        w.passive(
            cube,
            None,
            true,
            true,
            AttackType::Weapon,
            false,
            &mut events,
        );
        if w.hero.afflictions.transient.helpless > 0 {
            break;
        }
    }
    assert!(
        said(&events, "You are frozen by the gelatinous cube!"),
        "{events:?}"
    );
    assert_eq!(w.multi_reason(), Some("frozen by a gelatinous cube"));
}

/// C uhitm.c:5891-5911: a cockatrice hit barehanded turns the hero to
/// stone; gloves keep her safe.
#[test]
fn a_cockatrice_stones_a_bare_handed_hero_and_gloves_protect_her() {
    let mut w = lit_room();
    let cock = spawn(&mut w, M::COCKATRICE, east());
    let hero = w.player_id;
    let gloves = give(&mut w, hero, K::LEATHER_GLOVES);
    w.setworn(Some(gloves), nethacked_data::WornMask::W_ARMG);
    let mut events = Vec::new();
    w.passive(
        cock,
        None,
        true,
        false,
        AttackType::Weapon,
        false,
        &mut events,
    );
    assert!(w.ending.game.is_none(), "{events:?}");
    let mut w = lit_room();
    let cock = spawn(&mut w, M::COCKATRICE, east());
    let mut events = Vec::new();
    w.passive(
        cock,
        None,
        true,
        false,
        AttackType::Weapon,
        false,
        &mut events,
    );
    assert!(said(&events, "You turn to stone..."), "{events:?}");
    assert!(w.ending.game.is_some());
}

/// C uhitm.c:5862-5889: an acid blob's acid splashes the hero who hits it.
#[test]
fn an_acid_blob_splashes_the_hero_who_hits_it() {
    let mut w = lit_room();
    let blob = spawn(&mut w, M::ACID_BLOB, east());
    let mut events = Vec::new();
    for _ in 0..30 {
        w.passive(
            blob,
            None,
            true,
            false,
            AttackType::Weapon,
            false,
            &mut events,
        );
    }
    assert!(
        said(&events, "You are splashed by the acid blob's acid!"),
        "{events:?}"
    );
}

/// C mhitm.c:1040-1067: a gaze at a blind monster does nothing.
#[test]
fn a_monster_that_gazes_at_another_is_stopped_by_a_blind_target() {
    let mut w = lit_room();
    let medusa = spawn(&mut w, M::MEDUSA, at(HERO.0 + 2, HERO.1));
    let newt = spawn(&mut w, M::NEWT, at(HERO.0 + 3, HERO.1));
    w.arena.actors[newt].mon.mcansee = false;
    w.attack.vis = true;
    let mut events = Vec::new();
    let gaze = attack(AttackType::Gaze, DamageType::Stone, 0, 0);
    let r = w.gazemm(medusa, &gaze, newt, &mut events);
    assert_eq!(r, MAttk::MISS);
    assert!(w.arena.actors[newt].hp > 0);
}

/// Hits `mon` with the hero's weapon blow until `line` is said, or 40
/// times; the hero comes back from her paralysis each time.
fn hit_until(w: &mut SimulationWorld, mon: ActorId, line: &str) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..40 {
        w.hero.afflictions.transient.helpless = 0;
        w.passive(
            mon,
            None,
            true,
            true,
            AttackType::Weapon,
            false,
            &mut events,
        );
        if said(&events, line) {
            break;
        }
    }
    events
}

/// C uhitm.c:6037-6039: with free action the floating eye's gaze only
/// stiffens her.
#[test]
fn free_action_only_stiffens_her_for_a_moment() {
    let mut w = lit_room();
    grant(&mut w, Prop::FreeAction);
    let eye = spawn(&mut w, M::FLOATING_EYE, east());
    let line = "You momentarily stiffen under the floating eye's gaze!";
    let events = hit_until(&mut w, eye, line);
    assert!(said(&events, line), "{events:?}");
    assert!(!said(&events, "You are frozen by the floating eye's gaze!"));
    assert_eq!(w.hero.afflictions.transient.helpless, 0);
}

/// C uhitm.c:6023-6025: a hero who cannot see the floating eye is not
/// frozen by it.
#[test]
fn a_blind_hero_hits_a_floating_eye_unharmed() {
    let mut w = lit_room();
    grant(&mut w, Prop::Blinded);
    w.vision_recalc();
    let eye = spawn(&mut w, M::FLOATING_EYE, east());
    let events = hit_until(&mut w, eye, "never said");
    assert!(lines(&events).is_empty(), "{events:?}");
    assert_eq!(w.hero.afflictions.transient.helpless, 0);
}

/// C uhitm.c:6047-6052: a blind floating eye cannot defend itself.
#[test]
fn a_blind_floating_eye_cannot_defend_itself() {
    let mut w = lit_room();
    let eye = spawn(&mut w, M::FLOATING_EYE, east());
    w.arena.actors[eye].mon.mcansee = false;
    let line = "The blind floating eye cannot defend itself.";
    let events = hit_until(&mut w, eye, line);
    assert!(said(&events, line), "{events:?}");
    assert_eq!(w.hero.afflictions.transient.helpless, 0);
}

/// C uhitm.c:6056-6063: a gelatinous cube freezes the hero who hits it.
#[test]
fn a_gelatinous_cube_freezes_the_hero_who_hits_it() {
    let mut w = lit_room();
    let cube = spawn(&mut w, M::GELATINOUS_CUBE, east());
    let mut events = Vec::new();
    for _ in 0..40 {
        w.passive(
            cube,
            None,
            true,
            true,
            AttackType::Weapon,
            false,
            &mut events,
        );
        if said(&events, "You are frozen by the gelatinous cube!") {
            break;
        }
    }
    assert!(
        said(&events, "You are frozen by the gelatinous cube!"),
        "{events:?}"
    );
    assert!(w.hero.afflictions.transient.helpless > 0);
}

/// C uhitm.c:5876-5883, 6019 (F105): a small mimic's empty attack slot is
/// its passive one; a living mimic draws the `rn2(3)` of it and does
/// nothing.
#[test]
fn a_mimic_answers_a_blow_with_the_passive_draw() {
    let mut w = lit_room();
    let mimic = spawn(&mut w, M::SMALL_MIMIC, east());
    let mut twin = w.clone();
    twin.rn2(3);
    let mut events = Vec::new();
    let r = w.passive(
        mimic,
        None,
        false,
        true,
        AttackType::Weapon,
        false,
        &mut events,
    );
    assert_eq!(r, MAttk::HIT.0 as i32, "malive | mhit");
    assert!(lines(&events).is_empty(), "{events:?}");
    use rand::RngCore;
    assert_eq!(w.rng.next_u64(), twin.rng.next_u64(), "one rn2(3)");
    // a dead one does not draw it
    let mut twin = w.clone();
    w.passive(
        mimic,
        None,
        true,
        false,
        AttackType::Weapon,
        false,
        &mut events,
    );
    assert_eq!(w.rng.next_u64(), twin.rng.next_u64(), "no draw");
}

/// C mhitu.c:1698, 1760-1763, 1887-1895: a hallucinating hero is
/// spared three gazes in four; the gazer only looks a reaction.
#[test]
fn a_hallucinating_hero_is_spared_most_gazes() {
    let mut w = lit_room();
    w.hero.afflictions.transient.hallucinating = 1000;
    let hulk = spawn(&mut w, M::UMBER_HULK, east());
    let gaze = attack(AttackType::Gaze, DamageType::Confuse, 0, 0);
    let (mut spared, mut gazes) = (0, 0);
    for _ in 0..40 {
        let mut events = Vec::new();
        w.arena.actors[hulk].mspec_used = 0;
        w.gazemu(hulk, &gaze, &mut events);
        let looks = lines(&events)
            .iter()
            .any(|l| l.starts_with("The umber hulk looks "));
        let confuses = said(&events, "The umber hulk's gaze confuses you!");
        spared += usize::from(looks);
        gazes += usize::from(confuses);
    }
    assert!(spared > gazes, "spared {spared}, confused {gazes}");
}

/// C mhitu.c:1760-1774: an umber hulk's gaze confuses the hero and sets
/// its `mspec_used` to `d(3,4) + rn2(6)`; then it waits.
#[test]
fn an_umber_hulks_gaze_confuses_and_sets_mspec_used() {
    let mut w = lit_room();
    let hulk = spawn(&mut w, M::UMBER_HULK, east());
    let gaze = attack(AttackType::Gaze, DamageType::Confuse, 0, 0);
    let mut events = Vec::new();
    for _ in 0..20 {
        w.gazemu(hulk, &gaze, &mut events);
        if w.arena.actors[hulk].mspec_used > 0 {
            break;
        }
    }
    assert!(
        said(&events, "The umber hulk's gaze confuses you!"),
        "{events:?}"
    );
    let used = w.arena.actors[hulk].mspec_used;
    assert!((3..=17).contains(&used), "d(3,4) + rn2(6): {used}");
    let mut again = Vec::new();
    w.gazemu(hulk, &gaze, &mut again);
    assert!(lines(&again).is_empty(), "{again:?}");
}

/// C mhitm.c:1332-1349: a pet that hits an acid blob is splashed by its
/// acid.
#[test]
fn the_passive_of_a_pets_victim_reaches_the_pet() {
    let mut w = lit_room();
    let kitten = spawn(&mut w, M::KITTEN, east());
    w.newedog(kitten);
    w.initedog(kitten, true);
    let blob = spawn(&mut w, M::ACID_BLOB, at(HERO.0 + 2, HERO.1));
    let line = "The kitten is splashed by the acid blob's acid!";
    let mut events = Vec::new();
    for _ in 0..40 {
        w.arena.actors[kitten].hp = w.arena.actors[kitten].max_hp;
        w.passivemm(kitten, blob, true, 0, None, &mut events);
        if said(&events, line) {
            break;
        }
    }
    assert!(said(&events, line), "{events:?}");
}

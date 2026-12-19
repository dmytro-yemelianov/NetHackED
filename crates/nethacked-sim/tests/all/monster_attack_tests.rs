//! Monster attacks use their NetHack attack lists and dice (D2 Task 4).
//!
//! C references: `mattacku` (mhitu.c:491, loop :768), `hitmu` (mhitu.c:1144,
//! `d(damn, damd)` :1187), `mattackm` (mhitm.c:293, `tmp = find_mac + m_lev`
//! :320, `rnd(20 + i)` :441), `breamm` (mthrowu.c:1093).

use nethacked_arena::{ActorId, ActorRecord, ItemLocation, ItemRecord};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{create_monster_record, ItemKindId, MonsterSpeciesId, Prop};
use nethacked_sim::{ActionAst, Alignment, Coord, GameEvent, Intrinsics, SimulationWorld, Tile};
use nethacked_types::{Buc, Direction, ItemClass, MonsterAbility, MonsterSpell, SlimingState};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERO: Coord = Coord::new_unchecked(10, 10);
const HERO_HP: i32 = 5000;

/// A world with only the hero at `HERO` (AC 10, so no `rnd(-AC)` absorption),
/// a clear room around it and a huge HP pool.
fn arena_world(seed: u64) -> SimulationWorld {
    // the hero alone: the seeds give the draws of a game without makedog's
    let config = nethacked_data::CharacterConfig {
        pettype: nethacked_data::PetType::None,
        ..Default::default()
    };
    let mut sim = one_hero::with(seed, config);
    let pid = sim.player_id;
    sim.arena.actors.retain(|id, _| id == pid);
    sim.arena.items.clear();
    for x in 5..=20 {
        for y in 5..=15 {
            // east of the hero a corridor: a monster that keeps its distance
            // (m_balks_at_approaching) stays lined up with her (T2)
            let floor = x <= HERO.x || y == HERO.y;
            let tile = if floor { Tile::Room } else { Tile::Stone };
            sim.level.set_tile(Coord::new_unchecked(x, y), tile);
        }
    }
    let p = sim.arena.actors.get_mut(pid).unwrap();
    p.coord = HERO;
    p.ac = 10;
    p.hp = HERO_HP as u32;
    p.max_hp = HERO_HP as u32;
    sim.hero_props = Default::default(); // no properties
    sim.hero.polymorph = None;
    // No random monster joins the fight (C's debug_mongen).
    sim.moveloop.debug_mongen = true;
    sim
}

/// Reset the hero's HP and the monster's position/HP before each turn.
fn reset(sim: &mut SimulationWorld, mon: ActorId, at: Coord) {
    let pid = sim.player_id;
    let p = sim.arena.actors.get_mut(pid).unwrap();
    p.hp = HERO_HP as u32;
    p.coord = HERO;
    let m = sim.arena.actors.get_mut(mon).unwrap();
    m.coord = at;
    m.hp = m.max_hp;
    m.movement = 12;
}

/// `(landed damage or None for a miss)` for every melee event by `attacker`.
fn attack_events(events: &[GameEvent], attacker: ActorId) -> Vec<Option<u32>> {
    events
        .iter()
        .filter_map(|e| match e {
            GameEvent::AttackLanded {
                attacker: a,
                damage,
                ..
            } if *a == attacker => Some(Some(*damage)),
            GameEvent::AttackMissed { attacker: a, .. } if *a == attacker => Some(None),
            _ => None,
        })
        .collect()
}

/// The hero's displayed HP (the player actor's `hp`).
fn hero_hp(sim: &SimulationWorld) -> i32 {
    sim.arena.actors.get(sim.player_id).unwrap().hp as i32
}

fn spawn(sim: &mut SimulationWorld, id: MonsterSpeciesId, at: Coord) -> ActorId {
    sim.arena.spawn_actor(create_monster_record(
        id,
        at,
        &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0),
    ))
}

fn east(n: usize) -> Coord {
    Coord::new_unchecked(HERO.x + n, HERO.y)
}

#[test]
fn jackal_bite_is_1d2_one_attack_per_move() {
    let mut sim = arena_world(7);
    let jackal = spawn(&mut sim, MonsterSpeciesId::JACKAL, east(1));
    let mut landed = 0;
    let mut seen = [false; 3];
    for _ in 0..200 {
        reset(&mut sim, jackal, east(1));
        let events = sim.step_player_action(ActionAst::Wait);
        for hit in attack_events(&events, jackal).into_iter().flatten() {
            // C jackal: ATTK(AT_BITE, AD_PHYS, 1, 2); hero AC 10, no absorption.
            assert!((1..=2).contains(&hit), "jackal bite dealt {hit}");
            seen[hit as usize] = true;
            landed += 1;
        }
    }
    assert!(landed > 50, "jackal (tmp 20) should land most bites");
    assert!(seen[1] && seen[2], "both faces of the d2 appear");
}

#[test]
fn red_dragon_adjacent_bites_and_claws_in_order() {
    let mut sim = arena_world(11);
    let dragon = spawn(&mut sim, MonsterSpeciesId::RED_DRAGON, east(1));
    let mut groups = 0;
    for _ in 0..60 {
        reset(&mut sim, dragon, east(1));
        sim.scheduler.hero_energy = 24;
        let base_before = hero_hp(&sim);
        let events = sim.step_player_action(ActionAst::Wait);
        if sim.hero_coord() != HERO {
            // the dragon knocked her back (uhitm.c mhitm_knockback): the
            // attacks after it are skipped (mhitu.c:780-783), her flight
            // may hurt her
            continue;
        }
        let atks = attack_events(&events, dragon);
        // C red dragon: Br 6d6 (ranged only, mhitu.c:873), B 3d8, C 1d4, C 1d4.
        // Adjacent: no breath, three melee attacks per move.
        assert_eq!(atks.len() % 3, 0, "bite+claw+claw per move: {atks:?}");
        let mut total = 0;
        for chunk in atks.chunks(3) {
            groups += 1;
            if let Some(b) = chunk[0] {
                assert!((3..=24).contains(&b), "bite 3d8 dealt {b}");
                total += b;
            }
            for c in chunk[1..].iter().flatten() {
                assert!((1..=4).contains(c), "claw 1d4 dealt {c}");
                total += c;
            }
        }
        // All hero damage this turn came from the landed melee hits.
        assert_eq!(base_before - hero_hp(&sim), total as i32);
    }
    assert!(groups > 0, "the dragon attacked at least once");
}

#[test]
fn red_dragon_breathes_6d6_fire_only_at_range_and_resistance_zeroes_it() {
    let mut sim = arena_world(5);
    let dragon = spawn(&mut sim, MonsterSpeciesId::RED_DRAGON, east(3));
    let mut breaths = 0;
    for _ in 0..60 {
        reset(&mut sim, dragon, east(3));
        let before = hero_hp(&sim);
        let events = sim.step_player_action(ActionAst::Wait);
        // At range the bite/claws (range2) never fire.
        assert!(attack_events(&events, dragon).is_empty());
        let dmg = before - hero_hp(&sim);
        if dmg > 0 {
            // C zhitu: d(nd, 6) with nd = damn = 6 (zap.c:4422).
            assert!((6..=36).contains(&dmg), "fire breath 6d6 dealt {dmg}");
            breaths += 1;
        }
    }
    assert!(breaths > 0, "the dragon breathed at least once");

    // Fire resistance zeroes the breath (zap.c ZT_FIRE).
    sim.set_intrinsic(Prop::FireRes, FROMOUTSIDE);
    let mut resisted = 0;
    for _ in 0..60 {
        reset(&mut sim, dragon, east(3));
        let events = sim.step_player_action(ActionAst::Wait);
        assert_eq!(hero_hp(&sim), HERO_HP);
        if events.iter().any(|e| {
            matches!(e, GameEvent::LogMessage { text } if text.contains("Fire") || text.contains("fire"))
        }) {
            resisted += 1;
        }
    }
    assert!(resisted > 0, "a resisted breath was reported");
}

#[test]
fn cold_touch_turns_physical_on_cold_resistance() {
    // C master lich: ATTK(AT_TUCH, AD_COLD, 3, 6); mhitm_ad_cold (uhitm.c:2626).
    // On a cold resistant hero getmattk makes it AD_PHYS 2d6 (mhitu.c:416-432).
    let mut sim = arena_world(3);
    let lich = spawn(&mut sim, MonsterSpeciesId::MASTER_LICH, east(1));
    sim.arena.actors.get_mut(lich).unwrap().abilities.clear();
    let mut landed = 0;
    for _ in 0..40 {
        reset(&mut sim, lich, east(1));
        sim.scheduler.hero_energy = 24;
        let before = hero_hp(&sim);
        let events = sim.step_player_action(ActionAst::Wait);
        let hits: Vec<u32> = attack_events(&events, lich).into_iter().flatten().collect();
        for h in &hits {
            assert!((3..=18).contains(h), "cold touch 3d6 dealt {h}");
        }
        landed += hits.len();
        assert_eq!(before - hero_hp(&sim), hits.iter().sum::<u32>() as i32);
    }
    assert!(landed > 0);

    sim.set_intrinsic(Prop::ColdRes, FROMOUTSIDE);
    let mut resisted_hits = 0;
    for _ in 0..40 {
        reset(&mut sim, lich, east(1));
        sim.scheduler.hero_energy = 24;
        let events = sim.step_player_action(ActionAst::Wait);
        let hits: Vec<u32> = attack_events(&events, lich).into_iter().flatten().collect();
        for h in &hits {
            assert!(
                (2..=12).contains(h),
                "a resisted cold touch is 2d6 physical, dealt {h}"
            );
            resisted_hits += 1;
        }
        assert_eq!(HERO_HP - hero_hp(&sim), hits.iter().sum::<u32>() as i32);
    }
    assert!(resisted_hits > 0);
}

#[test]
fn pet_uses_mhitm_to_hit_without_plus_ten() {
    // little dog m_lev 2 vs goblin AC -1: mhitm tmp = -1 + 2 = 1, never > rnd(20+i).
    // (The mhitu formula would give AC_VALUE(-1) + 10 + 2 = 11 and hit often.)
    let mut sim = arena_world(21);
    let pet_at = Coord::new_unchecked(10, 11);
    let foe_at = east(1);
    let dog = spawn(&mut sim, MonsterSpeciesId::LITTLE_DOG, pet_at);
    // a pet, as tamedog makes one: tame, peaceful, with its edog. A tame
    // monster that is not peaceful attacks the hero (monmove.c dochug), and
    // dog_move moves none without an edog (dogmove.c:1004-1006)
    sim.newedog(dog);
    sim.initedog(dog, true);
    let goblin = spawn(&mut sim, MonsterSpeciesId::GOBLIN, foe_at);
    // C `find_mac` reads the species (goblin 10) and what it wears: a +4 plate
    // mail (7 + 4) makes it AC -1
    let mut mail = nethacked_data::create_item_record(
        nethacked_data::ItemKindId::PLATE_MAIL,
        ItemLocation::CarriedBy(goblin),
        nethacked_types::Buc::Uncursed,
    );
    mail.enchantment = 4;
    let mail = sim.arena.spawn_item(mail);
    let worn = nethacked_data::WornMask::W_ARM.bits();
    sim.arena.items[mail].obj.owornmask = worn;
    sim.arena
        .actors
        .get_mut(goblin)
        .unwrap()
        .mon
        .misc_worn_check |= worn;
    assert_eq!(sim.find_mac(goblin), -1);
    let mut misses = 0;
    for _ in 0..40 {
        reset(&mut sim, goblin, foe_at);
        reset(&mut sim, dog, pet_at);
        let events = sim.step_player_action(ActionAst::Wait);
        for a in attack_events(&events, dog) {
            assert_eq!(a, None, "tmp 1 never beats rnd(20)");
            misses += 1;
        }
    }
    assert!(misses > 0, "the pet attacked");

    // AC 10 and a dog of level 12: tmp 22 always hits; damage is the little
    // dog's B 1d6.
    sim.arena.destroy_item(mail);
    sim.arena
        .actors
        .get_mut(goblin)
        .unwrap()
        .mon
        .misc_worn_check = 0;
    sim.arena.actors.get_mut(dog).unwrap().level = 12;
    let (mut hits, mut goblin) = (0, goblin);
    for _ in 0..40 {
        // movemon ends with dmonsfree (mon.c:1340): a goblin the dog killed
        // is gone, another stands in its place
        if sim.arena.actors.get(goblin).is_none() {
            goblin = spawn(&mut sim, MonsterSpeciesId::GOBLIN, foe_at);
        }
        reset(&mut sim, goblin, foe_at);
        reset(&mut sim, dog, pet_at);
        let events = sim.step_player_action(ActionAst::Wait);
        for a in attack_events(&events, dog) {
            let d = a.expect("tmp 22 always hits");
            assert!((1..=6).contains(&d));
            hits += 1;
        }
    }
    assert!(hits > 0);
}

fn named_monster(name: &str, at: Coord) -> ActorRecord {
    ActorRecord {
        sex: None,
        species: None,
        name: name.into(),
        coord: at,
        hp: 50,
        max_hp: 50,
        ac: 10,
        level: 0,
        speed: 12,
        movement: 0,
        alignment: Alignment::Chaotic,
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
    }
}

/// Max single-hit damage over many turns for a monster with this name.
fn max_hit(name: &str, seed: u64) -> u32 {
    let mut sim = arena_world(seed);
    let mon = sim.arena.spawn_actor(named_monster(name, east(1)));
    let mut max = 0;
    for _ in 0..200 {
        reset(&mut sim, mon, east(1));
        let events = sim.step_player_action(ActionAst::Wait);
        for d in attack_events(&events, mon).into_iter().flatten() {
            max = max.max(d);
        }
    }
    max
}

#[test]
fn hostile_goblin_uses_goblin_weapon_1d4() {
    // "hostile goblin" resolves to the goblin archetype: ATTK(AT_WEAP, AD_PHYS, 1, 4).
    let max = max_hit("hostile goblin", 31);
    assert!((1..=4).contains(&max), "goblin W1d4 max {max}");
}

fn quaff_healing(sim: &mut SimulationWorld) {
    let pid = sim.player_id;
    let potion = sim.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "potion of healing".into(),
        class: ItemClass::Potion,
        weight: 20,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(pid),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 0,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
    let idx = sim
        .arena
        .items_carried_by(pid)
        .iter()
        .position(|&id| id == potion)
        .unwrap();
    sim.step_player_action(ActionAst::Quaff(idx));
}

/// Wait with `mon` kept at `at` until one of its melee hits lands; returns the
/// HP lost meanwhile. Asserts every turn's HP loss equals that turn's
/// landed hits, less the turn's regeneration (C regen_hp: at most 1 here;
/// the hero's HP is never reset from a stale copy).
fn wait_for_melee_hit(sim: &mut SimulationWorld, mon: ActorId, at: Coord) -> i32 {
    let mut total = 0;
    for _ in 0..200 {
        sim.arena.actors.get_mut(mon).unwrap().coord = at;
        let before = hero_hp(sim);
        let events = sim.step_player_action(ActionAst::Wait);
        let landed: u32 = attack_events(&events, mon).into_iter().flatten().sum();
        let healed = hero_hp(sim) - (before - landed as i32);
        assert!(
            (0..=1).contains(&healed),
            "HP loss must equal the landed melee damage, less regeneration"
        );
        total += before - hero_hp(sim);
        if landed > 0 {
            return total;
        }
    }
    panic!("no melee hit landed");
}

#[test]
fn healing_persists_through_a_later_melee_hit() {
    // One HP source of truth: the player actor's hp. A melee hit must
    // subtract from the healed value, not reset HP from a stale hero copy.
    let mut sim = arena_world(41);
    let pid = sim.player_id;
    // Keep the natural-healing draw, with a low threshold for this HP-owner
    // test (C's ACURR floors Con at 3).
    sim.arena.actors.get_mut(pid).unwrap().level = 0;
    sim.progress.attr_base[4] = 0;
    sim.arena.actors.get_mut(pid).unwrap().hp = 100;
    quaff_healing(&mut sim);
    let healed = hero_hp(&sim);
    assert_eq!(healed, 110, "potion of healing restores 10 HP");
    let jackal = spawn(&mut sim, MonsterSpeciesId::JACKAL, east(1));
    let dmg = wait_for_melee_hit(&mut sim, jackal, east(1));
    assert_eq!(hero_hp(&sim), healed - dmg);
}

#[test]
fn breath_damage_persists_through_a_later_melee_hit() {
    let mut sim = arena_world(43);
    let dragon = spawn(&mut sim, MonsterSpeciesId::RED_DRAGON, east(3));
    let mut breathed = false;
    for _ in 0..200 {
        sim.arena.actors.get_mut(dragon).unwrap().coord = east(3);
        sim.step_player_action(ActionAst::Wait);
        if hero_hp(&sim) < HERO_HP {
            breathed = true;
            break;
        }
    }
    assert!(breathed, "the dragon's breath hit");
    let after_breath = hero_hp(&sim);
    let dmg = wait_for_melee_hit(&mut sim, dragon, east(1));
    assert_eq!(hero_hp(&sim), after_breath - dmg, "breath damage persists");
}

fn is_breath_message(e: &GameEvent) -> bool {
    matches!(e, GameEvent::LogMessage { text } if text.contains("blast") || text.contains("breath"))
}

#[test]
fn breath_cooldown_keeps_breath_rate_far_below_two_thirds() {
    // C breamm (mthrowu.c:1117-1132): `!mspec_used && rn2(3)` gates the
    // breath; after breathing at the hero, `!rn2(3)` sets
    // `mspec_used = 8 + rn2(18)`, decremented once per turn (mon_regen,
    // monmove.c:311). Without the cooldown a lined-up dragon breathes on
    // 2/3 of its moves.
    let mut sim = arena_world(47);
    let dragon = spawn(&mut sim, MonsterSpeciesId::RED_DRAGON, east(3));
    let turns = 400;
    let mut breaths = 0;
    for _ in 0..turns {
        reset(&mut sim, dragon, east(3));
        let events = sim.step_player_action(ActionAst::Wait);
        breaths += events.iter().filter(|e| is_breath_message(e)).count();
    }
    assert!(breaths > 0, "the dragon breathed");
    let rate = breaths as f64 / turns as f64;
    assert!(rate < 0.3, "breath rate {rate} should be far below 2/3");
}

#[test]
fn fire_breath_burns_away_slime_even_when_resisted() {
    // C zhitu ZT_FIRE (zap.c:4421-4432): burn_away_slime() runs after the
    // Fire_resistance check, whether or not the hero resisted.
    let mut sim = arena_world(53);
    sim.set_intrinsic(Prop::FireRes, FROMOUTSIDE);
    let dragon = spawn(&mut sim, MonsterSpeciesId::RED_DRAGON, east(3));
    for _ in 0..200 {
        sim.hero.afflictions.sliming = Some(SlimingState {
            turns_remaining: 10,
        });
        reset(&mut sim, dragon, east(3));
        let events = sim.step_player_action(ActionAst::Wait);
        let resisted = events
            .iter()
            .any(|e| matches!(e, GameEvent::LogMessage { text } if text == "You don't feel hot!"));
        if resisted {
            assert!(
                sim.hero.afflictions.sliming.is_none(),
                "a resisted fire breath still burns away the slime"
            );
            return;
        }
    }
    panic!("no resisted fire breath hit the hero");
}

// ---------------------------------------------------------------------------
// D2 final fix wave: gaze/spell turns still resolve melee; breath vs polyform.
// ---------------------------------------------------------------------------

/// Remove every actor except the hero and `keep` (e.g. summoned skeletons).
fn clear_others(sim: &mut SimulationWorld, keep: ActorId) {
    let pid = sim.player_id;
    sim.arena.actors.retain(|id, _| id == pid || id == keep);
}

fn msg_index(events: &[GameEvent], needle: &str) -> Option<usize> {
    events
        .iter()
        .position(|e| matches!(e, GameEvent::LogMessage { text } if text.contains(needle)))
}

fn first_attack_index(events: &[GameEvent], attacker: ActorId) -> Option<usize> {
    events.iter().position(|e| {
        matches!(e, GameEvent::AttackLanded { attacker: a, .. }
            | GameEvent::AttackMissed { attacker: a, .. } if *a == attacker)
    })
}

#[test]
fn adjacent_medusa_gazes_then_resolves_her_melee_attacks() {
    // C dochug: m_respond -> m_respond_medusa gazes (monmove.c:753,
    // mon.c:4109-4118), then mattacku (monmove.c:971) resolves
    // W 2d4, C 1d8, B 1d6 and skips her AT_GAZE slot (mhitu.c:832-836).
    // She is cancelled, or her gaze would stone the hero: "Medusa gazes
    // ineffectually." (mhitu.c:1705-1719)
    let mut sim = arena_world(29);
    let medusa = spawn(&mut sim, MonsterSpeciesId::MEDUSA, east(1));
    sim.arena.actors[medusa].is_cancelled = true;
    let mut turns_with_both = 0;
    for _ in 0..30 {
        reset(&mut sim, medusa, east(1));
        let events = sim.step_player_action(ActionAst::Wait);
        let Some(gaze) = msg_index(&events, "gaze") else {
            continue;
        };
        let atks = attack_events(&events, medusa);
        assert_eq!(
            atks.len(),
            3,
            "weapon, claw and bite after the gaze: {atks:?}"
        );
        let first = first_attack_index(&events, medusa).unwrap();
        assert!(gaze < first, "gaze (m_respond) precedes mattacku");
        turns_with_both += 1;
    }
    assert!(
        turns_with_both > 0,
        "Medusa gazed and attacked in the same turn"
    );
}

#[test]
fn adjacent_master_lich_touches_on_a_spell_turn() {
    // C mattacku loop (mhitu.c:768): slot 0 AT_TUCH 3d6 cold resolves
    // before slot 1 AT_MAGC (`castmu`, mhitu.c:926-931) in the same round.
    let mut sim = arena_world(31);
    sim.moveloop.debug_mongen = false; // the spell summons with makemon
    let lich = spawn(&mut sim, MonsterSpeciesId::MASTER_LICH, east(1));
    // The slot order is under test, not the spell choice: pin a spell that
    // always has an effect (a hero with no items cannot be cursed).
    sim.arena.actors.get_mut(lich).unwrap().abilities = vec![MonsterAbility::Spellcaster {
        spell: MonsterSpell::SummonMonsters,
        cooldown_turns: 8,
    }];
    let mut spell_turns = 0;
    for _ in 0..80 {
        clear_others(&mut sim, lich);
        reset(&mut sim, lich, east(1));
        let events = sim.step_player_action(ActionAst::Wait);
        let Some(spell) = msg_index(&events, "incantation") else {
            continue;
        };
        let first = first_attack_index(&events, lich).expect("touch resolved on a spell turn");
        assert!(first < spell, "AT_TUCH (slot 0) before AT_MAGC (slot 1)");
        spell_turns += 1;
    }
    assert!(
        spell_turns > 0,
        "the lich cast at least once while adjacent"
    );
}

#[test]
fn breath_on_a_polymorphed_hero_rehumanizes_instead_of_killing() {
    // C zhitu -> losehp (hack.c:4256): when polymorphed, damage goes to
    // u.mh and u.mh < 1 calls rehumanize() (base u.uhp unchanged).
    let mut sim = arena_world(61);
    let dragon = spawn(&mut sim, MonsterSpeciesId::RED_DRAGON, east(3));
    let pid = sim.player_id;
    for _ in 0..300 {
        reset(&mut sim, dragon, east(3));
        sim.hero.base_hp = 40;
        sim.hero.base_max_hp = 40;
        sim.hero.polymorph = Some(nethacked_types::PolymorphForm {
            monster_id: 1,
            hp: 5,
            max_hp: 20,
            duration: 100,
        });
        {
            let p = sim.arena.actors.get_mut(pid).unwrap();
            p.hp = 5;
            p.max_hp = 20;
        }
        let events = sim.step_player_action(ActionAst::Wait);
        if events
            .iter()
            .any(|e| matches!(e, GameEvent::LogMessage { text } if text == "The blast of fire hits you!"))
        {
            let p = sim.arena.actors.get(pid).unwrap();
            assert!(
                !p.is_dead,
                "6d6 breath on a 5 HP polyform reverts, not kills"
            );
            assert!(sim.hero.polymorph.is_none(), "rehumanized");
            assert_eq!(p.hp, 40, "base HP unchanged after rehumanize");
            return;
        }
    }
    panic!("the dragon never breathed on the hero");
}

// ---- C mhitm_ad_* hero branches (sim/ad_effects.rs) ----

/// Run up to `turns` waits next to `mon`, resetting both each turn, and
/// collect every event.
fn fight(sim: &mut SimulationWorld, mon: ActorId, turns: usize) -> Vec<GameEvent> {
    let mut all = Vec::new();
    for _ in 0..turns {
        clear_others(sim, mon);
        reset(sim, mon, east(1));
        all.extend(sim.step_player_action(ActionAst::Wait));
    }
    all
}

#[test]
fn elec_bite_zaps_and_shock_resistance_zeroes_it() {
    // C grid bug: ATTK(AT_BITE, AD_ELEC, 1, 1); uhitm.c:2706-2721.
    let mut sim = arena_world(5);
    let bug = spawn(&mut sim, MonsterSpeciesId::GRID_BUG, east(1));
    assert!(msg_index(&fight(&mut sim, bug, 60), "You get zapped!").is_some());
    sim.set_intrinsic(Prop::ShockRes, FROMOUTSIDE);
    for _ in 0..60 {
        let ev = fight(&mut sim, bug, 1);
        if msg_index(&ev, "You get zapped!").is_some() {
            assert!(msg_index(&ev, "doesn't shock you").is_some());
            assert_eq!(hero_hp(&sim), HERO_HP);
        }
    }
}

#[test]
fn magic_cancellation_3_mostly_negates_elec() {
    // C magic_negation: best worn a_can; cloak of protection has a_can 3, so
    // rn2(10) < 9 negates 90% (uhitm.c:87).
    let mut sim = arena_world(6);
    let pid = sim.player_id;
    let cloak = sim
        .ruleset
        .create_item_record_by_id(
            ItemKindId::CLOAK_OF_PROTECTION,
            ItemLocation::CarriedBy(pid),
            Buc::Uncursed,
        )
        .unwrap();
    let cloak_id = sim.arena.spawn_item(cloak);
    sim.setworn(Some(cloak_id), nethacked_sim::WornMask::W_ARMC);
    let bug = spawn(&mut sim, MonsterSpeciesId::GRID_BUG, east(1));
    let ev = fight(&mut sim, bug, 200);
    let avoided = ev
        .iter()
        .filter(|e| matches!(e, GameEvent::LogMessage { text } if text == "You avoid harm."))
        .count();
    let zapped = ev
        .iter()
        .filter(|e| matches!(e, GameEvent::LogMessage { text } if text == "You get zapped!"))
        .count();
    assert!(
        avoided > 0 && avoided > 3 * zapped,
        "avoided {avoided}, zapped {zapped}"
    );
}

#[test]
fn sleep_bite_makes_the_hero_helpless_then_wakes() {
    // C homunculus: ATTK(AT_BITE, AD_SLEE, 1, 3); fall_asleep(-rnd(10)).
    let mut sim = arena_world(11);
    let homunculus = spawn(&mut sim, MonsterSpeciesId::HOMUNCULUS, east(1));
    let mut slept = false;
    for _ in 0..200 {
        let ev = fight(&mut sim, homunculus, 1);
        if msg_index(&ev, "You are put to sleep").is_some() {
            slept = true;
            break;
        }
    }
    assert!(slept);
    assert!(sim.hero.afflictions.transient.helpless > 0);
    let pid = sim.player_id;
    sim.arena.actors.retain(|id, _| id == pid);
    let before = sim.arena.actors[pid].coord;
    sim.step_player_action(ActionAst::Move(Direction::West));
    assert_eq!(
        sim.arena.actors[pid].coord, before,
        "a sleeping hero cannot move"
    );
    let mut woke = false;
    for _ in 0..12 {
        let ev = sim.step_player_action(ActionAst::Wait);
        woke |= msg_index(&ev, "You wake up.").is_some();
    }
    assert!(woke && sim.hero.afflictions.transient.helpless == 0);
}

#[test]
fn blinding_claw_blinds_until_the_timeout_runs_out() {
    // C raven: ATTK(AT_CLAW, AD_BLND, 1, 6); make_blinded(BlindedTimeout + dmg).
    let mut sim = arena_world(8);
    let raven = spawn(&mut sim, MonsterSpeciesId::RAVEN, east(1));
    let ev = fight(&mut sim, raven, 80);
    assert!(msg_index(&ev, "blinds you!").is_some());
    let pid = sim.player_id;
    sim.arena.actors.retain(|id, _| id == pid);
    assert!(sim.blind());
    let mut cleared = false;
    for _ in 0..600 {
        let ev = sim.step_player_action(ActionAst::Wait);
        if msg_index(&ev, "You can see again.").is_some() {
            cleared = true;
            break;
        }
    }
    assert!(cleared && !sim.blind());
}

#[test]
fn slowing_touch_removes_intrinsic_speed() {
    // C skeleton: ATTK(AT_TUCH, AD_SLOW, 1, 6); u_slow_down().
    let mut sim = arena_world(9);
    let skel = spawn(&mut sim, MonsterSpeciesId::SKELETON, east(1));
    sim.set_intrinsic(Prop::Fast, FROMOUTSIDE);
    let ev = fight(&mut sim, skel, 200);
    assert!(msg_index(&ev, "You slow down.").is_some());
    assert!(!sim.fast());
}

#[test]
fn level_drain_touch_costs_a_level() {
    // C wraith: ATTK(AT_TUCH, AD_DRLI, 1, 6); !rn2(3) -> losexp("life drainage").
    let mut sim = arena_world(10);
    let pid = sim.player_id;
    sim.arena.actors.get_mut(pid).unwrap().level = 5;
    let wraith = spawn(&mut sim, MonsterSpeciesId::WRAITH, east(1));
    let ev = fight(&mut sim, wraith, 60);
    assert!(msg_index(&ev, "Farvel level 5.").is_some()); // C Goodbye() for a Valkyrie
    assert!(sim.arena.actors[pid].level < 5);
}

#[test]
fn poisonous_sting_poisons_unless_resistant() {
    // C soldier ant: ATTK(AT_STNG, AD_DRST, 3, 4); !rn2(8) -> poisoned(..., A_STR, 30).
    let mut sim = arena_world(11);
    let ant = spawn(&mut sim, MonsterSpeciesId::SOLDIER_ANT, east(1));
    let ev = fight(&mut sim, ant, 120);
    // C uhitm.c:3155: s_suffix(Monnam(magr)) (findings F16).
    assert!(msg_index(&ev, "The soldier ant's sting was poisoned!").is_some());
    sim.set_intrinsic(Prop::PoisonRes, FROMOUTSIDE);
    let ev = fight(&mut sim, ant, 120);
    if msg_index(&ev, "was poisoned!").is_some() {
        assert!(msg_index(&ev, "doesn't seem to affect you").is_some());
    }
}

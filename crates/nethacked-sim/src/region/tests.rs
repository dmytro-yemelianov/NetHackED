//! Clouds of gas past what their traces reach. The lines and numbers are C's.

use nethacked_arena::ActorId;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_types::{Coord, DoorState, Tile};

use super::clouds::cloud_glyph;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::world::SimulationWorld;

/// The hero alone in a lit room.
fn world() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(1);
    w.arena.actors.retain(|id, _| id == w.player_id);
    w.level.traps.clear();
    let here = w.level.rooms[0].center();
    w.arena.actors[w.player_id].coord = here;
    w.level.rooms[0].is_dark = false;
    for dx in [-1, 0, 1] {
        w.level.set_tile(off(here, dx), Tile::Room);
    }
    w.vision_recalc();
    w
}

fn off(c: Coord, dx: isize) -> Coord {
    Coord::new_unchecked((c.x as isize + dx) as usize, c.y)
}

fn said(events: &[GameEvent]) -> Vec<&str> {
    let lines = events.iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text.as_str()),
        _ => None,
    });
    lines.collect()
}

fn monster(w: &mut SimulationWorld, species: M, at: Coord) -> ActorId {
    let ptr = w.species_index(species);
    let made = w.makemon(ptr, Some(at), MmFlags::NO_MINVENT, &mut Vec::new());
    made.unwrap()
}

/// A cloud of one square, made by nobody's fault.
fn cloud(w: &mut SimulationWorld, at: Coord, damage: i32) -> usize {
    w.attack.mon_moving = true;
    let region = w.create_gas_cloud(at, 1, damage, &mut Vec::new()).unwrap();
    w.attack.mon_moving = false;
    region
}

fn run(w: &mut SimulationWorld) -> Vec<String> {
    let mut events = Vec::new();
    w.run_regions(&mut events);
    said(&events).into_iter().map(String::from).collect()
}

// C: region.c run_regions, expire_gas_cloud
#[test]
fn a_thick_cloud_thins_before_it_goes() {
    let mut w = world();
    let at = off(w.hero_coord(), 1);
    let i = cloud(&mut w, at, 8);
    w.level.regions[i].ttl = 0;
    assert!(run(&mut w).is_empty());
    let reg = &w.level.regions[i];
    assert_eq!(
        (reg.arg, reg.ttl),
        (4, 1),
        "half the damage, two more turns"
    );
    assert!(run(&mut w).is_empty());
    assert_eq!(run(&mut w), ["You see a gas cloud dissipate."]);
    assert!(w.level.regions.is_empty() && !w.does_block(at));

    let here = w.hero_coord();
    w.hero_props.get_mut(Prop::PoisonRes).intrinsic |= FROMOUTSIDE;
    for c in [here, at] {
        let i = cloud(&mut w, c, 0);
        w.level.regions[i].ttl = 0;
    }
    assert_eq!(run(&mut w), ["The gas cloud around you dissipates."]);
}

// C: region.c inside_gas_cloud, the hero
#[test]
fn gas_burns_the_lungs_and_only_stings_who_resists_poison() {
    let mut w = world();
    let here = w.hero_coord();
    w.arena.actors[w.player_id].hp = 90;
    cloud(&mut w, here, 8);
    let lines = run(&mut w);
    assert_eq!(
        lines,
        [
            "Your eyes sting.",
            "Something is burning your lungs!",
            "You cough and spit blood!"
        ]
    );
    let lost = 90 - w.arena.actors[w.player_id].hp;
    assert!((6..=13).contains(&lost), "rnd(8) + 5: {lost}");
    assert!(w.region_danger());

    w.hero_props.get_mut(Prop::PoisonRes).intrinsic |= FROMOUTSIDE;
    let hp = w.arena.actors[w.player_id].hp;
    w.make_blinded(0, false, &mut Vec::new());
    assert_eq!(run(&mut w), ["Your eyes sting.", "You cough!"]);
    assert_eq!(w.arena.actors[w.player_id].hp, hp);
    assert!(!w.region_danger());
}

// C: region.c inside_gas_cloud, a monster; run_regions, the list
#[test]
fn a_monster_dies_in_the_gas_and_leaves_the_list() {
    let mut w = world();
    let at = off(w.hero_coord(), 1);
    let jackal = monster(&mut w, M::JACKAL, at);
    w.arena.actors[jackal].hp = 1;
    let i = cloud(&mut w, at, 8);
    assert_eq!(w.level.regions[i].monsters.len(), 1);
    let lines = run(&mut w);
    assert_eq!(lines[0], "The jackal coughs!");
    assert!(w.level.regions[i].monsters.is_empty());
    assert!(w.m_at(at).is_none());

    // one that needs no breath is left alone, but it is on the list
    let zombie = monster(&mut w, M::KOBOLD_ZOMBIE, at);
    w.update_monster_region(zombie);
    assert!(run(&mut w).is_empty());
    assert_eq!(w.level.regions[i].monsters.len(), 1);
    w.arena.actors[zombie].coord = off(at, -2);
    w.update_monster_region(zombie);
    assert!(w.level.regions[i].monsters.is_empty());
}

// C: region.c inside_gas_cloud, `reg->ttl += 5`
#[test]
fn a_fog_cloud_keeps_its_vapor_alive() {
    let mut w = world();
    let at = off(w.hero_coord(), 1);
    let fog = monster(&mut w, M::FOG_CLOUD, at);
    w.m_everyturn_effect(fog, &mut Vec::new());
    w.m_everyturn_effect(fog, &mut Vec::new());
    assert_eq!(w.level.regions.len(), 1, "one cloud, not two");
    let ttl = w.level.regions[0].ttl;
    assert!((4..=6).contains(&ttl), "rn1(3, 4): {ttl}");
    run(&mut w);
    assert_eq!(w.level.regions[0].ttl, ttl - 1 + 5);

    w.clear_regions();
    w.level.set_tile(
        at,
        Tile::Door {
            state: DoorState::Closed,
            trapped: false,
        },
    );
    w.m_everyturn_effect(fog, &mut Vec::new());
    assert!(w.level.regions.is_empty(), "it flows under the door");
}

// C: region.c in_out_region: the messages and a region that refuses
#[test]
fn a_region_speaks_as_she_comes_and_goes_and_may_refuse_her() {
    let mut w = world();
    let (here, at) = (w.hero_coord(), off(w.hero_coord(), 1));
    let i = cloud(&mut w, at, 0);
    let reg = &mut w.level.regions[i];
    reg.enter_msg = Some("in".into());
    reg.leave_msg = Some("out".into());
    let mut events = Vec::new();
    assert!(w.in_out_region(at, &mut events));
    assert!(w.in_out_region(here, &mut events));
    assert_eq!(said(&events), ["in", "out"]);
    // a deed that says no
    w.level.regions[i].can_enter_f = 0;
    assert!(!w.in_out_region(at, &mut events));
    let orc = monster(&mut w, M::HILL_ORC, off(here, -1));
    assert!(!w.m_in_out_region(orc, at, &mut events));
    w.level.regions[i].attach_2_u = true;
    assert!(
        w.in_out_region(at, &mut events),
        "her own region goes along"
    );
}

// C: region.c rest_regions
#[test]
fn clouds_age_while_the_hero_is_away() {
    let mut w = world();
    let here = w.hero_coord();
    for (dx, ttl) in [(-1, 3), (0, 9), (1, -1)] {
        let i = cloud(&mut w, off(here, dx), 8);
        w.level.regions[i].ttl = ttl;
    }
    w.rest_regions(4);
    let mut left: Vec<i64> = w.level.regions.iter().map(|r| r.ttl).collect();
    left.sort_unstable();
    assert_eq!(left, [-1, 5], "the first ended, and did not thin");
}

// C: region.c create_gas_cloud, the time to live of a cloud in a small space
#[test]
fn a_cloud_with_no_room_to_grow_lasts_longer() {
    let mut w = world();
    let at = Coord::new_unchecked(1, 1);
    for c in [(1, 0), (2, 1), (1, 2), (1, 1)] {
        w.level
            .set_tile(Coord::new_unchecked(c.0, c.1), Tile::Stone);
    }
    let i = w.create_gas_cloud(at, 10, 5, &mut Vec::new()).unwrap();
    let reg = &w.level.regions[i];
    assert_eq!(reg.rects.len(), 1);
    assert!([40, 50, 60].contains(&reg.ttl), "{}", reg.ttl);
    assert_eq!(reg.glyph, cloud_glyph(true));
}

// C: display.c newsym, mon_overrides_region; vision.c does_block
#[test]
fn a_cloud_hides_who_is_in_it_unless_beside_the_hero() {
    let mut w = world();
    let here = w.hero_coord();
    let (near, far) = (off(here, 1), off(here, 2));
    w.level.set_tile(far, Tile::Room);
    cloud(&mut w, far, 0);
    assert!(w.does_block(far));
    let orc = monster(&mut w, M::HILL_ORC, far);
    assert!(w.shown_region(far).is_some());
    w.arena.actors[orc].coord = near;
    cloud(&mut w, near, 0);
    assert!(w.shown_region(near).is_none(), "she makes it out");
    cloud(&mut w, here, 8);
    let region = w.shown_region(here).expect("it hides the hero too");
    assert_eq!(w.show_region(region).0, '#');
    assert_eq!(
        (w.cloud_at(here), w.cloud_at(near)),
        (Some(true), Some(false))
    );
}

// C: mon.c mfndpos, poisongas_ok
#[test]
fn a_monster_walks_round_poison_gas_but_not_out_of_its_way_in_it() {
    let mut w = world();
    let here = w.hero_coord();
    let (at, orc) = (off(here, 1), monster(&mut w, M::HILL_ORC, off(here, -1)));
    w.arena.actors[orc].coord = here;
    w.arena.actors[w.player_id].coord = off(here, -1);
    cloud(&mut w, at, 8);
    let goes = |w: &mut SimulationWorld| w.mfndpos(orc, 0).iter().any(|p| p.at == at);
    assert!(!goes(&mut w));
    cloud(&mut w, here, 8);
    assert!(goes(&mut w), "it is in gas already");
}

// C: monmove.c m_postmove_effect
#[test]
fn a_hezrou_leaves_its_stench() {
    let mut w = world();
    let at = off(w.hero_coord(), 1);
    let hezrou = monster(&mut w, M::HEZROU, at);
    w.m_postmove_effect(hezrou, &mut Vec::new());
    assert_eq!(w.level.regions[0].arg, 8);
}

// C: region.c region_safety
#[test]
fn a_prayer_takes_the_gas_away() {
    let mut w = world();
    let here = w.hero_coord();
    let mut events = Vec::new();
    cloud(&mut w, here, 8);
    w.region_safety(&mut events);
    assert!(w.level.regions.is_empty());
    w.region_safety(&mut events);
    assert_eq!(
        said(&events),
        [
            "The gas cloud enveloping you dissipates.",
            "The gas cloud has dissipated."
        ]
    );
    cloud(&mut w, here, 8);
    cloud(&mut w, here, 8);
    w.region_safety(&mut events);
    assert!(!w.region_danger(), "she is elsewhere, or can breathe");
}

// C: timeout.c phaze_dialogue, region_dialogue
#[test]
fn the_ends_of_phasing_and_of_a_prayers_breath_are_told() {
    let mut w = world();
    let mut events = Vec::new();
    for left in (1..=6).rev() {
        w.hero_props.get_mut(Prop::PassesWalls).intrinsic = left;
        w.phaze_dialogue(&mut events);
    }
    let here = w.hero_coord();
    for damage in [0, 8] {
        w.clear_regions();
        if damage > 0 {
            cloud(&mut w, here, damage);
        }
        for left in (1..=6).rev() {
            w.hero_props.get_mut(Prop::MagicalBreathing).intrinsic = left;
            w.region_dialogue(&mut events);
            assert_eq!(w.uprop(Prop::MagicalBreathing).intrinsic, left);
        }
    }
    assert_eq!(
        said(&events),
        [
            "You start to feel bloated.",
            "You are feeling rather flabby.",
            "You seem to have some trouble breathing.",
            "The air here seems foul."
        ]
    );
}

// C: region.c visible_region_summary
#[test]
fn the_summary_of_the_clouds_has_a_line_for_each() {
    let mut w = world();
    assert!(w.visible_region_summary().is_empty());
    let at = w.hero_coord();
    let i = cloud(&mut w, at, 8);
    w.level.regions[i].ttl = 4;
    let (x, y) = (at.x, at.y);
    let line = format!("    5  poison gas (8)    @[{x},{y}..{x},{y}]");
    assert_eq!(w.visible_region_summary(), ["", "Visible regions", &line]);
}

//! GR24-13: a monster with no free square on the level goes to limbo in the middle of what it,
//! or the hero, does (C mon.c `deal_with_overcrowding`, `m_into_limbo`). C's caller goes on with
//! the struct, which is at <0,0> on `migrating_mons` and no more on `fmon`.

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::{
    Attack, AttackType, DamageType, ItemKindId as K, MonsterSpeciesId as M, WornMask,
};
use nethacked_dungeon::DungeonLevel;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld, StoredLevel, Tile};
use nethacked_types::{BranchId, Coord, COLNO, ROWNO};

use super::shk_keeper_tests::{eshk, keeper_at_post, said};
use walk::{at, give, room, spawn};

const LAND_HARD: &str = "Brrooaa...  You land hard at some distance.";

/// Every square but the hero's and `keep` is stone: no one finds a place.
fn full_level(w: &mut SimulationWorld, keep: &[Coord]) {
    let hero = w.hero_coord();
    for x in 1..COLNO {
        for y in 0..ROWNO {
            let c = at(x, y);
            if c != hero && !keep.contains(&c) {
                w.level.set_tile(c, Tile::Stone);
            }
        }
    }
}

/// The one monster in limbo, which `mon` was; it is off the level.
fn in_limbo(w: &SimulationWorld, mon: ActorId) -> &ActorRecord {
    assert!(!w.fmon().contains(&mon), "off the level");
    assert_eq!(w.migrating.len(), 1);
    &w.migrating[0].actor
}

/// A hero in a cell of one square, inside a monster of `species` for `uswldtim` turns.
fn engulfed(species: M, uswldtim: u32) -> (SimulationWorld, ActorId) {
    let mut w = room();
    let hero = w.hero_coord();
    full_level(&mut w, &[]);
    let mon = spawn(&mut w, species, hero);
    w.plight.uswallow = true;
    w.plight.ustuck = Some(mon);
    w.plight.uswldtim = uswldtim;
    (w, mon)
}

// C: mhitu.c expels
#[test]
fn an_engulfer_with_no_room_beside_her_leaves_her_at_a_distance() {
    let (mut w, fog) = engulfed(M::FOG_CLOUD, 3);
    let mut events = Vec::new();
    w.expels(fog, None, true, &mut events);
    let lines = said(&events);
    assert_eq!(
        lines[..2],
        ["You get expelled from the fog cloud!", LAND_HARD]
    );
    assert!(!w.plight.uswallow && w.plight.ustuck.is_none());
    in_limbo(&w, fog);
}

// C: mhitu.c gulpmu, expels
#[test]
fn an_engulfer_whose_time_is_up_goes_to_limbo_in_its_turn() {
    let (mut w, fog) = engulfed(M::FOG_CLOUD, 1);
    let mattk = Attack {
        at: AttackType::Engulf,
        ad: DamageType::Phys,
        n: 1,
        d: 6,
    };
    let mut events = Vec::new();
    w.gulpmu(fog, &mattk, &mut events);
    assert!(said(&events).iter().any(|l| l == LAND_HARD), "{events:?}");
    in_limbo(&w, fog);
}

// C: monmove.c monflee, release_hero; m_move goes on in the turn of the engulfer
#[test]
fn an_engulfer_that_flees_is_in_limbo_and_flees() {
    let (mut w, fog) = engulfed(M::FOG_CLOUD, 5);
    let mut events = Vec::new();
    w.monflee(fog, 20, false, false, &mut events);
    assert!(said(&events).iter().any(|l| l == LAND_HARD), "{events:?}");
    in_limbo(&w, fog);
    // what the caller did to it after it left is kept
    w.step_player_action(ActionAst::Wait);
    let fog = &w.migrating[0].actor;
    assert!(fog.is_fleeing && fog.mon.mfleetim > 0);
}

// C: monmove.c dochug (conflict has ended), release_hero
#[test]
fn a_peaceful_engulfer_lets_her_out_in_its_turn_and_comes_back() {
    let (mut w, fog) = engulfed(M::FOG_CLOUD, 5);
    w.arena.actors[fog].is_peaceful = true;
    let dagger = give(&mut w, fog, K::DAGGER);
    let mut events = Vec::new();
    w.dochugw(fog, true, &mut events);
    assert!(said(&events).iter().any(|l| l == LAND_HARD), "{events:?}");
    in_limbo(&w, fog);
    assert!(!w.arena.items.contains_key(dagger), "its pack goes along");
    // it comes back once, with its pack, when there is room
    w.level.set_tile(at(21, 10), Tile::Room);
    w.losedogs(Vec::new(), &mut Vec::new());
    assert!(w.migrating.is_empty());
    let [back] = w.fmon()[..] else {
        panic!("one monster: {:?}", w.fmon());
    };
    assert_eq!(w.arena.items_carried_by(back).len(), 1);
    assert_eq!(w.arena.actors.iter().count(), 2, "the hero and the cloud");
}

// C: monmove.c m_move, postmov
#[test]
fn a_tengu_that_finds_no_room_beside_her_goes_to_limbo() {
    let mut w = room();
    let far = at(28, 14);
    full_level(&mut w, &[far]);
    let tengu = spawn(&mut w, M::TENGU, far);
    w.arena.actors[tengu].hp = 30;
    w.arena.actors[tengu].max_hp = 30;
    let mut events = Vec::new();
    for _ in 0..200 {
        if !w.migrating.is_empty() {
            break;
        }
        w.dochugw(tengu, true, &mut events);
    }
    in_limbo(&w, tengu);
    let moved = |e: &GameEvent| matches!(e, GameEvent::ActorMoved { to, .. } if to.x == 0);
    assert!(!events.iter().any(moved), "no step off the map is told");
}

// C: mon.c minliquid_core, movemon_singlemon, m_calcdistress
#[test]
fn a_monster_saved_from_water_or_lava_goes_to_limbo() {
    for (species, tile) in [
        (M::JACKAL, Tile::Pool),
        (M::JACKAL, Tile::Lava),
        (M::BROWN_MOLD, Tile::Lava), // it never moves: m_calcdistress
    ] {
        let mut w = room();
        let far = at(28, 14);
        full_level(&mut w, &[]);
        w.level.set_tile(far, tile.clone());
        let mon = spawn(&mut w, species, far);
        w.arena.actors[mon].mon.mcansee = true;
        let amulet = give(&mut w, mon, K::AMULET_OF_LIFE_SAVING);
        w.arena.items[amulet].obj.owornmask = WornMask::W_AMUL.0;
        w.arena.actors[mon].mon.misc_worn_check = WornMask::W_AMUL.0;
        for _ in 0..8 {
            w.step_player_action(ActionAst::Wait);
        }
        assert!(in_limbo(&w, mon).hp > 0, "{species:?} {tile:?}");
        assert!(!w.arena.actors.contains_key(mon), "it left the arena");
    }
}

// C: teleport.c u_teleport_mon, uhitm.c mhitm_ad_tlpt
#[test]
fn an_engulfer_she_teleports_on_a_level_without_teleport_goes_to_limbo() {
    let (mut w, fog) = engulfed(M::FOG_CLOUD, 5);
    w.level.no_teleport = true;
    let hero = w.player_id;
    let mattk = Attack {
        at: AttackType::Claw,
        ad: DamageType::Teleport,
        n: 1,
        d: 4,
    };
    let mut mhm = nethacked_sim::mhitm_ad::MhitmData {
        damage: 500,
        ..Default::default()
    };
    // magic may negate the touch
    for _ in 0..50 {
        if !w.migrating.is_empty() {
            break;
        }
        mhm.damage = 500;
        w.mhitm_ad_tlpt(hero, &mattk, fog, &mut mhm, &mut Vec::new());
    }
    let hp = in_limbo(&w, fog).hp as i32;
    assert!(mhm.damage < hp.max(2), "the damage left is never fatal");
}

// C: shk.c shopdig
#[test]
fn a_keeper_who_cannot_come_next_to_a_digger_curses_her_from_limbo() {
    let (mut w, shk) = keeper_at_post();
    let far = at(19, 3);
    w.arena.actors[shk].coord = far;
    full_level(&mut w, &[far]);
    let mut events = Vec::new();
    w.shopdig(true, &mut events);
    assert_eq!(
        said(&events).last().unwrap(),
        "Holmavik curses you in anger and frustration!"
    );
    in_limbo(&w, shk);
    w.step_player_action(ActionAst::Wait);
    assert!(!w.migrating[0].actor.is_peaceful, "riled where he waits");
}

// C: shk.c pay_for_damage, getcad, hot_pursuit
#[test]
fn a_keeper_who_leaps_to_her_and_finds_no_room_pursues_her_from_limbo() {
    let (mut w, shk) = keeper_at_post();
    let far = at(19, 3);
    w.arena.actors[shk].coord = far;
    full_level(&mut w, &[far]);
    w.add_damage(super::shk_keeper_tests::DOOR, 400);
    let mut events = Vec::new();
    w.pay_for_damage("break", false, &mut events);
    let cry = [
        "Holmavik leaps towards you!",
        "\"How dare you break my door?\"",
    ];
    assert_eq!(said(&events), cry);
    in_limbo(&w, shk);
    w.step_player_action(ActionAst::Wait);
    let keeper = &w.migrating[0].actor;
    assert!(!keeper.is_peaceful);
    assert!(keeper.mon.eshk.as_ref().unwrap().following);
}

/// A keeper paid off on another level goes to his own, where the Kops are
/// dismissed when the hero comes.
// C: shk.c make_happy_shk (`migrate_to_level`, then `dismiss_kops`)
#[test]
fn a_keeper_paid_off_away_from_his_level_goes_home_and_dismisses_the_kops() {
    let (mut w, shk) = keeper_at_post();
    let home = (BranchId::DungeonsOfDoom, 7);
    let e = eshk(&mut w, shk);
    (e.shoplevel.dnum, e.shoplevel.dlevel) = (0, 7);
    w.stored_levels.push((
        home,
        StoredLevel {
            level: DungeonLevel::new_solid(Tile::Stone),
            monsters: Vec::new(),
            items: Vec::new(),
            tmstamp: 1,
        },
    ));
    w.arena.actors[shk].is_peaceful = false;
    w.make_happy_shk(shk, false, &mut Vec::new());
    in_limbo(&w, shk);
    w.step_player_action(ActionAst::Wait);
    let mm = &w.migrating[0];
    assert_eq!((mm.mux, mm.muy), home);
    assert!(mm.actor.is_peaceful);
    assert!(mm.actor.mon.eshk.as_ref().unwrap().dismiss_kops);
}

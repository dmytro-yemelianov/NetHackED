//! Gate 2 (card I2): a game walked by its stairs alone from level 1 to the bottom of the Mines,
//! the top of Sokoban and the Castle. Each arrival is on the stairs that lead back, and the game
//! is saved, loaded and played on from the loaded world, which must go as the saved one does and
//! tell the same overview. The portals, the Castle's hole and the Valley's stairs are walked by
//! `actions::stairs::ways_tests`. `I2_SEEDS` and `I2_FROM` walk more games, and `I2_EVERY=1`
//! saves at every arrival, not at every seventh.

use std::time::Instant;

use nethacked_arena::DLevel;
use nethacked_core::{ActionAst, BranchId};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{MonsterSpeciesId, Prop};
use nethacked_dungeon::Stairway;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

/// The stored level of which the size of the save and its load time are told.
const MEASURED_AT: usize = 30;

/// A walk of one seed: the game, and how often it is saved.
struct Walk {
    w: SimulationWorld,
    seed: u64,
    every: u64,
    arrivals: u64,
}

/// A hero nothing on the way kills or holds.
fn hardy(w: &mut SimulationWorld) {
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp) = (30_000, 30_000);
    hero.level = 30;
    for prop in [
        Prop::Antimagic,
        Prop::Reflecting,
        Prop::StoneRes,
        Prop::DisintRes,
        Prop::PoisonRes,
        Prop::SickRes,
        Prop::Unchanging,
        Prop::FreeAction,
        Prop::DrainRes,
    ] {
        w.set_intrinsic(prop, FROMOUTSIDE);
    }
    w.pending = None;
    w.set_ustuck(None);
}

fn load(w: &SimulationWorld, save: &str) -> SimulationWorld {
    SimulationWorld::from_save_json(save, w.ruleset.clone(), &w.ruleset_ref).expect("loads")
}

/// The keys of the two saves that differ.
fn differ(a: &SimulationWorld, b: &SimulationWorld) -> Vec<String> {
    let value = |w: &SimulationWorld| -> serde_json::Value {
        serde_json::from_str(&w.to_save_json().unwrap()).unwrap()
    };
    let (a, b) = (value(a), value(b));
    let keys = a.as_object().unwrap().iter();
    // C's restore turns the object timers of one turn round
    keys.filter(|(k, v)| *k != "object_timers" && b.get(k.as_str()) != Some(v))
        .map(|(k, _)| k.clone())
        .collect()
}

fn overview(w: &mut SimulationWorld) -> Vec<String> {
    w.overview_rows(0, 0).into_iter().map(|r| r.text).collect()
}

/// Saves and loads `w`, plays both on alike and goes on with the loaded one.
fn saved_and_loaded(w: &mut SimulationWorld, at: &str) {
    let told = overview(w);
    let save = w.to_save_json().expect("saves");
    let begun = Instant::now();
    let mut loaded = load(w, &save);
    let took = begun.elapsed();
    if w.stored_levels.len() == MEASURED_AT {
        let mb = save.len() as f64 / 1e6;
        eprintln!("{at}: {MEASURED_AT} stored levels, save {mb:.2} MB, load {took:?}");
    }
    assert_eq!(overview(&mut loaded), told, "{at}: overview after a load");
    for _ in 0..3 {
        for world in [&mut *w, &mut loaded] {
            hardy(world);
            world.step_player_action(ActionAst::Search);
        }
    }
    let apart = differ(w, &loaded);
    assert!(apart.is_empty(), "{at}: the loaded game parts in {apart:?}");
    *w = loaded;
}

fn coord(s: &Stairway) -> Coord {
    Coord::new_unchecked(s.sx as usize, s.sy as usize)
}

fn key(level: DLevel) -> (i16, i16) {
    (level.dnum, level.dlevel)
}

/// Takes the stairs of this level that `pick` chooses and checks where she arrives.
fn take(walk: &mut Walk, pick: impl Fn(&Stairway) -> bool) {
    let (w, seed) = (&mut walk.w, walk.seed);
    let from = w.u_uz();
    let stway = *w.level.stairs.iter().find(|s| pick(s)).unwrap_or_else(|| {
        panic!(
            "seed {seed} {from:?}: no such stairs in {:?}",
            w.level.stairs
        )
    });
    let action = if stway.up {
        ActionAst::Ascend
    } else {
        ActionAst::Descend
    };
    for _ in 0..40 {
        hardy(w);
        w.arena.actors[w.player_id].coord = coord(&stway);
        w.step_player_action(action.clone());
        if w.u_uz() != from {
            break;
        }
    }
    let at = format!("seed {seed} {:?} from {from:?}", w.u_uz());
    assert_eq!(
        key(w.u_uz()),
        stway.tolev,
        "{at}: not where the stairs lead"
    );
    let back = w
        .level
        .stairs
        .iter()
        .find(|s| s.tolev == key(from) && s.up != stway.up);
    let back = coord(back.unwrap_or_else(|| panic!("{at}: no stairs back")));
    let here = w.hero_coord();
    // C `u_collide_m`: a monster on the stairs, and she steps aside
    let aside =
        here.chebyshev_distance(back) <= 2 && w.arena.actors.iter().any(|(_, a)| a.coord == back);
    assert!(
        here == back || aside,
        "{at}: at {here:?}, the stairs at {back:?}"
    );
    walk.arrivals += 1;
    if walk.arrivals % walk.every == 0 || walk.w.stored_levels.len() == MEASURED_AT {
        saved_and_loaded(&mut walk.w, &at);
    }
}

/// Up or down the stairs of her own dungeon to its level `to`.
fn to_level(walk: &mut Walk, to: i16) {
    while walk.w.u_uz().dlevel != to {
        let here = walk.w.u_uz();
        let next = DLevel {
            dnum: here.dnum,
            dlevel: here.dlevel + (to - here.dlevel).signum(),
        };
        take(walk, |s| s.tolev == key(next));
    }
}

/// From the Dungeons into `branch`, to its end farthest from the way in, and back.
fn visit(walk: &mut Walk, branch: BranchId) {
    let (seed, w) = (walk.seed, &walk.w);
    let dnum = branch as i16;
    let found = w.dungeon.branches.iter().find(|b| b.end2.dnum == dnum);
    let found = found.unwrap_or_else(|| panic!("seed {seed}: no way to {branch:?}"));
    let (outside, inside) = (found.end1, found.end2);
    to_level(walk, outside.dlevel);
    take(walk, |s| s.tolev == key(inside));
    let last = walk.w.dungeon.def(walk.w.u_uz()).num_dunlevs as i16;
    let far = if inside.dlevel == 1 { last } else { 1 };
    to_level(walk, far);
    // the far end is always saved
    saved_and_loaded(&mut walk.w, &format!("seed {seed} the end of {branch:?}"));
    to_level(walk, inside.dlevel);
    take(walk, |s| s.tolev == key(outside));
}

fn walk(seed: u64, every: u64) {
    let w = SimulationWorld::new_with_seed(seed);
    let mut walk = Walk {
        w,
        seed,
        every,
        arrivals: 0,
    };
    saved_and_loaded(&mut walk.w, "a new game");
    visit(&mut walk, BranchId::GnomishMines);
    visit(&mut walk, BranchId::Sokoban);
    let castle = walk.w.dungeon.topology.stronghold_level;
    to_level(&mut walk, castle.dlevel);
    assert_eq!(walk.w.u_uz(), castle, "seed {seed}");
    let stairs = &walk.w.level.stairs;
    assert!(stairs.iter().all(|s| s.up), "seed {seed}: C Castle");
    saved_and_loaded(&mut walk.w, &format!("seed {seed} the Castle"));
}

// C: do.c goto_level; save.c, restore.c (the levels and the overview come back)
#[test]
fn a_game_is_walked_by_its_stairs_and_saved_and_loaded_on_the_way() {
    let number = |name: &str, or| std::env::var(name).map_or(or, |n| n.parse().unwrap());
    let every = number("I2_EVERY", 7);
    (number("I2_FROM", 1)..=number("I2_SEEDS", 1)).for_each(|seed| walk(seed, every));
}

// C: monmove.c dochug (`mstate` after `tactics`); mon.c mnexto, deal_with_overcrowding
#[test]
fn a_covetous_monster_with_no_room_beside_her_goes_to_limbo() {
    let mut w = walk::room();
    let (hero, far) = (w.hero_coord(), walk::at(28, 14));
    for x in 1..COLNO {
        for y in 0..ROWNO {
            let c = walk::at(x, y);
            if c != hero && c != far {
                w.level.set_tile(c, Tile::Stone);
            }
        }
    }
    let lich = walk::spawn(&mut w, MonsterSpeciesId::ARCH_LICH, far);
    // one turn in five it tries to come next to her
    for _ in 0..200 {
        if !w.arena.actors.contains_key(lich) {
            break;
        }
        hardy(&mut w);
        w.dochugw(lich, true, &mut Vec::new());
    }
    assert!(!w.arena.actors.contains_key(lich));
    assert_eq!(w.migrating.len(), 1);
}

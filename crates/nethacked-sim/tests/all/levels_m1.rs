//! M1: C's `fixup_special`, against its traces. A level file's end is another card's for now,
//! so each level is C's own with what `fixup_special` made taken away; the draws are those
//! after the flip.

use super::oracle_levels::raws;
use nethacked_data::mondata::is_orc;
use nethacked_sim::oracle::{
    self, replay_level_with, LevelMode, LevelReport, LevelTrace, Reach, Seg,
};
use nethacked_sim::splev::{LevRegion, RegionArea};
use nethacked_sim::world::SimulationWorld;
use nethacked_types::LevelRegionType::{self, *};
use nethacked_types::{Coord, Tile, TrapRecord, TrapType, COLNO, ROWNO};

const NONE: [i32; 4] = [-1, -1, -1, -1];

fn area([x1, y1, x2, y2]: [i32; 4]) -> RegionArea {
    RegionArea { x1, y1, x2, y2 }
}

fn region(rtype: LevelRegionType, inarea: [i32; 4], delarea: [i32; 4]) -> LevRegion {
    LevRegion {
        inarea: area(inarea),
        delarea: area(delarea),
        rtype,
        ..LevRegion::default()
    }
}

fn portal(inarea: [i32; 4], name: &str) -> LevRegion {
    LevRegion {
        rname: Some(name.into()),
        ..region(Portal, inarea, NONE)
    }
}

/// The trace with its `enter` mark after the two draws of `flip_level_rnd`, and how many
/// draws are left. A draw of more than one raw number is one line, so where in C's raw
/// numbers the mark is stays to be found.
fn after_flip(name: &str) -> (LevelTrace, usize) {
    let mut t = LevelTrace::parse(&oracle::load(&format!("levels/{name}")));
    let made = &mut t.levels[0];
    let flip = |s: &Seg| matches!(s, Seg::Draw(d) if d.site.starts_with("flip_level_rnd"));
    let at = made.segs.iter().rposition(flip).expect("a flip") + 1;
    let of = |s: &Seg| match s {
        Seg::Draw(_) => 1,
        Seg::Hash { n, .. } => *n,
    };
    let leave = made.mark("leave").expect("a leave mark");
    let left = made.segs[at..leave.at].iter().map(of).sum();
    let enter = made.marks.iter_mut().find(|m| m.kind == "enter").unwrap();
    enter.at = at;
    (t, left)
}

/// Each square of the level through `change`.
fn retile(w: &mut SimulationWorld, change: impl Fn(&Tile) -> Option<Tile>) {
    for x in 1..COLNO {
        for y in 0..ROWNO {
            let c = Coord::new_unchecked(x, y);
            if let Some(tile) = change(w.level.get_tile(c)) {
                w.level.set_tile(c, tile);
            }
        }
    }
}

/// `fixup_special` on C's level of `name` without what `undo` takes away, against C's.
fn fixes_as_c(name: &str, regions: &[LevRegion], undo: impl Fn(&mut SimulationWorld, u32)) {
    let (t, left) = after_flip(name);
    let leave = t.levels[0].mark("leave").expect("a leave mark").draws;
    let tries = (left..left + 60).map(|n| fixed(&t, leave - n, regions, &undo));
    let best = tries.max_by_key(|r| r.compared).expect("a try");
    assert_eq!(best.verdict(), Ok(Reach::Whole), "{name}");
}

/// The replay of `fixup_special` from C's raw number `from`.
fn fixed(
    t: &LevelTrace,
    from: usize,
    regions: &[LevRegion],
    undo: &impl Fn(&mut SimulationWorld, u32),
) -> LevelReport {
    let mut t = t.clone();
    t.levels[0]
        .marks
        .iter_mut()
        .find(|m| m.kind == "enter")
        .unwrap()
        .draws = from;
    let leave = t.levels[0].mark("leave").unwrap();
    let mut engine = |w: &mut SimulationWorld, events: &mut Vec<_>| {
        let start = w.ident;
        let (dungeon, place) = (w.dungeon.clone(), (w.current_branch, w.depth));
        w.adopt(t.c_world(leave).0);
        (w.current_branch, w.depth) = place;
        (w.dungeon, w.ident) = (dungeon, start);
        w.in_mklev = true;
        let portal = |t: &TrapRecord| t.trap_type == TrapType::MagicPortal;
        let at = w.level.traps.values().find(|t| portal(t)).map(|t| t.coord);
        at.map(|c| w.level.traps.remove(&c));
        undo(w, start);
        w.making_mut().lregions = regions.to_vec();
        w.fixup_special(events);
    };
    replay_level_with(&t, 0, LevelMode::Load, &raws(&t, 0), &mut engine)
}

fn without(w: &mut SimulationWorld, is: impl Fn(&Tile) -> bool, then: Tile) {
    retile(w, |t| is(t).then(|| then.clone()));
}

/// setup_waterlevel, mk_bubble and mv_bubble's first placing, then the portal to the next
/// Plane and where she arrives.
// C: mkmaze.c setup_waterlevel, mk_bubble, mv_bubble, place_lregion, mkportal
#[test]
fn bubbles_and_clouds_are_made_as_c_makes_them() {
    let water = [
        region(Tele, [3, 0, 28, 19], [-1, 21, -1, 21]),
        portal([54, 0, 78, 19], "astral"),
    ];
    fixes_as_c("splev-water", &water, |w, _| {
        for x in 1..COLNO {
            for y in 0..ROWNO {
                let c = Coord::new_unchecked(x, y);
                w.level.set_lit(c, false);
            }
        }
        retile(w, |_| Some(Tile::Stone));
    });
    let air = [
        region(UpTele, [57, 0, 80, 20], [2, 0, 56, 20]),
        region(DownTele, [2, 0, 25, 20], [26, 0, 80, 20]),
        portal([3, 1, 24, 19], "fire"),
    ];
    fixes_as_c("splev-air", &air, |w, _| {
        without(w, |t| *t == Tile::Cloud, Tile::Stone);
    });
}

/// The statues of those that Medusa stoned, no more and no less than C's.
// C: mkmaze.c fixup_special
#[test]
fn medusas_statues_are_made_as_c_makes_them() {
    let regions = [
        region(DownTele, [4, 2, 8, 18], NONE),
        region(UpTele, [29, 5, 53, 16], NONE),
        region(Branch, [4, 1, 82, 21], [33, 7, 49, 14]),
    ];
    fixes_as_c("splev-medusa-1", &regions, |w, start| {
        // the first run only counts the numbers
        if start > 2 {
            w.arena.items.retain(|_, o| o.obj.o_id < start);
        }
    });
}

/// Orcish Town: the loot and the orcs that carry it down the Mines, and the names of those
/// that stay.
// C: mkmaze.c stolen_booty, migrate_orc, shiny_orc_stuff, migr_booty_item
#[test]
fn orctowns_booty_is_as_c_draws_it() {
    let regions = [
        region(Tele, [1, 1, 75, 19], [22, 1, 56, 22]),
        region(UpStair, [1, 3, 21, 19], [21, 2, 57, 18]),
        region(DownStair, [57, 3, 75, 19], [21, 2, 57, 18]),
    ];
    fixes_as_c("splev-minetn-1", &regions, |w, _| {
        without(w, |t| matches!(t, Tile::Stairs { .. }), Tile::Room);
        w.level.stairs.clear();
        for m in w.fmon() {
            if w.ruleset
                .monster_for_actor(&w.arena.actors[m])
                .is_some_and(is_orc)
            {
                w.arena.actors[m].mon.mgivenname = None;
            }
        }
        w.making_mut().ransacked = true;
    });
}

/// The walls of the "beetle": the pools are gone, and the legs as C leaves them.
// C: mkmaze.c baalz_fixup
#[test]
fn baalzebubs_lair_has_cs_walls() {
    let lair = [1, 0, 15, 20];
    let regions = [
        region(UpStair, lair, [15, 1, 70, 16]),
        region(Branch, lair, [15, 1, 70, 16]),
        region(Tele, lair, [15, 1, 70, 16]),
    ];
    fixes_as_c("splev-baalz", &regions, |w, _| {
        without(w, |t| *t == Tile::Stairs { up: true }, Tile::Corr);
        w.level.stairs.retain(|s| !s.up);
        // the two pools of the file, which mark where the walls are mended
        for y in [8, 14] {
            w.level.set_tile(Coord::new_unchecked(68, y), Tile::Pool);
        }
    });
}

/// The rooms of every recorded level that C sorted, put back in the order they were made in
/// (`roomnoidx`) and sorted again: those of one left edge too come out as C's.
// C: mklev.c sort_rooms
#[test]
fn rooms_are_sorted_as_c_sorts_them() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/oracle/traces/levels"
    );
    let (mut sorted, mut unstable) = (0, 0);
    for file in std::fs::read_dir(dir).expect("the traces") {
        let file = file.unwrap().path();
        if file.extension().is_none_or(|e| e != "trace") {
            continue;
        }
        let name = file.file_stem().unwrap().to_str().unwrap();
        let t = LevelTrace::parse(&oracle::load(&format!("levels/{name}")));
        for made in &t.levels {
            let Some(mark) = made.mark("end") else {
                continue;
            };
            let mut w = t.c_world(mark).0;
            let order = |w: &SimulationWorld| -> Vec<_> {
                let rooms = w.level.rooms.iter();
                rooms.map(|r| (r.x1, r.roomnoidx)).collect()
            };
            let c = order(&w);
            if c.len() < 2 || !c.is_sorted_by_key(|r| r.0) {
                continue; // a level file's rooms, which C does not sort
            }
            let mut stable = c.clone();
            stable.sort_by_key(|r| r.1);
            w.level.rooms.sort_by_key(|r| r.roomnoidx);
            w.sort_rooms();
            assert_eq!(order(&w), c, "{name} {}", made.name);
            sorted += 1;
            stable.sort_by_key(|r| r.0);
            unstable += usize::from(stable != c);
        }
    }
    assert_eq!((sorted, unstable), (72, 5));
}

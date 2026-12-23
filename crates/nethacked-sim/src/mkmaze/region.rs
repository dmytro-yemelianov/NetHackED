//! C `mkmaze.c`: a stair, a portal, a branch or the hero somewhere in a region of the level.

use nethacked_dungeon::{room::NO_ROOM, DestArea, Rect};
use nethacked_types::LevelRegionType::{self, *};
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use super::{Leads, NOWHERE};
use crate::events::GameEvent;
use crate::mtravel::RLOC_NOMSG;
use crate::splev::RegionArea;
use crate::trap::undestroyable_trap;
use crate::world::SimulationWorld;

/// C `within_bounded_area(x, y, lx, ly, hx, hy)`.
// C: hacklib.c within_bounded_area
pub(super) fn within_bounded_area(x: i32, y: i32, a: &RegionArea) -> bool {
    x >= a.x1 && x <= a.x2 && y >= a.y1 && y <= a.y2
}

/// What `place_lregion` puts in its region.
#[derive(Clone, Copy)]
struct Placed {
    rtype: LevelRegionType,
    /// C `nlx, nly, nhx, nhy`: not here.
    not: RegionArea,
    /// C `lev`.
    lev: Leads,
}

/// C's `lx, ly, hx, hy` of an area of `updest` or `dndest`: zeros for none.
fn region_of(r: Option<Rect>) -> RegionArea {
    r.map_or(RegionArea::default(), |r| RegionArea {
        x1: r.x1 as i32,
        y1: r.y1 as i32,
        x2: r.x2 as i32,
        y2: r.y2 as i32,
    })
}

impl SimulationWorld {
    /// C `is_exclusion_zone(type, x, y)`: the level's file keeps what `type` places from
    /// `x, y`.
    // C: mkmaze.c is_exclusion_zone
    pub fn is_exclusion_zone(&self, kind: LevelRegionType, x: i32, y: i32) -> bool {
        self.level.exclusion_zones.iter().any(|ez| {
            let any_way = matches!(kind, DownTele | UpTele) && ez.zonetype == Tele;
            let area = RegionArea {
                x1: ez.lx.into(),
                y1: ez.ly.into(),
                x2: ez.hx.into(),
                y2: ez.hy.into(),
            };
            (any_way || kind == ez.zonetype) && within_bounded_area(x, y, &area)
        })
    }

    /// C `bad_location(x, y, nlx, nly, nhx, nhy)`: occupied, in the region `not`, or neither
    /// floor nor air nor a corridor of a maze.
    // C: mkmaze.c bad_location
    pub(crate) fn bad_location(&self, c: Coord, not: &RegionArea) -> bool {
        self.occupied(c)
            || within_bounded_area(c.x as i32, c.y as i32, not)
            || match self.level.get_tile(c) {
                Tile::Corr => !self.level.flags.is_maze_lev,
                Tile::Room | Tile::Air => false,
                _ => true,
            }
    }

    /// The hero comes to the level's region for arrivals (`LR_UPTELE`, `LR_DOWNTELE`) of
    /// C's `u_on_rndspot`.
    // C: dungeon.c u_on_rndspot
    pub(crate) fn place_hero_in(
        &mut self,
        area: Option<Rect>,
        exclude: Option<Rect>,
        rtype: LevelRegionType,
        events: &mut Vec<GameEvent>,
    ) {
        self.place_lregion(region_of(area), region_of(exclude), rtype, None, events);
    }

    /// C `place_lregion(lx, ly, hx, hy, nlx, nly, nhx, nhy, rtype, lev)`: what `rtype` says
    /// goes to a random place of `area` (`x1` 0: the whole level) but not of `not`.
    // C: mkmaze.c place_lregion
    pub(crate) fn place_lregion(
        &mut self,
        mut area: RegionArea,
        not: RegionArea,
        rtype: LevelRegionType,
        lev: Leads,
        events: &mut Vec<GameEvent>,
    ) {
        let (last_x, last_y) = (COLNO as i32 - 1, ROWNO as i32 - 1);
        if area.x1 == 0 {
            // if there are rooms and this a branch, let place_branch choose the branch
            // location (to avoid putting branches in corridors)
            if rtype == Branch && self.level.nroom != 0 {
                return self.place_branch(self.Is_branchlev(self.u_uz()), NOWHERE);
            }
            area = RegionArea {
                x1: 1,
                y1: 0,
                x2: last_x,
                y2: last_y,
            };
        }
        // clamp the area to the map
        let (lx, ly) = (area.x1.max(1), area.y1.max(0));
        let (hx, hy) = (area.x2.min(last_x), area.y2.min(last_y));
        let what = Placed { rtype, not, lev };
        // first a probabilistic approach
        let oneshot = lx == hx && ly == hy;
        for _ in 0..200 {
            let x = self.rn1((hx - lx + 1) as u32, lx);
            let y = self.rn1((hy - ly + 1) as u32, ly);
            if self.put_lregion_here((x, y), what, oneshot, events) {
                return;
            }
        }
        // then a deterministic one
        for x in lx..=hx {
            for y in ly..=hy {
                if self.put_lregion_here((x, y), what, true, events) {
                    return;
                }
            }
        }
        // C's impossible: "Couldn't place lregion type %d!"
    }

    /// C `put_lregion_here(x, y, nlx, nly, nhx, nhy, rtype, oneshot, lev)`: whether it was
    /// placed. `oneshot`: there is no other place, so a trap or a monster there has to go.
    // C: mkmaze.c put_lregion_here
    fn put_lregion_here(
        &mut self,
        (x, y): (i32, i32),
        what: Placed,
        oneshot: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let c = Coord::new_unchecked(x as usize, y as usize);
        let bad = |w: &Self| w.bad_location(c, &what.not) || w.is_exclusion_zone(what.rtype, x, y);
        if bad(self) {
            if !oneshot {
                return false; // caller should try again
            }
            // Must make do with the only location possible; avoid failure due to a misplaced
            // trap. It might still fail if there's a dungeon feature here.
            if self.trap_at(c).is_some_and(|t| !undestroyable_trap(t)) {
                if let Some(mtmp) = self.m_at(c) {
                    self.arena.actors[mtmp].mon.mtrapped = false;
                }
                self.deltrap(c, events);
            }
            if bad(self) {
                return false;
            }
        }
        match what.rtype {
            Tele | UpTele | DownTele => return self.put_hero_here(c, oneshot, events),
            Portal => {
                if let Some(lev) = what.lev {
                    self.mkportal(x, y, lev.dnum, lev.dlevel);
                }
            }
            DownStair | UpStair => {
                self.mkstairs(c, what.rtype == UpStair, usize::from(NO_ROOM), false)
            }
            Branch => self.place_branch(self.Is_branchlev(self.u_uz()), c),
            MonGen => {}
        }
        true
    }

    /// `put_lregion_here`'s hero: a monster in the way is moved if there is no choice.
    // C: mkmaze.c put_lregion_here
    fn put_hero_here(&mut self, c: Coord, oneshot: bool, events: &mut Vec<GameEvent>) -> bool {
        if let Some(mtmp) = self.m_at(c) {
            if !oneshot {
                return false;
            }
            if !self.rloc(mtmp, RLOC_NOMSG, events) {
                self.m_into_limbo(mtmp, events);
            }
        }
        // C u_on_newpos, from another level
        self.u_on_arrival(c);
        self.earth_sense(events);
        true
    }

    /// Where a level change that uses no stairs lands: `inarea` and `delarea` of a region
    /// kept for `goto_level`.
    // C: mkmaze.c fixup_special
    pub(super) fn dest_area(inarea: &RegionArea, delarea: &RegionArea) -> Option<DestArea> {
        let rect = |a: &RegionArea| {
            let at = |n: i32| n.max(0) as usize;
            let (x1, y1, x2, y2) = (at(a.x1), at(a.y1), at(a.x2), at(a.y2));
            (a.x1 > 0).then_some(Rect { x1, y1, x2, y2 })
        };
        Some(DestArea {
            area: rect(inarea)?,
            exclude: rect(delarea),
        })
    }
}

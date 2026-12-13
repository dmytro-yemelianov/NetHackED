//! Where a pet goes (P2; C dogmove.c `dog_goal`, `can_reach_location`,
//! `wantdoor`).

use nethacked_arena::{ActorId, ItemLocation, MCoord};
use nethacked_data::mondata::{passes_walls, tunnels};
use nethacked_types::{BranchId, Coord, DoorState, Tile};

use crate::mon_types::DogFood;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

/// C `SQSRCHRADIUS` (dogmove.c:511): how far a pet looks for objects.
const SQSRCHRADIUS: i64 = 5;

/// C's `gg.gtyp`, `gg.gx`, `gg.gy` and the result of `dog_goal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DogGoal {
    /// What the goal is.
    pub gtyp: DogFood,
    /// `gx`, `gy`: signed, as a goal of -1 (`initedog`'s `ogoal`) is kept.
    pub at: MCoord,
    /// 1 it comes nearer, -1 it goes away, 0 it wanders.
    pub appr: i32,
}

/// `c` as a goal.
pub(crate) fn mc(c: Coord) -> MCoord {
    MCoord {
        x: c.x as i16,
        y: c.y as i16,
    }
}

/// C `dist2(x, y, gx, gy)` of a square and a goal.
pub(crate) fn gdist(c: Coord, g: MCoord) -> i64 {
    let (dx, dy) = (c.x as i64 - i64::from(g.x), c.y as i64 - i64::from(g.y));
    dx * dx + dy * dy
}

/// C `IS_ROOM(typ)` (rm.h:126): a room, stairs, furniture, ice, a lowered
/// bridge.
pub(crate) fn is_room(tile: &Tile) -> bool {
    matches!(
        tile,
        Tile::Room
            | Tile::Stairs { .. }
            | Tile::BranchStairs { .. }
            | Tile::Pit { .. }
            | Tile::Altar { .. }
            | Tile::HighAltar { .. }
            | Tile::Drawbridge { open: true }
            | Tile::Pool { frozen: true }
    )
}

impl SimulationWorld {
    /// C's `fobj`: the objects on the floor of the level, newest first.
    pub(crate) fn fobj(&self) -> Vec<(nethacked_arena::ItemId, Coord)> {
        let mut all: Vec<_> = (self.arena.items.iter())
            .filter_map(|(id, item)| match item.location {
                ItemLocation::Floor(c) => Some((id, c, item.link)),
                _ => None,
            })
            .collect();
        all.sort_by_key(|(_, _, link)| std::cmp::Reverse(*link));
        all.into_iter().map(|(id, c, _)| (id, c)).collect()
    }

    /// C `dog_goal(mtmp, edog, after, udist, whappr)`: the pet's goal and
    /// whether it comes to the hero; `None` (C's -2) when it stays.
    // not modelled: a steed, which does not move of its own will, and a
    // leashed pet, whose goal is the hero (M7)
    // C: dogmove.c dog_goal
    pub fn dog_goal(
        &mut self,
        mon: ActorId,
        after: bool,
        udist: i64,
        whappr: bool,
    ) -> Option<DogGoal> {
        let om = self.arena.actors[mon].coord;
        let in_masters_sight = self.couldsee(om);
        let dog_has_minvent = self.droppables(mon).is_some();
        let has_edog = self.arena.actors[mon].mon.edog.is_some();
        let hero = self.hero_coord();
        let mut g = if has_edog {
            self.nearby_goal(mon, in_masters_sight, dog_has_minvent)
        } else {
            DogGoal {
                gtyp: DogFood::Apport,
                at: mc(hero),
                appr: 0,
            }
        };
        let hungrytime = self.arena.actors[mon]
            .mon
            .edog
            .as_ref()
            .map_or(0, |e| e.hungrytime);
        let moves = self.scheduler.turn as i64;
        let follows = g.gtyp == DogFood::Undef
            || (g.gtyp != DogFood::Dogfood && g.gtyp != DogFood::Apport && moves < hungrytime);
        if follows {
            g.at = mc(hero);
            if after && udist <= 4 {
                return None;
            }
            g.appr = self.follows_hero(mon, udist, whappr, dog_has_minvent);
        } else {
            g.appr = 1;
        }
        if self.arena.actors[mon].mon.mconf {
            g.appr = 0;
        }
        self.out_of_sight_goal(mon, om, in_masters_sight, &mut g);
        Some(g)
    }

    /// Nearby food is the first choice, then other objects, in the order of
    /// the floor list: `dogfood` and `rn2(8)` draw for each.
    // C: dogmove.c dog_goal
    fn nearby_goal(&mut self, mon: ActorId, in_sight: bool, has_minvent: bool) -> DogGoal {
        let om = self.arena.actors[mon].coord;
        let near = |n: Coord| n.chebyshev_distance(om) as i64 <= SQSRCHRADIUS && n.x >= 1;
        let hero = self.hero_coord();
        let lit_ok = !self.level.lit_at(om) || self.level.lit_at(hero);
        let mut g = DogGoal {
            gtyp: DogFood::Undef,
            at: MCoord::default(),
            appr: 0,
        };
        for (obj, n) in self.fobj() {
            if !near(n) {
                continue;
            }
            let otyp = self.dogfood(mon, obj);
            // skip inferior goals
            if otyp > g.gtyp || otyp == DogFood::Undef {
                continue;
            }
            // avoid cursed items unless starving
            let starving = self.arena.actors[mon]
                .mon
                .edog
                .as_ref()
                .is_some_and(|e| e.mhpmax_penalty != 0);
            if self.cursed_object_at(n) && !(starving && otyp < DogFood::Manfood) {
                continue;
            }
            // skip completely unreachable goals
            if !self.could_reach_item(mon, n) || !self.can_reach_location(mon, om, n) {
                continue;
            }
            if otyp < DogFood::Manfood {
                if otyp < g.gtyp || dist2(n, om) < gdist(om, g.at) {
                    (g.at, g.gtyp) = (mc(n), otyp);
                }
            } else if g.gtyp == DogFood::Undef
                && in_sight
                && !has_minvent
                && lit_ok
                && (otyp == DogFood::Manfood || self.m_cansee(mon, n))
                && self.apport(mon) > self.rn2(8) as i32
                && self.can_carry(mon, obj) > 0
            {
                (g.at, g.gtyp) = (mc(n), DogFood::Apport);
            }
        }
        g
    }

    fn apport(&self, mon: ActorId) -> i32 {
        self.arena.actors[mon]
            .mon
            .edog
            .as_ref()
            .map_or(0, |e| e.apport)
    }

    /// How a pet that follows the hero comes: nearer when far, away when it
    /// flees; more closely if she has dog food, is on stairs or by a magic
    /// portal.
    // not modelled: the magic portal (the engine's traps have none, M6)
    // C: dogmove.c dog_goal
    fn follows_hero(&mut self, mon: ActorId, udist: i64, whappr: bool, has_minvent: bool) -> i32 {
        let mut appr = if udist >= 9 {
            1
        } else if self.arena.actors[mon].is_fleeing {
            -1
        } else {
            0
        };
        let hero = self.hero_coord();
        if udist > 1
            && (!is_room(self.level.get_tile(hero))
                || self.rn2(4) == 0
                || whappr
                || (has_minvent && self.rn2(self.apport(mon).max(0) as u32) != 0))
        {
            appr = 1;
        }
        if appr != 0 {
            return appr;
        }
        if matches!(
            self.level.get_tile(hero),
            Tile::Stairs { .. } | Tile::BranchStairs { .. }
        ) {
            return 1;
        }
        for obj in self.invent() {
            if self.dogfood(mon, obj) == DogFood::Dogfood {
                return 1;
            }
        }
        0
    }

    /// A goal at the hero whom the pet cannot see: her track, its last goal,
    /// or the farthest square it sees from where it stands (a door).
    // C: dogmove.c dog_goal
    fn out_of_sight_goal(&mut self, mon: ActorId, om: Coord, in_sight: bool, g: &mut DogGoal) {
        let hero = self.hero_coord();
        let has_edog = self.arena.actors[mon].mon.edog.is_some();
        if g.at != mc(hero) || in_sight {
            self.forget_ogoal(mon);
            return;
        }
        if let Some(cp) = self.gettrack(om) {
            g.at = mc(cp);
            self.forget_ogoal(mon);
            return;
        }
        // assume the hero has not moved far, and reuse the previous goal
        let ogoal = self.arena.actors[mon].mon.edog.as_ref().map(|e| e.ogoal);
        if let Some(og) = ogoal.filter(|o| o.x != 0 && *o != mc(om)) {
            g.at = og;
            self.forget_ogoal(mon);
            return;
        }
        let door = self.wantdoor(om);
        match door.filter(|d| *d != om) {
            Some(d) if has_edog => {
                g.at = mc(d);
                if let Some(edog) = self.arena.actors[mon].mon.edog.as_mut() {
                    edog.ogoal = mc(d);
                }
            }
            Some(d) => g.at = mc(d),
            // in a vault, say
            None => g.at = mc(hero),
        }
    }

    /// C `edog->ogoal.x = 0`.
    fn forget_ogoal(&mut self, mon: ActorId) {
        if let Some(edog) = self.arena.actors[mon].mon.edog.as_mut() {
            edog.ogoal.x = 0;
        }
    }

    /// C `do_clear_area(omx, omy, 9, wantdoor, &fardist)`: of the squares the
    /// pet at `om` sees within 9, the first nearest to the hero.
    // C: dogmove.c wantdoor
    pub fn wantdoor(&mut self, om: Coord) -> Option<Coord> {
        let hero = self.hero_coord();
        let mut best: Option<(Coord, i64)> = None;
        for c in self.do_clear_area(om, 9) {
            let ndist = dist2(c, hero);
            if best.is_none_or(|(_, d)| d > ndist) {
                best = Some((c, ndist));
            }
        }
        best.map(|(c, _)| c)
    }

    /// C `can_reach_location(mon, mx, my, fx, fy)`: a path of squares each
    /// nearer to `to` leads there from `from`, five deep at most.
    // C: dogmove.c can_reach_location
    pub fn can_reach_location(&self, mon: ActorId, from: Coord, to: Coord) -> bool {
        if from == to {
            return true;
        }
        let Some(ptr) = self.mdat(mon) else {
            return false;
        };
        let dist = dist2(from, to);
        let digs = tunnels(ptr) && self.current_branch != BranchId::RogueLevel;
        for i in from.x as i64 - 1..=from.x as i64 + 1 {
            for j in from.y as i64 - 1..=from.y as i64 + 1 {
                let Some(c) = (i >= 1)
                    .then(|| Coord::new(i as usize, j.max(-1) as usize))
                    .flatten()
                else {
                    continue;
                };
                if j < 0 || dist2(c, to) >= dist {
                    continue;
                }
                let tile = self.level.get_tile(c);
                let obstructed = matches!(
                    tile,
                    Tile::Stone | Tile::Wall { .. } | Tile::SecretDoor { .. }
                );
                if obstructed && !passes_walls(ptr) && (!self.may_dig(c) || !digs) {
                    continue;
                }
                let shut = matches!(
                    tile,
                    Tile::Door {
                        state: DoorState::Closed | DoorState::Locked,
                        ..
                    }
                );
                if shut || !self.could_reach_item(mon, c) {
                    continue;
                }
                if self.can_reach_location(mon, c, to) {
                    return true;
                }
            }
        }
        false
    }
}

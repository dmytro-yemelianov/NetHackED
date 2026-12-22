//! The travel command's path (card R1): C hack.c `findtravelpath`, `is_valid_travelpt` and
//! the asking modes of `test_move`, and the travel map (C selvar.c `selection_*` on
//! `gt.travelmap`).

use nethacked_data::mondata::{needspick, tunnels};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};

use crate::actions::impaired::DIRS_ORD;
use crate::events::GameEvent;
use crate::monmove::flags::{nodiag, passes_bars};
use crate::monmove::isok;
use crate::run::UDir;
use crate::throw::{closed_door, zap_pos};
use crate::world::{say, SimulationWorld};

/// C `TRAVP_TRAVEL` (hack.c:67): `findtravelpath`'s mode for the path itself.
pub(crate) const TRAVP_TRAVEL: i32 = 0;
/// C `TRAVP_GUESS` (hack.c:68): the mode that guesses a step when no path is found.
pub(crate) const TRAVP_GUESS: i32 = 1;
/// C `TRAVP_VALID` (hack.c:69): the mode that only asks whether a path is found.
pub(crate) const TRAVP_VALID: i32 = 2;

/// C `TEST_MOVE` (hack.h:1317): `test_move` asks about a step.
pub(crate) const TEST_MOVE: i32 = 1;
/// C `TEST_TRAV` (hack.h:1318): `test_move` asks about a step of travel's path.
pub(crate) const TEST_TRAV: i32 = 2;
/// C `TEST_TRAP` (hack.h:1319): `test_move` asks whether the step is onto a known trap.
pub(crate) const TEST_TRAP: i32 = 3;

/// C's `travel[COLNO][ROWNO]`: the search radius at which each square was reached.
type Radii = Vec<[i32; ROWNO]>;

impl SimulationWorld {
    /// The way of the traveller's next step, into `u` (C `u.dx`, `u.dy`), to `u.tx`, `u.ty`
    /// (`hero_rooms`): the next square of a path searched from the goal back to her (or,
    /// guessing, from her to the square nearest the goal), along squares she has seen.
    /// True when a step is found.
    // not modelled: the search drawn on the map with `iflags.trav_debug` (M8)
    // C: hack.c findtravelpath
    pub fn findtravelpath(&mut self, mode: i32, u: &mut UDir, events: &mut Vec<GameEvent>) -> bool {
        if self.move_ctx.travelmap.is_none() {
            self.selection_new();
        }
        let hero = self.hero_coord();
        let (ux, uy) = (hero.x as i32, hero.y as i32);
        let (tx, ty) = (i32::from(self.hero_rooms.tx), i32::from(self.hero_rooms.ty));
        let next2u = (tx - ux).pow(2) + (ty - uy).pow(2) <= 2;
        let to = isok(tx, ty);
        if (mode == TRAVP_TRAVEL || mode == TRAVP_VALID)
            && self.move_ctx.travel1
            && next2u
            && to.is_some_and(|to| self.crawl_destination(to, events))
        {
            self.end_running(false);
            if self.test_move(hero, (tx - ux, ty - uy), TEST_MOVE, events) {
                if mode == TRAVP_TRAVEL {
                    (u.dx, u.dy) = (tx - ux, ty - uy);
                    self.nomul();
                    self.move_ctx.travelcc = (0, 0);
                }
                return true;
            }
            if mode == TRAVP_TRAVEL {
                self.move_ctx.run = 8;
            }
        }
        if (tx, ty) == (ux, uy) {
            return self.travel_found(u);
        }
        let guess = mode == TRAVP_GUESS || mode == TRAVP_VALID;
        let (start, goal) = if guess {
            ((ux, uy), (tx, ty))
        } else {
            ((tx, ty), (ux, uy))
        };
        match self.travel_search(mode, (start, goal), u, events) {
            Ok(found) => found,
            Err(radii) if mode == TRAVP_GUESS => self.travel_guess(&radii, goal, u, events),
            Err(_) => false,
        }
    }

    /// C `findtravelpath`'s `found:`: no step; she stops.
    // C: hack.c findtravelpath
    fn travel_found(&mut self, u: &mut UDir) -> bool {
        (u.dx, u.dy) = (0, 0);
        self.nomul();
        false
    }

    /// `findtravelpath`'s search, ring by ring from `start` in C's `dirs_ord` order, to
    /// `goal`: `Ok` with what C returns when it reaches `goal`, else the radii it reached.
    /// A closed door, a boulder and a known trap delay the search there by two rings.
    // C: hack.c findtravelpath
    fn travel_search(
        &mut self,
        mode: i32,
        (start, goal): ((i32, i32), (i32, i32)),
        u: &mut UDir,
        events: &mut Vec<GameEvent>,
    ) -> Result<bool, Radii> {
        let mut travel: Radii = vec![[0; ROWNO]; COLNO];
        let (mut ring, mut radius) = (vec![start], 1);
        let dirmax = if self.youmonst_data().is_some_and(nodiag) {
            4
        } else {
            8
        };
        while !ring.is_empty() {
            let mut next = Vec::new();
            for &(x, y) in &ring {
                let mut alreadyrepeated = false;
                for dir in &DIRS_ORD[..dirmax] {
                    let (dx, dy) = dir.delta();
                    let (nx, ny) = (x + dx as i32, y + dy as i32);
                    let Some(n) = isok(nx, ny) else { continue };
                    if mode == TRAVP_GUESS && !self.couldsee(n) {
                        continue;
                    }
                    let at = Coord::new_unchecked(x as usize, y as usize);
                    let step = (nx - x, ny - y);
                    if self.travel_delays(at, step, events)
                        && travel[x as usize][y as usize] > radius - 3
                    {
                        if !alreadyrepeated {
                            next.push((x, y));
                            alreadyrepeated = true;
                        }
                        continue;
                    }
                    let seen =
                        self.level.memory.contains_key(&n) || (!self.blind() && self.couldsee(n));
                    if !(self.test_move(at, step, TEST_TRAV, events) && seen) {
                        continue;
                    }
                    if (nx, ny) == goal {
                        if mode == TRAVP_TRAVEL || mode == TRAVP_VALID {
                            return Ok(self.travel_step(mode, (x, y), goal, u, events));
                        }
                    } else if travel[nx as usize][ny as usize] == 0 {
                        next.push((nx, ny));
                        travel[nx as usize][ny as usize] = radius;
                    }
                }
            }
            ring = next;
            radius += 1;
        }
        Err(travel)
    }

    /// The squares `findtravelpath` passes later: a closed door (for a hero who neither
    /// passes walls nor oozes), a boulder she cannot step onto, a known trap ahead.
    // C: hack.c findtravelpath
    fn travel_delays(&mut self, at: Coord, step: (i32, i32), events: &mut Vec<GameEvent>) -> bool {
        let door = !self.passes_walls()
            && !self.can_ooze(self.player_id)
            && closed_door(self.level.get_tile(at));
        door || (self.sobj_at(K::BOULDER, at) && !self.could_move_onto_boulder(at))
            || self.test_move(at, step, TEST_TRAP, events)
    }

    /// The search reached the hero from `(x, y)` (or, asking, the goal): the step is
    /// there. Travel that has come to its goal, or to a square it stood on before ("You
    /// stop, unsure which way to go."), stops.
    // C: hack.c findtravelpath
    fn travel_step(
        &mut self,
        mode: i32,
        (x, y): (i32, i32),
        (ux, uy): (i32, i32),
        u: &mut UDir,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let visited = self.selection_getpoint(Coord::new_unchecked(x as usize, y as usize));
        (u.dx, u.dy) = (x - ux, y - uy);
        let goal = (i32::from(self.hero_rooms.tx), i32::from(self.hero_rooms.ty));
        if mode == TRAVP_TRAVEL && ((x, y) == goal || visited) {
            self.nomul();
            self.move_ctx.run = 8; // so that domove's checks of a run work
            if visited {
                say(events, Messages::stop_unsure_which_way(self.locale));
            } else {
                self.move_ctx.travelcc = (0, 0);
            }
        }
        self.selection_setpoint(self.hero_coord());
        true
    }

    /// `findtravelpath` with no path to the goal: the square in view, reached by the
    /// search, nearest the goal (fewest moves, then the straightest), and the search again
    /// from there; none, a step straight at the goal if she may take it.
    // C: hack.c findtravelpath
    fn travel_guess(
        &mut self,
        travel: &Radii,
        (ux, uy): (i32, i32),
        u: &mut UDir,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let hero = self.hero_coord();
        let dist2 =
            |(ax, ay): (i32, i32), (bx, by): (i32, i32)| (ax - bx).pow(2) + (ay - by).pow(2);
        let distmin =
            |(ax, ay): (i32, i32), (bx, by): (i32, i32)| (ax - bx).abs().max((ay - by).abs());
        let mut p = (hero.x as i32, hero.y as i32);
        let (mut dist, mut d2, mut ptrav) = (
            distmin((ux, uy), p),
            dist2((ux, uy), p),
            (COLNO * ROWNO) as i32,
        );
        for (tx, col) in travel.iter().enumerate().skip(1) {
            for (ty, &ctrav) in col.iter().enumerate() {
                let t = (tx as i32, ty as i32);
                if !(self.couldsee(Coord::new_unchecked(tx, ty)) && ctrav > 0) {
                    continue;
                }
                let nxtdist = distmin((ux, uy), t);
                if nxtdist == dist && ctrav < ptrav {
                    let nd2 = dist2((ux, uy), t);
                    if nd2 < d2 {
                        (p, d2, ptrav) = (t, nd2, ctrav); // prefer non-zigzag path
                    }
                } else if nxtdist < dist {
                    (p, dist, d2, ptrav) = (t, nxtdist, dist2((ux, uy), t), ctrav);
                }
            }
        }
        let here = (hero.x as i32, hero.y as i32);
        if p == here {
            // no guesses, just go in the general direction
            (u.dx, u.dy) = ((ux - here.0).signum(), (uy - here.1).signum());
            if self.test_move(hero, (u.dx, u.dy), TEST_MOVE, events) {
                self.selection_setpoint(hero);
                return true;
            }
            return self.travel_found(u);
        }
        self.travel_search(TRAVP_TRAVEL, (p, here), u, events)
            .unwrap_or(false)
    }

    /// Whether the hero could travel to `at` (the travel cursor's test): her own square, or
    /// one with a path to it; never one of unexplored rock.
    // not modelled: the cursor of `getpos`, which the frontend is (M8)
    // C: hack.c is_valid_travelpt
    pub fn is_valid_travelpt(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let (tx, ty) = (self.hero_rooms.tx, self.hero_rooms.ty);
        if at == self.hero_coord() {
            return true;
        }
        // C: the glyph of unexplored stone (`S_stone` and no `seenv`)
        if !self.level.memory.contains_key(&at)
            && matches!(self.level.get_tile(at), Tile::Stone | Tile::SecretCorr)
        {
            return false;
        }
        (self.hero_rooms.tx, self.hero_rooms.ty) = (at.x as i16, at.y as i16);
        let ret = self.findtravelpath(TRAVP_VALID, &mut UDir::default(), events);
        (self.hero_rooms.tx, self.hero_rooms.ty) = (tx, ty);
        ret
    }

    /// C `test_move(ux, uy, dx, dy, mode)` in the modes that only ask (`TEST_MOVE`,
    /// `TEST_TRAV`, `TEST_TRAP`): whether the hero at `from` may step by `(dx, dy)`.
    /// Travel (C `context.run` 8) avoids known traps and water; `TEST_TRAP` asks only that.
    // not modelled: the option `autodig`, off, whose dig is `use_pick_axe2` (M8)
    // C: hack.c test_move
    pub(crate) fn test_move(
        &mut self,
        from: Coord,
        (dx, dy): (i32, i32),
        mode: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(to) = isok(from.x as i32 + dx, from.y as i32 + dy) else {
            return false;
        };
        let diagonal = dx != 0 && dy != 0;
        if !self.test_move_terrain(to, diagonal, mode, events) {
            return false;
        }
        let you = self.youmonst_data().cloned();
        let (c1, c2) = (
            Coord::new_unchecked(from.x, to.y),
            Coord::new_unchecked(to.x, from.y),
        );
        if let Some(you) = you.as_ref().filter(|_| diagonal) {
            if self.bad_rock(you, c1) && self.bad_rock(you, c2) {
                if self
                    .hero_cant_squeeze_thru(you, self.passes_walls())
                    .is_some()
                {
                    return false;
                }
            } else if self.worm_cross(from.x as i32, from.y as i32, to.x as i32, to.y as i32) {
                return false;
            }
        }
        if self.move_ctx.run == 8 && to != self.hero_coord() && self.travel_avoids(to) {
            return mode == TEST_TRAP;
        }
        if mode == TEST_TRAP {
            return false; // do not move through traps
        }
        let out_of_door = matches!(self.level.get_tile(from), Tile::Door { .. });
        if diagonal
            && !self.passes_walls()
            && out_of_door
            && (!self.doorless_door(from) || self.block_entry(to, events))
        {
            return false;
        }
        self.test_move_boulder(from, to, mode)
    }

    /// `test_move`'s rock, walls and doors at `to`: a closed door is in the way of a step
    /// (`TEST_MOVE`) but not of travel's path, unless diagonal.
    // C: hack.c test_move
    fn test_move_terrain(
        &mut self,
        to: Coord,
        diagonal: bool,
        mode: i32,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let tile = self.level.get_tile(to).clone();
        let you = self.youmonst_data().cloned();
        let chews = you.as_ref().is_some_and(|d| tunnels(d) && !needspick(d));
        let passes = self.passes_walls();
        let bars = tile == Tile::IronBars;
        if !zap_pos(&tile) || bars {
            // IS_OBSTRUCTED, or iron bars
            let through = match bars {
                true => passes || you.as_ref().is_some_and(passes_bars),
                false => chews,
            };
            return (passes && self.may_passwall(to)) || (!self.plight.uinwater && through);
        }
        if !matches!(tile, Tile::Door { .. }) {
            return true;
        }
        if closed_door(&tile) {
            if passes || self.can_ooze(self.player_id) {
                return true;
            }
            if self.plight.uinwater {
                return false;
            }
            if chews {
                return true;
            }
            if mode != TEST_TRAV && mode != TEST_TRAP {
                return false;
            }
        }
        // testdiag:
        !diagonal || passes || (self.doorless_door(to) && !self.block_door(to, events))
    }

    /// Travel's squares to keep off (C `context.run == 8`): a trap she has seen, water or
    /// lava she knows of and would fall in.
    // C: hack.c test_move
    fn travel_avoids(&self, to: Coord) -> bool {
        if self.avoid_moving_on_trap(to, false) {
            return true;
        }
        let tile = self.level.get_tile(to);
        let liquid = tile.is_pool() || tile.is_lava();
        let hero_on_lava = self.level.get_tile(self.hero_coord()).is_lava();
        let walks = if tile.is_pool() {
            self.known_wwalking()
        } else {
            self.known_lwalking() && hero_on_lava
        };
        // never enter a wall of liquid
        let wall = tile.is_waterwall() || *tile == Tile::LavaWall;
        let falls = wall || !(self.levitation() || self.flying() || walks);
        self.level.memory.contains_key(&to) && liquid && falls
    }

    /// `test_move`'s boulder at `to`: a seeing runner (C `context.run` 2 or more) does not
    /// push it unless she could step onto it; travel's path never crosses one in Sokoban,
    /// nor leaves one she stands on without a way through it.
    // C: hack.c test_move
    fn test_move_boulder(&self, from: Coord, to: Coord, mode: i32) -> bool {
        let soko = self.sokoban_rules();
        if !(self.sobj_at(K::BOULDER, to) && (soko || !self.passes_walls())) {
            return true;
        }
        let sees = !(self.blind() || self.hallucination());
        if mode != TEST_TRAV && self.move_ctx.run >= 2 && sees && !self.could_move_onto_boulder(to)
        {
            return false;
        }
        if mode != TEST_TRAV {
            return true;
        }
        if soko {
            return false;
        }
        let chews = self
            .youmonst_data()
            .is_some_and(|d| tunnels(d) && !needspick(d));
        let wand = self.carrying(K::WAN_DIGGING).and_then(|w| self.obj_idx(w));
        let digs = chews
            || self.carrying(K::PICK_AXE).is_some()
            || self.carrying(K::DWARVISH_MATTOCK).is_some()
            || wand.is_some_and(|i| !self.oc_name_known_at(i));
        !(self.sobj_at(K::BOULDER, from)
            && !self.passes_walls()
            && !self.could_move_onto_boulder(from)
            && !digs)
    }

    /// C `selection_new()` for `gt.travelmap`: no square marked.
    // C: selvar.c selection_new
    pub(crate) fn selection_new(&mut self) {
        self.move_ctx.travelmap = Some(vec![vec![false; ROWNO]; COLNO]);
    }

    /// C `selection_getpoint(x, y, gt.travelmap)`: travel stood on `at`.
    // C: selvar.c selection_getpoint
    pub(crate) fn selection_getpoint(&self, at: Coord) -> bool {
        let map = self.move_ctx.travelmap.as_ref();
        map.and_then(|m| m.get(at.x)?.get(at.y).copied())
            .unwrap_or(false)
    }

    /// C `selection_setpoint(x, y, gt.travelmap, 1)`.
    // C: selvar.c selection_setpoint
    pub(crate) fn selection_setpoint(&mut self, at: Coord) {
        if let Some(cell) =
            (self.move_ctx.travelmap.as_mut()).and_then(|m| m.get_mut(at.x)?.get_mut(at.y))
        {
            *cell = true;
        }
    }

    /// C `selection_free(gt.travelmap, TRUE)`, `gt.travelmap = NULL`.
    // C: selvar.c selection_free
    pub(crate) fn selection_free(&mut self) {
        self.move_ctx.travelmap = None;
    }
}

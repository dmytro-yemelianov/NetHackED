//! What stops a running hero and where she turns (card R1): C hack.c `lookaround`,
//! `end_running`, `u_rooted`, `u_locomotion` and `avoid_running_into_trap_or_liquid`.

use nethacked_arena::MApType;
use nethacked_data::symbols::cmap::{S_hcdoor, S_vcdoor};
use nethacked_i18n::{Gait, Messages};
use nethacked_types::{Coord, Tile};

use super::UDir;
use crate::events::GameEvent;
use crate::monmove::flags::nodiag;
use crate::monmove::gait::gait;
use crate::throw::{closed_door, zap_pos};
use crate::world::{say, SimulationWorld};

/// The corridor `lookaround` follows: C's `x0`, `y0`, `m0`, `i0`, `corrct` and `noturn`.
struct Corridor {
    x0: i32,
    y0: i32,
    m0: bool,
    i0: i32,
    corrct: i32,
    noturn: bool,
}

/// What one square around the hero does to her run.
#[derive(PartialEq, Eq)]
enum Look {
    /// C `continue`: nothing.
    Pass,
    /// C `goto bcorr`: a corridor to follow.
    Corridor,
    /// C `goto stop`: the run ends.
    Stop,
}

impl SimulationWorld {
    /// Before each move of a run (C's loop with `multi > 0`): a monster, a door, a trap or
    /// the end of a corridor in sight stops her; in a corridor she turns with it (the run
    /// modes 1, 3 and 8). `u` is C's `u.dx`, `u.dy` and `u.last_str_turn`.
    // not modelled: the lines of the option `mention_walls`, off (a_monnam's "%s blocks your path.",
    // "You stop in front of the door.", "The corridor widens here.") (M8)
    // C: hack.c lookaround
    pub fn lookaround(&mut self, u: &mut UDir, events: &mut Vec<GameEvent>) {
        let grid_bug = self.youmonst_data().is_some_and(nodiag);
        if grid_bug && u.dx != 0 && u.dy != 0 {
            say(events, Messages::cannot_move_diagonally(self.locale));
            self.nomul();
            return;
        }
        if self.blind() || self.move_ctx.run == 0 {
            return;
        }
        let hero = self.hero_coord();
        let (ux, uy) = (hero.x as i32, hero.y as i32);
        let mut corr = Corridor {
            x0: 0,
            y0: 0,
            m0: true,
            i0: 9,
            corrct: 0,
            noturn: false,
        };
        for x in ux - 1..=ux + 1 {
            for y in uy - 1..=uy + 1 {
                let Some(c) = crate::monmove::isok(x, y) else {
                    continue;
                };
                if c == hero || (grid_bug && x != ux && y != uy) {
                    continue;
                }
                let look = self.look_at(u, c);
                if look == Look::Stop {
                    self.nomul();
                    return;
                }
                if look == Look::Corridor {
                    self.bcorr(u, c, &mut corr);
                }
            }
        }
        if corr.corrct > 1 && self.move_ctx.run == 2 {
            self.nomul();
            return;
        }
        self.turn_with_corridor(u, &corr);
    }

    /// The body of `lookaround`'s loop for the square `c`, up to its `goto`s.
    // C: hack.c lookaround
    fn look_at(&self, u: &UDir, c: Coord) -> Look {
        let hero = self.hero_coord();
        let (ux, uy, x, y) = (hero.x as i32, hero.y as i32, c.x as i32, c.y as i32);
        let infront = x == ux + u.dx && y == uy + u.dy;
        let (run, travel) = (self.move_ctx.run, self.move_ctx.travel);
        let mtmp = self.m_at(c);
        if let Some(m) = mtmp {
            let rec = &self.arena.actors[m];
            let posing = matches!(rec.mon.m_ap_type, MApType::Furniture | MApType::Object);
            if !posing
                && self.mon_visible(rec)
                && ((run != 1 && !self.is_safemon(m)) || (infront && !travel))
            {
                return Look::Stop;
            }
        }
        let tile = self.level.get_tile(c);
        if matches!(tile, Tile::Stone) || (x == ux - u.dx && y == uy - u.dy) {
            return Look::Pass;
        }
        if self.avoid_moving_on_trap(c, infront && run > 1) {
            if run == 1 {
                return Look::Corridor;
            }
            if infront {
                return Look::Stop;
            }
        }
        self.look_at_terrain(u, c, tile, mtmp.is_some(), infront)
    }

    /// `lookaround`'s terrain of the square `c` (C `levl[x][y].typ`).
    // not modelled: the furniture (fountains, thrones, sinks, graves), iron bars, air and
    // clouds, which the engine's map makes room or wall (M6)
    // C: hack.c lookaround
    fn look_at_terrain(&self, u: &UDir, c: Coord, tile: &Tile, mon: bool, infront: bool) -> Look {
        let hero = self.hero_coord();
        let (ux, uy, x, y) = (hero.x as i32, hero.y as i32, c.x as i32, c.y as i32);
        let (run, travel) = (self.move_ctx.run, self.move_ctx.travel);
        if !zap_pos(tile) || matches!(tile, Tile::Room | Tile::Air) || tile.is_ice() {
            Look::Pass
        } else if closed_door(tile) || self.m_at(c).is_some_and(|m| self.is_door_mappear(m)) {
            if x != ux && y != uy {
                Look::Pass
            } else if run != 1 && !travel {
                Look::Stop
            } else {
                Look::Corridor
            }
        } else if matches!(tile, Tile::Corr) {
            Look::Corridor
        } else if tile.is_pool() || tile.is_lava() {
            if infront && self.avoid_moving_on_liquid(c, true) {
                Look::Stop
            } else {
                Look::Pass
            }
        } else if run == 1 {
            Look::Corridor
        } else if run == 8
            || mon
            || (x == ux - u.dx && y != uy + u.dy)
            || (y == uy - u.dy && x != ux + u.dx)
        {
            Look::Pass
        } else {
            Look::Stop
        }
    }

    /// `lookaround`'s `bcorr:`: off a room's floor, a corridor square on or next to the
    /// square ahead is the way the run may turn (C's nearest, `i0`).
    // C: hack.c lookaround
    fn bcorr(&self, u: &UDir, c: Coord, corr: &mut Corridor) {
        let hero = self.hero_coord();
        if matches!(self.level.get_tile(hero), Tile::Room) {
            return;
        }
        let (ux, uy, x, y) = (hero.x as i32, hero.y as i32, c.x as i32, c.y as i32);
        if matches!(self.move_ctx.run, 1 | 3 | 8) {
            let dist2 = |(ax, ay): (i32, i32), (bx, by): (i32, i32)| {
                (ax - bx) * (ax - bx) + (ay - by) * (ay - by)
            };
            let i = dist2((x, y), (ux + u.dx, uy + u.dy));
            if i > 2 {
                return;
            }
            if corr.corrct == 1 && dist2((x, y), (corr.x0, corr.y0)) != 1 {
                corr.noturn = true;
            }
            if i < corr.i0 {
                (corr.i0, corr.x0, corr.y0) = (i, x, y);
                corr.m0 = self.m_at(c).is_some();
            }
        }
        corr.corrct += 1;
    }

    /// The end of `lookaround`: one corridor ahead (or two, one of them straight on), and no
    /// monster in it, turns the run, by at most two eighths from where it began.
    // C: hack.c lookaround
    fn turn_with_corridor(&self, u: &mut UDir, corr: &Corridor) {
        let one_way = corr.corrct == 1 || (corr.corrct == 2 && corr.i0 == 1);
        if !matches!(self.move_ctx.run, 1 | 3 | 8)
            || corr.noturn
            || corr.m0
            || corr.i0 == 0
            || !one_way
        {
            return;
        }
        let hero = self.hero_coord();
        let (ux, uy, x0, y0) = (hero.x as i32, hero.y as i32, corr.x0, corr.y0);
        let mut i = if corr.i0 == 2 {
            if u.dx == y0 - uy && u.dy == ux - x0 {
                2 // straight turn right
            } else {
                -2 // straight turn left
            }
        } else if u.dx != 0 && u.dy != 0 {
            if (u.dx == u.dy && y0 == uy) || (u.dx != u.dy && y0 != uy) {
                -1 // half turn left
            } else {
                1 // half turn right
            }
        } else if (x0 - ux == y0 - uy && u.dy == 0) || (x0 - ux != y0 - uy && u.dy != 0) {
            1 // half turn right
        } else {
            -1 // half turn left
        };
        i += u.last_str_turn;
        if (-2..=2).contains(&i) {
            (u.last_str_turn, u.dx, u.dy) = (i, x0 - ux, y0 - uy);
        }
    }

    /// C `is_door_mappear(mon)`: a mimic that looks like a closed door.
    // C: monst.h is_door_mappear
    fn is_door_mappear(&self, mon: nethacked_arena::ActorId) -> bool {
        let m = &self.arena.actors[mon].mon;
        m.m_ap_type == MApType::Furniture && [S_vcdoor, S_hcdoor].contains(&(m.mappearance as _))
    }

    /// The end of a run or of travel: C's `context.run` and, with `and_travel`, its
    /// `travel`, `travel1` and `mv`; the travel map; a count left.
    // not modelled: the status line's time and terrain (`time_botl`, `classify_terrain`)
    // (M8)
    // C: hack.c end_running
    pub fn end_running(&mut self, and_travel: bool) {
        let ctx = &mut self.move_ctx;
        ctx.run = 0;
        if and_travel {
            (ctx.travel, ctx.travel1, ctx.mv) = (false, false, false);
        }
        if ctx.travelmap.is_some() {
            self.selection_free();
        }
        self.moveloop.multi = 0;
    }

    /// A hero in a form that does not move (C `!youmonst.data->mmove`): "You are rooted
    /// in place." while she levitates, else "to the ground."; she stops.
    // not modelled: the Planes of Air and Water (M6)
    // C: hack.c u_rooted
    pub fn u_rooted(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.youmonst_data().is_none_or(|d| d.speed != 0) {
            return false;
        }
        let in_place = self.levitation();
        say(events, Messages::rooted(in_place, self.locale));
        self.nomul();
        true
    }

    /// How the hero moves, as a verb: "float" while she levitates, "fly" while she flies,
    /// else her form's (C `locomotion`), `def` for one that walks; with the case of `def`.
    // C: hack.c u_locomotion
    pub fn u_locomotion(&self, def: &str) -> String {
        let form = if self.levitation() {
            Gait::Floats
        } else if self.flying() {
            Gait::Flies
        } else {
            self.youmonst_data().map_or(Gait::Walks, gait)
        };
        Messages::locomotion(form, def, self.locale)
    }

    /// A runner's step onto a trap she has seen, or, blind, into water she knows of: she
    /// stops; with C's `context.run` 2 or more before the step (true: no time passes).
    // C: hack.c avoid_running_into_trap_or_liquid
    pub fn avoid_running_into_trap_or_liquid(&mut self, at: Coord) -> bool {
        let would_stop = self.move_ctx.run >= 2;
        if self.move_ctx.run == 0 {
            return false;
        }
        if self.avoid_moving_on_trap(at, would_stop)
            || (self.blind() && self.avoid_moving_on_liquid(at, would_stop))
        {
            self.nomul();
            return would_stop;
        }
        false
    }
}

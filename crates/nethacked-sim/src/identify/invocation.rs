//! The ground round the vibrating square: what the hero feels on it (C
//! `hack.c` `invocation_message`) and how it opens (C `mklev.c`
//! `mkinvokearea`).

use nethacked_arena::MApType;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, TrapType};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::sight::UTrapType;
use crate::splev::lua::location::{X_MAZE_MAX, Y_MAZE_MAX};
use crate::trap::parts::Part;
use crate::vault::typ::{is_stwall, typ_of};
use crate::world::{say, SimulationWorld};

/// The squares of the ring `dist` round `centre`, in the order C takes them:
/// the top and bottom rows, column by column, then the left and right ones.
/// The third ring has no rows, for the area is wider than it is high.
// C: part of `mkinvokearea` (mklev.c)
fn ring((cx, cy): (i32, i32), dist: i32) -> Vec<(i32, i32)> {
    let high = if dist < 3 { dist } else { dist - 1 };
    let (xmin, xmax, ymin, ymax) = (cx - dist, cx + dist, cy - high, cy + high);
    let rows = (xmin + 1..xmax).flat_map(|x| [(x, ymin), (x, ymax)]);
    let sides = (ymin..=ymax).flat_map(|y| [(xmin, y), (xmax, y)]);
    rows.filter(|_| dist != 3).chain(sides).collect()
}

impl SimulationWorld {
    /// The ground round the hero opens and the stairs down appear.
    // C: mklev.c mkinvokearea
    pub(crate) fn mkinvokearea(&mut self, events: &mut Vec<GameEvent>) {
        let Some(inv_pos) = self.vibrating_square else {
            return; // C is called on it only
        };
        let centre = (inv_pos.x as i32, inv_pos.y as i32);
        // slightly odd if levitating, but not wrong
        say(events, Messages::floor_shakes_violently(self.locale));
        let wall = |c| self.mkinvk_check_wall(c);
        let walls = wall(centre) || (1..7).any(|dist| ring(centre, dist).into_iter().any(wall));
        if walls {
            say(events, Messages::walls_bend_and_crumble(self.locale));
        }
        // any trap hero is stuck in will be going away now
        if self.plight.utrap != 0 {
            if self.plight.utraptype == UTrapType::BuriedBall {
                self.buried_ball_to_punishment(events);
            }
            self.reset_utrap(false, events);
        }
        // C puts each square into the view that she has; there is no recalculation until the end
        let view = self.viz_array();
        self.viz_array_stands(view);
        self.mkinvpos(centre, 0, events); // middle, before placing stairs
        for dist in 1..7 {
            for at in ring(centre, dist) {
                self.mkinvpos(at, dist, events);
            }
        }
        say(events, Messages::top_of_a_stairwell(self.locale));
        self.mkstairs(self.hero_coord(), false, 0, false); // down
        self.vision.full_recalc = true; // everything changed
    }

    /// Changes the square `(x, y)`, `dist` rings from the stairs: floor, a
    /// trap of fire or the moat, without boulders or old traps.
    // not modelled: `waslit`, which the engine's squares do not remember (M8)
    // C: mklev.c mkinvpos
    fn mkinvpos(&mut self, (x, y): (i32, i32), dist: i32, events: &mut Vec<GameEvent>) {
        // clip at existing map borders if necessary
        if !(2..=X_MAZE_MAX).contains(&x) || !(2..=Y_MAZE_MAX).contains(&y) {
            return; // C's impossible within the fifth ring
        }
        let at = Coord::new_unchecked(x as usize, y as usize);
        self.deltrap(at, events);
        self.clear_boulders(at, !matches!(dist, 1 | 4 | 5), events);

        // fake out saved state
        self.level.set_seenv(at, 0);
        self.level.set_wall_info(at, 0); // C's doormask, and `horizontal`
        if dist < 6 {
            self.level.set_lit(at, true);
        }
        match dist {
            1 if self.is_pool(at) => {}
            1 => {
                self.level.set_tile(at, Tile::Room);
                self.maketrap(at, TrapType::Fire, events);
                if let Some(ttmp) = self.level.traps.get_mut(&at) {
                    ttmp.tseen = true;
                }
            }
            4 | 5 => self.level.set_tile(at, Tile::Moat), // no kelp!
            _ => self.level.set_tile(at, Tile::Room),
        }
        self.short_circuit_vision(at, dist < 6);
        if let Some(mon) = self.m_at(at) {
            // wake up mimics, don't want to deal with them blocking vision
            if self.arena.actors[mon].mon.m_ap_type != MApType::Nothing {
                self.seemimic(mon, events);
            }
            if self.trap_at(at).is_some() {
                self.mintrap(mon, NO_TRAP_FLAGS, events);
            } else {
                self.minliquid(mon, false, events);
            }
        }
        if !self.does_block(at) {
            self.unblock_point(at); // make sure vision knows location is open
        }
    }

    /// `mkinvpos` marks `at` in C's `viz_array`: she could see it, and does when it is `lit`,
    /// whatever is between and even when she is blind.
    // C: part of `mkinvpos` (mklev.c)
    fn short_circuit_vision(&mut self, at: Coord, lit: bool) {
        let mut view = std::mem::take(&mut self.vision);
        view.couldsee.insert(at);
        match lit {
            true => view.cansee.insert(at),
            false => view.cansee.remove(at),
        }
        self.viz_array_stands(view);
    }

    /// `mkinvpos`'s boulders of a square: they go, and with `make_rocks` the
    /// first leaves rocks.
    // C: part of `mkinvpos` (mklev.c)
    fn clear_boulders(&mut self, at: Coord, mut make_rocks: bool, events: &mut Vec<GameEvent>) {
        while let Some(otmp) = self.floor_boulder_at(at) {
            if make_rocks {
                self.fracture_rock(otmp, events);
                make_rocks = false; // don't bother with more rocks
            } else {
                self.obj_extract_self(otmp);
                self.obfree(otmp);
            }
        }
    }

    /// Whether `(x, y)` is stone, a wall or iron bars.
    // C: mklev.c mkinvk_check_wall
    fn mkinvk_check_wall(&self, (x, y): (i32, i32)) -> bool {
        isok(x, y).is_some_and(|at| {
            let tile = self.level.get_tile(at);
            is_stwall(typ_of(tile).0) || matches!(tile, Tile::IronBars)
        })
    }

    /// A special clue when the hero is on the vibrating square.
    // C: hack.c invocation_message
    pub(crate) fn invocation_message(&mut self, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        if !self.invocation_pos(here) || self.on_stairs(here) {
            return;
        }
        self.nomul(); // stop running or travelling
        let loc = self.locale;
        let line = if let Some(steed) = self.usteed() {
            let steed = nethacked_i18n::monnam::y_monnam(&self.augmented_view(steed), loc);
            Messages::invocation_vibration(Some(&steed), loc)
        } else if self.levitation() || self.flying() {
            Messages::invocation_vibration(None, loc)
        } else {
            let foot = self.body_part(self.player_id, Part::Foot);
            Messages::vibration_underfoot(&nethacked_i18n::makeplural(foot), loc)
        };
        say(events, &line);
        self.plight.uevent.uvibrated = true;
        let candelabrum = self.carrying(K::CANDELABRUM_OF_INVOCATION);
        let Some(otmp) =
            candelabrum.filter(|&o| self.spe(o) == 7 && self.arena.items[o].obj.lamplit)
        else {
            return;
        };
        let name = self.xname_observe(otmp);
        let line = Messages::candelabrum_answers(&name, self.blind(), loc);
        say(events, &line);
    }
}

//! C `mkmaze.c`: how the bubbles of the Plane of Water move with what they hold, and the clouds
//! of the Plane of Air; the gas that the Plane of Fire puffs out.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::symbols::cmap::{S_cloud, S_water};
use nethacked_dungeon::region::REG_NOT_HEROS;
use nethacked_dungeon::Bubble;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Tile, TrapType, COLNO, ROWNO};

use super::water::{GBXMAX, GBXMIN, GBYMAX, GBYMIN};
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mtravel::{MON_BUBBLEMOVE, RLOC_NOMSG};
use crate::props::effects::dist2;
use crate::run::UDir;
use crate::world::SimulationWorld;

/// C `struct container`: what a bubble holds on the square `at`.
struct Container {
    at: Coord,
    what: Cons,
}

/// C `CONS_OBJ` to `CONS_TRAP`.
enum Cons {
    /// The pile, its bottom first.
    Obj(Vec<ItemId>),
    Mon(ActorId),
    Hero,
    /// The trap's place in the level's list.
    Trap(usize),
}

/// The squares of bubble `b`, a column after the other.
pub(crate) fn squares_of(b: &Bubble) -> Vec<(i32, i32)> {
    let rows = b.bm[2..].iter().zip(b.y..);
    let cells = |i: i32| {
        rows.clone()
            .filter_map(move |(row, y)| (row & (1 << i) != 0).then_some((b.x + i, y)))
    };
    (0..i32::from(b.bm[0])).flat_map(cells).collect()
}

impl SimulationWorld {
    /// C `movebubbles()`: every bubble or cloud of the level moves, with what it holds. Every
    /// second time it walks the list the other way, or all that changes owners when bubbles
    /// overlap would end up in the last one.
    // not modelled: the pin of the ball and the chain, and that they are put back (F211): `unplacebc_and_covet_placebc`,
    // `lift_covet_and_placebc` (M7c)
    // C: mkmaze.c movebubbles
    pub(crate) fn movebubbles(&mut self, events: &mut Vec<GameEvent>) {
        self.set_wportal();
        self.vision_blank();
        self.water.hero_bubble = None;
        let n = self.level.bubbles.len();
        let order = |up: bool| (0..n).map(move |i| if up { i } else { n - 1 - i });
        let mut held: Vec<Vec<Container>> = Vec::new();
        held.resize_with(n, Vec::new);
        if self.is_waterlevel() {
            self.unplacebc(events); // keep them separate from bubble objects
            for i in order(self.water.up) {
                held[i] = self.empty_bubble(i);
            }
        } else if self.is_airlevel() {
            self.clear_the_air();
        }
        self.water.up = !self.water.up;
        for i in order(self.water.up) {
            let (rx, ry) = (self.rn2(3) as i32, self.rn2(3) as i32);
            let mut b = self.level.bubbles[i].clone();
            let drift = |d: i32, r: i32| d + 1 - if d == 0 { r } else { r.min(1) };
            let step = (drift(b.dx, rx), drift(b.dy, ry));
            let (step, border) = self.shift_bubble(&mut b, step);
            // C pushed each on the head of `cons`
            for cons in std::mem::take(&mut held[i]).into_iter().rev() {
                self.put_back_held(cons, step, events);
            }
            self.turn_bubble(&mut b, border, false);
            self.level.bubbles[i] = b;
        }
        self.vision = Default::default(); // the readers look afresh
        self.vision.full_recalc = true;
    }

    /// C `set_wportal()`: where the magic portal of the level is. C keeps its trap, once found.
    // C: mkmaze.c set_wportal
    fn set_wportal(&mut self) {
        let mut portals = self.level.traps.values();
        let portal = portals.find(|t| t.trap_type == TrapType::MagicPortal);
        self.water.wportal = portal.map(|t| t.coord);
    }

    /// `movebubbles` picks up all that is inside bubble `i` and fills it with water.
    // C: mkmaze.c movebubbles
    fn empty_bubble(&mut self, i: usize) -> Vec<Container> {
        let mut held = Vec::new();
        let water = self.cmap_glyph(S_water);
        for (x, y) in squares_of(&self.level.bubbles[i]) {
            let Some(at) = isok(x, y) else {
                continue;
            };
            let mut hold = |what| held.push(Container { at, what });
            let mut pile = self.arena.items_at_floor(at);
            if !pile.is_empty() {
                pile.iter().for_each(|&obj| self.take_off_floor(obj, at));
                pile.reverse();
                hold(Cons::Obj(pile));
            }
            if let Some(mon) = self.mon_at(at) {
                if self.arena.actors[mon].mon.wormno != 0 {
                    self.remove_worm(mon);
                }
                let m = &mut self.arena.actors[mon];
                m.coord = Coord::new_unchecked(0, 0);
                m.mon.mstate |= MON_BUBBLEMOVE;
                hold(Cons::Mon(mon));
            }
            if !self.plight.uswallow && self.hero_coord() == at {
                hold(Cons::Hero);
                self.water.hero_bubble = Some(i);
            }
            if let Some(trap) = self.level.traps.values().position(|t| t.coord == at) {
                hold(Cons::Trap(trap));
            }
            self.reset_square(at, Tile::Water, false, water);
            self.block_point(at);
        }
        held
    }

    /// C `levl[x][y] = water_pos` or `air_pos`: the square as if it was never anything else, and
    /// what the hero remembers of it.
    // C: mkmaze.c movebubbles
    fn reset_square(&mut self, at: Coord, tile: Tile, lit: bool, glyph: (char, u8)) {
        self.level.sq.remove(&at);
        self.level.set_tile(at, tile);
        self.level.set_lit(at, lit);
        self.level.remembered_unseen.remove(&at);
        self.level.remember(at, glyph, None);
    }

    /// `movebubbles` makes the whole Plane of Air anew: air, whose edge clouds break up.
    // C: mkmaze.c movebubbles
    fn clear_the_air(&mut self) {
        let cloud = self.cmap_glyph(S_cloud);
        for x in 1..COLNO {
            for y in 0..ROWNO {
                let at = Coord::new_unchecked(x, y);
                self.reset_square(at, Tile::Air, true, cloud);
                self.recalc_block_point(at);
                let xedge = !(GBXMIN..=GBXMAX).contains(&(x as i32));
                let yedge = !(GBYMIN..=GBYMAX).contains(&(y as i32));
                if (xedge || yedge) && self.rn2(if xedge { 3 } else { 5 }) == 0 {
                    self.level.set_tile(at, Tile::Cloud);
                    self.block_point(at);
                }
            }
        }
    }

    /// `mv_bubble` puts back what the bubble held, a `step` further.
    // C: mkmaze.c mv_bubble
    fn put_back_held(&mut self, cons: Container, step: (i32, i32), events: &mut Vec<GameEvent>) {
        let to = isok(cons.at.x as i32 + step.0, cons.at.y as i32 + step.1);
        let to = to.unwrap_or(cons.at); // a bubble stays inside the borders
        self.vision_blank();
        match cons.what {
            Cons::Obj(pile) => {
                for obj in pile {
                    self.lay_down(obj, to, events);
                    self.stackobj(obj, events);
                }
            }
            Cons::Mon(mon) => {
                // C goes to elemental_clog() at once, not by deal_with_overcrowding()
                if self.mnearto(mon, to, true, RLOC_NOMSG, events) == 0 {
                    self.elemental_clog(mon, events);
                }
            }
            Cons::Hero => {
                let there = self.mon_at(to);
                self.u_on_newpos(to);
                if let Some(steed) = self.hero.mount.as_ref().map(|m| m.steed_id) {
                    self.arena.actors[steed].coord = to; // it always shares her place
                }
                if let Some(mon) = there {
                    self.mnexto(mon, RLOC_NOMSG, events);
                }
            }
            Cons::Trap(i) => {
                let Some(trap) = self.level.traps.values_mut().nth(i) else {
                    return;
                };
                trap.coord = to;
                if trap.trap_type == TrapType::MagicPortal {
                    self.water.wportal = Some(to);
                }
            }
        }
    }

    /// C `maybe_adjust_hero_bubble()`: the bubble the hero is in may take the way of her step
    /// `u`.
    // C: mkmaze.c maybe_adjust_hero_bubble
    pub(crate) fn maybe_adjust_hero_bubble(&mut self, u: &UDir) {
        if !self.is_waterlevel() || (u.dx == 0 && u.dy == 0) {
            return;
        }
        let Some(i) = self.water.hero_bubble else {
            return;
        };
        if self.rn2(2) == 0 {
            if let Some(b) = self.level.bubbles.get_mut(i) {
                (b.dx, b.dy) = (u.dx, u.dy);
            }
        }
    }

    /// C `fumaroles()`: the level puffs out clouds of gas from its lava, more and larger ones
    /// where it is hot and on the Plane of Fire.
    // C: mkmaze.c fumaroles
    pub(crate) fn fumaroles(&mut self, events: &mut Vec<GameEvent>) {
        let mut nmax = self.rn2(3);
        let mut sizemin = 5;
        for more in [self.is_firelevel(), self.level.flags.temperature > 0] {
            if more {
                nmax += 1;
                sizemin += 5;
            }
        }
        let (mut snd, mut loud) = (false, false);
        for _ in 0..nmax {
            let x = self.rn1(COLNO as u32 - 4, 3) as usize;
            let y = self.rn1(ROWNO as u32 - 4, 3) as usize;
            let at = Coord::new_unchecked(x, y);
            if *self.level.get_tile(at) != Tile::Lava {
                continue;
            }
            let (size, damage) = (self.rn1(10, sizemin), self.rn1(10, 5));
            if let Some(r) = self.create_gas_cloud(at, size, damage, events) {
                self.level.regions[r].player_flags |= REG_NOT_HEROS; // clear_heros_fault
            }
            snd = true;
            loud |= dist2(at, self.hero_coord()) < 15;
        }
        if snd && !self.deaf() {
            self.norep(events, Messages::hear_a_whoosh(loud, self.locale));
        }
    }
}

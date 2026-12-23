//! C `mkmaze.c`: the air bubbles of the Plane of Water and the clouds of the Plane of Air.

use crate::events::GameEvent;
use crate::run::UDir;
use nethacked_dungeon::Bubble;
use nethacked_types::{Coord, Tile, COLNO, ROWNO};
use serde::{Deserialize, Serialize};

use crate::world::SimulationWorld;

/// C `gbxmin`, `gbymin`, `gbxmax`, `gbymax` (mkmaze.c:1524): a step inside `svx.xmin` 3,
/// `svy.ymin` 1, `svx.xmax` 78 and `svy.ymax` 20.
const GBXMIN: i32 = 3 + 1;
const GBYMIN: i32 = 1 + 1;
const GBXMAX: i32 = COLNO as i32 - 2 - 1;
const GBYMAX: i32 = ROWNO as i32 - 1 - 1;

/// C `bmask[]`: the width of a bubble and its rows of bits, the lowest the leftmost. They
/// make visually pleasing bubbles, so they cannot be computed.
// C: mkmaze.c mk_bubble
const BMASK: [(i32, &[u8]); 7] = [
    (2, &[0x3]),
    (3, &[0x7, 0x7]),
    (4, &[0x6, 0xf, 0x6]),
    (5, &[0xe, 0x1f, 0xe]),
    (6, &[0x1e, 0x3f, 0x3f, 0x1e]),
    (7, &[0x3e, 0x7f, 0x7f, 0x3e]),
    (8, &[0x7e, 0xff, 0xff, 0x7e]),
];

/// What C keeps beside the list of bubbles (which is on the level).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaterState {
    /// C `movebubbles`'s static `up`: which way it walked the list last.
    pub up: bool,
    /// C `gw.wportal`: where the level's magic portal is.
    pub wportal: Option<Coord>,
    /// C `hero_bubble`: the index in the level's list of the bubble the hero
    /// is in. Not saved by C; none after a load until the bubbles move.
    #[serde(skip)]
    pub hero_bubble: Option<usize>,
    /// C `elemental_clog`'s static `msgmv`: the turn of its last message, 0
    /// for none. Not saved by C.
    #[serde(skip)]
    pub clog_msgmv: u64,
}

impl WaterState {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl SimulationWorld {
    /// C `setup_waterlevel()`: what the file left as stone is water, or air, with bubbles or
    /// clouds in it.
    // C: mkmaze.c setup_waterlevel
    pub(super) fn setup_waterlevel(&mut self) {
        let water = self.is_waterlevel();
        let typ = if water { Tile::Water } else { Tile::Air };
        // not modelled: levl[x][y].glyph, the whole level remembered as water or air (M6c)
        for x in 1..COLNO {
            for y in 0..ROWNO {
                let c = Coord::new_unchecked(x, y);
                if *self.level.get_tile(c) == Tile::Stone {
                    self.level.set_tile(c, typ.clone());
                }
            }
        }
        // make bubbles
        let (xskip, yskip) = if water {
            (10 + self.rn2(10), 4 + self.rn2(4))
        } else {
            (6 + self.rn2(4), 3 + self.rn2(3))
        };
        for x in (GBXMIN..=GBXMAX).step_by(xskip as usize) {
            for y in (GBYMIN..=GBYMAX).step_by(yskip as usize) {
                let n = self.rn2(7) as usize;
                self.mk_bubble(x, y, n);
            }
        }
    }

    /// C `mk_bubble(x, y, n)`: a bubble of the size `n` with its corner at `x, y`.
    // not modelled: svb.bbubbles, the bubbles kept for movebubbles to move (M6c)
    // C: mkmaze.c mk_bubble
    fn mk_bubble(&mut self, x: i32, y: i32, n: usize) {
        if x >= GBXMAX || y >= GBYMAX {
            return;
        }
        let (wide, rows) = BMASK[n];
        let dx = 1 - self.rn2(3) as i32;
        let dy = 1 - self.rn2(3) as i32;
        let mut bm = vec![wide as u8, rows.len() as u8];
        bm.extend_from_slice(rows);
        let mut b = Bubble {
            x: x.min(GBXMAX - wide + 1),
            y: y.min(GBYMAX - rows.len() as i32 + 1),
            dx,
            dy,
            bm,
        };
        self.mv_bubble(&mut b, 0, 0, true);
    }

    /// C `mv_bubble(b, dx, dy, ini)`: the bubble a step further, or where it is made; at the
    /// level's border it turns back.
    // not modelled: objects in the bubble (cons), `place_object`, `stackobj` (M6c)
    // not modelled: monsters in it, `mnearto` and `elemental_clog` without room (M6c)
    // not modelled: the hero in it, `u_on_newpos`, `mnexto` of who is there (M6c)
    // C: mkmaze.c mv_bubble
    fn mv_bubble(&mut self, b: &mut Bubble, dx: i32, dy: i32, ini: bool) {
        let (wide, high) = (i32::from(b.bm[0]), i32::from(b.bm[1]));
        let (last_x, last_y) = (GBXMAX - wide + 1, GBYMAX - high + 1);
        let (mut at_side, mut at_top) = (false, false);
        // clouds move slowly
        if !self.is_airlevel() || self.rn2(6) == 0 {
            // collision with level borders?
            at_side = b.x <= GBXMIN || b.x >= last_x;
            at_top = b.y <= GBYMIN || b.y >= last_y;
            b.x = b.x.max(GBXMIN).min(last_x);
            b.y = b.y.max(GBYMIN).min(last_y);
            // bounce if we're trying to move off the border
            let bounce = |at: i32, first: i32, last: i32, step: i32| {
                let step = if at == first && step < 0 { -step } else { step };
                if at == last && step > 0 {
                    -step
                } else {
                    step
                }
            };
            b.x += bounce(b.x, GBXMIN, last_x, dx.signum());
            b.y += bounce(b.y, GBYMIN, last_y, dy.signum());
        }
        self.draw_bubble(b);
        // boing?
        if at_side {
            b.dx = -b.dx;
        }
        if at_top {
            b.dy = -b.dy;
        }
        let still = b.dx == 0 && b.dy == 0;
        // sometimes alter direction for fun anyway (higher probability for stationary bubbles)
        if !at_side && !at_top && !ini && self.rn2(if still { 5 } else { 20 }) == 0 {
            b.dx = 1 - self.rn2(3) as i32;
            b.dy = 1 - self.rn2(3) as i32;
        }
    }

    // C: mkmaze.c mv_bubble
    fn draw_bubble(&mut self, b: &Bubble) {
        let water = self.is_waterlevel();
        for i in 0..i32::from(b.bm[0]) {
            for (y, row) in (b.y..).zip(&b.bm[2..]) {
                if row & (1 << i) == 0 {
                    continue;
                }
                let c = Coord::new_unchecked((b.x + i) as usize, y as usize);
                self.level
                    .set_tile(c, if water { Tile::Air } else { Tile::Cloud });
                self.level.set_lit(c, true);
                if water {
                    self.unblock_point(c);
                } else {
                    self.block_point(c);
                }
            }
        }
    }
}

impl SimulationWorld {
    /// Every bubble or cloud of the level moves, with what it holds.
    // not ported: movebubbles (W1)
    // C: mkmaze.c movebubbles
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn movebubbles(&mut self, events: &mut Vec<GameEvent>) {
        self.entered_stub("movebubbles");
        let _ = events;
    }

    /// The gas clouds that a level with fumaroles puffs out.
    // not ported: fumaroles (W1)
    // C: mkmaze.c fumaroles
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn fumaroles(&mut self, events: &mut Vec<GameEvent>) {
        self.entered_stub("fumaroles");
        let _ = events;
    }

    /// The bubble the hero is in may take the direction of her step `u`.
    // not ported: maybe_adjust_hero_bubble (W1)
    // C: mkmaze.c maybe_adjust_hero_bubble
    #[allow(dead_code)] // no caller until the port of its C caller
    pub(crate) fn maybe_adjust_hero_bubble(&mut self, u: &UDir) {
        self.entered_stub("maybe_adjust_hero_bubble");
        let _ = u;
    }
}

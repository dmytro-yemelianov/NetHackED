//! C zap.c `dobuzz`'s bounce (`make_bounce`, `bounce_dir`) and the
//! symbol C draws a ray with.

use nethacked_data::attack_tables::ZT_FIRE;
use nethacked_i18n::Messages;
use nethacked_types::Tile;

use super::buzz::{Flow, Ray};
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::pets::is_room;
use crate::throw::{closed_door, zap_pos};
use crate::world::{say, SimulationWorld};

/// C `zapdir_to_glyph(dx, dy, beam_type)` (display.c:2461) less
/// `GLYPH_ZAP_OFF`.
// C: display.c zapdir_to_glyph
pub(super) fn zapdir_to_glyph(dx: i32, dy: i32, beam_type: i32) -> u8 {
    let dir = if dx == dy {
        2
    } else if dx != 0 && dy != 0 {
        3
    } else if dx != 0 {
        1
    } else {
        0
    };
    ((beam_type << 2) | dir) as u8
}

impl SimulationWorld {
    /// C `dobuzz`'s `make_bounce` (zap.c:4999-5022): the ray turns at a
    /// wall, or a fireball stops before it; on the Plane of Air it vanishes.
    // C: zap.c dobuzz
    pub(super) fn buzz_bounce(
        &mut self,
        r: &mut Ray,
        glyph: &mut u8,
        events: &mut Vec<GameEvent>,
    ) -> Flow {
        let here = isok(r.sx, r.sy);
        let tile = here.map(|c| self.level.get_tile(c).clone());
        let mines = self.In_mines(self.u_uz());
        let bchance = match tile {
            None | Some(Tile::Stone) => 10,
            Some(Tile::Wall { .. } | Tile::DrawbridgeWall) if mines => 20,
            _ => 75,
        };
        r.range -= 1;
        let last_seen = isok(r.lsx, r.lsy).is_some_and(|l| self.cansee(l));
        if (r.range > 0 && last_seen) || r.fireball {
            if self.is_airlevel() {
                // nothing to bounce off of
                let fltxt = self.flash_str(r.fltyp, false);
                say(events, &Messages::ray_vanishes(&fltxt, self.locale));
                if r.fireball {
                    // C means to skip the pending fireball, but its flag stays: it
                    // explodes where the ray left the map, as a wand's
                    r.kind = ZT_FIRE;
                }
                return Flow::Stop;
            }
            if r.fireball {
                // fireballs explode before the obstacle
                r.sx = r.lsx;
                r.sy = r.lsy;
                return Flow::Stop;
            }
            let fltxt = self.flash_str(r.fltyp, false);
            say(events, &Messages::ray_bounces(&fltxt, self.locale));
        }
        self.bounce_dir(r.sx, r.sy, (&mut r.dx, &mut r.dy), bchance);
        // C tmp_at(DISP_CHANGE, zapdir_to_glyph(dx, dy, hdmgtype))
        *glyph = zapdir_to_glyph(r.dx, r.dy, r.hdmgtype);
        Flow::Go
    }

    /// C `bounce_dir(sx, sy, ddx, ddy, bounceback)` (zap.c:4664): which way
    /// a ray turns at `sx`, `sy`; back the way it came one time in
    /// `bounceback`.
    // C: zap.c bounce_dir
    fn bounce_dir(&mut self, sx: i32, sy: i32, (ddx, ddy): (&mut i32, &mut i32), bounceback: u32) {
        if *ddx == 0 || *ddy == 0 || (bounceback > 0 && self.rn2(bounceback) == 0) {
            *ddx = -*ddx;
            *ddy = -*ddy;
            return;
        }
        let (lsx, lsy) = (sx - *ddx, sy - *ddy);
        let mut bounce = 0;
        if self.bounce_side(sx, lsy, (sx + *ddx, lsy)) {
            bounce = 1;
        }
        if self.bounce_side(lsx, sy, (lsx, sy + *ddy)) && (bounce == 0 || self.rn2(2) != 0) {
            bounce = 2;
        }
        match bounce {
            0 => {
                *ddx = -*ddx;
                *ddy = -*ddy;
            }
            1 => *ddy = -*ddy,
            _ => *ddx = -*ddx,
        }
    }

    /// `bounce_dir`'s test of a side square `x`, `y` (zap.c:4677-4686): open
    /// to a ray, and a room or with `beyond` open too.
    fn bounce_side(&self, x: i32, y: i32, beyond: (i32, i32)) -> bool {
        let tile_at = |x: i32, y: i32| isok(x, y).map(|c| self.level.get_tile(c));
        let Some(rmn) = tile_at(x, y) else {
            return false;
        };
        zap_pos(rmn)
            && !closed_door(rmn)
            && (is_room(rmn) || tile_at(beyond.0, beyond.1).is_some_and(zap_pos))
    }
}

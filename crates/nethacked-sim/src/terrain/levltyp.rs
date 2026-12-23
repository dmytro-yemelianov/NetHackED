//! A square's type changes (C mkmaze.c `set_levltyp`), and what a square is
//! (C dbridge.c), card H0.

use nethacked_dungeon::DungeonLevel;
use nethacked_types::{Coord, DbDir, DbUnder, Direction, Tile};

use crate::events::GameEvent;
use crate::object_timers::ObjectTimerKind;
use crate::world::SimulationWorld;

/// The light of [`SimulationWorld::set_levltyp_lit`]'s square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetLit {
    /// C `SET_LIT_NOCHANGE`.
    NoChange,
    /// C `SET_LIT_RANDOM`.
    Random,
    /// C's 0 and 1.
    To(bool),
}

impl SetLit {
    /// C's number, whose `lit` of a square is one bit.
    pub(crate) fn of(lit: i32) -> Self {
        match lit {
            -2 => Self::NoChange,
            -1 => Self::Random,
            lit => Self::To(lit & 1 != 0),
        }
    }
}

/// C `count_level_features()`: the level's fountains and sinks.
// C: mklev.c count_level_features
pub(crate) fn count_level_features(level: &mut DungeonLevel) {
    let count = |is: fn(&Tile) -> bool| {
        let squares = level.tiles.iter().flatten();
        squares.filter(|t| is(t)).count().min(255) as u8
    };
    let fountains = count(|t| matches!(t, Tile::Fountain { .. }));
    let sinks = count(|t| matches!(t, Tile::Sink { .. }));
    (level.flags.nfountains, level.flags.nsinks) = (fountains, sinks);
}

impl SimulationWorld {
    /// C `set_levltyp(x, y, newtyp)`: the square's type becomes that of `new`,
    /// with its flags, unless stairs or a ladder are there. Whether it did.
    // C: mkmaze.c set_levltyp
    pub(crate) fn set_levltyp(&mut self, at: Coord, new: Tile) -> bool {
        let old = self.level.get_tile(at).clone();
        // hack for secret doors in garden theme rooms: it stays one, with C's
        // arboreal_sdoor, which is candig (rm.h:224)
        if matches!((&old, &new), (Tile::SecretDoor { .. }, Tile::Air)) {
            self.level.sq.entry(at).or_default().candig = true;
            return true;
        }
        if !old.can_overwrite_terrain() {
            return false;
        }
        let was_ice = old.is_ice();
        let differs = |is: fn(&Tile) -> bool| is(&old) != is(&new);
        let recount = differs(|t| matches!(t, Tile::Fountain { .. }))
            || differs(|t| matches!(t, Tile::Sink { .. }));
        let (lava, ice) = (new.is_lava(), new.is_ice());
        self.level.set_tile(at, new);
        if lava {
            self.level.set_lit(at, true);
        }
        if was_ice && !ice {
            // frozen corpses resume rotting, no more ice to melt away
            self.obj_ice_effects(at, true);
            self.spot_stop_timers(at, ObjectTimerKind::MeltIceAway);
        }
        if recount {
            count_level_features(&mut self.level);
        }
        true
    }

    /// C `set_levltyp_lit(x, y, typ, lit)`: the type and the light.
    // C: mkmaze.c set_levltyp_lit
    pub(crate) fn set_levltyp_lit(&mut self, at: Coord, new: Tile, lit: SetLit) -> bool {
        let lava = new.is_lava();
        let ret = self.set_levltyp(at, new);
        if ret {
            let lit = match lit {
                SetLit::NoChange => return ret,
                _ if lava => true,
                SetLit::Random => self.rn2(2) != 0,
                SetLit::To(lit) => lit,
            };
            self.level.set_lit(at, lit);
        }
        ret
    }

    /// C `db_under_typ(mask)` of the raised drawbridge at `at`: what it
    /// spans; `None` where no raised drawbridge is.
    // C: dbridge.c db_under_typ
    pub(crate) fn db_under_typ(&self, at: Coord) -> Option<Tile> {
        let Tile::Drawbridge {
            open: false, under, ..
        } = *self.level.get_tile(at)
        else {
            return None;
        };
        Some(match under {
            DbUnder::Ice => Tile::Ice { was_moat: false },
            DbUnder::Lava => Tile::Lava,
            DbUnder::Moat => Tile::Moat,
            DbUnder::Floor => Tile::Stone,
        })
    }

    /// C `lev->drawbridgemask &= ~DB_UNDER, |= under`: what the drawbridge at `at` spans.
    // C: rm.h DB_UNDER
    pub(crate) fn set_db_under(&mut self, at: Coord, spans: DbUnder) {
        if let Tile::Drawbridge { open, dir, .. } = *self.level.get_tile(at) {
            let under = spans;
            self.level
                .set_tile(at, Tile::Drawbridge { open, dir, under });
        }
    }

    /// C `SURFACE_AT(x, y)`: the square, or what a raised drawbridge there spans.
    // C: rm.h SURFACE_AT
    pub(crate) fn surface_at(&self, at: Coord) -> Tile {
        let spanned = self.db_under_typ(at);
        spanned.unwrap_or_else(|| self.level.get_tile(at).clone())
    }

    /// C `is_moat(x, y)`: a moat, or a raised drawbridge over one; the MOATs of Juiblex's swamp
    /// are none.
    // C: dbridge.c is_moat
    pub(crate) fn is_moat(&self, at: Coord) -> bool {
        self.level.get_tile(at).is_moat() && !self.at_level(self.dungeon.topology.juiblex_level)
    }

    /// C `is_drawbridge_wall(x, y)`: the way from the portcullis at `at`, a
    /// doorway or a raised bridge's wall, to its drawbridge.
    // C: dbridge.c is_drawbridge_wall
    pub(crate) fn is_drawbridge_wall(&self, at: Coord) -> Option<Direction> {
        if !matches!(
            self.level.get_tile(at),
            Tile::Door { .. } | Tile::DrawbridgeWall
        ) {
            return None;
        }
        use Direction::{East, North, South, West};
        // the bridge on each side opens back towards `at`
        let sides = [
            (East, DbDir::West),
            (West, DbDir::East),
            (North, DbDir::South),
            (South, DbDir::North),
        ];
        let opens = |c: Coord, back: DbDir| matches!(self.level.get_tile(c), Tile::Drawbridge { dir, .. } if *dir == back);
        sides
            .into_iter()
            .find(|(side, back)| at.step(*side).is_some_and(|c| opens(c, *back)))
            .map(|(side, _)| side)
    }

    /// C `is_db_wall(x, y)`: the wall of a raised drawbridge.
    // C: dbridge.c is_db_wall
    pub(crate) fn is_db_wall(&self, at: Coord) -> bool {
        matches!(self.level.get_tile(at), Tile::DrawbridgeWall)
    }

    /// C `find_drawbridge(x, y)`: the drawbridge at `at`, or the one whose
    /// portcullis `at` is.
    // C: dbridge.c find_drawbridge
    pub(crate) fn find_drawbridge(&self, at: Coord) -> Option<Coord> {
        if matches!(self.level.get_tile(at), Tile::Drawbridge { .. }) {
            return Some(at);
        }
        self.is_drawbridge_wall(at).and_then(|dir| at.step(dir))
    }

    /// C `lev->typ == DRAWBRIDGE_DOWN || is_drawbridge_wall(x, y) >= 0`.
    // C: part of furniture_handled (dig.c)
    pub(crate) fn bridge_or_portcullis(&self, at: Coord) -> bool {
        matches!(self.level.get_tile(at), Tile::Drawbridge { open: true, .. })
            || self.is_drawbridge_wall(at).is_some()
    }

    /// C `spot_checks(x, y, old_typ)`: what depends on the ice that was at
    /// `at` when its square was `old`.
    // C: hack.c spot_checks
    pub(crate) fn spot_checks(&mut self, at: Coord, old: &Tile) {
        let new = self.level.get_tile(at);
        let gone = match old {
            // `db_ice_now`: the square is still a bridge over ice
            Tile::Drawbridge { open: false, .. } => !matches!(
                new,
                Tile::Drawbridge {
                    open: false,
                    under: DbUnder::Ice,
                    ..
                }
            ),
            Tile::Ice { .. } => !matches!(new, Tile::Ice { .. }),
            _ => false,
        };
        if gone {
            // make sure there's no MELT_ICE_AWAY timer
            if self.spot_time_left(at, ObjectTimerKind::MeltIceAway) != 0 {
                self.spot_stop_timers(at, ObjectTimerKind::MeltIceAway);
            }
            // adjust things affected by the ice
            self.obj_ice_effects(at, false);
        }
    }

    /// C `set_uinwater(in_out)`: the hero is in the water or not.
    // C: hack.c set_uinwater
    pub(crate) fn set_uinwater(&mut self, in_out: bool, events: &mut Vec<GameEvent>) {
        if in_out != self.plight.uinwater {
            self.plight.uinwater = in_out;
            self.switch_terrain(events);
        }
    }
}

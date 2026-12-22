//! A square's type changes (C mkmaze.c `set_levltyp`), and what a square is
//! (C dbridge.c), card H0.

use nethacked_dungeon::DungeonLevel;
use nethacked_types::{Coord, Direction, Tile};

use crate::events::GameEvent;
use crate::object_timers::ObjectTimerKind;
use crate::world::SimulationWorld;

/// The light of [`SimulationWorld::set_levltyp_lit`]'s square.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // digactualhole's (D1) and the liquids' (W1)
pub(crate) enum SetLit {
    /// C `SET_LIT_NOCHANGE`.
    NoChange,
    /// C `SET_LIT_RANDOM`.
    Random,
    /// C's 0 and 1.
    To(bool),
}

/// C `count_level_features()`: the level's fountains and sinks.
// C: mklev.c count_level_features
fn count_level_features(level: &mut DungeonLevel) {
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
        // not modelled: arboreal_sdoor, the secret door of a garden theme
        // room, which stays one when its square becomes air (M6c)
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
    #[allow(dead_code)] // digactualhole's (D1) and the liquids' (W1)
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
    // not modelled: `DB_UNDER`'s ice, lava and floor: the engine's bridge has
    // no mask and spans a moat (M6b)
    // C: dbridge.c db_under_typ
    pub(crate) fn db_under_typ(&self, at: Coord) -> Option<Tile> {
        matches!(self.level.get_tile(at), Tile::Drawbridge { open: false }).then_some(Tile::Moat)
    }

    /// C `is_drawbridge_wall(x, y)`: the way from the portcullis at `at`, a
    /// doorway or a raised bridge's wall, to its drawbridge.
    // not modelled: DBWALL, and `DB_DIR`, the way the bridge itself opens: any
    // drawbridge beside the doorway answers (M6b)
    // C: dbridge.c is_drawbridge_wall
    pub(crate) fn is_drawbridge_wall(&self, at: Coord) -> Option<Direction> {
        if !matches!(self.level.get_tile(at), Tile::Door { .. }) {
            return None;
        }
        use Direction::{East, North, South, West};
        let bridge = |c: Coord| matches!(self.level.get_tile(c), Tile::Drawbridge { .. });
        [East, West, North, South]
            .into_iter()
            .find(|dir| at.step(*dir).is_some_and(bridge))
    }

    /// C `is_db_wall(x, y)`: the wall of a raised drawbridge.
    // not modelled: DBWALL, which the engine's levels do not have (M6b)
    // C: dbridge.c is_db_wall
    pub(crate) fn is_db_wall(&self, _at: Coord) -> bool {
        false
    }

    /// C `find_drawbridge(x, y)`: the drawbridge at `at`, or the one whose
    /// portcullis `at` is.
    // C: dbridge.c find_drawbridge
    #[allow(dead_code)] // mbhit's (muse.c:1781) and zap_map's (W1)
    pub(crate) fn find_drawbridge(&self, at: Coord) -> Option<Coord> {
        if matches!(self.level.get_tile(at), Tile::Drawbridge { .. }) {
            return Some(at);
        }
        self.is_drawbridge_wall(at).and_then(|dir| at.step(dir))
    }

    /// C `spot_checks(x, y, old_typ)`: what depends on the ice that was at
    /// `at` when its square was `old`.
    // C: hack.c spot_checks
    #[allow(dead_code)] // the callers are W1's and D1's
    pub(crate) fn spot_checks(&mut self, at: Coord, old: &Tile) {
        let raised = matches!(old, Tile::Drawbridge { open: false });
        // a raised bridge never spans ice here (db_under_typ)
        if raised || (old.is_ice() && !self.level.get_tile(at).is_ice()) {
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

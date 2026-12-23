//! A trap is made and goes (C trap.c `maketrap`, `deltrap`, `delfloortrap`),
//! and what holds the hero in one (`set_utrap`, `reset_utrap`), card H0.
//! With the oracle's loader these are the only places of the engine that
//! change `level.traps`.

use nethacked_data::ItemKindId as K;
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, DbUnder, DoorState, Tile, TrapRecord, TrapType, TrapVl};

use super::pits::is_hole;
use crate::events::GameEvent;
use crate::monmove::isok;
use crate::mtravel::is_pit;
use crate::object_timers::ObjectTimerKind;
use crate::sight::UTrapType;
use crate::world::{say, SimulationWorld};

/// C `SHOP_HOLE_COST` (hack.h:78).
const SHOP_HOLE_COST: i64 = 200;

/// C `undestroyable_trap(ttyp)` (trap.h:116).
// C: trap.h undestroyable_trap
pub(crate) const fn undestroyable_trap(typ: TrapType) -> bool {
    matches!(typ, TrapType::MagicPortal | TrapType::VibratingSquare)
}

impl SimulationWorld {
    /// C `maketrap(x, y, typ)`: a trap of type `typ` at `at`, in place of the
    /// one there; whether it was made. The trap is `level.traps`'s at `at`.
    /// A pit, a hole or a trap door changes the square and gives up what was
    /// buried there.
    // C: trap.c maketrap
    pub fn maketrap(&mut self, at: Coord, typ: TrapType, events: &mut Vec<GameEvent>) -> bool {
        self.maketrap_from(at, typ, (0, 0), events)
    }

    /// [`Self::maketrap`] with C's global `gl.launchplace`, which only `des.trap` sets: a
    /// boulder's place from the trap, or a teleporter's destination on the file's map.
    // C: trap.c maketrap
    pub(crate) fn maketrap_from(
        &mut self,
        at: Coord,
        typ: TrapType,
        launchplace: (i32, i32),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // C's TRAPPED_DOOR and TRAPPED_CHEST are no `TrapType`
        let old = self.trap_at(at);
        if let Some(old) = old {
            if undestroyable_trap(old) {
                return false;
            }
            if at == self.hero_coord() && self.utrap_ends_with(at, typ) {
                self.reset_utrap(false, events);
            }
        } else if self.maketrap_refused(at, typ) {
            return false;
        }
        // C links a new trap in below; the calls between do not look for it
        self.level.traps.insert(at, TrapRecord::new(typ, at));
        match typ {
            TrapType::SqueakyBoard => {
                let tnote = self.choose_trapnote(at);
                self.level.traps.get_mut(&at).expect("just made").vl = TrapVl::Tnote(tnote);
            }
            TrapType::Statue => self.mk_trap_statue(at),
            TrapType::RollingBoulder => {
                self.mkroll_launch(at, launchplace, i32::from(K::BOULDER.0), 1);
            }
            TrapType::Pit | TrapType::SpikedPit | TrapType::Hole | TrapType::TrapDoor => {
                self.dig_trap_square(at, typ, events);
            }
            TrapType::Teleport => self.set_teledest(at, launchplace),
            _ => {}
        }
        // it shouldn't be possible to override a sokoban pit or hole with
        // some other trap, but we'll check just to be safe
        if old.is_some() && self.sokoban_rules() {
            self.maybe_finish_sokoban(events);
        }
        true
    }

    /// `maketrap`: the fixed destination (C's `teledest`) of the teleporter at `at`.
    // not modelled: impossible("making fixed-dest tele trap pointing to itself") (interface, M8)
    // C: trap.c maketrap
    fn set_teledest(&mut self, at: Coord, (x, y): (i32, i32)) {
        if isok(x, y).is_none() {
            return;
        }
        let (xstart, ystart) = (self.making_mut().xstart, self.making_mut().ystart);
        if let Some(t) = self.level.traps.get_mut(&at) {
            t.launch = isok(xstart + x, ystart + y);
        }
    }

    /// `maketrap`: the hero is held at `at` by something that a trap of type
    /// `typ` is not.
    // C: trap.c maketrap
    fn utrap_ends_with(&self, at: Coord, typ: TrapType) -> bool {
        self.plight.utrap > 0
            && match self.plight.utraptype {
                UTrapType::BearTrap => typ != TrapType::BearTrap,
                UTrapType::Web => typ != TrapType::Web,
                UTrapType::Pit => !is_pit(typ),
                UTrapType::Lava => !self.level.get_tile(at).is_lava(),
                _ => false,
            }
    }

    /// `maketrap`: no trap on stairs, in water or lava, on furniture (but a
    /// pit or a hole), in the air (but a portal); no level teleporter in a
    /// branch with only one level.
    // C: trap.c maketrap
    fn maketrap_refused(&self, at: Coord, typ: TrapType) -> bool {
        let tile = self.level.get_tile(at);
        !tile.can_overwrite_terrain()
            || tile.is_pool()
            || tile.is_lava()
            || (tile.is_furniture() && !matches!(typ, TrapType::Pit | TrapType::Hole))
            || (matches!(tile, Tile::Drawbridge { open: false, .. })
                && typ == TrapType::MagicPortal)
            || (tile.is_air() && typ != TrapType::MagicPortal)
            || (typ == TrapType::LevelTeleport && self.single_level_branch(self.u_uz()))
    }

    /// `maketrap`'s pit, hole or trap door: where it leads, the shop's
    /// repair, and what becomes of the square.
    // C: trap.c maketrap
    fn dig_trap_square(&mut self, at: Coord, typ: TrapType, events: &mut Vec<GameEvent>) {
        if is_hole(typ) {
            let dst = self.hole_destination();
            self.level.traps.get_mut(&at).expect("just made").dst = Some(dst);
        }
        let tile = self.level.get_tile(at).clone();
        let door_or_wall = tile.is_wall() || matches!(tile, Tile::Door { .. });
        if !self.in_rooms(at, SHOPBASE).is_empty() && (is_hole(typ) || door_or_wall) {
            // schedule repair
            let billed = door_or_wall && !self.attack.mon_moving;
            self.add_damage(at, if billed { SHOP_HOLE_COST } else { 0 });
        }
        match tile {
            // it keeps its drawbridgemask
            Tile::Drawbridge { open: false, .. } => self.pit_under_bridge(at),
            t if t.is_room() => {
                self.set_levltyp(at, Tile::Room);
            }
            // some cases which can happen when digging down while phasing
            // thru solid areas
            Tile::Stone | Tile::SecretCorr => {
                self.set_levltyp(at, Tile::Corr);
            }
            Tile::Wall { .. } | Tile::DrawbridgeWall | Tile::SecretDoor { .. } => {
                let flags = &self.level.flags;
                let new = match (flags.is_maze_lev, flags.is_cavernous_lev) {
                    (true, _) => Tile::Room,
                    (false, true) => Tile::Corr,
                    (false, false) => doorway(),
                };
                self.set_levltyp(at, new);
            }
            // lev->flags = 0
            Tile::Door { .. } => self.level.set_tile(at, doorway()),
            Tile::Tree { .. } => {
                let (looted, swarm) = (false, false);
                self.level.set_tile(at, Tile::Tree { looted, swarm });
            }
            _ => {}
        }
        self.unearth_objs(at, events);
        self.recalc_block_point(at);
    }

    /// `maketrap`'s hole or pit at the span of a raised drawbridge: what is there becomes floor,
    /// be it moat, lava or ice.
    // C: trap.c maketrap
    fn pit_under_bridge(&mut self, at: Coord) {
        let was_ice = self.level.get_tile(at).is_ice();
        self.set_db_under(at, DbUnder::Floor);
        if was_ice {
            // frozen corpses resume rotting, no more ice to melt away
            self.obj_ice_effects(at, true);
            self.spot_stop_timers(at, ObjectTimerKind::MeltIceAway);
        }
    }

    /// C `choose_trapnote(ttmp)`: a note no other squeaky board of the level
    /// has; if all are in use, a random one.
    // C: trap.c choose_trapnote
    fn choose_trapnote(&mut self, at: Coord) -> u8 {
        let others = self.level.traps.values().filter(|t| t.coord != at);
        let used: Vec<u8> = others.filter_map(tnote).collect();
        let tpick: Vec<u8> = (0..12).filter(|k| !used.contains(k)).collect();
        match tpick.len() {
            0 => self.rn2(12) as u8,
            tcnt => tpick[self.rn2(tcnt as u32) as usize],
        }
    }

    /// C `deltrap(trap)`: the trap at `at`, if there is one, is gone.
    // C: trap.c deltrap
    pub fn deltrap(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        self.clear_conjoined_pits(at);
        let gone = self.level.traps.remove(&at).map(|t| t.trap_type);
        if self.sokoban_rules() && matches!(gone, Some(TrapType::Pit | TrapType::Hole)) {
            self.maybe_finish_sokoban(events);
        }
    }

    /// C `delfloortrap(ttmp)`: a trap that emanates from the floor is
    /// destroyed, and lets go of who is in it. Whether it was one.
    // C: trap.c delfloortrap
    pub(crate) fn delfloortrap(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        use TrapType::*;
        // some of these are arbitrary -dlc
        let floor = matches!(
            self.trap_at(at),
            Some(
                SqueakyBoard
                    | BearTrap
                    | Landmine
                    | Fire
                    | Pit
                    | SpikedPit
                    | Hole
                    | TrapDoor
                    | Teleport
                    | LevelTeleport
                    | Web
                    | Magic
                    | AntiMagic
            )
        );
        if !floor {
            return false;
        }
        if at == self.hero_coord() {
            if self.plight.utraptype != UTrapType::BuriedBall {
                self.reset_utrap(true, events);
            }
        } else if let Some(mtmp) = self.m_at(at) {
            self.arena.actors[mtmp].mon.mtrapped = false;
        }
        self.deltrap(at, events);
        true
    }

    /// C `set_utrap(tim, typ)`: the hero is held for `tim` turns by `typ`; 0
    /// lets her go.
    // C: trap.c set_utrap
    pub(crate) fn set_utrap(&mut self, tim: u32, typ: UTrapType) {
        self.plight.utrap = tim;
        self.plight.utraptype = if tim > 0 { typ } else { UTrapType::None };
        self.float_vs_flight(); // maybe block Lev and/or Fly
    }

    /// C `reset_utrap(msg)`: nothing holds the hero any more; `msg` tells of
    /// the levitation or flight that comes back.
    // C: trap.c reset_utrap
    pub(crate) fn reset_utrap(&mut self, msg: bool, events: &mut Vec<GameEvent>) {
        let (was_lev, was_fly) = (self.levitation(), self.flying());
        self.set_utrap(0, UTrapType::None);
        if msg {
            if !was_lev && self.levitation() {
                self.float_up(events);
            }
            if !was_fly && self.flying() {
                say(events, Messages::you_can_fly(self.locale));
            }
        }
    }
}

/// The note of a squeaky board.
pub(super) fn tnote(t: &TrapRecord) -> Option<u8> {
    match (t.trap_type, t.vl) {
        (TrapType::SqueakyBoard, TrapVl::Tnote(n)) => Some(n),
        // C's tnote of a board that was given none is 0
        (TrapType::SqueakyBoard, _) => Some(0),
        _ => None,
    }
}

/// C `D_NODOOR` (rm.h): an empty doorway.
fn doorway() -> Tile {
    Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    }
}

/// C `trapnote(trap, noprefix)`: the note of the squeaky board `trap`, "an F
/// sharp", in English.
// C: trap.c trapnote
pub(crate) fn trapnote(trap: &TrapRecord, noprefix: bool) -> String {
    const TNNAMES: [&str; 12] = [
        "C note", "D flat", "D note", "E flat", "E note", "F note", "F sharp", "G note", "G sharp",
        "A note", "B flat", "B note",
    ];
    let tn = TNNAMES[usize::from(tnote(trap).unwrap_or(0))];
    match noprefix {
        true => tn.to_string(),
        false => nethacked_i18n::grammar::an(tn),
    }
}

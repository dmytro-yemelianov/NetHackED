//! The traps of a new level (C mklev.c): their kinds, places and first victims.

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_types::{BranchId, Coord, ItemClass, TrapType};

use crate::events::GameEvent;
use crate::mkobj::species::TAINT_AGE;
use crate::mkobj::CorpstatFlags;
use crate::mon_types::MmFlags;
use crate::mtravel::is_pit;
use crate::trap::pits::is_hole;
use crate::world::SimulationWorld;

// hack.h:1430
pub(crate) const MKTRAP_SEEN: u32 = 0x1;
pub(crate) const MKTRAP_MAZEFLAG: u32 = 0x2;
pub(crate) const MKTRAP_NOSPIDERONWEB: u32 = 0x4;
pub(crate) const MKTRAP_NOVICTIM: u32 = 0x8;

/// C `TRAPNUM` (trap.h): one past the last trap type.
pub(crate) const TRAPNUM: u32 = 26;

/// Where `mktrap` puts its trap: at `tm`, or somewhere in the room `croom`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct MktrapWhere {
    pub(crate) croom: Option<usize>,
    pub(crate) tm: Option<Coord>,
    /// C's global `gl.launchplace`, which only a level file sets.
    pub(crate) launchplace: (i32, i32),
}

impl SimulationWorld {
    /// C `mktrap(num, mktrapflags, croom, tm)`: a trap of type `num`, or for 0
    /// of a random one, at `tm` or somewhere in room `croom`; on the first
    /// levels it may have killed somebody already.
    // C: mklev.c mktrap
    pub fn mktrap(
        &mut self,
        num: i32,
        mktrapflags: u32,
        croom: Option<usize>,
        tm: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) {
        let launchplace = (0, 0);
        let place = MktrapWhere {
            croom,
            tm,
            launchplace,
        };
        self.mktrap_from(num, mktrapflags, place, events);
    }

    /// [`Self::mktrap`] with C's `gl.launchplace`.
    // C: mklev.c mktrap
    pub(crate) fn mktrap_from(
        &mut self,
        num: i32,
        mktrapflags: u32,
        place: MktrapWhere,
        events: &mut Vec<GameEvent>,
    ) {
        let MktrapWhere { croom, tm, .. } = place;
        if tm.is_none() && croom.is_none() && mktrapflags & MKTRAP_MAZEFLAG == 0 {
            return; // C's paniclog("mktrap", "args ... are invalid")
        }
        // no traps in pools
        let wet = |c: Coord| self.is_pool(c) || self.level.get_tile(c).is_lava();
        if tm.is_some_and(wet) {
            return;
        }
        let mut kind = self.mktrap_kind(num, mktrapflags);
        if is_hole(kind) && !self.can_fall_thru() {
            kind = TrapType::RockFall;
        }
        let found = match tm {
            Some(tm) => Some(tm),
            None => self.mktrap_place(kind, mktrapflags, croom),
        };
        let Some(m) = found else { return };
        let made = self.maketrap_from(m, kind, place.launchplace, events);
        // it should be the type asked for, but be paranoid
        let made = if made { self.trap_at(m) } else { None };
        if made == Some(TrapType::Web) && mktrapflags & MKTRAP_NOSPIDERONWEB == 0 {
            let spider = self.species_index(Pm::GIANT_SPIDER);
            self.makemon(spider, Some(m), MmFlags::NONE, events);
        }
        if mktrapflags & MKTRAP_SEEN != 0 {
            if let Some(t) = self.level.traps.get_mut(&m) {
                t.tseen = true;
            }
        }
        // not modelled: u.ucamefrom, where a portal made by a level's own
        // script leads (M6c)
        if let Some(kind) = made {
            self.mktrap_has_victim(m, kind, mktrapflags);
        }
    }

    /// `mktrap`'s type of trap.
    // C: mklev.c mktrap
    fn mktrap_kind(&mut self, num: i32, mktrapflags: u32) -> TrapType {
        if let Some(kind) = TrapType::from_ttyp(num).filter(|_| num > 0) {
            return kind;
        }
        if self.is_rogue_level() {
            return self.traptype_roguelvl();
        }
        // bias the frequency of fire traps in Gehennom
        if self.inhell() && self.rn2(5) == 0 {
            return TrapType::Fire;
        }
        loop {
            if let Some(kind) = self.traptype_rnd(mktrapflags) {
                return kind;
            }
        }
    }

    /// `mktrap`'s free place in the room `croom` or in a maze; a pit or a hole not under a
    /// boulder.
    // C: mklev.c mktrap
    fn mktrap_place(
        &mut self,
        kind: TrapType,
        mktrapflags: u32,
        croom: Option<usize>,
    ) -> Option<Coord> {
        let maze = mktrapflags & MKTRAP_MAZEFLAG != 0;
        let room = match croom {
            Some(croom) => self.svr_room(croom).copied(),
            None => None,
        };
        let avoid_boulder = is_pit(kind) || is_hole(kind);
        for _ in 0..200 {
            let m = match maze {
                true => self.place_in_maze(),
                false => self.somexyspace(&room?)?,
            };
            let blocked = avoid_boulder && self.sobj_at(K::BOULDER, m);
            if !blocked && !self.occupied(m) {
                return Some(m);
            }
        }
        None
    }

    /// C `traptype_rnd(mktrapflags)`: a random type of trap, or none when that
    /// type does not belong here.
    // C: mklev.c traptype_rnd
    pub fn traptype_rnd(&mut self, mktrapflags: u32) -> Option<TrapType> {
        let lvl = self.level_difficulty_here();
        // a trapped door and a trapped chest are no `TrapType`: they come with
        // what they guard
        let kind = TrapType::from_ttyp(self.rnd(TRAPNUM - 1) as i32)?;
        let fits = match kind {
            // these can have a random location but can't be generated randomly
            TrapType::MagicPortal | TrapType::VibratingSquare => false,
            TrapType::RollingBoulder | TrapType::SleepingGas => lvl >= 2,
            TrapType::LevelTeleport => {
                // C single_level_branch
                let single = self.current_branch == BranchId::FortLudios;
                lvl >= 5 && !self.level.no_teleport && !single
            }
            TrapType::SpikedPit => lvl >= 5,
            TrapType::Landmine => lvl >= 6,
            TrapType::Web => lvl >= 7 || mktrapflags & MKTRAP_NOSPIDERONWEB != 0,
            TrapType::Statue | TrapType::Polymorph => lvl >= 8,
            TrapType::Fire => self.inhell(),
            TrapType::Teleport => !self.level.no_teleport,
            // make these much less often than other traps
            TrapType::Hole => self.rn2(7) == 0,
            _ => true,
        };
        fits.then_some(kind)
    }

    /// `mktrap`: on the shallowest levels the trap has often killed someone.
    // C: mklev.c mktrap
    fn mktrap_has_victim(&mut self, at: Coord, kind: TrapType, mktrapflags: u32) {
        if !self.in_mklev || mktrapflags & MKTRAP_NOVICTIM != 0 {
            return;
        }
        if self.level_difficulty_here() > self.rnd(4) as i32
            || matches!(kind, TrapType::SqueakyBoard | TrapType::Rust)
        {
            return;
        }
        // a rolling boulder trap without a boulder has no dead predecessor
        let t = &self.level.traps[&at];
        let idle = kind == TrapType::RollingBoulder && t.launch == Some(at);
        let deadly = kind.ttyp() < TrapType::Hole.ttyp() || kind == TrapType::Magic;
        if idle || is_pit(kind) || !deadly {
            return;
        }
        if kind == TrapType::Landmine {
            // it has exploded: an unconcealed pit, and nothing scattered
            let t = self.level.traps.get_mut(&at).expect("just made");
            t.trap_type = TrapType::Pit;
            t.tseen = true;
        }
        self.mktrap_victim(at);
    }

    /// C `mktrap_victim(ttmp)`: who died in the trap at `at`: what it shot,
    /// some cursed possessions, and a corpse too old to eat.
    // C: mklev.c mktrap_victim
    pub fn mktrap_victim(&mut self, at: Coord) {
        let kind = self.level.traps[&at].trap_type;
        let shot = match kind {
            TrapType::Arrow => Some(K::ARROW),
            TrapType::Dart => Some(K::DART),
            TrapType::RockFall => Some(K::ROCK),
            _ => None,
        };
        if let Some(otyp) = shot {
            let otmp = self.mksobj(otyp, true, false);
            if otyp == K::ARROW {
                self.arena.items[otmp].poisoned = false;
            }
            self.place_object(otmp, at);
        }
        loop {
            let poss_class = match self.rn2(4) {
                0 => ItemClass::Weapon,
                1 => ItemClass::Tool,
                2 => ItemClass::Food,
                _ => ItemClass::Gem,
            };
            let otmp = self.mkobj(Some(poss_class), false);
            self.curse(otmp);
            // a pit here is an exploded land mine: nothing fragile is left
            if kind == TrapType::Pit && self.breaktest(otmp) {
                self.dealloc_obj(otmp);
            } else {
                self.place_object(otmp, at);
            }
            if self.rn2(5) != 0 {
                break; // 20% chance of an additional item
            }
        }
        let victim = self.victim_species(kind, at);
        let init = CorpstatFlags { init: true, spe: 0 };
        let corpse = self.mkcorpstat(K::CORPSE, None, self.species_index(victim), Some(at), init);
        // died too long ago to safely eat
        self.arena.items[corpse].obj.age -= TAINT_AGE + 1;
    }

    /// `mktrap_victim`'s race of the dead; a gnome may leave a candle too.
    // C: mklev.c mktrap_victim
    fn victim_species(&mut self, kind: TrapType, at: Coord) -> Pm {
        let victim = match self.rn2(15) {
            // elven adventurers get sleep resistance early
            0 => {
                let lvl = self.level_difficulty_here();
                let gassed = kind == TrapType::SleepingGas && !(lvl <= 2 && self.rn2(2) != 0);
                if gassed {
                    Pm::HUMAN
                } else {
                    Pm::ELF
                }
            }
            1 | 2 => Pm::DWARF,
            3..=5 => Pm::ORC,
            6..=9 => {
                if self.rn2(10) == 0 {
                    self.victims_candle(at);
                }
                Pm::GNOME
            }
            _ => Pm::HUMAN,
        };
        // usually a fake player monster, always human
        if victim == Pm::HUMAN && self.rn2(25) != 0 {
            let roles = (Pm::WIZARD.0 - Pm::ARCHEOLOGIST.0) as u32;
            return Pm(self.rn1(roles, i32::from(Pm::ARCHEOLOGIST.0)) as _);
        }
        victim
    }

    // C: mklev.c mktrap_victim
    fn victims_candle(&mut self, at: Coord) {
        let otyp = match self.rn2(4) {
            0 => K::WAX_CANDLE,
            _ => K::TALLOW_CANDLE,
        };
        let otmp = self.mksobj(otyp, true, false);
        self.arena.items[otmp].quantity = 1;
        self.set_own_weight(otmp);
        self.curse(otmp);
        self.place_object(otmp, at);
        if !self.level.lit_at(at) {
            // not modelled: the candle that burns down (begin_burn's timer, M7)
            self.arena.items[otmp].obj.lamplit = true;
        }
    }
}

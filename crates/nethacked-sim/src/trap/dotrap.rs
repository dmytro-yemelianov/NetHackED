//! What a trap does when walked into (C trap.c `dotrap`, `mintrap`,
//! `trapeffect_selector`, `steedintrap`), card T1.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{is_clinger, is_floater, is_flyer, metallivorous, mindless};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, TrapType};

use super::hit::TrapHit;
use super::make::undestroyable_trap;
use super::pits::is_hole;
use crate::events::GameEvent;
use crate::memory::trapname;
use crate::mon_types::MTrap;
use crate::mtrap::mintrapflags::{
    FAILEDUNTRAP, FORCEBUNGLE, FORCETRAP, HURTLING, TOOKPLUNGE, VIASITTING,
};
use crate::mtravel::is_pit;
use crate::steed::Dismount;
use crate::world::{say, SimulationWorld};

/// The result of a `trapeffect_*` that returns C's number (hack.h
/// `Trap_Effect_Finished`..`Trap_Moved_Mon`).
pub(super) fn mtrap_of(result: i32) -> MTrap {
    match result {
        1 => MTrap::Caught,
        2 => MTrap::Killed,
        3 => MTrap::Moved,
        _ => MTrap::NotCaught,
    }
}

impl SimulationWorld {
    /// C `check_in_air(mtmp, trflags)`: `who` is over the trap, not on it.
    // C: trap.c check_in_air
    fn check_in_air(&self, who: ActorId, trflags: u32) -> bool {
        let plunged = trflags & (TOOKPLUNGE | VIASITTING) != 0;
        let (floats, flies) = match who == self.player_id {
            true => (self.levitation(), self.flying()),
            false => {
                let ptr = self.mdat(who);
                (ptr.is_some_and(is_floater), ptr.is_some_and(is_flyer))
            }
        };
        trflags & HURTLING != 0 || floats || (flies && !plunged)
    }

    /// C `trapeffect_selector(mtmp, trap, trflags)`: the effect of the trap at
    /// `trap` on `mon`, the hero's `player_id` for her.
    // C: trap.c trapeffect_selector
    fn trapeffect_selector(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        use TrapType as T;
        let Some(ttyp) = self.trap_at(trap) else {
            return MTrap::NotCaught;
        };
        mtrap_of(match ttyp {
            T::Arrow => return self.trapeffect_arrow_trap(mon, trap, events),
            T::Dart => return self.trapeffect_dart_trap(mon, trap, events),
            T::RockFall => return self.trapeffect_rocktrap(mon, trap, events),
            T::SqueakyBoard => return self.trapeffect_sqky_board(mon, trap, trflags, events),
            T::BearTrap => return self.trapeffect_bear_trap(mon, trap, trflags, events),
            T::SleepingGas => return self.trapeffect_slp_gas_trap(mon, trap, events),
            T::Rust => return self.trapeffect_rust_trap(mon, trap, events),
            T::Fire => return self.trapeffect_fire_trap(mon, trap, events),
            T::Magic => return self.trapeffect_magic_trap(mon, trap, events),
            T::AntiMagic => return self.trapeffect_anti_magic(mon, trap, events),
            T::Polymorph => return self.trapeffect_poly_trap(mon, trap, trflags, events),
            T::Pit | T::SpikedPit => self.trapeffect_pit(mon, trap, trflags, events),
            T::Hole | T::TrapDoor => self.trapeffect_hole(mon, trap, trflags, events),
            T::LevelTeleport => self.trapeffect_level_telep(mon, trap, trflags, events),
            T::MagicPortal => self.trapeffect_magic_portal(mon, trap, trflags, events),
            T::Teleport => self.trapeffect_telep_trap(mon, trap, trflags, events),
            T::Web => self.trapeffect_web(mon, trap, trflags, events),
            T::Statue => self.trapeffect_statue_trap(mon, trap, trflags, events),
            T::Landmine => self.trapeffect_landmine(mon, trap, trflags, events),
            T::RollingBoulder => self.trapeffect_rolling_boulder_trap(mon, trap, trflags, events),
            T::VibratingSquare => self.trapeffect_vibrating_square(mon, trap, trflags, events),
        })
    }

    /// C `fixed_tele_trap(t)` (trap.h:125): a teleportation trap that leads to a fixed place.
    pub(crate) fn fixed_tele_trap(&self, trap: Coord) -> bool {
        let t = self.level.traps.get(&trap);
        t.is_some_and(|t| t.trap_type == TrapType::Teleport && t.launch.is_some())
    }

    /// C `dotrap(trap, trflags)`: the hero is on the trap at `trap`.
    // C: trap.c dotrap
    pub(crate) fn dotrap(&mut self, trap: Coord, trflags: u32, events: &mut Vec<GameEvent>) {
        let Some(t) = self.level.traps.get(&trap) else {
            return;
        };
        let (ttype, by_you, already_seen) = (t.trap_type, t.madeby_u, t.tseen);
        let fixed = self.fixed_tele_trap(trap);
        let trflags = trflags | if fixed { FORCETRAP } else { 0 };
        let forcetrap = trflags & (FORCETRAP | FAILEDUNTRAP) != 0;
        self.nomul();
        // KMH -- You can't escape the Sokoban level traps
        if self.sokoban_rules() && (is_pit(ttype) || is_hole(ttype)) {
            // The "air currents" message is still appropriate -- even when the
            // hero isn't flying or levitating -- because it conveys the reason
            // why the player cannot escape the trap
            let line = Messages::air_currents_pull_into(by_you, trapname(ttype), self.locale);
            say(events, &line);
        } else if !forcetrap {
            let owner = (by_you, ttype == TrapType::Arrow);
            if ttype.floor_trigger() && self.check_in_air(self.player_id, trflags) {
                if already_seen {
                    let verb = self.u_locomotion("step");
                    let line = Messages::go_over_trap(&verb, owner, trapname(ttype), self.locale);
                    say(events, &line);
                }
                return;
            }
            if already_seen && self.escapes_trap(trap, ttype, trflags) {
                let line = Messages::escape_trap(owner, trapname(ttype), self.locale);
                say(events, &line);
                return;
            }
        }
        if let Some(steed) = self.hero.mount.as_ref().map(|m| m.steed_id) {
            self.mon_learns_traps(steed, ttype);
        }
        self.mons_see_trap(trap, ttype);
        self.trapeffect_selector(self.player_id, trap, trflags, events);
    }

    /// Whether the hero escapes a trap she knows, one time in five.
    // C: trap.c dotrap
    fn escapes_trap(&mut self, trap: Coord, ttype: TrapType, trflags: u32) -> bool {
        let u0 = self.plight.u0();
        let way = (
            (trap.x as i32 - u0.x as i32).signum(),
            (trap.y as i32 - u0.y as i32).signum(),
        );
        let bound = self.fumbling()
            || undestroyable_trap(ttype)
            || ttype == TrapType::AntiMagic
            || trflags & (FORCEBUNGLE | TOOKPLUNGE) != 0
            || self.conjoined_pits(trap, u0, true)
            || self.adj_nonconjoined_pit(trap, way);
        !bound
            && (self.rn2(5) == 0 || (is_pit(ttype) && self.youmonst_data().is_some_and(is_clinger)))
    }

    /// C `mintrap(mtmp, mintrapflags)`: `mon` is on its square's trap, if
    /// there is one; `mintrapflags` are [`crate::mtrap::mintrapflags`].
    // C: trap.c mintrap
    pub fn mintrap(
        &mut self,
        mon: ActorId,
        mintrapflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> MTrap {
        let at = self.arena.actors[mon].coord;
        let Some(tt) = self.trap_at(at) else {
            self.arena.actors[mon].mon.mtrapped = false; // perhaps teleported?
            return MTrap::NotCaught;
        };
        if self.arena.actors[mon].mon.mtrapped {
            // is currently in the trap
            self.mon_struggles(mon, tt, events);
            return self.mtrap_result(mon, false);
        }
        let fixed = self.fixed_tele_trap(at);
        let mintrapflags = mintrapflags | if fixed { FORCETRAP } else { 0 };
        if self.mon_escapes_trap(mon, tt, mintrapflags) {
            return MTrap::NotCaught;
        }
        self.mon_learns_traps(mon, tt);
        self.mons_see_trap(at, tt);
        // Monster is aggravated by being trapped by you. Recognizing who made
        // the trap isn't completely unreasonable; everybody has their own
        // style.
        if self.trap_madeby_u(at) && self.rnl(5) != 0 {
            self.setmangry(mon, false, events);
        }
        let result = self.trapeffect_selector(mon, at, mintrapflags, events);
        // mtmp can't stay hiding under an object if trapped in non-pit
        if !self.deadmonster(mon) && self.arena.actors[mon].mon.mtrapped {
            let alreadyspotted = self.canspotmon(&self.arena.actors[mon]);
            self.maybe_unhide_at(self.arena.actors[mon].coord, events);
            if !alreadyspotted && self.canseemon(&self.arena.actors[mon]) {
                let who = self.monster_view(mon);
                say(events, &Messages::trapped_mon_appears(&who, self.locale));
            }
        }
        result
    }

    /// Whether `mon` passes the trap of type `tt` on its square by.
    // C: trap.c mintrap
    fn mon_escapes_trap(&mut self, mon: ActorId, tt: TrapType, flags: u32) -> bool {
        let at = self.arena.actors[mon].coord;
        // monster has seen such a trap before
        let already_seen = self.mon_knows_traps(mon, tt.ttyp())
            || (tt == TrapType::Hole && !self.mdat(mon).is_some_and(mindless));
        // the steed: true when called from dotrap, inescapable is not an option
        let sokoban = self.sokoban_rules() && (is_pit(tt) || is_hole(tt));
        if self.is_usteed(mon) || (sokoban && !self.trap_madeby_u(at)) || flags & FORCETRAP != 0 {
            return false;
        }
        (tt.floor_trigger() && self.check_in_air(mon, flags))
            || (already_seen && self.rn2(4) != 0 && flags & FORCEBUNGLE == 0)
    }

    /// `mon` is held by the trap of type `tt`: it may get out, or eat it.
    // C: trap.c mintrap
    fn mon_struggles(&mut self, mon: ActorId, tt: TrapType, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[mon].coord;
        let sees = self.canseemon(&self.arena.actors[mon]);
        let obvious =
            is_pit(tt) || matches!(tt, TrapType::BearTrap | TrapType::Hole | TrapType::Web);
        let tseen = self.level.traps.get(&at).is_some_and(|t| t.tseen);
        if !tseen && self.cansee(at) && sees && obvious {
            // If you come upon an obviously trapped monster, then you must be
            // able to see the trap it's in too.
            self.seetrap(at);
        }
        let easily = self.m_easy_escape_pit(mon);
        if self.rn2(40) == 0 || (is_pit(tt) && easily) {
            if self.sobj_at(K::BOULDER, at) && is_pit(tt) {
                if self.rn2(2) == 0 {
                    self.arena.actors[mon].mon.mtrapped = false;
                    self.mon_says(mon, Messages::mon_pulls_free, events);
                    self.fill_pit(at, events);
                }
                return;
            }
            if is_pit(tt) {
                let line = |v: &_, l| Messages::mon_climbs_out_of_pit(v, easily, l);
                self.mon_says(mon, line, events);
            } else if matches!(tt, TrapType::BearTrap | TrapType::Web) {
                let line = |v: &_, l| Messages::mon_pulls_free_of(v, trapname(tt), l);
                self.mon_says(mon, line, events);
            }
            self.arena.actors[mon].mon.mtrapped = false;
        } else if self.mdat(mon).is_some_and(metallivorous) {
            self.mon_eats_its_trap(mon, tt, events);
        }
    }

    /// A metallivore eats the bear trap, or the spikes of the pit, that holds
    /// it.
    // C: trap.c mintrap
    fn mon_eats_its_trap(&mut self, mon: ActorId, tt: TrapType, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[mon].coord;
        let spikes = match tt {
            TrapType::BearTrap => false,
            TrapType::SpikedPit => true,
            _ => return,
        };
        let line = |v: &_, l| Messages::mon_eats_trap(v, spikes, l);
        self.mon_says(mon, line, events);
        if !spikes {
            self.deltrap(at, events);
            self.arena.actors[mon].mon.mtrapped = false;
        } else if let Some(t) = self.level.traps.get_mut(&at) {
            t.trap_type = TrapType::Pit;
        }
        self.arena.actors[mon].mon.meating = 5;
    }

    /// The line of what a monster in a trap does, when it is seen.
    fn mon_says(
        &self,
        mon: ActorId,
        line: impl Fn(&nethacked_i18n::monnam::MonsterView, nethacked_types::Locale) -> String,
        events: &mut Vec<GameEvent>,
    ) {
        if self.canseemon(&self.arena.actors[mon]) {
            say(events, &line(&self.monster_view(mon), self.locale));
        }
    }

    /// C `steedintrap(trap, otmp)`: the trap the hero rides into gets her
    /// steed: 0 when it does not, 1, or 2 (`Trap_Killed_Mon`).
    // C: trap.c steedintrap
    pub(crate) fn steedintrap(
        &mut self,
        trap: Coord,
        obj: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id);
        let (Some(steed), Some(tt)) = (steed, self.trap_at(trap)) else {
            return 0;
        };
        self.arena.actors[steed].coord = self.hero_coord();
        let mut hit = TrapHit::default();
        match tt {
            TrapType::Arrow => hit.tlev = 8,
            TrapType::Dart => hit.tlev = 7,
            TrapType::SleepingGas => {
                if self.gas_puts_to_sleep(steed, events) {
                    // no in_sight check here; you can feel it even if blind
                    let who = self.monster_view(steed);
                    say(events, &Messages::mon_suddenly_asleep(&who, self.locale));
                }
                return 1;
            }
            TrapType::Landmine => hit.d_override = self.rnd(16) as i32,
            TrapType::Pit | TrapType::SpikedPit if self.deadmonster(steed) => {
                return self.steed_dies_in_trap(events);
            }
            TrapType::Pit => hit.d_override = self.rnd(6) as i32,
            TrapType::SpikedPit => hit.d_override = self.rnd(10) as i32,
            TrapType::Polymorph => {
                if !self.resists_magm(steed) {
                    // newcham() will probably end up calling poly_steed()
                    self.polymorph_trap_changes(steed, events);
                }
                return 1;
            }
            _ => return 0,
        }
        if self.thitm(steed, obj, hit, events) {
            return self.steed_dies_in_trap(events);
        }
        1
    }

    /// `Trap_Killed_Mon` of `steedintrap`.
    // C: trap.c steedintrap
    fn steed_dies_in_trap(&mut self, events: &mut Vec<GameEvent>) -> i32 {
        self.dismount_steed(Dismount::Poly, events);
        2
    }
}

//! The traps that teleport monsters (C teleport.c `mtele_trap`,
//! `mlevel_tele_trap`).

use nethacked_arena::ActorId;
use nethacked_data::generation::is_home_elemental;
use nethacked_data::mondata::{control_teleport, is_dlord, is_dprince};
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{LeashLine, Messages, MonLeavesBy};
use nethacked_types::{BranchId, Coord, TrapType};

use super::goto::branch_of;
use crate::carry_over::migr;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::mtravel::RLOC_MSG;
use crate::trap::effects::{TRAP_EFFECT_FINISHED, TRAP_MOVED_MON};
use crate::trap::pits::is_hole;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `m_blocks_teleporting(mtmp)`: a demon lord or prince, whose court
    /// keeps others from teleporting.
    // C: teleport.c m_blocks_teleporting
    pub(crate) fn m_blocks_teleporting(&self, mon: ActorId) -> bool {
        self.mdat(mon).is_some_and(|d| is_dlord(d) || is_dprince(d))
    }

    /// C `teleport_pet(mtmp, force_it)`: whether `mon` may be teleported; the
    /// steed may not.
    // C: teleport.c teleport_pet
    pub(crate) fn teleport_pet(
        &mut self,
        mon: ActorId,
        force_it: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.is_usteed(mon) {
            return false;
        }
        if !self.arena.actors[mon].mon.mleashed {
            return true;
        }
        if let Some(otmp) = self.get_mleash(mon) {
            if self.is_cursed(otmp) && !force_it {
                self.yelp(mon, events);
                return false;
            }
            self.leash_says(LeashLine::GoesSlack, events);
        }
        self.m_unleash(mon, false, events);
        true
    }

    /// C `mvault_tele(mtmp)`: into the vault, or anywhere.
    // C: teleport.c mvault_tele
    fn mvault_tele(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if let Some(c) = self.vault_spot() {
            if self.goodpos_mon(c, mon, MmFlags::NONE) {
                self.rloc_to(mon, c, events);
                return;
            }
        }
        self.rloc(mon, 0, events);
    }

    /// C `mtele_trap(mtmp, trap, in_sight)`: the teleportation trap at
    /// `trap` sends `mon` away.
    // C: teleport.c mtele_trap
    pub(crate) fn mtele_trap(
        &mut self,
        mon: ActorId,
        trap: Coord,
        in_sight: i32,
        events: &mut Vec<GameEvent>,
    ) {
        // no feedback here: a monster stepping on a trap and not teleporting
        // from it isn't visible
        if self.noteleport_level(mon) || !self.teleport_pet(mon, false, events) {
            return;
        }
        // the name with pre-movement visibility
        let monname = monnam_cap(&self.monster_view(mon), self.locale);
        let at = self.level.traps.get(&trap).map(|t| (t.once, t.launch));
        let (once, teledest) = at.unwrap_or_default();
        if once {
            // the trap stays, or the monster would be stuck in the vault
            self.mvault_tele(mon, events);
        } else if let Some(dest) = teledest {
            if self.mon_at(dest).is_none() && self.hero_coord() != dest {
                self.rloc_to_core(mon, dest, RLOC_MSG, events);
            }
        } else {
            self.rloc(mon, 0, events);
        }
        if in_sight != 0 {
            let line = if self.canseemon(&self.arena.actors[mon]) {
                Messages::trap_disoriented(&monname, self.locale)
            } else {
                Messages::suddenly_disappears(&monname, self.locale)
            };
            say(events, &line);
            self.seetrap(trap);
        }
    }

    /// C `mlevel_tele_trap(mtmp, trap, force_it, in_sight)`: `mon` goes to
    /// another level by a hole, a trap door, a portal or a level teleporter,
    /// or (`trap` is `None`) is forced off this one. Returns C's
    /// `Trap_Moved_Mon` or `Trap_Effect_Finished`.
    // C: teleport.c mlevel_tele_trap
    pub(crate) fn mlevel_tele_trap(
        &mut self,
        mon: ActorId,
        trap: Option<Coord>,
        force_it: bool,
        in_sight: i32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let tt = trap.and_then(|t| self.level.traps.get(&t).map(|r| r.trap_type));
        let stuck = self.plight.ustuck == Some(mon); // probably a vortex
        if stuck || !self.teleport_pet(mon, force_it, events) {
            return TRAP_EFFECT_FINISHED;
        }
        let sees = in_sight != 0;
        let to = match (tt, trap) {
            (Some(t), Some(at)) if is_hole(t) => self.mlevel_by_hole(mon, at, sees, events),
            (Some(TrapType::MagicPortal), Some(at)) => self.mlevel_by_portal(mon, at, sees, events),
            (Some(TrapType::LevelTeleport) | None, _) => {
                self.mlevel_by_teleporter(mon, tt.is_none(), sees, events)
            }
            _ => None, // impossible()
        };
        let Some(to) = to else {
            return TRAP_EFFECT_FINISHED;
        };
        if sees {
            let by = match tt {
                Some(TrapType::Hole) => MonLeavesBy::Hole,
                Some(TrapType::TrapDoor) => MonLeavesBy::TrapDoor,
                _ => MonLeavesBy::Other,
            };
            let view = self.monster_view(mon);
            say(events, &Messages::suddenly_leaves(&view, by, self.locale));
            if let Some(at) = trap {
                self.seetrap(at);
            }
        }
        let xport = matches!(tt, Some(TrapType::LevelTeleport | TrapType::MagicPortal));
        if xport && !self.mdat(mon).is_some_and(control_teleport) {
            self.arena.actors[mon].mon.mconf = true;
        }
        let typ = match tt {
            Some(TrapType::MagicPortal) => migr::PORTAL,
            _ => migr::RANDOM,
        };
        self.migrate_to_level(mon, to, (typ as i16, None), events);
        TRAP_MOVED_MON
    }

    /// The level below a hole or a trap door.
    // C: teleport.c mlevel_tele_trap
    fn mlevel_by_hole(
        &mut self,
        mon: ActorId,
        at: Coord,
        in_sight: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<(BranchId, usize)> {
        let trap = self.level.traps.get(&at)?;
        let (hole, tseen, dst) = (trap.trap_type == TrapType::Hole, trap.tseen, trap.dst);
        if self.Is_stronghold() {
            return Some(self.valley_level());
        }
        if self.is_botlevel() {
            if in_sight && tseen {
                let view = self.monster_view(mon);
                say(events, &Messages::avoids_the_hole(&view, hole, self.locale));
            }
            return None;
        }
        let (b, l) = dst.map_or((self.current_branch, self.depth + 1), |d| {
            (branch_of(d.0), d.1.max(1) as usize)
        });
        Some((b, self.clamp_hole_destination((b, l))))
    }

    /// The level behind a magic portal; the endgame's lets few through.
    // C: teleport.c mlevel_tele_trap
    fn mlevel_by_portal(
        &mut self,
        mon: ActorId,
        at: Coord,
        in_sight: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<(BranchId, usize)> {
        let mdat = self.mdat(mon).cloned();
        let plane = self.monster_spawn_context().endgame_plane;
        let home = mdat.as_ref().is_some_and(|d| is_home_elemental(d, plane));
        if self.in_endgame() && (self.mon_has_amulet(mon) || home || self.rn2(7) != 0) {
            // S_ELEMENTAL
            if in_sight && mdat.is_some_and(|d| d.glyph != 'E') {
                let view = self.monster_view(mon);
                say(events, &Messages::seems_to_shimmer(&view, self.locale));
                self.seetrap(at);
            }
            return None;
        }
        let dst = self.level.traps.get(&at)?.dst?;
        Some((branch_of(dst.0), dst.1.max(1) as usize))
    }

    /// A random level, or for one `forced` off this level the level itself,
    /// to which it tries to return.
    // C: teleport.c mlevel_tele_trap
    fn mlevel_by_teleporter(
        &mut self,
        mon: ActorId,
        forced: bool,
        in_sight: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<(BranchId, usize)> {
        let view = self.monster_view(mon);
        let (loc, nowhere) = (self.locale, Coord::new_unchecked(0, 0));
        // onscary(0, 0) is true for the Wizard, Riders, lawful minions,
        // Angels, a shopkeeper or priest inside his own special room
        if self.mon_has_amulet(mon) || self.in_endgame() || (forced && self.onscary(nowhere, mon)) {
            if in_sight {
                say(events, &Messages::muse_seems_disoriented(&view, true, loc));
            }
            return None;
        }
        if forced {
            return Some((self.current_branch, self.depth));
        }
        let nlev = self.random_teleport_level();
        if nlev == self.cur_depth() {
            if in_sight {
                say(events, &Messages::shudders_for_a_moment(&view, loc));
            }
            return None;
        }
        Some(self.get_level(nlev))
    }
}

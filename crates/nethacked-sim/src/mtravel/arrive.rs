//! A monster comes to the level, or next to the hero (V1; C dog.c
//! `losedogs`, `mon_arrive`, mon.c `mnexto`, `maybe_mnexto`, `mnearto`).

use std::collections::HashMap;
use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation, ItemRecord, MCoord};
use nethacked_types::{BranchId, Coord, COLNO, ROWNO};

use super::levels::off_map;
use super::{migr, Arrival, MON_LIMBO, MON_MIGRATING, MON_OFFMAP, MON_STILL_ARRIVING};
use super::{RLOC_NOMSG, STRAT_ARRIVE};
use crate::carry_over;
use crate::dig::DF_ALL;
use crate::dungeon::d_level;
use crate::events::GameEvent;
use crate::mon_types::{MigratingMon, MmFlags};
use crate::monmove::flags::nodiag;
use crate::world::SimulationWorld;
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_types::TrapType;

impl SimulationWorld {
    /// C `losedogs()` (dog.c:304), in C's order: those kept on
    /// `migrating_mons` that never left this level, the hero's companions
    /// (`mydogs`, as `keepdogs` gave them), the others bound for this level;
    /// those that find no room wait in limbo to come back.
    // C: dog.c losedogs
    pub fn losedogs(&mut self, mydogs: Vec<ActorId>, events: &mut Vec<GameEvent>) {
        if self.kops_dismissed(&mydogs) {
            self.make_happy_shoppers(true, events);
        }
        self.migrants_leave();
        let mut failed = Vec::new();
        self.arrive_migrants(true, &mut failed, events);
        for mon in mydogs {
            self.mon_arrive(mon, Arrival::WithYou, events);
        }
        self.arrive_migrants(false, &mut failed, events);
        // C's `failed_arrivals` is a stack: the last to fail goes first
        for mon in failed.into_iter().rev() {
            self.m_into_limbo(mon, events);
        }
        self.migrants_leave();
    }

    /// Whether a shopkeeper who comes back to this level, paid off elsewhere,
    /// dismisses his Kops: not while one who is not pacified comes too.
    // C: dog.c losedogs
    fn kops_dismissed(&mut self, mydogs: &[ActorId]) -> bool {
        let here = (self.current_branch, self.depth);
        let (mut dismiss, mut hostile) = (false, false);
        // check for returning shk(s)
        for m in self.migrating.iter_mut().filter(|m| (m.mux, m.muy) == here) {
            let peaceful = m.actor.is_peaceful;
            if let Some(eshk) = m
                .actor
                .mon
                .eshk
                .as_deref_mut()
                .filter(|_| m.actor.mon.isshk)
            {
                if std::mem::take(&mut eshk.dismiss_kops) {
                    dismiss = true;
                } else if !peaceful {
                    // an unpacified shk is returning; don't dismiss kops even
                    // if another pacified one is willing to do so
                    hostile = true;
                }
            }
        }
        // hostile shk might accompany hero
        hostile |= mydogs.iter().any(|&mon| {
            let m = &self.arena.actors[mon];
            m.mon.isshk && !m.is_peaceful
        });
        dismiss && !hostile
    }

    /// The migrants of this level whose code is (`exact`) or is not
    /// `MIGR_EXACT_XY` arrive, in the order of `migrating_mons` (newest first).
    // C: dog.c losedogs
    fn arrive_migrants(
        &mut self,
        exact: bool,
        failed: &mut Vec<ActorId>,
        events: &mut Vec<GameEvent>,
    ) {
        let here = (self.current_branch, self.depth);
        let mut i = 0;
        while i < self.migrating.len() {
            let m = &self.migrating[i];
            if (m.mux, m.muy) != here || (m.mtrack0.x == migr::EXACT_XY) != exact {
                i += 1;
                continue;
            }
            let mm = self.migrating.remove(i);
            let from = mm.mtrack2;
            let mon = self.put_back(mm);
            let when = if exact {
                Arrival::BeforeYou
            } else {
                Arrival::AfterYou
            };
            if !self.mon_arrive_from(mon, when, Some(from), events) {
                failed.push(mon);
            }
        }
    }

    /// A monster of `migrating_mons` is in the arena again, with its pack,
    /// off the map; the codes of where it arrives are in its `mtrack[0]` and
    /// `mtrack[1]`, as C has them when `mon_arrive` reads them.
    pub fn put_back(&mut self, mm: MigratingMon) -> ActorId {
        let mut actor = mm.actor;
        (actor.mon.mtrack[0], actor.mon.mtrack[1]) = (mm.mtrack0, mm.mtrack1);
        actor.mon.mw = None;
        let mon = self.arena.spawn_actor(actor);
        self.gets_back_its_pack(mon, mm.pack);
        mon
    }

    /// `pack`, which left the arena with `mon`, is in it again and `mon` carries it.
    pub(super) fn gets_back_its_pack(&mut self, mon: ActorId, mut pack: Vec<(ItemId, ItemRecord)>) {
        pack.sort_by_key(|(_, it)| it.link);
        let mut ids = HashMap::new();
        let mut spawned = Vec::new();
        for (old, item) in pack {
            let new = self.arena.spawn_item(item);
            ids.insert(old, new);
            spawned.push(new);
        }
        for new in spawned {
            let item = &mut self.arena.items[new];
            item.location = match item.location.clone() {
                ItemLocation::InContainer(old) => ItemLocation::InContainer(ids[&old]),
                _ => ItemLocation::CarriedBy(mon),
            };
        }
        self.restore_wielded_by_monsters(std::iter::once(mon));
    }

    /// C `mon_arrive(mtmp, when)` for one that comes with the hero or for
    /// the Wizard: see [`Self::mon_arrive_from`].
    // C: dog.c mon_arrive
    pub fn mon_arrive(&mut self, mon: ActorId, when: Arrival, events: &mut Vec<GameEvent>) -> bool {
        self.mon_arrive_from(mon, when, None, events)
    }

    /// C `mon_arrive(mtmp, when)` (dog.c:420): `mon`, off the map, is now
    /// the newest of `fmon` and comes to the level. A companion stands on the
    /// hero's square when it is free and `rn2(10)`, `rn2(5)` or `rn2(2)` (tame,
    /// peaceful, hostile) gives 0, else beside her; the steed stays off the
    /// map. Another catches up with the time it was away and comes by its
    /// code (`from`: the level it left, C `mtrack[2]`). False when it found
    /// no room; the Wizard then waits in limbo.
    // C: dog.c mon_arrive
    pub fn mon_arrive_from(
        &mut self,
        mon: ActorId,
        when: Arrival,
        from: Option<(BranchId, usize)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.arrives_newest(mon);
        self.set_residency(mon, false); // a shopkeeper's
        self.worm_arrives(mon);
        let hero = self.hero_coord();
        let m = &mut self.arena.actors[mon];
        m.mon.mstate |= MON_STILL_ARRIVING;
        m.mon.mstrategy |= STRAT_ARRIVE;
        m.mon.mstate &= !(MON_MIGRATING | MON_LIMBO);
        (m.mon.mux, m.mon.muy) = (hero.x as i16, hero.y as i16);
        let [code, locale, ..] = m.mon.mtrack;
        self.mon_track_clear(mon);
        // in case Protection_from_shape_changers is different now from when
        // it went onto the migrating monsters list
        self.restore_cham(mon, events);
        if self.is_usteed(mon) {
            self.arena.actors[mon].coord = hero;
            return true;
        }
        if when == Arrival::WithYou {
            self.with_you(mon, events);
            // one with no room went to limbo (`deal_with_overcrowding`)
            if let Some(m) = self.arena.actors.get_mut(mon) {
                m.mon.mstate &= !MON_STILL_ARRIVING;
            }
            return true;
        }
        let xyloc = if when == Arrival::WizArrive {
            migr::WITH_HERO
        } else {
            code.x
        };
        let placed = self.arrive_by_code(mon, (xyloc, code.y), locale, from, events);
        // C's `relmon` of one with no room onto `failed_arrivals` is the
        // caller's list (`losedogs`)
        if !placed && when == Arrival::WizArrive {
            // not being called by losedogs(), which deals with the others
            self.m_into_limbo(mon, events);
            self.migrants_leave();
            if let Some(mm) = self.migrating.first_mut() {
                mm.actor.mon.mstate &= !MON_STILL_ARRIVING;
            }
            return false;
        }
        self.arena.actors[mon].mon.mstate &= !MON_STILL_ARRIVING;
        placed
    }

    /// C `mtmp->nmon = fmon; fmon = mtmp`: `mon` walks first.
    pub(crate) fn arrives_newest(&mut self, mon: ActorId) {
        let others = self.arena.actors.iter().filter(|(id, _)| *id != mon);
        let newest = others.map(|(_, a)| a.mon.birth).max().unwrap_or(0);
        self.arena.actors[mon].mon.birth = newest + 1;
    }

    /// `mon_arrive` for a companion of the hero (dog.c:468).
    // C: dog.c mon_arrive
    fn with_you(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let hero = self.hero_coord();
        let m = &self.arena.actors[mon];
        let bound = if m.tameness > 0 {
            10
        } else if m.is_peaceful {
            5
        } else {
            2
        };
        if self.mon_at(hero).is_none() && self.rn2(bound) == 0 {
            self.rloc_to(mon, hero, events);
        } else {
            self.mnexto(mon, RLOC_NOMSG, events);
        }
    }

    /// `mon_arrive` for a monster that arrives by its code (dog.c:483): the
    /// time away, then the place near which it may wander up to eight squares.
    // C: dog.c mon_arrive
    fn arrive_by_code(
        &mut self,
        mon: ActorId,
        (xyloc, xyflags): (i16, i16),
        locale: MCoord,
        from: Option<(BranchId, usize)>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let moves = self.scheduler.turn as i64;
        let mlstmv = self.arena.actors[mon].mon.mlstmv;
        let mut wander = 0;
        if mlstmv < moves - 1 {
            let nmv = moves - 1 - mlstmv;
            self.mon_catchup_elapsed_time(mon, nmv);
            wander = nmv.min(8) as i32;
        }
        let (mut x, mut y) = (i32::from(locale.x), i32::from(locale.y));
        let hero = self.hero_coord();
        let fromdlev = from.map(d_level);
        let stairs = |isladder| {
            let stway = self.stairway_find_from(fromdlev?, isladder)?;
            Some((i32::from(stway.sx), i32::from(stway.sy)))
        };
        match xyloc {
            migr::APPROX_XY => {}
            migr::EXACT_XY => wander = 0,
            migr::WITH_HERO => (x, y) = (hero.x as i32, hero.y as i32),
            migr::STAIRS_UP | migr::STAIRS_DOWN => (x, y) = stairs(false).unwrap_or((x, y)),
            migr::LADDER_UP | migr::LADDER_DOWN => (x, y) = stairs(true).unwrap_or((x, y)),
            migr::SSTAIRS => {
                let stway = fromdlev.and_then(|from| self.stairway_find(from));
                (x, y) = stway.map_or((x, y), |s| (s.sx.into(), s.sy.into()));
            }
            migr::PORTAL => (x, y) = self.portal_mark(),
            _ => (x, y) = (0, 0),
        }
        let leftovers =
            self.arena.actors[mon].mon.migflags & i64::from(carry_over::migr::LEFTOVERS) != 0;
        if leftovers && !self.carry.migrating_objs.is_empty() {
            // Pick up the rest of the MIGR_TO_SPECIES objects
            self.deliver_obj_to_mon(mon, 0, DF_ALL);
        }
        if x != 0 && wander != 0 {
            (x, y) = self.wander_from((x, y), wander);
        }
        self.arena.actors[mon].coord = Coord::new_unchecked(0, xyflags.max(0) as usize);
        if x != 0 {
            let c = Coord::new_unchecked(x as usize, y as usize);
            self.mnearto(mon, c, false, RLOC_NOMSG, events) != 0
        } else {
            self.rloc(mon, RLOC_NOMSG, events)
        }
    }

    /// dog.c:543: where a migrant by a portal comes: the level's portal; the endgame has none.
    // C: dog.c mon_arrive
    fn portal_mark(&mut self) -> (i32, i32) {
        if self.in_endgame() {
            let Some(updest) = self.level.updest else {
                return (0, 0);
            };
            let area = updest.area;
            let (lx, ly) = (area.x1 as i32, area.y1 as i32);
            let x = self.rn1((area.x2 - area.x1 + 1) as u32, lx);
            return (x, self.rn1((area.y2 - area.y1 + 1) as u32, ly));
        }
        // find the arrival portal
        let mut traps = self.level.traps.iter();
        let portal = traps.find(|t| t.1.trap_type == TrapType::MagicPortal);
        portal.map_or((0, 0), |t| (t.0.x as i32, t.0.y as i32))
    }

    /// dog.c:571: a migrant away longer than a turn wanders `wander` squares
    /// from its mark: inside a room to any square of it, else by two draws.
    // C: dog.c mon_arrive
    fn wander_from(&mut self, (x, y): (i32, i32), wander: i32) -> (i32, i32) {
        let c = Coord::new_unchecked(x as usize, y as usize);
        if let Some(&r) = self.in_rooms(c, 0).first() {
            let at = self.somexy(usize::from(r - ROOMOFFSET));
            return at.map_or((0, 0), |at| (at.x as i32, at.y as i32)); // dog.c:591
        }
        let (i, j) = (1.max(x - wander), (COLNO as i32 - 1).min(x + wander));
        let nx = self.rn1((j - i) as u32, i);
        let (i, j) = (0.max(y - wander), (ROWNO as i32 - 1).min(y + wander));
        let ny = self.rn1((j - i) as u32, i);
        (nx, ny)
    }

    /// C `mnexto(mtmp, rlocflags)` (mon.c:3955): `mon` goes next to the hero,
    /// maybe behind a wall or a boulder; without room it waits in limbo. The
    /// steed only keeps up with her.
    // not modelled: the debug choice of a place, `control_mon_tele`, which
    // keeps C's `false`
    // C: mon.c mnexto
    pub fn mnexto(&mut self, mon: ActorId, flags: u32, events: &mut Vec<GameEvent>) {
        let hero = self.hero_coord();
        if self.is_usteed(mon) {
            self.arena.actors[mon].coord = hero;
            return;
        }
        let rules = Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return;
        };
        match self.enexto(hero, mdat) {
            Some(mm) => self.rloc_to_flag(mon, mm, flags, events),
            None => self.deal_with_overcrowding(mon, events),
        }
    }

    /// C `maybe_mnexto(mtmp)` (mon.c:3999): `mnexto` to a square the hero
    /// could see, and not diagonally for a grid bug; 20 tries.
    // C: mon.c maybe_mnexto
    pub fn maybe_mnexto(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let rules = Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return;
        };
        let diagok = !nodiag(mdat);
        let at = self.arena.actors[mon].coord;
        for _ in 0..20 {
            let Some(mm) = self.enexto(self.hero_coord(), mdat) else {
                return;
            };
            if self.couldsee(mm) && (diagok || mm.x == at.x || mm.y == at.y) {
                self.rloc_to(mon, mm, events);
                return;
            }
        }
    }

    /// C `mnearto(mtmp, x, y, move_other, rlocflags)` (mon.c:4031): `mon`
    /// goes to `c` or near it. With `move_other` the one standing there is
    /// taken off and comes back near it, once. 2 when another was moved, 1
    /// when `mon` was placed, 0 when there was no room.
    // C: mon.c mnearto
    pub fn mnearto(
        &mut self,
        mon: ActorId,
        c: Coord,
        move_other: bool,
        flags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if self.arena.actors[mon].coord == c && self.mon_at(c) == Some(mon) {
            return 1;
        }
        let othermon = if move_other { self.mon_at(c) } else { None };
        if let Some(other) = othermon {
            self.mon_leaving_level(other, events);
            self.arena.actors[other].coord = off_map();
            self.arena.actors[other].mon.mstate |= MON_OFFMAP;
        }
        let mut to = c;
        if !self.goodpos_mon(c, mon, MmFlags::NONE) {
            let rules = Arc::clone(&self.ruleset);
            let mdat = rules.monster_for_actor(&self.arena.actors[mon]);
            let mm = mdat.and_then(|d| self.enexto(c, d));
            let Some(mm) = mm else {
                if let Some(other) = othermon {
                    self.deal_with_overcrowding(other, events);
                }
                return 0;
            };
            to = mm;
        }
        self.rloc_to_flag(mon, to, flags, events);
        let Some(other) = othermon else {
            return 1;
        };
        if self.mnearto(other, c, false, flags, events) == 0 {
            self.deal_with_overcrowding(other, events);
        }
        2
    }
}

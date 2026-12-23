//! A monster moves to another place of the level (V1; C teleport.c `rloc`,
//! `rloc_to_core`, `rloc_pos_ok`, `tele_restrict`, `control_mon_tele`).

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::mondata::passes_walls;
use nethacked_i18n::{Messages, Reappears};
use nethacked_types::{Coord, Tile, BOLT_LIM, COLNO, ROWNO};

use super::{RLOC_MSG, RLOC_NOMSG};
use crate::events::GameEvent;
use crate::makemon::STRAT_APPEARMSG;
use crate::mon_types::MmFlags;
use crate::mtrap::mintrapflags;
use crate::mturn::post::MON_FLOOR;
use crate::placement::Collect;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `rloc(mtmp, rlocflags)`: `mon` goes to a random place: 50 tries of
    /// `rnd(COLNO - 1)` and `rn2(ROWNO)`, then every free square in an order
    /// shuffled here, and last a square that only `goodpos` takes. False
    /// when there is none. A monster in column 0 is arriving from elsewhere.
    // not modelled: the steed, whose teleport takes the hero along (M7); the
    // debug choice of a place, `control_mon_tele`, which keeps C's `false`
    // C: teleport.c rloc
    pub fn rloc(&mut self, mon: ActorId, flags: u32, events: &mut Vec<GameEvent>) -> bool {
        if self.is_usteed(mon) {
            return true;
        }
        let Some(found) = self.rloc_spot(mon) else {
            return false;
        };
        self.rloc_to_core(mon, found, flags, events);
        true
    }

    /// The place `rloc` finds for `mon`.
    // C: teleport.c rloc
    fn rloc_spot(&mut self, mon: ActorId) -> Option<Coord> {
        let m = &self.arena.actors[mon];
        if m.mon.iswiz && m.coord.x != 0 {
            // Wizard, not just arriving: if he teleports away to heal, try the up
            // staircase, to block the player's escaping before he's healed
            let stway = if !self.in_w_tower_at(self.hero_coord()) {
                self.stairway_find_forwiz(false, true)
            } else if self.stairway_find_forwiz(true, false).is_none() {
                self.stairway_find_forwiz(true, true) // bottom of tower
            } else {
                self.stairway_find_forwiz(true, false)
            };
            if let Some(at) = stway.filter(|&at| self.goodpos_mon(at, mon, MmFlags::NONE)) {
                return Some(at);
            }
        }
        for _ in 0..50 {
            let x = self.rnd((COLNO - 1) as u32) as usize;
            let y = self.rn2(ROWNO as u32) as usize;
            let c = Coord::new_unchecked(x, y);
            if self.rloc_pos_ok(c, mon) {
                return Some(c);
            }
        }
        let rules = Arc::clone(&self.ruleset);
        let walls = rules
            .monster_for_actor(&self.arena.actors[mon])
            .is_some_and(passes_walls);
        let how = Collect {
            incl_center: true,
            unshuffled: true,
            skip_mons: true,
            skip_inaccs: !walls,
            ..Collect::default()
        };
        let center = Coord::new_unchecked(COLNO / 2, ROWNO / 2);
        let mut candy = self.collect_coords(center, 0, how);
        let mut backup = None;
        for i in 0..candy.len() {
            let j = self.rn2((candy.len() - i) as u32) as usize;
            candy.swap(i, i + j);
            if self.rloc_pos_ok(candy[i], mon) {
                return Some(candy[i]);
            }
            if backup.is_none() && self.goodpos_mon(candy[i], mon, MmFlags::NONE) {
                backup = Some(candy[i]);
            }
        }
        // a level full of monsters: C's impossible() of RLOC_ERR
        backup
    }

    /// C `stairway_find_forwiz(isladder, up)`: the stairs or the ladder that go `up` in this
    /// dungeon, not a branch's.
    // C: teleport.c stairway_find_forwiz
    fn stairway_find_forwiz(&self, isladder: bool, up: bool) -> Option<Coord> {
        if self.made_dungeon().is_some() {
            let here = self.u_uz().dnum;
            let mut stairs = self.level.stairs.iter();
            let found =
                stairs.find(|s| s.isladder == isladder && s.up == up && s.tolev.0 == here)?;
            return Coord::new(found.sx as usize, found.sy as usize);
        }
        if isladder {
            return None; // the engine's own levels have none
        }
        let at = match up {
            true => self.level.stairs_up,
            false => self.level.stairs_down,
        };
        matches!(self.level.get_tile(at), Tile::Stairs { up: u } if *u == up).then_some(at)
    }

    /// C `rloc_pos_ok(x, y, mtmp)`: whether `mon` may come to `c` by a
    /// teleport or a fall: `goodpos` with `onscary`.
    // C: teleport.c rloc_pos_ok
    pub(crate) fn rloc_pos_ok(&mut self, c: Coord, mon: ActorId) -> bool {
        if !self.goodpos_mon(c, mon, MmFlags::GP_CHECKSCARY) {
            return false;
        }
        let from = self.arena.actors[mon].coord;
        if from.x == 0 {
            // no current location: a migrating monster arrives, with C's
            // flags in the row, bit 0 for one that moves up, bit 1 for one that was inside the
            // Wizard's Tower
            let tower = self.level.dndest.and_then(|d| d.exclude);
            if let Some(tower) = tower.filter(|_| self.On_W_tower_level(self.u_uz())) {
                return (from.y & 2 != 0) == tower.within(c);
            }
            let up = from.y & 1 != 0;
            let dest = if up {
                self.level.updest
            } else {
                self.level.dndest
            };
            return dest.is_none_or(|d| d.takes(c));
        }
        // [try to] prevent a shopkeeper or temple priest from being sent out
        // of his room
        let m = &self.arena.actors[mon].mon;
        let room = if m.isshk && self.inhishop(mon) {
            m.eshk.as_ref().map(|e| e.shoproom)
        } else if self.inhistemple(Some(mon)) {
            m.epri.as_ref().map(|e| e.shroom)
        } else {
            None
        };
        if room.is_some_and(|r| i32::from(self.level.roomno(c)) != r as i32) {
            return false;
        }
        self.tele_jump_ok(from, c)
    }

    /// C `rloc_to(mtmp, x, y)`: `mon` goes to `c` without a line.
    // C: teleport.c rloc_to
    pub fn rloc_to(&mut self, mon: ActorId, c: Coord, events: &mut Vec<GameEvent>) {
        self.rloc_to_core(mon, c, RLOC_NOMSG, events);
    }

    /// C `rloc_to_flag(mtmp, x, y, rlocflags)`.
    // C: teleport.c rloc_to_flag
    pub fn rloc_to_flag(
        &mut self,
        mon: ActorId,
        c: Coord,
        flags: u32,
        events: &mut Vec<GameEvent>,
    ) {
        self.rloc_to_core(mon, c, flags, events);
    }

    /// C `rloc_to_core(mtmp, x, y, rlocflags)`: `mon` is taken from its square
    /// (none in column 0) and put on `c`; its track is cleared, it aims again,
    /// one who holds the hero lets go or takes her along, and the hero is
    /// told what she sees of it. A trapped one is tried by its new trap.
    // C: teleport.c rloc_to_core
    pub(crate) fn rloc_to_core(
        &mut self,
        mon: ActorId,
        c: Coord,
        flags: u32,
        events: &mut Vec<GameEvent>,
    ) {
        let from = self.arena.actors[mon].coord;
        let resident_shk = self.arena.actors[mon].mon.isshk && self.inhishop(mon);
        let appearmsg = self.arena.actors[mon].mon.mstrategy & STRAT_APPEARMSG != 0;
        let vanishmsg = flags & RLOC_MSG != 0;
        let domsg = !self.in_mklev && (vanishmsg || appearmsg) && flags & RLOC_NOMSG == 0;
        if c == from && self.mon_at(c) == Some(mon) {
            return;
        }
        let (mut telemsg, mut appearmsg) = (false, appearmsg);
        let worm = self.arena.actors[mon].mon.wormno != 0;
        if from.x != 0 {
            if domsg && self.canspotmon(&self.arena.actors[mon]) {
                if self.couldsee(c) || self.sensemon(&self.arena.actors[mon]) {
                    telemsg = true;
                } else {
                    let who = self.mon_nam(&self.arena.actors[mon]);
                    say(events, &Messages::teleports_away(&who, self.locale));
                }
                appearmsg = false;
            }
            events.push(GameEvent::ActorMoved {
                actor: mon,
                from,
                to: c,
            });
            if worm {
                self.remove_worm(mon);
            }
        }
        self.mon_track_clear(mon);
        self.arena.actors[mon].coord = c; // place_monster
        self.arena.actors[mon].mon.mstate = MON_FLOOR;
        self.update_monster_region(mon);
        if worm {
            self.place_worm_tail_randomly(mon, c); // now put down tail
        }
        self.rloc_takes_along(mon, c, events);
        self.maybe_unhide_at(c, events);
        self.set_apparxy(mon);
        let stuck = self.plight.ustuck == Some(mon);
        let told = self.canspotmon(&self.arena.actors[mon]) || appearmsg || stuck;
        if domsg && told {
            self.arena.actors[mon].mon.mstrategy &= !STRAT_APPEARMSG;
            let together = stuck && self.hero_coord() != self.plight.u0();
            self.rloc_line(mon, (from, c), (telemsg, appearmsg, together), events);
            // not modelled: gc.current_wand, a wand of teleportation that is
            // then known: no zap of the engine teleports a monster (M7)
        }
        self.rloc_shop_goods(mon, resident_shk, (from, c), events);
        self.rloc_ends(mon, events);
    }

    /// The end of C `rloc_to_core`: the hero may notice `mon` and stop, and a
    /// trapped one, but no long worm, is tried by its new trap.
    // C: teleport.c rloc_to_core
    fn rloc_ends(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.moveloop.occupation.is_some() {
            self.dochugw(mon, false, events);
        }
        let m = &self.arena.actors[mon].mon;
        if m.mtrapped && m.wormno == 0 {
            self.mintrap(mon, mintrapflags::NO_TRAP_FLAGS, events);
        }
    }

    /// C `rloc_to_core`: an engulfer takes the hero inside along, one that
    /// only holds her lets go when she is no longer next to it.
    // C: teleport.c rloc_to_core
    fn rloc_takes_along(&mut self, mon: ActorId, c: Coord, events: &mut Vec<GameEvent>) {
        if self.plight.ustuck != Some(mon) {
            return;
        }
        if self.plight.uswallow {
            let at = self.hero_coord();
            self.u_on_newpos(c);
            self.earth_sense(events);
            events.extend(self.check_special_room(false, at, c));
        } else if dist2(c, self.hero_coord()) >= 3 {
            self.unstuck(mon, events);
        }
    }

    /// The shop of `rloc_to_core`: a shopkeeper teleported out of his shop
    /// is angry, and the goods a monster carries out of a shop are the hero's
    /// theft (`no_charge` ones are only ordinary now). `(from, to)`: its
    /// squares.
    // C: teleport.c rloc_to_core
    fn rloc_shop_goods(
        &mut self,
        mon: ActorId,
        resident_shk: bool,
        (from, to): (Coord, Coord),
        events: &mut Vec<GameEvent>,
    ) {
        if resident_shk && !self.inhishop(mon) {
            self.make_angry_shk(mon, from, events);
        }
        let minvent = self.arena.items_carried_by(mon);
        if minvent.is_empty() || self.costly_spot(to) {
            return;
        }
        let shkp = self.find_objowner(minvent[0], from);
        let peaceful = shkp.is_none_or(|k| self.arena.actors[k].is_peaceful);
        for otmp in minvent {
            if self.arena.items[otmp].obj.no_charge {
                self.arena.items[otmp].obj.no_charge = false;
            } else if shkp.is_some() && self.onshopbill(otmp, shkp, true) {
                let _ = self.stolen_value(otmp, from, peaceful, false, events);
            }
        }
    }

    /// The line of `rloc_to_core` for a monster the hero sees come.
    /// `(from, to)`: its squares; `(telemsg, appearmsg, together)`: she saw it
    /// go, it is one whose arrival is told, and it took her along.
    // C: teleport.c rloc_to_core
    fn rloc_line(
        &mut self,
        mon: ActorId,
        (from, to): (Coord, Coord),
        (telemsg, appearmsg, together): (bool, bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let hero = self.hero_coord();
        let (du, olddu) = (dist2(to, hero), dist2(from, hero));
        let place = match du {
            ..=2 => Reappears::NextToYou,
            _ if du <= i64::from(BOLT_LIM * BOLT_LIM) => Reappears::CloseBy,
            _ if du == olddu => Reappears::SameDistance,
            _ if du < olddu => Reappears::CloserToYou,
            _ => Reappears::FartherAway,
        };
        let view = self.monster_view(mon);
        let line = if together {
            let who = nethacked_i18n::monnam::mon_nam(&view, self.locale);
            Messages::teleport_together(&who, self.locale)
        } else if telemsg && (self.couldsee(to) || self.sensemon(&self.arena.actors[mon])) {
            let who = nethacked_i18n::monnam::mon_nam(&view, self.locale);
            Messages::teleports_in_sight(&who, place, self.locale)
        } else {
            let who = if appearmsg {
                nethacked_i18n::monnam::a_monnam(&view, self.locale)
            } else {
                nethacked_i18n::monnam::mon_nam(&view, self.locale)
            };
            Messages::teleports_into_sight(&who, place, appearmsg, self.blind(), self.locale)
        };
        say(events, &line);
    }

    /// C `if (!tele_restrict(mon)) (void) rloc(mon, RLOC_MSG);`: a thief, a
    /// nurse, a seducer goes away unless the level keeps it.
    // C: mhitu.c, uhitm.c, steal.c (the callers)
    pub(crate) fn rloc_unless_restricted(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if !self.tele_restrict(mon, events) {
            self.rloc(mon, RLOC_MSG, events);
        }
    }

    /// C `mtmp == u.usteed`: the hero rides `mon`.
    pub(crate) fn is_usteed(&self, mon: ActorId) -> bool {
        self.hero.mount.as_ref().is_some_and(|m| m.steed_id == mon)
    }

    /// C `tele_restrict(mon)`: whether the level keeps `mon` from teleporting,
    /// with the line when the hero sees it.
    // C: teleport.c tele_restrict
    pub fn tele_restrict(&self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let kept = self.noteleport_level(mon);
        if kept && self.canseemon(&self.arena.actors[mon]) {
            let who = self.mon_nam(&self.arena.actors[mon]);
            say(events, &Messages::cannot_teleport_here(&who, self.locale));
        }
        kept
    }
}

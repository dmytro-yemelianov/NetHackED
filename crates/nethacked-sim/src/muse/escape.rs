//! A monster's escapes (C muse.c): the stairs, a teleportation trap and the
//! hole it digs, found by `find_defensive` and taken by `use_defensive`.

use nethacked_arena::{ActorId, DLevel};
use nethacked_data::mondata::{is_floater, passes_walls, throws_rocks, verysmall};
use nethacked_data::{ItemKindId as K, MonsterDef};
use nethacked_i18n::{Escape, Messages};
use nethacked_types::{Coord, Tile, TrapType};

use super::defensive::*;
use crate::dungeon::branch_level;
use crate::events::GameEvent;
use crate::monmove::flags::nodiag;
use crate::monmove::isok;
use crate::mtravel::migr;
use crate::seduce::sex_of;
use crate::trap::pits::is_hole;
use crate::world::{say, SimulationWorld};

/// C `MIGR_RANDOM` (dungeon.h:150): it arrives anywhere.
pub(crate) const MIGR_RANDOM: i16 = 0;

impl SimulationWorld {
    /// C `On_stairs(x, y)`: stairs or a ladder at `c`.
    // C: stairs.c On_stairs
    pub(crate) fn on_stairs(&self, c: Coord) -> bool {
        self.stairway_at(c).is_some()
    }

    /// The stairs and traps of `find_defensive` (muse.c:558-639).
    // C: muse.c find_defensive
    pub(super) fn escape_route(&mut self, mon: ActorId, mdat: &MonsterDef, stuck: bool) {
        let m = &self.arena.actors[mon];
        let immobile = mdat.speed == 0;
        if stuck || immobile || m.mon.mtrapped {
            return; // fleeing by stairs or traps is not possible
        }
        if !matches!(
            self.level.get_tile(m.coord),
            Tile::Stairs { .. } | Tile::BranchStairs { .. } | Tile::Ladder { .. }
        ) {
            return self.trap_route(mon, mdat);
        }
        let Some(stway) = self.stairway_at(m.coord) else {
            return;
        };
        let same = stway.tolev.0 == self.u_uz().dnum;
        let floater = is_floater(mdat);
        self.attack.muse.has_defense = match (stway.up, same) {
            _ if !stway.up && floater => 0,
            (_, false) => MUSE_SSTAIRS,
            (true, true) if stway.isladder => MUSE_UP_LADDER,
            (true, true) => MUSE_UPSTAIRS,
            (false, true) if stway.isladder => MUSE_DN_LADDER,
            (false, true) => MUSE_DOWNSTAIRS,
        };
    }

    /// `find_defensive`'s trap next to it or under it (muse.c:584-638).
    // C: muse.c find_defensive
    fn trap_route(&mut self, mon: ActorId, mdat: &MonsterDef) {
        let at = self.arena.actors[mon].coord;
        let ignore_boulders = verysmall(mdat) || throws_rocks(mdat) || passes_walls(mdat);
        let diag_ok = !nodiag(mdat);
        // collect viable spots; monster's <mx,my> comes first
        let (x, y) = (at.x as i32, at.y as i32);
        let around = (x - 1..=x + 1).flat_map(|xx| (y - 1..=y + 1).map(move |yy| (xx, yy)));
        let around = around
            .filter_map(|(xx, yy)| isok(xx, yy))
            .filter(|c| *c != at);
        let locs: Vec<Coord> = std::iter::once(at).chain(around).collect();
        for c in locs {
            let diagonal = c.x != at.x && c.y != at.y;
            let taken = c != at && self.m_at(c).is_some();
            if c == self.hero_coord() || (diagonal && !diag_ok) || taken {
                continue;
            }
            let Some(t) = self.trap_at(c) else { continue };
            if (!ignore_boulders && self.sobj_at(K::BOULDER, c)) || self.onscary(c, mon) {
                continue;
            }
            let keeper = self.arena.actors[mon].mon.isshk
                || self.arena.actors[mon].mon.isgd
                || self.arena.actors[mon].mon.ispriest;
            if is_hole(t) && !is_floater(mdat) && !keeper && self.can_fall_thru() {
                (self.attack.trapx, self.attack.trapy) = (c.x as i16, c.y as i16);
                self.attack.muse.has_defense = MUSE_TRAPDOOR;
                break; // no need to look at any other spots
            }
            if t == TrapType::Teleport {
                (self.attack.trapx, self.attack.trapy) = (c.x as i16, c.y as i16);
                self.attack.muse.has_defense = MUSE_TELEPORT_TRAP;
            }
        }
    }

    /// C `reveal_trap(t, seeit)`: a trap a monster enters on purpose is seen.
    // C: muse.c reveal_trap
    pub(super) fn reveal_trap(&mut self, at: Coord, seeit: bool) {
        if *self.level.get_tile(at) == Tile::SecretCorr {
            self.level.set_tile(at, Tile::Corr);
            self.unblock_point(at);
        }
        if seeit {
            self.seetrap(at);
        }
    }

    /// C `mon_escape(mon, vismon)`: it leaves the dungeon for good, unless it
    /// carries the Amulet or an invocation tool, or is the only Wizard.
    // C: muse.c mon_escape
    pub(super) fn mon_escape(
        &mut self,
        mon: ActorId,
        vismon: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let iswiz = self.arena.actors[mon].mon.iswiz;
        if self.mon_has_special(mon) || (iswiz && self.attack.no_of_wizards < 2) {
            return 0;
        }
        if vismon {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::mon_escapes(&view, Escape::Dungeon, self.locale),
            );
        }
        self.mongone(mon, events);
        2
    }

    /// `use_defensive`'s stairs and ladders (muse.c:1065-1135): `how` is
    /// `MUSE_UPSTAIRS`, `MUSE_DOWNSTAIRS`, `MUSE_UP_LADDER`, `MUSE_DN_LADDER` or `MUSE_SSTAIRS`.
    // C: muse.c use_defensive
    pub(super) fn use_stairs(&mut self, u: DefUse, how: i32, events: &mut Vec<GameEvent>) -> i32 {
        let mon = u.mon;
        self.m_flee(u, events);
        let Some(stway) = self.stairway_at(self.arena.actors[mon].coord) else {
            return 0;
        };
        let first = self.on_first_level();
        if matches!(how, MUSE_UPSTAIRS | MUSE_SSTAIRS) && first {
            // an upstairs here is impossible; level 1 upstairs are SSTAIRS
            return self.mon_escape(mon, u.vismon, events);
        }
        let to = branch_level(DLevel {
            dnum: stway.tolev.0,
            dlevel: stway.tolev.1,
        });
        let view = self.monster_view(mon);
        let (b, depth) = (self.current_branch, self.depth);
        let locale = self.locale;
        let line = |way| Messages::mon_escapes(&view, way, locale);
        let (line, xyloc) = match how {
            MUSE_UPSTAIRS => {
                if self.inhell()
                    && self.mon_has_amulet(mon)
                    && self.rn2(4) == 0
                    && self.dunlev() + 3 < self.dunlevs_in_dungeon(b)
                {
                    if u.vismon {
                        let him = sex_of(self.mon_gender(mon)); // mhim
                        let line = Messages::mysterious_force_on_stairs(&view, him, self.locale);
                        say(events, &line);
                    }
                    self.migrate_to_level(mon, (b, depth + 1), (MIGR_RANDOM, None), events);
                    return 2;
                }
                (line(Escape::Upstairs), migr::STAIRS_DOWN)
            }
            MUSE_DOWNSTAIRS => (line(Escape::Downstairs), migr::STAIRS_UP),
            MUSE_UP_LADDER => (line(Escape::Ladder { up: true }), migr::LADDER_DOWN),
            MUSE_DN_LADDER => (line(Escape::Ladder { up: false }), migr::LADDER_UP),
            _ => (line(Escape::Branch { up: stway.up }), migr::SSTAIRS),
        };
        if u.vismon {
            say(events, &line);
        }
        self.migrate_to_level(mon, to, (xyloc, None), events);
        2
    }

    /// `use_defensive`'s teleportation trap (muse.c:1137-1158).
    // C: muse.c use_defensive
    pub(super) fn use_teleport_trap(&mut self, u: DefUse, events: &mut Vec<GameEvent>) -> i32 {
        let mon = u.mon;
        self.m_flee(u, events);
        let to = self.jump_to_trap(u, events);
        self.maybe_unhide_at(to, events);
        // 0: 'no object' rather than STRANGE_OBJECT; FALSE: obj not seen
        self.m_tele(mon, u.vismon, false, None, events);
        2
    }
}

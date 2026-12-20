//! A monster's escapes (C muse.c): the stairs, a teleportation trap and the
//! hole it digs, found by `find_defensive` and taken by `use_defensive`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::branch::exit_branch;
use nethacked_data::mondata::{is_floater, passes_walls, throws_rocks, verysmall};
use nethacked_data::{ItemKindId as K, MonsterDef};
use nethacked_i18n::{Escape, Messages};
use nethacked_types::{BranchCoord, BranchId, Coord, Locale, Tile, TrapType};

use super::defensive::*;
use crate::events::GameEvent;
use crate::memory::trapname;
use crate::monmove::flags::nodiag;
use crate::monmove::gait::gait;
use crate::monmove::isok;
use crate::mtravel::migr;
use crate::seduce::sex_of;
use crate::world::{say, SimulationWorld};

/// C `MIGR_RANDOM` (dungeon.h:150): it arrives anywhere.
pub(super) const MIGR_RANDOM: i16 = 0;

/// C `stairway`: where a stair leads. `to` is `None` for the up stairs of
/// the first level, out of the dungeon.
pub(crate) struct Stairway {
    pub up: bool,
    pub to: Option<(BranchId, usize)>,
}

impl SimulationWorld {
    /// C `stairway_at(x, y)` (stairs.c) of the engine's stairs: those of a
    /// branch's first level lead to the level it was entered from.
    // not modelled: ladders (M6)
    // C: stairs.c stairway_at
    pub(crate) fn stairway_at(&self, c: Coord) -> Option<Stairway> {
        let (b, depth) = (self.current_branch, self.depth);
        let to = match *self.level.get_tile(c) {
            Tile::Stairs { up: false } => (false, Some((b, depth + 1))),
            Tile::Stairs { up: true } if depth > 1 => (true, Some((b, depth - 1))),
            Tile::Stairs { up: true } => {
                let parent = exit_branch(BranchCoord { branch: b, depth });
                let parent = parent.filter(|_| b != BranchId::DungeonsOfDoom);
                (true, parent.map(|p| (p.branch, p.depth)))
            }
            Tile::BranchStairs { branch, level, up } => (up, Some((branch, level))),
            _ => return None,
        };
        Some(Stairway { up: to.0, to: to.1 })
    }

    /// C `On_stairs(x, y)`: stairs (or, in C, a ladder) at `c`.
    // C: stairs.c On_stairs
    pub(crate) fn on_stairs(&self, c: Coord) -> bool {
        self.stairway_at(c).is_some()
    }

    /// C `ledger_no(&u.uz) == 1`: the first level of the Dungeons of Doom.
    fn on_first_level_of_dungeon(&self) -> bool {
        self.current_branch == BranchId::DungeonsOfDoom && self.depth == 1
    }

    /// The stairs and traps of `find_defensive` (muse.c:558-639).
    // not modelled: ladders, MUSE_UP_LADDER and MUSE_DN_LADDER (M6)
    // C: muse.c find_defensive
    pub(super) fn escape_route(&mut self, mon: ActorId, mdat: &MonsterDef, stuck: bool) {
        let m = &self.arena.actors[mon];
        let immobile = mdat.speed == 0;
        if stuck || immobile || m.mon.mtrapped {
            return; // fleeing by stairs or traps is not possible
        }
        let Some(stway) = self.stairway_at(m.coord) else {
            return self.trap_route(mon, mdat);
        };
        let same = stway.to.is_some_and(|(b, _)| b == self.current_branch);
        let floater = is_floater(mdat);
        self.attack.muse.has_defense = match (stway.up, same) {
            (false, true) if !floater => MUSE_DOWNSTAIRS,
            (true, true) => MUSE_UPSTAIRS,
            (up, false) if up || !floater => MUSE_SSTAIRS,
            _ => 0,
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
            // not modelled: trap doors and holes, MUSE_TRAPDOOR, which come
            // first, on a level `Can_fall_thru` (M6)
            if t == TrapType::Teleport {
                (self.attack.trapx, self.attack.trapy) = (c.x as i16, c.y as i16);
                self.attack.muse.has_defense = MUSE_TELEPORT_TRAP;
            }
        }
    }

    /// C `reveal_trap(t, seeit)`: a trap a monster enters on purpose is seen.
    // not modelled: SCORR, the secret corridors of the niches (M6)
    // C: muse.c reveal_trap
    fn reveal_trap(&mut self, at: Coord, seeit: bool) {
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

    /// `use_defensive`'s stairs (muse.c:1065-1135): `how` is
    /// `MUSE_UPSTAIRS`, `MUSE_DOWNSTAIRS` or `MUSE_SSTAIRS`.
    // C: muse.c use_defensive
    pub(super) fn use_stairs(&mut self, u: DefUse, how: i32, events: &mut Vec<GameEvent>) -> i32 {
        let mon = u.mon;
        self.m_flee(u, events);
        let Some(stway) = self.stairway_at(self.arena.actors[mon].coord) else {
            return 0;
        };
        let first = self.on_first_level_of_dungeon();
        if how != MUSE_DOWNSTAIRS && first {
            // an upstairs here is impossible; level 1 upstairs are SSTAIRS
            return self.mon_escape(mon, u.vismon, events);
        }
        let Some(to) = stway.to else { return 0 };
        let view = self.monster_view(mon);
        let (b, depth) = (self.current_branch, self.depth);
        let locale = self.locale;
        let line = |way| Messages::mon_escapes(&view, way, locale);
        let (line, xyloc) = match how {
            MUSE_UPSTAIRS => {
                let bottom = nethacked_core::branch::branch_max_depth(b) as i32;
                if self.inhell()
                    && self.mon_has_amulet(mon)
                    && self.rn2(4) == 0
                    && (depth as i32) < bottom - 3
                {
                    if u.vismon {
                        let him = sex_of(self.mon_gender(mon)); // mhim
                        let line = Messages::mysterious_force_on_stairs(&view, him, self.locale);
                        say(events, &line);
                    }
                    self.migrate_to_level(mon, (b, depth + 1), MIGR_RANDOM, None);
                    return 2;
                }
                (line(Escape::Upstairs), migr::STAIRS_DOWN)
            }
            MUSE_DOWNSTAIRS => (line(Escape::Downstairs), migr::STAIRS_UP),
            _ => (line(Escape::Branch { up: stway.up }), migr::SSTAIRS),
        };
        if u.vismon {
            say(events, &line);
        }
        self.migrate_to_level(mon, to, xyloc, None);
        2
    }

    /// `use_defensive`'s teleportation trap (muse.c:1137-1158).
    // C: muse.c use_defensive
    pub(super) fn use_teleport_trap(&mut self, u: DefUse, events: &mut Vec<GameEvent>) -> i32 {
        let mon = u.mon;
        self.m_flee(u, events);
        let to = Coord::new_unchecked(self.attack.trapx as usize, self.attack.trapy as usize);
        if u.vis {
            let def = match self.locale {
                Locale::En => "jump",
                Locale::Uk => "стрибає",
            };
            let mdat = self.mdat(mon).map(gait);
            let verb = mdat.map_or(def.to_string(), |g| {
                Messages::locomotion(g, def, self.locale)
            });
            // C fakename[0] (decl.c:51)
            let verb = match self.locale {
                Locale::En => nethacked_i18n::grammar::vtense(Some("mon"), &verb),
                Locale::Uk => verb,
            };
            // not modelled: trapname's names for a hallucinating hero (M8)
            let trap = trapname(TrapType::Teleport);
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::moves_onto_trap(&view, &verb, trap, self.locale),
            );
        }
        // if trap was in a concealed niche, it's no longer concealed
        self.reveal_trap(to, u.vis);
        // don't use rloc_to() because worm tails must "move"
        self.place_monster(mon, to); // remove_monster
        if self.arena.actors[mon].mon.wormno != 0 {
            self.worm_move(mon);
        }
        self.maybe_unhide_at(to, events);
        // 0: 'no object' rather than STRANGE_OBJECT; FALSE: obj not seen
        self.m_tele(mon, u.vismon, false, None, events);
        2
    }

    /// `use_defensive`'s wand of digging (muse.c:916-967).
    // C: muse.c use_defensive
    pub(super) fn use_digging(
        &mut self,
        u: DefUse,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mon = u.mon;
        self.m_flee(u, events);
        self.mzapwand(mon, otmp, false, events);
        if u.oseen {
            self.makeknown(K::WAN_DIGGING);
        }
        let at = self.arena.actors[mon].coord;
        // not modelled: thrones, sinks, fountains and graves; the walls of a
        // drawbridge, is_drawbridge_wall (M6)
        let furniture = matches!(
            self.level.get_tile(at),
            Tile::Altar { .. } | Tile::HighAltar { .. } | Tile::Drawbridge { .. }
        );
        if furniture || self.stairway_at(at).is_some() {
            say(events, Messages::digging_ray_ineffective(self.locale));
            return 2;
        }
        // not modelled: hardfloor, Invocation_lev and levl[][].candig (M6)
        if self.is_botlevel() {
            // can't dig further if there's already a pit (or other trap)
            // here, or if pit creation fails for some reason
            if self.trap_at(at).is_some() || !self.maketrap(at) {
                if u.vismon {
                    let surface = self.surface(at);
                    say(events, &Messages::too_hard_to_dig(surface, self.locale));
                }
                return 2;
            }
            // not modelled: the pit made, `seetrap`, fill_pit and
            // mintrap(FORCEBUNGLE) (M6)
            return 2;
        }
        if !self.maketrap(at) {
            return 2;
        }
        // not modelled: the hole made, `seetrap`, its lines, fill_pit and the
        // fall to ledger_no + 1 (M6)
        2
    }

    /// C `maketrap(x, y, PIT)` or `maketrap(x, y, HOLE)` of a monster's wand
    /// of digging. Stub (M6): no trap is made, as when C's fails.
    // C: trap.c maketrap
    pub fn maketrap(&mut self, _at: Coord) -> bool {
        self.entered_stub("maketrap");
        false
    }
}

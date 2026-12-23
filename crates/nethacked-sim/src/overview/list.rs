//! The list of the dungeons for a wizard (dungeon.c `print_dungeon`).

use nethacked_arena::DLevel;
use nethacked_i18n::{BranchWay, DungeonSpan, EntranceAt, Messages};
use nethacked_types::TrapType;

use crate::dungeon::MAXLEVEL;
use crate::dungeon::{Branch, BranchType};
use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// A row of `print_dungeon`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DungeonRow {
    pub text: String,
    /// The level the row leads to; `None` for a heading.
    pub level: Option<DLevel>,
    /// The menu does not offer the level (C `unreachable_level`).
    pub cannotreach: bool,
}

/// C `br_string(type)`.
// C: dungeon.c br_string
fn br_string(typ: BranchType) -> BranchWay {
    match typ {
        BranchType::Portal => BranchWay::Portal,
        BranchType::NoEnd1 => BranchWay::Connection,
        BranchType::NoEnd2 => BranchWay::OneWayStair,
        BranchType::Stair => BranchWay::Stair,
    }
}

impl SimulationWorld {
    /// C `print_dungeon(bymenu, rlev, rdgn)`: the dungeons, their special
    /// levels and branches. The depth of the level that was picked, which is
    /// always 0: no one picks inside a call.
    // not modelled: the pick of a row with `bymenu`, which the frontend makes
    // of `dungeon_rows(true)`; no `tport_menu` here (interface, M8)
    // C: dungeon.c print_dungeon
    pub fn print_dungeon(
        &mut self,
        bymenu: bool,
        _rlev: &mut i32,
        _rdgn: &mut i16,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mut lines: Vec<String> = self.dungeon_rows(bymenu).into_iter().map(tport).collect();
        if !bymenu {
            self.floating_branches(&mut lines);
            self.special_places(&mut lines);
        }
        let lines = lines.into_iter();
        events.extend(lines.map(|text| GameEvent::LogMessage { text }));
        0
    }

    /// The rows of `print_dungeon` for each dungeon.
    // C: dungeon.c print_dungeon
    pub fn dungeon_rows(&self, bymenu: bool) -> Vec<DungeonRow> {
        let mut rows = Vec::new();
        for i in 0..self.dungeon.dungeons.len() as i16 {
            if bymenu && self.in_endgame() && i != self.dungeon.topology.astral_level.dnum {
                continue;
            }
            let unplaced = self.unplaced_floater(i);
            rows.push(DungeonRow {
                text: self.dungeon_heading(i, unplaced),
                level: None,
                cannotreach: false,
            });
            let mut last_level = 0;
            let levels = self.dungeon.sp_levchn.iter();
            for slev in levels.filter(|slev| slev.dlevel.dnum == i) {
                // print any branches before this level
                self.print_branch((i, last_level, slev.dlevel.dlevel), bymenu, &mut rows);
                let mark = self.chr_u_on_lvl(slev.dlevel);
                let depth = self.dungeon.depth(slev.dlevel);
                let mut text = format!("{mark} {}: {depth}", slev.proto);
                if slev.dlevel == self.dungeon.topology.stronghold_level {
                    text += &Messages::dungeon_tune(&self.dungeon.tune, self.locale);
                }
                rows.push(DungeonRow {
                    text,
                    level: Some(slev.dlevel),
                    cannotreach: bymenu && self.unreachable_level(slev.dlevel, unplaced),
                });
                last_level = slev.dlevel.dlevel;
            }
            // print branches after the last special level
            self.print_branch((i, last_level, MAXLEVEL as i16), bymenu, &mut rows);
        }
        rows
    }

    /// `print_dungeon`'s heading of dungeon `i`.
    // C: dungeon.c print_dungeon
    fn dungeon_heading(&self, i: i16, unplaced: bool) -> String {
        let def = &self.dungeon.dungeons[i as usize];
        // most entrances are uninteresting
        let entrance = if def.entry_lev == 1 {
            None
        } else if def.entry_lev == def.num_dunlevs {
            Some(EntranceAt::Below)
        } else {
            let at = def.depth_start + i32::from(def.entry_lev) - 1;
            Some(EntranceAt::Level(at))
        };
        let span = DungeonSpan {
            unplaced,
            first: def.depth_start,
            levels: i32::from(def.num_dunlevs),
            entrance,
        };
        let name = Messages::dungeon_name(i32::from(i), self.locale);
        Messages::dungeon_span(name, span, self.locale)
    }

    /// C `unplaced_floater(dptr)`: Fort Ludios before its portal is made.
    // C: dungeon.c unplaced_floater
    fn unplaced_floater(&self, idx: i16) -> bool {
        let floats = |br: &Branch| br.end1.dnum == self.n_dgns() && br.end2.dnum == idx;
        idx == self.dungeon.topology.knox_level.dnum && self.dungeon.branches.iter().any(floats)
    }

    /// C `svn.n_dgns`, the dungeon number of a branch without a place.
    fn n_dgns(&self) -> i16 {
        self.dungeon.dungeons.len() as i16
    }

    /// C `unreachable_level(lvl_p, unplaced)`.
    // C: dungeon.c unreachable_level
    fn unreachable_level(&self, lvl: DLevel, unplaced: bool) -> bool {
        let dummy = self.find_level("dummy");
        unplaced
            || (self.in_endgame() && !self.lev_in_endgame(lvl))
            || dummy.is_some_and(|dummy| dummy.dlevel == lvl)
    }

    /// C `chr_u_on_lvl(dlev)`: a star at the hero's level.
    // C: dungeon.c chr_u_on_lvl
    fn chr_u_on_lvl(&self, dlev: DLevel) -> char {
        match self.u_uz() == dlev {
            true => '*',
            false => ' ',
        }
    }

    /// C `print_branch(win, dnum, lower_bound, upper_bound, bymenu, lchoices)`:
    /// the branches from the levels between the bounds.
    // not modelled: a branch as a row to pick, `tport_menu` (interface, M8)
    // C: dungeon.c print_branch
    fn print_branch(
        &self,
        (dnum, lower_bound, upper_bound): (i16, i16, i16),
        bymenu: bool,
        rows: &mut Vec<DungeonRow>,
    ) {
        for br in &self.dungeon.branches {
            let at = br.end1;
            if at.dnum != dnum || at.dlevel <= lower_bound || at.dlevel > upper_bound {
                continue;
            }
            let mark = if bymenu { self.chr_u_on_lvl(at) } else { ' ' };
            let to = Messages::dungeon_name(i32::from(br.end2.dnum), self.locale);
            let depth = self.dungeon.depth(at);
            let text = Messages::dungeon_branch(br_string(br.typ), to, depth, self.locale);
            rows.push(DungeonRow {
                text: format!("{mark} {text}"),
                level: Some(at),
                cannotreach: bymenu && self.unreachable_level(at, false),
            });
        }
    }

    /// `print_dungeon`: the branches without a place.
    // C: dungeon.c print_dungeon
    fn floating_branches(&self, lines: &mut Vec<String>) {
        let branches = self.dungeon.branches.iter();
        let floating = branches.filter(|br| br.end1.dnum == self.n_dgns());
        for (n, br) in floating.enumerate() {
            if n == 0 {
                lines.push(String::new());
                lines.push(Messages::floating_branches(self.locale).into());
            }
            let to = Messages::dungeon_name(i32::from(br.end2.dnum), self.locale);
            let way = br_string(br.typ);
            lines.push(Messages::floating_branch(way, to, self.locale));
        }
    }

    /// `print_dungeon`: the invocation position or the magic portal of the
    /// hero's level.
    // C: dungeon.c print_dungeon
    fn special_places(&self, lines: &mut Vec<String>) {
        let (hero, loc) = (self.hero_coord(), self.locale);
        let line = if self.invocation_lev() {
            let at = self.vibrating_square;
            at.map(|at| Messages::invocation_at(at, hero, loc))
        } else {
            let mut traps = self.level.traps.values();
            let trap = traps.find(|t| t.trap_type == TrapType::MagicPortal);
            // only report "no portal found" when actually expecting a portal
            let top = &self.dungeon.topology;
            let levels = [
                top.earth_level,
                top.water_level,
                top.fire_level,
                top.air_level,
                top.qstart_level,
                top.knox_level,
            ];
            let expected =
                levels.into_iter().any(|z| self.at_level(z)) || self.at_dgn_entrance("The Quest");
            let at = trap.map(|t| t.coord);
            (at.is_some() || expected).then(|| Messages::portal_at(at, hero, loc))
        };
        lines.extend(line.into_iter().flat_map(|line| [String::new(), line]));
    }
}

/// C `tport_menu`: a level that cannot be reached has no letter, and its row
/// is padded.
// C: dungeon.c tport_menu
fn tport(row: DungeonRow) -> String {
    match row.cannotreach {
        true => format!("    {}", row.text),
        false => row.text,
    }
}

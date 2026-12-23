//! C `dungeon.c`: the overview of the dungeon (`mapseen`), its commands, and
//! the levels by name.

use nethacked_arena::DLevel;
use nethacked_i18n::{AskName, LevelPlace, Messages};

use crate::events::GameEvent;
use crate::question::{AnnotateQuestion, PendingQuestion};
use crate::world::SimulationWorld;

mod by_name;
mod chain;
#[cfg(test)]
mod chain_tests;
mod list;
mod print;
mod recalc;

/// A row of the overview's window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverviewRow {
    pub text: String,
    /// The name of a dungeon, above its levels.
    pub heading: bool,
    /// The level whose first line this is: a menu may offer it.
    pub level: Option<DLevel>,
}

impl OverviewRow {
    fn text(text: String) -> Self {
        Self {
            text,
            heading: false,
            level: None,
        }
    }

    fn heading(text: String) -> Self {
        Self {
            heading: true,
            ..Self::text(text)
        }
    }
}

impl SimulationWorld {
    /// C `dooverview()`: `^O` and `#overview`. Returns whether the command
    /// took time.
    // not modelled: the `m` prefix, with which a row picks the level to name:
    // the frontend asks `overview_rows(-1, 0)` (interface, M8)
    // C: dungeon.c dooverview
    pub fn dooverview(&mut self, events: &mut Vec<GameEvent>) -> bool {
        self.show_overview(0, 0, events);
        false
    }

    /// C `donamelevel()`: `#annotate`. Returns whether the command took time.
    // not modelled: the `m` prefix, which asks `dooverview` for the level (interface, M8)
    // C: dungeon.c donamelevel
    #[allow(clippy::ptr_arg)] // the commands' own form
    pub fn donamelevel(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.query_annotation(None);
        false
    }

    /// C `show_overview(why, reason)`: the overview's rows as lines. `why` is
    /// 0 for the command, 1 at the end of a game the hero lived through and 2
    /// of one she died in, `reason` how it ended.
    // not modelled: the row picked in the menu, handed to `query_annotation` (interface, M8)
    // C: dungeon.c show_overview
    pub fn show_overview(&mut self, why: i32, reason: i32, events: &mut Vec<GameEvent>) {
        for row in self.overview_rows(why, reason) {
            events.push(GameEvent::LogMessage { text: row.text });
        }
    }

    /// The rows of [`Self::show_overview`]; `why` -1 is a menu of the levels.
    // C: dungeon.c show_overview
    pub fn overview_rows(&mut self, why: i32, reason: i32) -> Vec<OverviewRow> {
        self.recalc_mapseen(); // lazy initialization
        let mut rows = Vec::new();
        let mut lastdun = -1;
        let endgame = self.lev_in_endgame(self.u_uz());
        // the endgame levels come before the rest of the dungeon
        if endgame {
            self.traverse_mapseenchn(true, (why, reason), &mut lastdun, &mut rows);
        }
        // the dungeon, if the game is over or she is not in the endgame yet
        if why > 0 || !endgame {
            self.traverse_mapseenchn(false, (why, reason), &mut lastdun, &mut rows);
        }
        rows
    }

    /// C `traverse_mapseenchn(viewendgame, win, why, reason, lastdun_p)`: the
    /// levels of the endgame or all the others.
    // C: dungeon.c traverse_mapseenchn
    fn traverse_mapseenchn(
        &self,
        viewendgame: bool,
        (why, reason): (i32, i32),
        lastdun: &mut i16,
        rows: &mut Vec<OverviewRow>,
    ) {
        for mptr in &self.dungeon.mapseen {
            if viewendgame != self.lev_in_endgame(mptr.lev) {
                continue;
            }
            // only a level or a dungeon of interest
            if why != 0 || self.interest_mapseen(mptr) {
                let showheader = mptr.lev.dnum != *lastdun;
                self.print_mapseen(mptr, why, reason, showheader, rows);
                *lastdun = mptr.lev.dnum;
            }
        }
    }

    /// C `print_level_annotation()`: the name the hero gave the level.
    // C: dungeon.c print_level_annotation
    pub fn print_level_annotation(&mut self, events: &mut Vec<GameEvent>) {
        let line = self.level_annotation();
        events.extend(line.map(|text| GameEvent::LogMessage { text }));
    }

    /// The line of [`Self::print_level_annotation`].
    // C: dungeon.c print_level_annotation, get_annotation
    pub fn level_annotation(&self) -> Option<String> {
        let mptr = self.find_mapseen(self.u_uz())?;
        let annotation = mptr.custom.as_deref()?;
        Some(Messages::remember_level_as(annotation, self.locale))
    }

    /// C `query_annotation(lev)`: asks for the name of the level `lev`, the
    /// hero's own for `None`; [`Self::answer_annotate`] gives it.
    // C: dungeon.c query_annotation
    pub fn query_annotation(&mut self, lev: Option<DLevel>) {
        let lev = lev.unwrap_or(self.u_uz());
        let Some(mptr) = self.find_mapseen(lev).filter(|_| self.pending.is_none()) else {
            return;
        };
        let ask = match mptr.custom.as_deref() {
            Some(custom) => AskName::Replace(custom),
            None => AskName::New(self.level_place(lev)),
        };
        let prompt = Messages::ask_level_name(ask, self.locale);
        self.pending = Some(PendingQuestion::Annotate(AnnotateQuestion { prompt, lev }));
    }

    /// C `describe_level(buf, dflgs)` of the level `lev`, as
    /// `query_annotation` calls it: with the dungeon if it is another.
    // C: botl.c describe_level
    fn level_place(&self, lev: DLevel) -> LevelPlace<'static> {
        let uz = self.u_uz();
        let top = &self.dungeon.topology;
        let dungeon = Messages::dungeon_name(i32::from(lev.dnum), self.locale);
        let branch = (lev.dnum != uz.dnum).then_some(dungeon);
        let depth = self.dungeon.depth(lev);
        if lev == uz {
            LevelPlace::Here
        } else if self.dungeon.is_level(lev, top.knox_level) {
            LevelPlace::Knox(dungeon)
        } else if lev.dnum == top.quest_dnum {
            LevelPlace::Home(i32::from(lev.dlevel), branch)
        } else if self.lev_in_endgame(lev) {
            let short = branch.is_none();
            LevelPlace::Plane { depth, short }
        } else if lev.dnum == top.tutorial_dnum && branch.is_none() {
            LevelPlace::Tutorial(depth)
        } else {
            LevelPlace::Level(depth, branch)
        }
    }

    /// The rest of `query_annotation`: an empty line or Escape changes
    /// nothing, spaces alone take the name away.
    // C: dungeon.c query_annotation
    pub(crate) fn annotate_level(&mut self, lev: DLevel, nbuf: &str) {
        if nbuf.is_empty() || nbuf.starts_with('\u{1b}') {
            return;
        }
        let name = crate::naming::mungspaces(nbuf);
        if let Some(mptr) = self.find_mapseen_mut(lev) {
            mptr.custom = Some(name).filter(|name| !name.is_empty());
        }
    }
}

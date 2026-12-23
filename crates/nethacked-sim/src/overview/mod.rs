//! C `dungeon.c`: the overview of the dungeon (`mapseen`) and its commands. V1's.

use nethacked_arena::DLevel;

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dooverview()`: `^O` and `#overview`. Returns whether the command took time.
    // C: dungeon.c dooverview
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn dooverview(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("dooverview");
        false
    }

    /// C `donamelevel()`: `#annotate`. Returns whether the command took time.
    // C: dungeon.c donamelevel
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn donamelevel(&mut self, _events: &mut Vec<GameEvent>) -> bool {
        self.entered_stub("donamelevel");
        false
    }

    // C: dungeon.c show_overview
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn show_overview(&mut self, _why: i32, _reason: i32, _events: &mut Vec<GameEvent>) {
        self.entered_stub("show_overview");
    }

    // C: dungeon.c print_level_annotation
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn print_level_annotation(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("print_level_annotation");
    }

    // C: dungeon.c print_dungeon
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn print_dungeon(
        &mut self,
        _bymenu: bool,
        _rlev: &mut i32,
        _rdgn: &mut i16,
        _events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.entered_stub("print_dungeon");
        0
    }

    // C: dungeon.c lev_by_name
    pub fn lev_by_name(&self, _nam: &str) -> i32 {
        self.entered_stub("lev_by_name");
        0
    }

    // C: dungeon.c init_mapseen
    pub fn init_mapseen(&mut self, _lev: DLevel) {
        self.entered_stub("init_mapseen");
    }

    // C: dungeon.c recalc_mapseen
    pub fn recalc_mapseen(&mut self) {
        self.entered_stub("recalc_mapseen");
    }

    // C: dungeon.c recbranch_mapseen
    pub fn recbranch_mapseen(&mut self, _source: DLevel, _dest: DLevel) {
        self.entered_stub("recbranch_mapseen");
    }

    // C: dungeon.c remdun_mapseen
    pub fn remdun_mapseen(&mut self, _dnum: i16) {
        self.entered_stub("remdun_mapseen");
    }

    // C: dungeon.c update_lastseentyp
    pub fn update_lastseentyp(&mut self, _x: i32, _y: i32) {
        self.entered_stub("update_lastseentyp");
    }

    /// Returns C's `lastseentyp` of the square.
    // C: dungeon.c update_mapseen_for
    pub fn update_mapseen_for(&mut self, _x: i32, _y: i32) -> i32 {
        self.entered_stub("update_mapseen_for");
        0
    }
}

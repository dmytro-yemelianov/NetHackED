//! C `mkmaze.c`: mazes and what finishes a special level. M1's.

use nethacked_types::{Coord, LevelRegionType};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    // C: mkmaze.c wallification
    pub fn wallification(&mut self, _x1: i32, _y1: i32, _x2: i32, _y2: i32) {
        self.entered_stub("wallification");
    }

    // C: mkmaze.c fix_wall_spines
    pub fn fix_wall_spines(&mut self, _x1: i32, _y1: i32, _x2: i32, _y2: i32) {
        self.entered_stub("fix_wall_spines");
    }

    // C: mkmaze.c is_exclusion_zone
    pub fn is_exclusion_zone(&self, _type: LevelRegionType, _x: i32, _y: i32) -> bool {
        self.entered_stub("is_exclusion_zone");
        false
    }

    // C: mkmaze.c fixup_special
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn fixup_special(&mut self, _events: &mut Vec<GameEvent>) {
        self.entered_stub("fixup_special");
    }

    // C: mkmaze.c create_maze
    pub fn create_maze(&mut self, _corrwid: i32, _wallthick: i32, _rmdeadends: bool) {
        self.entered_stub("create_maze");
    }

    // C: mkmaze.c pick_vibrasquare_location
    pub fn pick_vibrasquare_location(&mut self) {
        self.entered_stub("pick_vibrasquare_location");
    }

    // C: mkmaze.c makemaz
    #[allow(clippy::ptr_arg)] // the port pushes its messages
    pub fn makemaz(&mut self, _s: &str, _events: &mut Vec<GameEvent>) {
        self.entered_stub("makemaz");
    }

    // C: mkmaze.c walkfrom
    pub fn walkfrom(&mut self, _x: i32, _y: i32, _typ: i16) {
        self.entered_stub("walkfrom");
    }

    // C: mkmaze.c mazexy
    pub fn mazexy(&mut self, _cc: &mut Coord) {
        self.entered_stub("mazexy");
    }

    // C: mkmaze.c mkportal
    pub fn mkportal(&mut self, _x: i32, _y: i32, _todnum: i16, _todlevel: i16) {
        self.entered_stub("mkportal");
    }
}

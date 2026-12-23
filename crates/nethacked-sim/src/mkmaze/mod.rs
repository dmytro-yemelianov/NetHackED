//! C `mkmaze.c`: mazes and what finishes a special level.

mod baalz;
mod booty;
mod maze;
mod region;
mod special;
mod walls;
mod water;

use nethacked_arena::DLevel;
use nethacked_data::{ItemKindId, MonsterSpeciesId};
use nethacked_types::{Coord, ItemClass, TrapType};

use crate::events::GameEvent;
use crate::mklev::MKTRAP_MAZEFLAG;
use crate::mon_types::MmFlags;
use crate::splev::lua::location::{X_MAZE_MAX, Y_MAZE_MAX};
use crate::world::{say, SimulationWorld};

/// C `mkstairs`' null `croom`, and column 0, which is no place.
const NO_ROOM: usize = 0;
const NOWHERE: Coord = Coord { x: 0, y: 0 };

impl SimulationWorld {
    /// C `makemaz(s)`: the special level `s`, or for "" that of the dungeon's `proto`, one
    /// of its variants by chance; a maze when it has no file.
    // C: mkmaze.c makemaz
    pub fn makemaz(&mut self, s: &str, events: &mut Vec<GameEvent>) {
        let mut protofile = self.maze_protofile(s);
        // not modelled: SPLEVTYPE, the variant that debug mode asks for (the interface)
        if !protofile.is_empty() {
            self.check_ransacked(&protofile);
            protofile.push_str(".lua"); // C LEV_EXT
            self.making_mut().in_mk_themerooms = false;
            if self.load_special(&protofile, events) {
                // some levels can end up with monsters on dead mon list, including light
                // source monsters
                self.dmonsfree();
                return; // no mazification right now
            }
            let line = format!("Couldn't load \"{protofile}\" - making a maze.");
            say(events, &line); // C's impossible
        }
        self.make_maze(events);
    }

    /// `makemaz`'s name of the file, without its ending.
    // C: mkmaze.c makemaz
    fn maze_protofile(&mut self, s: &str) -> String {
        let uz = self.u_uz();
        let made = self.made_dungeon();
        let proto = made.map_or(String::new(), |d| d.def(uz).proto.clone());
        let rndlevs = self.Is_special(uz).map_or(0, |sp| sp.rndlevs);
        let mut name = if !s.is_empty() {
            s.to_string()
        } else if !proto.is_empty() && self.dunlevs_in_dungeon(self.current_branch) > 1 {
            format!("{proto}{}", self.dunlev())
        } else {
            proto
        };
        if !name.is_empty() && rndlevs != 0 {
            let n = self.rnd(rndlevs.into());
            name = format!("{name}-{n}");
        }
        name
    }

    /// `makemaz`'s maze, with its stairs and all that is in it.
    // C: mkmaze.c makemaz
    fn make_maze(&mut self, events: &mut Vec<GameEvent>) {
        self.level.flags.is_maze_lev = true;
        self.level.flags.corrmaze = self.rn2(3) == 0;
        let invocation = self.invocation_lev();
        if !invocation && self.rn2(2) != 0 {
            let rmdeadends = self.rn2(5) == 0;
            self.create_maze(-1, -1, rmdeadends);
        } else {
            self.create_maze(1, 1, false);
        }
        if !self.level.flags.corrmaze {
            self.wallification(2, 2, X_MAZE_MAX, Y_MAZE_MAX);
        }
        let mm = self.place_in_maze();
        self.mkstairs(mm, true, NO_ROOM, false);
        if invocation {
            // choose "vibrating square" location
            self.pick_vibrasquare_location();
            if let Some(at) = self.vibrating_square {
                self.maketrap(at, TrapType::VibratingSquare, events);
            }
        } else {
            let mm = self.place_in_maze();
            self.mkstairs(mm, false, NO_ROOM, false);
        }
        // place branch stair or portal
        self.place_branch(self.Is_branchlev(self.u_uz()), NOWHERE);
        self.populate_maze(events);
    }

    /// `mazexy`'s place.
    pub(crate) fn place_in_maze(&mut self) -> Coord {
        let mut mm = NOWHERE;
        self.mazexy(&mut mm);
        mm
    }

    /// Objects and monsters for a random maze.
    // C: mkmaze.c populate_maze
    fn populate_maze(&mut self, events: &mut Vec<GameEvent>) {
        for _ in 0..self.rn1(8, 11) {
            let mm = self.place_in_maze();
            let class = (self.rn2(2) != 0).then_some(ItemClass::Gem);
            self.mkobj_at(class, mm, true);
        }
        for _ in 0..self.rn1(10, 2) {
            let mm = self.place_in_maze();
            self.mksobj_at(ItemKindId::BOULDER, mm, true, false);
        }
        for _ in 0..self.rn2(3) {
            let mm = self.place_in_maze();
            let minotaur = self.species_index(MonsterSpeciesId::MINOTAUR);
            self.makemon(minotaur, Some(mm), MmFlags::NONE, events);
        }
        for _ in 0..self.rn1(5, 7) {
            let mm = self.place_in_maze();
            self.makemon(None, Some(mm), MmFlags::NONE, events);
        }
        for _ in 0..self.rn1(6, 7) {
            let mm = self.place_in_maze();
            self.mkgold(0, mm);
        }
        for _ in 0..self.rn1(6, 7) {
            self.mktrap(0, MKTRAP_MAZEFLAG, None, None, events);
        }
    }

    /// C `mkportal(x, y, todnum, todlevel)`: a magic portal at `x, y` to that level, whose
    /// own portal leads here.
    // C: mkmaze.c mkportal
    pub fn mkportal(&mut self, x: i32, y: i32, todnum: i16, todlevel: i16) {
        let Some(at) = crate::monmove::isok(x, y) else {
            return;
        };
        // C's impossible when it is not made: "portal on top of portal?"
        if self.maketrap(at, TrapType::MagicPortal, &mut Vec::new()) {
            if let Some(ttmp) = self.level.traps.get_mut(&at) {
                ttmp.dst = Some((todnum, todlevel));
            }
        }
    }
}

/// C `lev` of `place_lregion`: where a portal leads.
type Leads = Option<DLevel>;

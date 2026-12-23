//! C `nhlua.c`, `nhlobj.c` and the shared half of `sp_lev.c`: the way into a level file. G1's.
//!
//! The doors for the other cards:
//! - [`HostFns`]: a module's `DES` table is its functions of `des` ([`des`]);
//! - [`args`]: `lcheck_param_table`, `get_table_*`, `nhl_error`;
//! - [`coord`]: `get_table_xy_or_coord`, `get_table_region`, `sp_coord_pack`;
//! - [`location`]: `get_location`, `get_location_coord` and the humidity flags;
//! - [`mapchr`]: the map characters, C's `typ` and `tile_of_typ`;
//! - `SimulationWorld::with_events`: the list for a call that tells something;
//! - `SimulationWorld::load_level_text`: a test's own level file.

pub mod args;
pub mod coord;
pub mod des;
pub mod level;
pub mod location;
pub mod mapchr;
mod nh;
mod nh_level;
mod nh_timer;
mod u;

pub use des::HostFns;

use nethacked_data::level_files::LEVEL_FILES;
use nethacked_lua::{Error, Lua};
use nethacked_types::{COLNO, ROWNO};

use crate::events::GameEvent;
use crate::splev::selection::lua::l_selection_register;
use crate::terrain::count_level_features;
use crate::world::{say, SimulationWorld};

/// The interpreter over the world.
pub type State = Lua<SimulationWorld>;

/// Why a file was not run to its end.
#[derive(Debug, Clone)]
pub enum LoadError {
    /// There is no file of the name.
    NoFile(String),
    /// The file has a mistake, or a host function refused its arguments.
    Lua(Error),
}

impl From<Error> for LoadError {
    fn from(error: Error) -> Self {
        LoadError::Lua(error)
    }
}

impl std::fmt::Display for LoadError {
    /// The texts of C's `impossible` in `nhl_loadlua` and `nhl_pcall_handle`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::NoFile(name) => write!(f, "nhl_loadlua: Error opening ({name})"),
            LoadError::Lua(error) => write!(f, "Lua error: {error}"),
        }
    }
}

/// The text of the game's file `name` (`oracle.lua`).
pub fn level_file(name: &str) -> Option<&'static str> {
    let at = LEVEL_FILES.binary_search_by_key(&name, |&(file, _)| file);
    at.ok().map(|i| LEVEL_FILES[i].1)
}

impl SimulationWorld {
    /// Runs `act` with a list of events; a host function has none, and what is told goes to
    /// `load_special`'s caller.
    pub fn with_events<T>(&mut self, act: impl FnOnce(&mut Self, &mut Vec<GameEvent>) -> T) -> T {
        let mut events = std::mem::take(&mut self.making_mut().events);
        let result = act(self, &mut events);
        // `act` may have run another function that told something
        events.append(&mut self.making_mut().events);
        self.making_mut().events = events;
        result
    }

    /// C `nhl_loadlua(L, fname)`: runs the game's file in a state.
    // C: nhlua.c nhl_loadlua
    pub fn nhl_loadlua(&mut self, lua: &mut State, fname: &str) -> Result<(), LoadError> {
        let source = level_file(fname).ok_or_else(|| LoadError::NoFile(fname.to_owned()))?;
        lua.exec(self, fname, source.as_bytes())?;
        Ok(())
    }

    /// C `nhl_init(sbi)`: a state with the host's tables, and `nhlib.lua` run in it, whose
    /// shuffle of `align` draws. C's `nhl_done` is the state's drop.
    // not modelled: the sandbox's limits of memory and steps (M8)
    // C: nhlua.c nhl_init
    pub fn nhl_init(&mut self) -> Result<State, LoadError> {
        let mut lua = State::new();
        nh::register(&mut lua);
        u::init_u_data(&mut lua);
        l_selection_register(&mut lua)?;
        des::l_register_des(&mut lua);
        self.nhl_loadlua(&mut lua, "nhlib.lua")?;
        Ok(lua)
    }

    /// C `load_lua(name, sbi)`: a new state, and the file run in it.
    // C: nhlua.c load_lua
    fn load_lua(&mut self, name: &str, source: Option<&str>) -> Result<(), LoadError> {
        let mut lua = self.nhl_init()?;
        let source = source.ok_or_else(|| LoadError::NoFile(name.to_owned()))?;
        lua.exec(self, name, source.as_bytes())?;
        Ok(())
    }

    /// C `load_special(name)`: runs the level file `name` (`oracle.lua`) over the level in the
    /// making, and finishes the level. False when there is no such file or the file has a
    /// mistake; as in C the level then has the flags of a new coder and what the file did
    /// before the mistake, and the caller makes another level over it (`makemaz`). A mistake
    /// is told, and in a build of tests it panics.
    // C: sp_lev.c load_special
    pub fn load_special(&mut self, name: &str, events: &mut Vec<GameEvent>) -> bool {
        let stubs = self.stubs_entered();
        match self.load_level_text(name, level_file(name), events) {
            Ok(()) => true,
            Err(error) => {
                let mistake = matches!(error, LoadError::Lua(_));
                // what an unported function gives back may be the mistake
                let unported = self.stubs_entered() > stubs;
                if cfg!(feature = "oracle") && mistake && !unported {
                    panic!("{name}: {error}");
                }
                say(events, &error.to_string());
                false
            }
        }
    }

    /// [`Self::load_special`] of a given text, with the mistake for its result: a test's own
    /// level file. `None` is a file that is not there.
    // C: sp_lev.c load_special
    pub fn load_level_text(
        &mut self,
        name: &str,
        source: Option<&str>,
        events: &mut Vec<GameEvent>,
    ) -> Result<(), LoadError> {
        self.create_des_coder();
        let loaded = self.load_lua(name, source);
        events.append(&mut self.making_mut().events);
        if loaded.is_ok() {
            self.finish_special(events);
        }
        self.making_mut().coder = None;
        loaded
    }

    /// `load_special` after the file.
    // C: sp_lev.c load_special
    fn finish_special(&mut self, events: &mut Vec<GameEvent>) {
        self.link_doors_rooms();
        self.remove_boundary_syms();
        if self.coder_mut().check_inaccessibles {
            self.ensure_way_out();
        }
        self.map_cleanup();
        if !self.level.flags.corrmaze {
            self.wallification(1, 0, COLNO as i32 - 1, ROWNO as i32 - 1);
        }
        let allow_flips = self.coder_mut().allow_flips;
        self.flip_level_rnd(allow_flips, false);
        count_level_features(&mut self.level);
        if self.coder_mut().solidify {
            self.solidify_map();
        }
        // before premap_detect, or branch stairs are not premapped
        self.fixup_special(events);
        if self.coder_mut().premapped != 0 {
            self.premap_detect(events);
        }
    }
}

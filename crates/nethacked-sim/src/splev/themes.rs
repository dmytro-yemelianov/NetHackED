//! C `mklev.c`: the Lua states of the themed rooms, and their steps before, between and after
//! the making of the rooms. C2's.

use nethacked_types::{COLNO, ROWNO};

use crate::events::GameEvent;
use crate::splev::lua::State;
use crate::world::{say, SimulationWorld};

/// C `enum lua_theme_group` (hack.h): which of the themes to free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LuaThemeGroup {
    AllThemes = 1,
    MostThemes,
    TutThemes,
}

impl SimulationWorld {
    /// C `free_luathemes(theme_group)`: the dungeons of the group forget their themes, whose
    /// state the engine keeps as the order of `align` (`DungeonDef::themes_align`).
    // C: mklev.c free_luathemes
    pub fn free_luathemes(&mut self, theme_group: LuaThemeGroup) {
        let tutorial_dnum = self.dungeon.topology.tutorial_dnum;
        let endgame_dnum = self.dungeon.topology.astral_level.dnum;
        for (i, dungeon) in (0..).zip(&mut self.dungeon.dungeons) {
            if (theme_group == LuaThemeGroup::TutThemes && i != tutorial_dnum)
                || (theme_group == LuaThemeGroup::MostThemes && i == endgame_dnum)
            {
                continue;
            }
            dungeon.themes_align = None;
        }
    }

    /// `makerooms`'s themes of the hero's dungeon, their file run: none in a dungeon without
    /// them, or whose file has a mistake; that one is not tried again.
    // C: mklev.c makerooms
    pub(crate) fn load_themes(&mut self, events: &mut Vec<GameEvent>) -> Option<State> {
        let dnum = self.u_uz().dnum as usize;
        let fname = self.dungeon.dungeons.get(dnum)?.themerms.clone();
        if fname.is_empty() {
            return None;
        }
        let loaded = self.nhl_init_themes(dnum).and_then(|mut themes| {
            let run = self.nhl_loadlua(&mut themes, &fname);
            match run {
                Ok(()) => Ok(themes),
                Err(error) => {
                    self.nhl_done(themes);
                    Err(error)
                }
            }
        });
        match loaded {
            Ok(themes) => Some(themes),
            Err(error) => {
                say(events, &error.to_string());
                // don't try again when making next level
                let dungeon = &mut self.dungeon.dungeons[dnum];
                dungeon.themerms.clear();
                dungeon.themes_align = None;
                None
            }
        }
    }

    /// Calls the function `name` of the themes' file, with `in_mk_themerooms` set. A mistake in
    /// it is told and gives false; C panics there, and a build of tests does.
    // C: mklev.c makerooms, themerooms_post_level_generate
    pub(crate) fn call_themes(
        &mut self,
        themes: &mut State,
        name: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let making = self.making_mut();
        making.in_mk_themerooms = true;
        making.themeroom_failed = false;
        let function = themes.global(name);
        let done = themes.call(self, &function, Vec::new());
        let making = self.making_mut();
        making.in_mk_themerooms = false;
        events.append(&mut making.events);
        match done {
            Ok(_) => true,
            Err(error) if cfg!(feature = "oracle") => panic!("{name}: {error}"),
            Err(error) => {
                say(events, &format!("Lua error: {error}"));
                false
            }
        }
    }

    /// C `themerooms_post_level_generate()`: what the themed rooms left to do once the whole
    /// level is there, and the walls again, on every level of a dungeon whose themes were
    /// loaded. `themes` is the state [`Self::load_themes`] gave for this level: on a level
    /// that `makerooms` did not make it has nothing left to do, so there is none.
    // C: mklev.c themerooms_post_level_generate
    pub(crate) fn themerooms_post_level_generate(
        &mut self,
        themes: Option<State>,
        events: &mut Vec<GameEvent>,
    ) {
        let dnum = self.u_uz().dnum as usize;
        let dungeon = self.dungeon.dungeons.get(dnum);
        if dungeon.is_none_or(|dungeon| dungeon.themes_align.is_none()) {
            return;
        }
        self.reset_xystart_size();
        if let Some(mut themes) = themes {
            self.call_themes(&mut themes, "post_level_generate", events);
            self.nhl_done(themes);
        }
        self.wallification(1, 0, COLNO as i32 - 1, ROWNO as i32 - 1);
        self.making_mut().coder = None;
    }
}

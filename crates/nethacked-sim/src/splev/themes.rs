//! C `mklev.c`: the themed rooms' Lua states. C2's.

use crate::world::SimulationWorld;

/// C `enum lua_theme_group` (hack.h): which of the themes to free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LuaThemeGroup {
    AllThemes = 1,
    MostThemes,
    TutThemes,
}

impl SimulationWorld {
    // C: mklev.c free_luathemes
    pub fn free_luathemes(&mut self, _theme_group: LuaThemeGroup) {
        self.entered_stub("free_luathemes");
    }

    // C: mklev.c themerooms_post_level_generate
    pub fn themerooms_post_level_generate(&mut self) {
        self.entered_stub("themerooms_post_level_generate");
    }
}

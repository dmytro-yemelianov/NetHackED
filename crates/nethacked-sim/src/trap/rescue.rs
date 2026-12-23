//! Where a hero saved from the water or the lava finds herself (C trap.c
//! `back_on_ground`, `rescued_from_terrain`), card H0.

use nethacked_i18n::Messages;

use crate::attack_state::PlnMsg;
use crate::end::EndHow;
use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `back_on_ground(rescued)`: "You are back on solid ground.", or for a
    /// hero just `rescued` "You find yourself on ...".
    // C: trap.c back_on_ground
    pub(crate) fn back_on_ground(&mut self, rescued: bool, events: &mut Vec<GameEvent>) {
        let over = self.levitation() || self.flying();
        let here = self.hero_coord();
        // not modelled: ice_descr, "thin ice" by the time it has left (M6c);
        // flags.verbose off, "Back" (M8)
        let surf = match self.level.get_tile(here).is_ice() {
            true => "ice",
            false => self.surface(here),
        };
        let line = Messages::back_on_ground(rescued, over, surf, self.locale);
        self.say_flagged(events, &line, PlnMsg::BackOnGround);
    }

    /// C `rescued_from_terrain(how)`: life-saving or divine rescue has
    /// attempted to get the hero out of hostile terrain and put her in an
    /// unexpected spot, or failed due to an overfull level and just prevented
    /// death so "back on solid ground" may be inappropriate.
    // C: trap.c rescued_from_terrain
    pub(crate) fn rescued_from_terrain(&mut self, how: EndHow, events: &mut Vec<GameEvent>) {
        let tile = self.level.get_tile(self.hero_coord());
        let l = self.locale;
        // not modelled: the Plane of Water, "in the midst of" and "an air
        // bubble" (M6c); hliquid's hallucinated liquids (M7)
        let line = match how {
            EndHow::Drowning if tile.is_pool() => {
                Some(Messages::find_yourself_of_water(tile.is_waterwall(), l))
            }
            EndHow::Drowning if tile.is_air() => Some(Messages::find_yourself_mid_air(l)),
            EndHow::Burning | EndHow::Dissolved if tile.is_pool() => {
                Some(Messages::find_yourself_water(self.plight.uinwater, l))
            }
            EndHow::Burning | EndHow::Dissolved if tile.is_lava() => {
                Some(Messages::find_yourself_on_lava(l))
            }
            _ => None,
        };
        match line {
            // for describe_decor()
            Some(line) => self.say_flagged(events, line, PlnMsg::BackOnGround),
            None => self.back_on_ground(true, events),
        }
        let here = self.hero_coord();
        self.update_lastseentyp(here.x as i32, here.y as i32);
        // not modelled: iflags.prev_decor, which only the option mention_decor
        // reads (M8)
    }
}

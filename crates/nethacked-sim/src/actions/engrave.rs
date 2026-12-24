//! The wear of an engraving underfoot (engrave.c).

use nethacked_core::engraving::EngravingMedium;
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `u_wipe_engr`: the engraving under the hero loses up to `cnt`
    /// characters, if she can reach the floor (here: is not levitating).
    // C: engrave.c u_wipe_engr
    pub(crate) fn u_wipe_engr(&mut self, cnt: u32) -> Vec<GameEvent> {
        let Some(hero) = self.arena.actors.get(self.player_id) else {
            return Vec::new();
        };
        if self.levitation() {
            return Vec::new();
        }
        self.wipe_engr_at(hero.coord, cnt, false)
    }

    /// C `wipe_engr_at`: `cnt` characters of a text in dust or blood wear; of an engraved or marked one
    /// a single character with chance `1 / (1 + 50 / (cnt + 1))`; burned text wears only on ice
    /// or by magic, half the time. A text with nothing left is gone.
    // C: engrave.c wipe_engr_at
    pub(crate) fn wipe_engr_at(&mut self, at: Coord, cnt: u32, magical: bool) -> Vec<GameEvent> {
        let Some(ep) = self.engr_at(at) else {
            return Vec::new();
        };
        // Headstones and some specially marked engravings are indelible
        if matches!(ep.medium, EngravingMedium::Headstone) || ep.nowipeout {
            return Vec::new();
        }
        let (medium, text) = (ep.medium, ep.text.clone());
        let ice = matches!(self.level.get_tile(at), Tile::Ice { .. });
        let burned = matches!(medium, EngravingMedium::Burned);
        if burned && !ice && !(magical && self.rn2(2) == 0) {
            return Vec::new();
        }
        let mut cnt = cnt;
        if !matches!(medium, EngravingMedium::Dust | EngravingMedium::Blood) {
            cnt = u32::from(self.rn2(1 + 50 / (cnt + 1)) == 0);
        }
        let worn = self.wipeout_text(&text, cnt, 0);
        let worn = worn.trim_start_matches(' ');
        if worn == text {
            return Vec::new();
        }
        let remaining = (!worn.is_empty()).then(|| worn.to_string());
        let mut events = Vec::new();
        match self.level.engravings.get_mut(&at) {
            Some(ep) if remaining.is_some() => {
                ep.text = worn.into();
                events.push(GameEvent::EngravingDegraded {
                    coord: at,
                    remaining,
                });
            }
            _ => self.del_engr(at, &mut events),
        }
        events
    }
}

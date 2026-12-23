//! Floor engraving creation across various media (dust, burn, carve, mark).

use nethacked_core::{energy::NORMAL_SPEED, engraving::EngravingMedium};
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    // not modelled: doengrave's stylus, and learnwand of a wand used as one (M7)
    pub(crate) fn handle_engrave(
        &mut self,
        text: String,
        medium: EngravingMedium,
    ) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let Some(player) = self.arena.actors.get(self.player_id).cloned() else {
            return events;
        };

        let p_coord = player.coord;
        let engraving = nethacked_core::engraving::Engraving::new(text.clone(), medium);
        self.level.set_engraving(p_coord, engraving);
        events.push(GameEvent::EngravingAdded {
            coord: p_coord,
            text: text.clone(),
        });
        let medium_desc = match medium {
            nethacked_core::engraving::EngravingMedium::Dust(_) => "in the dust",
            nethacked_core::engraving::EngravingMedium::Burned => "with searing fire",
            nethacked_core::engraving::EngravingMedium::Carved(_) => "into the stone",
            nethacked_core::engraving::EngravingMedium::Marked(_) => "with marking ink",
            nethacked_core::engraving::EngravingMedium::Headstone => "into the stone",
        };
        events.push(GameEvent::LogMessage {
            text: format!("You write \"{text}\" {medium_desc} on the floor."),
        });
        self.scheduler.hero_act(NORMAL_SPEED);

        events
    }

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

    /// C `wipe_engr_at`: dust wears by `cnt`; engraved and marked text by
    /// one with chance `1 / (1 + 50 / (cnt + 1))`; burned text only on ice
    /// or by magic, half the time. Rust wears an engraving by whole steps
    /// (`Engraving::smudge`), not C's character rubouts (`wipeout_text`).
    // not modelled: wipeout_text and its table rubouts[] (M6b)
    // C: engrave.c wipe_engr_at
    pub(crate) fn wipe_engr_at(&mut self, at: Coord, cnt: u32, magical: bool) -> Vec<GameEvent> {
        let Some(medium) = self.level.engravings.get(&at).map(|e| e.medium) else {
            return Vec::new();
        };
        // Headstones are indelible
        if matches!(medium, EngravingMedium::Headstone) {
            return Vec::new();
        }
        let ice = matches!(self.level.get_tile(at), Tile::Ice { .. });
        let burned = matches!(medium, EngravingMedium::Burned);
        if burned && !ice && !(magical && self.rn2(2) == 0) {
            return Vec::new();
        }
        let mut cnt = cnt;
        if !matches!(medium, EngravingMedium::Dust(_)) {
            cnt = u32::from(self.rn2(1 + 50 / (cnt + 1)) == 0);
        }
        let mut remaining = None;
        for _ in 0..cnt {
            match self.level.smudge_engraving(at) {
                Some(Some(e)) => remaining = Some(Some(e.text)),
                Some(None) => remaining = Some(None),
                None => break,
            }
        }
        remaining.map_or_else(Vec::new, |remaining| {
            vec![GameEvent::EngravingDegraded {
                coord: at,
                remaining,
            }]
        })
    }
}

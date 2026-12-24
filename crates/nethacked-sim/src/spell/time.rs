//! What time does to the hero's spells: she forgets them, and the spell of
//! protection wears off.

use nethacked_data::{mondata, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::Messages;
use nethacked_types::{SkillLevel, Tile};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `age_spells()`, once a turn: her knowledge of every spell fades.
    // C: spell.c age_spells
    pub(crate) fn age_spells(&mut self) {
        for spell in &mut self.spells.spl_book {
            if spell.sp_know != 0 {
                spell.sp_know -= 1;
            }
        }
    }

    /// Dissipates the protection of the spell.
    // C: part of timeout.c nh_timeout (`u.usptime`)
    pub(crate) fn spellprot_dissipates(&mut self, events: &mut Vec<GameEvent>) {
        if self.spells.usptime == 0 {
            return;
        }
        self.spells.usptime -= 1;
        if self.spells.usptime == 0 && self.progress.uspellprot > 0 {
            self.spells.usptime = self.spells.uspmtime;
            self.progress.uspellprot -= 1;
            self.find_ac();
            if !self.blind() {
                let left = self.progress.uspellprot > 0;
                self.norep(events, Messages::haze_dissipates(left, self.locale));
            }
        }
    }

    /// C `cast_protection()`: a golden haze about her stops blows. The more
    /// of it she has, and the better her natural armor, the less she gets.
    // C: spell.c cast_protection
    pub(super) fn cast_protection(&mut self, events: &mut Vec<GameEvent>) {
        let uspellprot = self.progress.uspellprot as i32;
        let loglev = self
            .hero_level()
            .checked_ilog2()
            .map_or(0, |l| l as i32 + 1);
        let natac = self.arena.actors[self.player_id].ac + uspellprot;
        let natac = (10 - natac) / 10; // convert to positive and scale down
        let gain = loglev - uspellprot / (4 - natac.min(3));
        if gain <= 0 {
            say(events, Messages::skin_feels_warm(self.locale));
            return;
        }
        if !self.blind() {
            // not modelled: hcolor, the color a hallucinating hero sees (M8)
            if uspellprot != 0 {
                say(events, Messages::haze_thickens(self.locale));
            } else {
                let line = Messages::haze_shimmers(self.atmosphere(), self.locale);
                say(events, &line);
            }
        }
        self.progress.uspellprot += gain as u32;
        let expert = self.spell_skill(K::SPE_PROTECTION) == SkillLevel::Expert;
        self.spells.uspmtime = if expert { 20 } else { 10 };
        if self.spells.usptime == 0 {
            self.spells.usptime = self.spells.uspmtime;
        }
        self.find_ac();
    }

    /// What is about her: the inside of an engulfer, water, trees or air.
    // not modelled: hliquid, a hallucinating hero's water (M8)
    // C: part of spell.c cast_protection
    fn atmosphere(&self) -> &'static str {
        let engulfer = self.plight.ustuck.filter(|_| self.plight.uswallow);
        if let Some(pm) = engulfer.and_then(|m| self.mdat(m)) {
            return if pm.id == Some(M::FOG_CLOUD) {
                "mist"
            } else if mondata::is_whirly(pm) {
                "maelstrom"
            } else if mondata::enfolds(pm) {
                "folds"
            } else if mondata::is_animal(pm) {
                "maw"
            } else {
                "ooze"
            };
        }
        match self.level.get_tile(self.hero_coord()) {
            _ if self.plight.uinwater => "water",
            Tile::Cloud => "cloud",
            Tile::Tree { .. } => "vegetation",
            tile if tile.is_stwall() => "stone",
            _ => "air",
        }
    }
}

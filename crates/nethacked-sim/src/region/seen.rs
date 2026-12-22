//! What the hero sees of the regions (region.c, display.c).

use nethacked_arena::MApType;
use nethacked_data::map_glyph;
use nethacked_data::symbols::cmap::{S_cloud, S_poisoncloud};
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use super::shape::inside_region;
use crate::props::accessible_at;
use crate::props::effects::dist2;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `visible_region_at(x, y)`: the first cloud over the square.
    // C: region.c visible_region_at
    pub(crate) fn visible_region_at(&self, at: Coord) -> Option<usize> {
        let mut regions = self.level.regions.iter();
        regions.position(|r| r.visible && inside_region(r, at))
    }

    /// C `any_visible_region()`.
    // C: region.c any_visible_region
    pub(crate) fn any_visible_region(&self) -> bool {
        self.level.regions.iter().any(|r| r.visible)
    }

    /// C `reg_damg(reg)`: what the cloud does to those inside, each turn.
    // C: region.c reg_damg
    pub(crate) fn reg_damg(&self, region: usize) -> i32 {
        let reg = &self.level.regions[region];
        if reg.visible {
            reg.arg
        } else {
            0
        }
    }

    /// Whether the cloud over `at` is of poison gas; `None` without a cloud.
    /// C reads its glyph, which a cloud keeps while it thins.
    pub fn cloud_at(&self, at: Coord) -> Option<bool> {
        let region = self.visible_region_at(at)?;
        Some(self.cloud_sym(region) == S_poisoncloud)
    }

    /// The map symbol of a cloud's glyph.
    // C: display.h glyph_to_cmap
    fn cloud_sym(&self, region: usize) -> usize {
        match self.level.regions[region].glyph == super::clouds::cloud_glyph(true) {
            true => S_poisoncloud,
            false => S_cloud,
        }
    }

    /// C `show_region(reg, x, y)`: the symbol and colour of the cloud, which
    /// the frontends draw where [`Self::shown_region`] has one.
    // C: region.c show_region
    pub fn show_region(&self, region: usize) -> (char, u8) {
        map_glyph(self.cloud_sym(region))
    }

    /// The cloud that hides what is at `at`, a square in sight: over floor,
    /// water and lava, unless the hero makes out a monster there.
    // C: display.c newsym
    pub fn shown_region(&self, at: Coord) -> Option<usize> {
        let region = self.visible_region_at(at)?;
        let tile = self.level.get_tile(at);
        let over = accessible_at(tile) || tile.is_pool() || tile.is_lava();
        (over && !self.mon_overrides_region(at)).then_some(region)
    }

    /// A monster at `at` that the hero senses, or has beside her, shows in
    /// the cloud; so does the memory of an unseen one.
    // C: display.c mon_overrides_region
    fn mon_overrides_region(&self, at: Coord) -> bool {
        if let Some(mon) = self.m_at(at) {
            let m = &self.arena.actors[mon];
            if m.coord == at && (self.sensemon(m) || self.mon_warning(m)) {
                return true;
            }
            let r = i64::from(self.plight.xray_range.max(1));
            let posed = matches!(m.mon.m_ap_type, MApType::Furniture | MApType::Object);
            let near = dist2(at, self.hero_coord()) <= r * (r + 1);
            if !self.blind() && self.mon_visible(m) && !posed && near {
                return true;
            }
        }
        self.level.remembered_unseen.contains(&at)
    }

    /// C `visible_region_summary(win)`: the lines of `#timeout` on the clouds.
    #[allow(dead_code)] // #timeout calls it (M8)
                        // C: region.c visible_region_summary
    pub(crate) fn visible_region_summary(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for reg in self.level.regions.iter().filter(|r| r.visible) {
            if lines.is_empty() {
                lines.push(String::new());
                lines.push(Messages::visible_regions(self.locale).to_string());
            }
            let b = reg.bounding_box;
            lines.push(format!(
                "{:5}  {:<16}  @[{},{}..{},{}]",
                reg.ttl + 1,
                Messages::region_type(reg.arg, self.locale),
                b.lx,
                b.ly,
                b.hx,
                b.hy
            ));
        }
        lines
    }
}

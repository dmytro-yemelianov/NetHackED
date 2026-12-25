//! `#terrain`: the known map without what lies on it (C `cmd.c` `doterrain`,
//! `detect.c` `reveal_terrain`).

use nethacked_arena::MApType;
use nethacked_data::symbols::cmap::{S_corr, S_darkroom, S_litcorr, S_room, S_stone, S_tree};
use nethacked_dungeon::Posed;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use super::{TER_MAP, TER_OBJ, TER_TRP};
use crate::events::GameEvent;
use crate::question::{BrowseView, ItemsAsk};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// "View which?"; no time elapses.
    // not modelled: the maps of explore and debug modes (M8)
    // C: cmd.c doterrain
    pub(crate) fn doterrain(&mut self) {
        self.recalc_mapseen();
        let rows = Self::text_rows(Messages::terrain_choices(self.locale).map(str::to_string));
        let prompt = Messages::view_which(self.locale).into();
        self.ask_items(ItemsAsk::Terrain, prompt, rows);
    }

    /// She looks about the known map; `None`: Escape. What shows is
    /// [`Self::reveal_terrain_getglyph`]'s.
    // C: detect.c reveal_terrain
    pub(crate) fn reveal_terrain(&mut self, ter_typ: Option<u32>, events: &mut Vec<GameEvent>) {
        let Some(which) = ter_typ else {
            return;
        };
        let stunned = self.hero.afflictions.transient.stunned > 0;
        if self.hallucination() || stunned || self.confusion() {
            return say(events, Messages::too_disoriented(self.locale));
        }
        let _ = self.unconstrain_map();
        let (traps, objects) = (which & TER_TRP != 0, which & TER_OBJ != 0);
        let line = Messages::showing_terrain(traps, objects, self.locale);
        say(events, line);
        let view = BrowseView {
            ter_typ: which | TER_MAP,
            ..BrowseView::default()
        };
        self.browse_map(view, Messages::anything_of_interest(self.locale));
        self.map_redisplay();
    }

    /// The symbol and colour that `#terrain` shows at `at`: what the hero
    /// remembers without the monsters and, unless `which` keeps them, the
    /// objects and the traps.
    // not modelled: TER_MON and TER_FULL, which no menu of normal play picks
    // (M8); the glyph of a remembered terrain that has changed since, unless a
    // mimic plays it: the terrain now shows (display, M8)
    // C: detect.c reveal_terrain_getglyph
    pub fn reveal_terrain_getglyph(&self, at: Coord, which: u32) -> (char, u8) {
        let (keep_traps, keep_objs) = (which & TER_TRP != 0, which & TER_OBJ != 0);
        let saw = self.level.last_seen.get(&at);
        let posed = self.level.posed.get(&at);
        let unseen = self.level.remembered_unseen.contains(&at);
        let object = saw.is_some_and(|saw| saw.object.is_some())
            || matches!(posed, Some(Posed::Object { .. }));
        let remembered = self.remembered_glyph(at);
        if keep_objs && object && !unseen {
            return remembered.unwrap_or(self.cmap_glyph(S_stone));
        }
        let region = self.visible_region_at(at).filter(|_| keep_traps);
        if let Some(trap) = self.trap_glyph(at).filter(|_| keep_traps) {
            if !self.covers_traps(at) || region.is_some() {
                return trap;
            }
        }
        if let Some(region) = region {
            return self.show_region(region);
        }
        let marked = self.shown_trap_sym(at).filter(|_| posed.is_some());
        if let Some(sym) = marked.filter(|_| keep_traps) {
            return self.cmap_glyph(sym);
        }
        let seen = match self.level.flags.hero_memory {
            true => self.level.seenv(at) != 0,
            false => self.cansee(at),
        };
        if !seen {
            let bare = match self.level.flags.arboreal {
                true => S_tree,
                false => S_stone,
            };
            return self.cmap_glyph(bare);
        }
        let mimic = self.m_at(at).filter(|m| *m != self.player_id);
        let plays = |m: &_| self.arena.actors[*m].mon.m_ap_type == MApType::Furniture;
        if let Some(glyph) = mimic.filter(plays).and_then(|m| self.disguise_glyph(m)) {
            return glyph;
        }
        self.undarkened(self.terrain_glyph(at))
    }

    /// A dark room and a lit corridor show as any other.
    // C: part of detect.c reveal_terrain_getglyph
    fn undarkened(&self, glyph: (char, u8)) -> (char, u8) {
        for (from, to) in [(S_darkroom, S_room), (S_litcorr, S_corr)] {
            if glyph == self.cmap_glyph(from) {
                return self.cmap_glyph(to);
            }
        }
        glyph
    }
}

//! The magic that shows the map (C detect.c): magic mapping, clairvoyance and
//! the wand of probing.

mod ball;
mod gold;
mod objects;
mod terrain;
mod things;
mod traps;

pub(crate) use gold::Detected;
pub(crate) use traps::ttyp_of;

use nethacked_arena::{ActorId, ItemId};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, Tile, COLNO, ROWNO};

use crate::events::GameEvent;
use crate::question::{BrowseView, MagicAsk};
use crate::uhitm::Shown;
use crate::walls::SVALL;
use crate::world::{say, SimulationWorld};

/// C `browse_map`'s `ter_typ` (flag.h:291).
pub(crate) const TER_MAP: u32 = 0x01;
pub(crate) const TER_TRP: u32 = 0x02;
pub(crate) const TER_OBJ: u32 = 0x04;
pub(crate) const TER_MON: u32 = 0x08;
pub(crate) const TER_DETECT: u32 = 0x20;

impl SimulationWorld {
    /// C `unconstrain_map()`: a hero under water or swallowed is put on the
    /// normal map; whether she was.
    // u.uburied has no field: nothing buries the hero alive but dig.c
    // bury_you, which C never calls
    // C: detect.c unconstrain_map
    pub(crate) fn unconstrain_map(&mut self) -> bool {
        let u = &mut self.plight;
        let res = u.uinwater || u.uswallow;
        u.save_uinwater = std::mem::take(&mut u.uinwater);
        u.save_uswallow = std::mem::take(&mut u.uswallow);
        res
    }

    /// C `reconstrain_map()`: back under water or into the engulfer.
    // C: detect.c reconstrain_map
    pub(crate) fn reconstrain_map(&mut self) {
        let u = &mut self.plight;
        u.uinwater = std::mem::take(&mut u.save_uinwater);
        u.uswallow = std::mem::take(&mut u.save_uswallow);
    }

    /// C `browse_map(ter_typ, ter_explain)`: she may look about the map with
    /// the cursor; the square she picks means nothing.
    // not modelled: iflags.autodescribe and the filter of the cursor by
    // `ter_typ` (interface, M8)
    // C: detect.c browse_map
    pub(crate) fn browse_map(&mut self, view: BrowseView, ter_explain: &str) {
        let prompt = Messages::move_cursor_to(ter_explain, self.locale);
        self.ask_magic(MagicAsk::Browse { view }, prompt, Vec::new());
    }

    /// C `show_map_spot(x, y, cnf)`: the ground of `at` becomes known, and the
    /// trap or the engraving there; what she remembers there stays.
    // not modelled: the floor remembered dark (`waslit`) and the drawing (M8)
    // C: detect.c show_map_spot
    // C: display.c magic_map_background, map_trap, map_engraving
    pub(crate) fn show_map_spot(&mut self, at: Coord, cnf: bool) {
        if cnf && self.rn2(7) != 0 {
            return;
        }
        self.level.set_seenv(at, SVALL);
        // secret corridors are found, but not secret doors
        if *self.level.get_tile(at) == Tile::SecretCorr {
            self.level.set_tile(at, Tile::Corr);
            self.unblock_point(at);
        }
        if self.level.flags.hero_memory {
            self.remember_mapped(at, cnf);
        }
        self.update_lastseentyp(at.x as i32, at.y as i32);
        let roomno = usize::from(self.level.roomno(at));
        if let Some(room) = roomno.checked_sub(ROOMOFFSET.into()).filter(|_| !cnf) {
            self.room_discovered(room);
        }
    }

    /// The hero's memory of the mapped square: the background takes the place
    /// of a map symbol only; unless it is furniture, a trap she knows of
    /// comes before an engraving, and both before what lies there.
    // C: part of detect.c show_map_spot
    fn remember_mapped(&mut self, at: Coord, cnf: bool) {
        let old = self.level.last_seen.get(&at).cloned().unwrap_or_default();
        let old_glyph = self.remembered_glyph(at);
        let kept = self.magic_map_background(at);
        if self.level.get_tile(at).is_furniture() {
            return;
        }
        if self.known_trap(at).is_some() {
            self.feeltrap(at); // map_trap
        } else if self.engr_at(at).is_some() && !cnf {
            let (glyph, ground) = (self.terrain_glyph(at), self.ground_at(at));
            self.remember_ground(at, glyph, ground);
        } else if let Some(glyph) = old_glyph.filter(|_| old.trap.is_some() && !kept) {
            self.level.remember(at, glyph, None);
            self.level.last_seen.entry(at).or_default().trap = old.trap;
        }
    }

    /// The background takes the place of a map symbol in her memory; whether
    /// an object or an 'I' is there, which stays.
    // C: display.c magic_map_background
    pub(crate) fn magic_map_background(&mut self, at: Coord) -> bool {
        let saw = self.level.last_seen.get(&at);
        let kept = saw.is_some_and(|saw| saw.object.is_some())
            || self.level.remembered_unseen.contains(&at);
        let memory = self.level.flags.hero_memory;
        if memory && !kept && !matches!(self.glyph_at(at), Shown::Posed(_)) {
            let mut ground = self.ground_at(at);
            ground.engraving = false;
            let glyph = self.terrain_glyph(at);
            self.remember_ground(at, glyph, ground);
        }
        kept
    }

    /// C `do_vicinity_map(sobj)`, clairvoyance: the hero senses what is around
    /// her. `sobj` is the book of the spell, `None` when it comes by itself.
    // not modelled: show_glyph and docrt, the map is drawn every
    // step; the option quick_farsight (M8)
    // C: detect.c do_vicinity_map
    pub(crate) fn do_vicinity_map(&mut self, sobj: Option<ItemId>, events: &mut Vec<GameEvent>) {
        let blessed = sobj.is_some_and(|id| self.arena.items[id].buc == Buc::Blessed);
        let extended = sobj.is_some() && (blessed || self.clairvoyant());
        let u = self.hero_coord();
        let rows = u.y.saturating_sub(5)..=(u.y + 6).min(ROWNO - 1);
        let cols = u.x.saturating_sub(9).max(1)..=(u.x + 10).min(COLNO - 1);
        let mut detected = false;
        let unconstrained = self.unconstrain_map();
        let mut shown = BrowseView::default();
        for at in cols.flat_map(|x| rows.clone().map(move |y| Coord::new_unchecked(x, y))) {
            detected |= self.sense_spot(at, extended, &mut shown);
        }
        if !self.level.flags.hero_memory || unconstrained || detected {
            say(events, Messages::sense_surroundings(self.locale));
            let mons = extended || self.canspotself();
            let ter_typ = TER_DETECT | TER_MAP | TER_TRP | TER_OBJ;
            shown.ter_typ = ter_typ | if mons { TER_MON } else { 0 };
            self.browse_map(shown, Messages::anything_of_interest(self.locale));
        }
        self.reconstrain_map();
        // who she does not see now is remembered, unseen
        for id in self.sensed_around(u) {
            if !self.canspotmon(&self.arena.actors[id]) {
                self.map_invisible(self.arena.actors[id].coord);
            }
        }
        self.see_monsters(events);
    }

    /// The monsters but the hero within reach of a clairvoyant at `u`.
    fn sensed_around(&self, u: Coord) -> Vec<ActorId> {
        let near = |c: Coord| {
            (c.x + 9 >= u.x && c.x <= u.x + 10) && (c.y + 5 >= u.y && c.y <= u.y + 6) && c.x > 0
        };
        let all = self.arena.actors.iter();
        all.filter(|(id, m)| *id != self.player_id && m.hp > 0 && near(m.coord))
            .map(|(id, _)| id)
            .collect()
    }

    /// One square of `do_vicinity_map`: the ground and the top object. Whether
    /// it shows an object under water, or a monster that was not shown
    /// (C `odetected`, `mdetected`).
    // C: part of detect.c do_vicinity_map
    fn sense_spot(&mut self, at: Coord, extended: bool, shown: &mut BrowseView) -> bool {
        let old = self.glyph_at(at);
        let cnf = self.confusion();
        self.show_map_spot(at, cnf);
        let mut detected = false;
        if let Some(&top) = self.arena.items_at_floor(at).first() {
            if extended {
                self.observe_object(top);
            }
            shown.objects.push((at, top));
            let tile = self.level.get_tile(at);
            let covered = tile.is_pool() || tile.is_lava(); // covers_objects
            detected = covered && old != Shown::Object(top);
            if self.level.flags.hero_memory {
                self.level.remembered_unseen.remove(&at);
                self.map_object(at, top);
            }
        }
        let head = self.m_at(at);
        let head = head.filter(|&m| self.arena.actors[m].coord == at && m != self.player_id);
        if let Some(m) = head.filter(|_| extended) {
            self.map_monst(m, at, shown);
        }
        detected | (extended && head.is_some() && old != Shown::Monster(None))
    }
}

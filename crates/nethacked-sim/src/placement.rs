//! Where a new monster goes: C teleport.c `goodpos`, `enexto_core` and
//! `collect_coords`, and the placing half of makemon.c `makemon`. Only the
//! djinni is placed by it so far; the other callers of `spawn_monster_near`
//! follow with the monsters (M5).

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_types::{BranchId, Coord, Tile, COLNO, ROWNO};

use crate::props::accessible_at;
use crate::throw::{closed_door, zap_pos};
use crate::world::SimulationWorld;

/// C's `cc_flags` of `collect_coords`. Not here: `CC_INCL_CENTER`,
/// `CC_UNSHUFFLED` and the filter, which no caller in the engine passes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Collect {
    /// `CC_RING_PAIRS`: rings 1 and 2, 3 and 4, ... are shuffled together.
    pub ring_pairs: bool,
    /// `CC_SKIP_MONS`: no place with a monster.
    pub skip_mons: bool,
    /// `CC_SKIP_INACCS`: no place a zap does not pass (`!ZAP_POS`).
    pub skip_inaccs: bool,
}

/// C `m_in_air` for a monster that is not on the map yet: a clinger has to
/// hide on the ceiling first. `is_floater` is S_EYE and S_LIGHT.
// C: mon.c m_in_air
fn m_in_air(mdat: &MonsterDef) -> bool {
    mdat.has_flag("fly") || matches!(mdat.glyph, 'e' | 'y')
}

impl SimulationWorld {
    /// C `makemon(ptr, u.ux, u.uy, mmflags)`: a new monster next to the hero,
    /// in a place that does not scare it, or else in any good one. `None`
    /// when the map has neither or the species is genocided.
    // C: makemon.c makemon
    pub(crate) fn makemon_by_hero(&mut self, species: M) -> Option<ActorId> {
        let rules = Arc::clone(&self.ruleset);
        let mdat = rules.monster_by_id(species)?;
        let here = self.hero_coord();
        let at =
            (self.enexto_core(here, mdat, true)).or_else(|| self.enexto_core(here, mdat, false))?;
        if self.actor_is_genocided(&mdat.name) {
            return None;
        }
        Some(self.make_monster_at(mdat, at))
    }

    /// The making half of C `makemon`, at a place already chosen.
    // not modelled: next_ident, the weapons and the other things a monster
    // comes with, and their draws (M5)
    // C: makemon.c makemon
    pub(crate) fn make_monster_at(&mut self, mdat: &MonsterDef, at: Coord) -> ActorId {
        let rules = Arc::clone(&self.ruleset);
        let context = self.monster_spawn_context();
        let mut rec = rules.create_monster_record_from_def(mdat, at, context, &mut self.rng);
        rec.is_peaceful = match mdat.id {
            Some(species) => self.roll_spawn_peaceful(species),
            None => mdat.peaceful_by_default,
        };
        self.set_monster_malign(&mut rec, mdat);
        self.arena.spawn_actor(rec)
    }

    /// C `enexto_core(cc, xx, yy, mdat, entflags)`: the good place for a
    /// `mdat` closest to `center`, by chance among equals. The three rings
    /// around it are tried first; the whole map is collected only when they
    /// have none. `checkscary` is `GP_CHECKSCARY`.
    // not modelled: GP_ALLOW_XY, the center itself as the last resort (M5)
    // C: teleport.c enexto_core
    pub fn enexto_core(
        &mut self,
        center: Coord,
        mdat: &MonsterDef,
        checkscary: bool,
    ) -> Option<Coord> {
        let near = self.collect_coords(center, 3, Collect::default());
        if let Some(c) = (near.iter()).find(|c| self.goodpos(**c, mdat, checkscary)) {
            return Some(*c);
        }
        // the near ones come again, in another order, and are passed over
        let all = self.collect_coords(center, 0, Collect::default());
        let mut rest = all.into_iter().skip(near.len());
        rest.find(|c| self.goodpos(*c, mdat, checkscary))
    }

    /// C `collect_coords(ccc, cx, cy, maxradius, cc_flags, NULL)`: the places
    /// around `center`, nearest rings first, each ring shuffled with `rn2`;
    /// to the edges of the map when `maxradius` is 0. Column 0 is not used.
    // C: teleport.c collect_coords
    pub(crate) fn collect_coords(
        &mut self,
        center: Coord,
        maxradius: usize,
        how: Collect,
    ) -> Vec<Coord> {
        let (cx, cy, maxradius) = (center.x as i64, center.y as i64, maxradius as i64);
        let (colno, rowno) = (COLNO as i64, ROWNO as i64);
        let rowrange = if cy < rowno / 2 { rowno - 1 - cy } else { cy };
        let colrange = if cx < colno / 2 { colno - 1 - cx } else { cx };
        let map = rowrange.max(colrange);
        let maxradius = if maxradius == 0 {
            map
        } else {
            maxradius.min(map)
        };
        let mut out: Vec<Coord> = Vec::new();
        let mut pass_start = 0;
        for radius in 1..=maxradius {
            // without ring_pairs every ring is a pass of its own
            let newpass = !how.ring_pairs || radius % 2 != 0;
            let passend = !how.ring_pairs || radius % 2 == 0 || radius == maxradius;
            if newpass {
                pass_start = out.len();
            }
            for y in (cy - radius).max(0)..=(cy + radius).min(rowno - 1) {
                for x in (cx - radius).max(1)..=(cx + radius).min(colno - 1) {
                    let edge = (x - cx).abs() == radius || (y - cy).abs() == radius;
                    let c = Coord::new_unchecked(x as usize, y as usize);
                    if edge && !self.skips(c, how) {
                        out.push(c);
                    }
                }
            }
            if passend {
                self.shuffle_pass(&mut out[pass_start..]);
            }
        }
        out
    }

    /// C `collect_coords`'s "quick filters".
    // C: teleport.c collect_coords
    fn skips(&self, c: Coord, how: Collect) -> bool {
        let monster = || self.actor_at(c).is_some_and(|id| id != self.player_id);
        (how.skip_mons && monster()) || (how.skip_inaccs && !zap_pos(self.level.get_tile(c)))
    }

    /// C `collect_coords`'s shuffle: the first of the rest changes places
    /// with any of the rest, itself included.
    // C: teleport.c collect_coords
    fn shuffle_pass(&mut self, pass: &mut [Coord]) {
        for first in 0..pass.len().saturating_sub(1) {
            let k = self.rn2((pass.len() - first) as u32) as usize;
            pass.swap(first, first + k);
        }
    }

    /// C `goodpos(x, y, &fakemon, gpflags)` for a monster still to be made:
    /// nobody is there, water and lava only for one that can bear them, and
    /// elsewhere a place it can stand on, without a boulder. An eel is put on
    /// land one time in 13.
    // not modelled: GP_ALLOW_U, MM_IGNOREWATER, MM_IGNORELAVA, and a monster
    // moved from its place, a long worm's tail included (M5)
    // C: teleport.c goodpos
    fn goodpos(&mut self, c: Coord, mdat: &MonsterDef, checkscary: bool) -> bool {
        if self.actor_at(c).is_some() {
            return false;
        }
        let tile = self.level.get_tile(c).clone();
        if tile.is_pool() {
            // not modelled: the Plane of Water, walls of water, and the moat
            // under a raised drawbridge (M6)
            return mdat.has_flag("swim") || m_in_air(mdat);
        }
        if mdat.glyph == ';' && self.rn2(13) != 0 {
            return false;
        }
        if tile.is_lava() {
            // a floating eye could, but would dry out
            let likes_lava = matches!(mdat.id, Some(M::FIRE_ELEMENTAL | M::SALAMANDER));
            return mdat.id != Some(M::FLOATING_EYE) && (m_in_air(mdat) || likes_lava);
        }
        // not modelled: may_passwall, the walls that nobody passes (M6)
        if mdat.has_flag("wallwalk") || (mdat.has_flag("amorphous") && closed_door(&tile)) {
            return true;
        }
        if checkscary && self.goodpos_onscary(c, mdat) {
            return false;
        }
        // not modelled: is_exclusion_zone(LR_MONGEN, x, y) (M6)
        accessible_at(&tile) && (!self.sobj_at(K::BOULDER, c) || mdat.has_flag("rockthrow"))
    }

    /// C `goodpos_onscary(x, y, mptr)`: whether the place scares a new `mdat`:
    /// an altar a vampire, the scroll all but '@', 'A' and the unique ones,
    /// and an engraved Elbereth, outside Gehennom and the endgame, those of
    /// them that can see and are no minotaur.
    // C: teleport.c goodpos_onscary
    fn goodpos_onscary(&self, c: Coord, mdat: &MonsterDef) -> bool {
        // a Rider is unique too
        if matches!(mdat.glyph, '@' | 'A') || mdat.is_unique {
            return false;
        }
        let tile = self.level.get_tile(c);
        let altar = matches!(tile, Tile::Altar { .. } | Tile::HighAltar { .. });
        if (altar && mdat.glyph == 'V') || self.sobj_at(K::SCR_SCARE_MONSTER, c) {
            return true;
        }
        // C Inhell and In_endgame: Vlad's Tower is not hellish (dungeon.lua)
        let weak = matches!(
            self.current_branch,
            BranchId::Gehennom | BranchId::WizardsTower | BranchId::AstralPlane
        );
        if weak || mdat.id == Some(M::MINOTAUR) || mdat.has_flag("noeyes") {
            return false;
        }
        // sengr_at is strict here: the whole text, in any letter case
        let engraving = self.level.get_engraving(c);
        engraving.is_some_and(|e| e.text.eq_ignore_ascii_case("Elbereth"))
    }

    /// C `sobj_at(otyp, x, y)`: whether an object of the type is on the floor.
    // C: invent.c sobj_at
    pub(crate) fn sobj_at(&self, otyp: K, c: Coord) -> bool {
        let mut here = self.arena.items_at_floor(c).into_iter();
        here.any(|id| self.otyp(id) == Some(otyp))
    }
}

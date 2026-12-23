//! Where a monster can stand (C teleport.c `goodpos`, `enexto`,
//! `enexto_core`, `collect_coords`). `makemon` and lane `travel` place by it.

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::mondata;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_types::{BranchId, Coord, LevelRegionType, Tile, COLNO, ROWNO};

use crate::mon_types::MmFlags;
use crate::props::accessible_at;
use crate::throw::{closed_door, zap_pos};
use crate::world::SimulationWorld;

/// C's `cc_flags` of `collect_coords`. Not here: the filter, which no
/// caller in the engine passes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Collect {
    /// `CC_INCL_CENTER`: the center itself comes first, as ring 0.
    pub incl_center: bool,
    /// `CC_UNSHUFFLED`: the places stay in the order they were collected.
    pub unshuffled: bool,
    /// `CC_RING_PAIRS`: rings 1 and 2, 3 and 4, ... are shuffled together.
    pub ring_pairs: bool,
    /// `CC_SKIP_MONS`: no place with a monster.
    pub skip_mons: bool,
    /// `CC_SKIP_INACCS`: no place a zap does not pass (`!ZAP_POS`).
    pub skip_inaccs: bool,
}

impl SimulationWorld {
    /// C `place_monster(mon, x, y)`: `mon` stands at `at`. The level keeps
    /// each monster's place, no grid of them and no `mstate`; C's
    /// `impossible` of a bad place is a bug report only.
    // C: steed.c place_monster
    pub(crate) fn place_monster(&mut self, mon: ActorId, at: Coord) {
        self.arena.actors[mon].coord = at;
    }
}

/// C `m_in_air` for a monster that is not on the map yet: a clinger has to
/// hide on the ceiling first.
// C: mon.c m_in_air
fn m_in_air(mdat: &MonsterDef) -> bool {
    mondata::is_flyer(mdat) || mondata::is_floater(mdat)
}

/// Whether the dungeon has the `hellish` flag (dungeon.lua): Gehennom with the
/// Wizard's Tower, and not Vlad's.
pub(crate) fn hellish(branch: BranchId) -> bool {
    matches!(branch, BranchId::Gehennom | BranchId::WizardsTower)
}

impl SimulationWorld {
    /// C `m_at(x, y)`: the monster on the square, or the long worm with a
    /// segment of its tail there. The hero is none, and the steed she rides
    /// is not on the map.
    // C: rm.h m_at
    pub(crate) fn mon_at(&self, c: Coord) -> Option<ActorId> {
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id);
        let mut actors = self.arena.actors.iter();
        let here = |id: ActorId| id != self.player_id && Some(id) != steed;
        let head =
            actors.find_map(|(id, a)| (a.coord == c && !a.is_dead && here(id)).then_some(id));
        head.or_else(|| self.worm_tail_at(c))
    }

    /// C `enexto(cc, xx, yy, mdat)`: the good place closest to `center` that
    /// does not scare a `mdat`, or else any good one.
    // C: teleport.c enexto
    pub fn enexto(&mut self, center: Coord, mdat: &MonsterDef) -> Option<Coord> {
        self.enexto_gpflags(center, mdat, MmFlags::NONE)
    }

    /// [`Self::enexto`] of a `mdat` that may be none: C's null, which
    /// `enexto_core` places as the hero's own species.
    // C: teleport.c enexto
    pub(crate) fn enexto_maybe(
        &mut self,
        center: Coord,
        mdat: Option<&MonsterDef>,
    ) -> Option<Coord> {
        self.enexto_core(center, mdat, MmFlags::GP_CHECKSCARY)
            .or_else(|| self.enexto_core(center, mdat, MmFlags::NONE))
    }

    /// [`Self::enexto`] with more flags for `goodpos`.
    // C: teleport.c enexto_gpflags
    pub fn enexto_gpflags(
        &mut self,
        center: Coord,
        mdat: &MonsterDef,
        entflags: MmFlags,
    ) -> Option<Coord> {
        self.enexto_core(center, Some(mdat), entflags | MmFlags::GP_CHECKSCARY)
            .or_else(|| self.enexto_core(center, Some(mdat), entflags))
    }

    /// C `enexto_core(cc, xx, yy, mdat, entflags)`: the good place for a
    /// `mdat` closest to `center`, by chance among equals; without a `mdat`
    /// the place is good for the hero's own species. The three rings around
    /// it are tried first; the whole map is collected only when they have
    /// none, and `center` itself comes last, with `GP_ALLOW_XY`.
    // C: teleport.c enexto_core
    pub fn enexto_core(
        &mut self,
        center: Coord,
        mdat: Option<&MonsterDef>,
        entflags: MmFlags,
    ) -> Option<Coord> {
        let rules = Arc::clone(&self.ruleset);
        let own = || rules.original_monster_for_role(self.role_id?);
        // a pack's role without a species of its own is placed as a human
        let human = || rules.monster_by_id(M::HUMAN);
        let mdat = mdat.or_else(own).or_else(human)?;
        let near = self.collect_coords(center, 3, Collect::default());
        if let Some(c) = (near.iter()).find(|c| self.goodpos(**c, Some(mdat), entflags)) {
            return Some(*c);
        }
        // the near ones come again, in another order, and are passed over
        let all = self.collect_coords(center, 0, Collect::default());
        let mut rest = all.into_iter().skip(near.len());
        if let Some(c) = rest.find(|c| self.goodpos(*c, Some(mdat), entflags)) {
            return Some(c);
        }
        let itself = entflags.contains(MmFlags::GP_ALLOW_XY);
        (itself && self.goodpos(center, Some(mdat), entflags)).then_some(center)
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
        let ring_pairs = how.ring_pairs && !how.unshuffled;
        for radius in i64::from(!how.incl_center)..=maxradius {
            // without ring_pairs every ring is a pass of its own
            let newpass = !ring_pairs || radius % 2 != 0 || radius == 0;
            let passend = !ring_pairs || radius % 2 == 0 || radius == maxradius;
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
            if passend && !how.unshuffled {
                self.shuffle_pass(&mut out[pass_start..]);
            }
        }
        out
    }

    /// C `collect_coords`'s "quick filters".
    // C: teleport.c collect_coords
    fn skips(&self, c: Coord, how: Collect) -> bool {
        (how.skip_mons && self.mon_at(c).is_some())
            || (how.skip_inaccs && !zap_pos(self.level.get_tile(c)))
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

    /// C `goodpos(x, y, &fakemon, gpflags)` for a monster still to be made
    /// (`None` is C's null `mtmp`: a place for any): nobody is there, water
    /// and lava only for one that can bear them, and elsewhere a place it can
    /// stand on, without a boulder. An eel is put on land one time in 13.
    // the hero has goodpos_hero, a monster that moves goodpos_mon
    // C: teleport.c goodpos
    pub(crate) fn goodpos(
        &mut self,
        c: Coord,
        mdat: Option<&MonsterDef>,
        gpflags: MmFlags,
    ) -> bool {
        let isok = (1..COLNO).contains(&c.x) && c.y < ROWNO;
        if !isok || (!gpflags.contains(MmFlags::GP_ALLOW_U) && c == self.hero_coord()) {
            return false;
        }
        let taken = mdat.is_some() || gpflags.contains(MmFlags::GP_AVOID_MONPOS);
        if taken && self.mon_at(c).is_some() {
            return false;
        }
        let tile = self.level.get_tile(c).clone();
        let water = tile.is_pool() && !gpflags.contains(MmFlags::IGNOREWATER);
        let lava = tile.is_lava() && !gpflags.contains(MmFlags::IGNORELAVA);
        if let Some(mdat) = mdat {
            let in_air = m_in_air(mdat);
            if let Some(answer) = self.goodpos_for(mdat, (c, &tile), (water, lava), gpflags, in_air)
            {
                return answer;
            }
            if gpflags.contains(MmFlags::GP_CHECKSCARY) && self.goodpos_onscary(c, mdat) {
                return false;
            }
        }
        self.goodpos_ground(c, &tile, mdat, (water, lava))
            // pretend GP_AVOID_MONPOS == monster creation
            && !(gpflags.contains(MmFlags::GP_AVOID_MONPOS) && self.monster_exclusion(c))
    }

    /// C `goodpos(x, y, mtmp, gpflags)` for `mon`, a monster on the level or
    /// one that arrives: its own square is good for it, the hero's only for
    /// her steed and for the engulfer that holds her, and `onscary` asks the
    /// monster itself.
    // C: teleport.c goodpos
    pub(crate) fn goodpos_mon(&mut self, c: Coord, mon: ActorId, gpflags: MmFlags) -> bool {
        if !((1..COLNO).contains(&c.x) && c.y < ROWNO) {
            return false;
        }
        let steed = self.is_usteed(mon);
        let engulfer = self.plight.ustuck == Some(mon) && self.plight.uswallow;
        if !gpflags.contains(MmFlags::GP_ALLOW_U) && c == self.hero_coord() && !engulfer && !steed {
            return false;
        }
        let avoid = gpflags.contains(MmFlags::GP_AVOID_MONPOS);
        // a long worm is never placed in its own location (its head or a
        // segment of its tail)
        let worm = self.arena.actors[mon].mon.wormno != 0;
        if self
            .mon_at(c)
            .is_some_and(|other| avoid || other != mon || worm)
        {
            return false;
        }
        let rules = Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return false;
        };
        let tile = self.level.get_tile(c).clone();
        let water = tile.is_pool() && !gpflags.contains(MmFlags::IGNOREWATER);
        let lava = tile.is_lava() && !gpflags.contains(MmFlags::IGNORELAVA);
        let in_air = self.m_in_air(mon);
        if let Some(answer) = self.goodpos_for(mdat, (c, &tile), (water, lava), gpflags, in_air) {
            return answer;
        }
        if gpflags.contains(MmFlags::GP_CHECKSCARY) && self.onscary(c, mon) {
            return false;
        }
        self.goodpos_ground(c, &tile, Some(mdat), (water, lava))
            // pretend GP_AVOID_MONPOS == monster creation
            && !(avoid && self.monster_exclusion(c))
    }

    /// No monster is made at `c`.
    // C: teleport.c goodpos
    fn monster_exclusion(&self, c: Coord) -> bool {
        self.is_exclusion_zone(LevelRegionType::MonGen, c.x as i32, c.y as i32)
    }

    /// C `goodpos` but for its last question: the terrain, and a boulder that only a giant
    /// shares.
    // C: teleport.c goodpos
    fn goodpos_ground(
        &self,
        c: Coord,
        tile: &Tile,
        mdat: Option<&MonsterDef>,
        (water, lava): (bool, bool),
    ) -> bool {
        let wet = (tile.is_pool() && !water) || (tile.is_lava() && !lava);
        if !accessible_at(tile) && !wet {
            return false;
        }
        !self.sobj_at(K::BOULDER, c) || mdat.is_some_and(mondata::throws_rocks)
    }

    /// The part of C `goodpos` that asks the species; `None` leaves the
    /// answer to `onscary` and the terrain. `(water, lava)`: the square is
    /// wet and the flags do not ignore it; `in_air`: C `m_in_air`.
    // C: teleport.c goodpos
    fn goodpos_for(
        &mut self,
        mdat: &MonsterDef,
        (c, tile): (Coord, &Tile),
        (water, lava): (bool, bool),
        gpflags: MmFlags,
        in_air: bool,
    ) -> Option<bool> {
        if water {
            // not modelled: the moat under a raised drawbridge (M6c)
            let surface = !self.is_waterlevel() && !tile.is_waterwall();
            return Some(mondata::is_swimmer(mdat) || (surface && in_air));
        }
        if mdat.glyph == ';' && self.rn2(13) != 0 && !gpflags.contains(MmFlags::IGNOREWATER) {
            return Some(false);
        }
        if lava {
            // a floating eye could, but would dry out
            let eye = mdat.id == Some(M::FLOATING_EYE);
            return Some(!eye && (in_air || mondata::likes_lava(mdat)));
        }
        let walls = (mondata::passes_walls(mdat) && self.may_passwall(c))
            || (mondata::amorphous(mdat) && closed_door(tile));
        walls.then_some(true)
    }

    /// C `goodpos_onscary(x, y, mptr)`: whether the place scares a new `mdat`:
    /// an altar a vampire, the scroll all but '@', 'A' and the unique ones,
    /// and an engraved Elbereth, outside Gehennom and the endgame, those of
    /// them that can see and are no minotaur.
    // C: teleport.c goodpos_onscary
    fn goodpos_onscary(&self, c: Coord, mdat: &MonsterDef) -> bool {
        // a Rider is unique too
        if matches!(mdat.glyph, '@' | 'A') || mondata::unique_corpstat(mdat) {
            return false;
        }
        let tile = self.level.get_tile(c);
        let altar = matches!(tile, Tile::Altar { .. });
        if (altar && mdat.glyph == 'V') || self.sobj_at(K::SCR_SCARE_MONSTER, c) {
            return true;
        }
        let weak = self.inhell() || self.current_branch == BranchId::ElementalPlanes;
        if weak || mdat.id == Some(M::MINOTAUR) || !mondata::haseyes(mdat) {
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

//! The squares a monster may enter (W1; C mon.c `mfndpos`, `monnear`, hack.c
//! `bad_rock`).

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Skill, WornMask};
use nethacked_dungeon::room::rtype::{SHOPBASE, TEMPLE};
use nethacked_types::{Buc, Coord, DamageType, DoorState, Tile, COLNO, ROWNO};

use super::flags::*;
use super::resist::dmgtype;
use super::traps::ttyp;
use crate::mgear::NO_WEAPON_WANTED;
use crate::mon_types::MonSquare;
use crate::props::effects::dist2;
use crate::throw::zap_pos;
use crate::world::SimulationWorld;

/// C `online2(x0, y0, x1, y1)` (hacklib.c): on a line or a diagonal.
// C: hacklib.c online2
pub(crate) fn online2(a: Coord, b: Coord) -> bool {
    let (dx, dy) = (a.x.abs_diff(b.x), a.y.abs_diff(b.y));
    dx == 0 || dy == 0 || dx == dy
}

/// What C's `mfndpos` works out once, before it looks at the squares.
struct Walk<'a> {
    mon: ActorId,
    mdat: &'a MonsterDef,
    from: Coord,
    /// An eel looks for water; when there is none, for land.
    wantpool: bool,
    poolok: bool,
    lavaok: bool,
    rockok: bool,
    treeok: bool,
    thrudoor: bool,
    /// It avoids poison gas: gas would trouble it, and it is in none.
    shuns_gas: bool,
    /// The running `flag`: `ALLOW_MDISP` leaves it at the first monster that
    /// `mon` does not attack.
    flag: u32,
}

impl SimulationWorld {
    /// C `IS_TREE(levl[x][y].typ)`: a tree, or the stone of an arboreal level.
    // C: rm.h IS_TREE
    pub(crate) fn is_tree(&self, c: Coord) -> bool {
        match self.level.get_tile(c) {
            Tile::Tree { .. } => true,
            Tile::Stone => self.level.flags.arboreal,
            _ => false,
        }
    }

    /// C `is_pool(x, y)` (dbridge.c): water to swim in.
    // C: dbridge.c is_pool
    pub(crate) fn is_pool(&self, c: Coord) -> bool {
        self.level.get_tile(c).is_pool()
    }

    /// Whether the diagonal step passes between two adjacent segments of a
    /// long worm (which may still be attacked that way): C's
    /// `m_at(x, ny) && m_at(nx, y) && worm_cross(x, y, nx, ny) && !m_at(nx, ny)
    /// && (nx != u.ux || ny != u.uy)`.
    // C: mon.c mfndpos
    fn between_segments(&self, from: Coord, at: Coord) -> bool {
        let (x, y, nx, ny) = (from.x as i32, from.y as i32, at.x as i32, at.y as i32);
        let side = |a: usize, b: usize| self.m_at(Coord::new_unchecked(a, b)).is_some();
        side(from.x, at.y)
            && side(at.x, from.y)
            && self.worm_cross(x, y, nx, ny)
            && self.m_at(at).is_none()
            && at != self.hero_coord()
    }

    /// C `m_at(x, y)`: the monster at `c`, or the long worm with a segment of
    /// its tail there; never the hero nor her steed, which is off C's map,
    /// and never the actor `attack.off_map` names (C leaves it at `mx == 0`).
    // C: rm.h m_at
    pub(crate) fn m_at(&self, c: Coord) -> Option<ActorId> {
        let off_map = |id: ActorId| self.attack.off_map == Some(id);
        let mut actors = self.arena.actors.iter();
        let head = actors
            .find(|(id, m)| {
                *id != self.player_id
                    && !self.is_usteed(*id)
                    && m.coord == c
                    && !m.is_dead
                    && !off_map(*id)
                    && !crate::mtravel::is_migrating(m)
            })
            .map(|(id, _)| id);
        head.or_else(|| self.worm_tail_at(c).filter(|&w| !off_map(w)))
    }

    /// C `mon->mux`, `mon->muy`: where `mon` takes the hero to be.
    pub(crate) fn mux(&self, mon: ActorId) -> Coord {
        let m = &self.arena.actors[mon].mon;
        Coord::new_unchecked(m.mux.max(0) as usize, m.muy.max(0) as usize)
    }

    /// C `monlineu(mon, nx, ny)`: `c` is in line with where `mon` takes the
    /// hero to be.
    // C: mon.c monlineu
    fn monlineu(&self, mon: ActorId, c: Coord) -> bool {
        online2(c, self.mux(mon))
    }

    /// C `monnear(mon, x, y)`: `c` is close enough for it to step on or
    /// attack; a grid bug has no diagonals.
    // C: mon.c monnear
    pub fn monnear(&self, mon: ActorId, c: Coord) -> bool {
        let distance = dist2(self.arena.actors[mon].coord, c);
        distance < 3 && !(distance == 2 && self.mdat(mon).is_some_and(nodiag))
    }

    /// C `may_dig(x, y)`.
    // C: hack.c may_dig
    pub fn may_dig(&self, c: Coord) -> bool {
        let tile = self.level.get_tile(c);
        let rock = tile.is_stwall() || matches!(tile, Tile::Tree { .. });
        !(rock && self.level.sq(c).nondiggable)
    }

    /// C `may_passwall(x, y)`.
    // C: hack.c may_passwall
    pub fn may_passwall(&self, c: Coord) -> bool {
        !(self.level.get_tile(c).is_stwall() && self.level.sq(c).nonpasswall)
    }

    /// C `bad_rock(mdat, x, y)`: rock or wall that stops `mdat`; a boulder in
    /// Sokoban.
    // C: hack.c bad_rock
    pub fn bad_rock(&self, mdat: &MonsterDef, c: Coord) -> bool {
        if self.sokoban_rules() && self.sobj_at(K::BOULDER, c) {
            return true;
        }
        let digs = tunnels(mdat) && !needspick(mdat) && self.may_dig(c);
        let passes = passes_walls(mdat) && self.may_passwall(c);
        !zap_pos(self.level.get_tile(c)) && !digs && !passes
    }

    /// C `mfndpos(mon, data, flag)`: the squares `mon` may step to, in C's
    /// order (x outside, y inside), each with its `info` bits. A monster next
    /// to the hero learns where she is.
    // C: mon.c mfndpos
    pub fn mfndpos(&mut self, mon: ActorId, flag: u32) -> Vec<MonSquare> {
        let rules = Arc::clone(&self.ruleset);
        let Some(mdat) = rules.monster_for_actor(&self.arena.actors[mon]) else {
            return Vec::new();
        };
        let in_air = self.m_in_air(mon);
        let wantpool = mdat.glyph == ';';
        let rockok = flag & ALLOW_DIG != 0 && self.digs_rock(mon, mdat);
        let treeok = flag & ALLOW_DIG != 0 && self.digs_trees(mon, mdat);
        let mut walk = Walk {
            mon,
            mdat,
            from: self.arena.actors[mon].coord,
            wantpool,
            poolok: (in_air && !self.is_waterlevel()) || (is_swimmer(mdat) && !wantpool),
            // a floating eye prefers to avoid heat
            lavaok: (in_air || likes_lava(mdat)) && mdat.id != Some(M::FLOATING_EYE),
            rockok,
            treeok,
            thrudoor: flag & (ALLOW_WALL | BUSTDOOR) != 0 || rockok || treeok,
            shuns_gas: self.m_poisongas_ok(mon) != PoisonGas::Ok
                && self.cloud_at(self.arena.actors[mon].coord) != Some(true),
            flag,
        };
        let m = &self.arena.actors[mon].mon;
        if m.mconf {
            walk.flag = (walk.flag | ALLOW_ALL) & !NOTONL;
        }
        if !m.mcansee {
            walk.flag |= ALLOW_SSM;
        }
        let mut found = self.squares(&mut walk);
        if found.is_empty() && wantpool && !self.is_pool(walk.from) {
            // eels prefer the water, but will crawl over land
            walk.wantpool = false;
            found = self.squares(&mut walk);
        }
        found
    }

    /// `rockok` of `mfndpos`: what it digs with now goes through rock.
    // C: mon.c mfndpos
    fn digs_rock(&self, mon: ActorId, mdat: &MonsterDef) -> bool {
        self.digs_with(
            mon,
            mdat,
            Skill::PickAxe,
            (K::PICK_AXE, K::DWARVISH_MATTOCK),
        )
    }

    /// `treeok` of `mfndpos`: it has an axe, which opens doors too
    /// (`thrudoor`).
    // C: mon.c mfndpos
    fn digs_trees(&self, mon: ActorId, mdat: &MonsterDef) -> bool {
        self.digs_with(mon, mdat, Skill::Axe, (K::AXE, K::BATTLE_AXE))
    }

    /// Whether `mon` digs: with its claws, with the cursed tool of `skill` it
    /// cannot put away, or with one of its tools, the second of which takes
    /// both hands.
    // C: mon.c mfndpos
    fn digs_with(&self, mon: ActorId, mdat: &MonsterDef, skill: Skill, tools: (K, K)) -> bool {
        if !needspick(mdat) {
            return true;
        }
        let m = &self.arena.actors[mon].mon;
        let stuck = m.mw.filter(|mw| {
            self.arena.items.get(*mw).map(|o| o.buc) == Some(Buc::Cursed)
                && m.weapon_check == NO_WEAPON_WANTED
        });
        if let Some(mw) = stuck {
            return self.is_tool_of(mw, skill);
        }
        self.m_carrying(mon, tools.0).is_some()
            || (self.m_carrying(mon, tools.1).is_some()
                && self.which_armor(mon, WornMask::W_ARMS).is_none())
    }

    /// The double loop of `mfndpos` over the eight squares around.
    // C: mon.c mfndpos
    fn squares(&mut self, walk: &mut Walk) -> Vec<MonSquare> {
        let (x, y) = (walk.from.x, walk.from.y);
        let mut found = Vec::new();
        for nx in x.saturating_sub(1).max(1)..=(x + 1).min(COLNO - 1) {
            for ny in y.saturating_sub(1)..=(y + 1).min(ROWNO - 1) {
                let at = Coord::new_unchecked(nx, ny);
                if at == walk.from || !self.terrain_lets(walk, at) {
                    continue;
                }
                let info = self.who_is_there(walk, at);
                if let Some(info) = info.and_then(|i| self.what_is_there(walk, at, i)) {
                    found.push(MonSquare { at, info });
                }
            }
        }
        found
    }

    /// The tests of `mfndpos` on the terrain of the square `at`: rock, doors,
    /// diagonals, water and lava.
    // C: mon.c mfndpos
    fn terrain_lets(&self, walk: &Walk, at: Coord) -> bool {
        let (mdat, flag) = (walk.mdat, walk.flag);
        let ntyp = self.level.get_tile(at);
        if !zap_pos(ntyp) {
            let passes = flag & ALLOW_WALL != 0 && self.may_passwall(at);
            let digs = match self.is_tree(at) {
                true => walk.treeok,
                false => walk.rockok,
            } && self.may_dig(at);
            if !passes && !digs {
                return false;
            }
            // intelligent peacefuls avoid digging shop and temple walls
            let special =
                |c| !self.in_rooms(c, TEMPLE).is_empty() || !self.in_rooms(c, SHOPBASE).is_empty();
            let m = &self.arena.actors[walk.mon];
            let polite = !mindless(mdat) && (m.is_peaceful || m.tameness > 0);
            if walk.rockok && polite && special(at) && !special(walk.from) {
                return false;
            }
        }
        if ntyp.is_waterwall() && !is_swimmer(mdat) {
            return false;
        }
        let corrodes = || dmgtype(mdat, DamageType::Rust) || dmgtype(mdat, DamageType::Corrode);
        if *ntyp == Tile::IronBars
            && (flag & ALLOW_BARS == 0 || (self.level.sq(at).nondiggable && corrodes()))
        {
            return false;
        }
        let shut = match ntyp {
            Tile::Door { state, .. } => {
                (*state == DoorState::Closed && flag & OPENDOOR == 0)
                    || (*state == DoorState::Locked && flag & UNLOCKDOOR == 0)
            }
            _ => false,
        };
        // it oozes under the door, but not with the hero inside
        let oozes = (amorphous(mdat) || self.can_fog(walk.mon)) && !self.engulfing_u(walk.mon);
        if shut && !walk.thrudoor && !oozes {
            return false;
        }
        if walk.shuns_gas && self.cloud_at(at) == Some(true) {
            return false;
        }
        if at.x != walk.from.x && at.y != walk.from.y {
            let is_door = |t: &Tile| matches!(t, Tile::Door { .. });
            let nowtyp = self.level.get_tile(walk.from);
            let rogue = self.is_rogue_level();
            if nodiag(mdat)
                || !self.can_step(walk.from, at)
                || (rogue && (is_door(nowtyp) || is_door(ntyp)))
                || self.between_segments(walk.from, at)
            {
                return false;
            }
        }
        (walk.poolok || self.is_pool(at) == walk.wantpool) && (walk.lavaok || !ntyp.is_lava())
    }

    /// The tests of `mfndpos` on who stands at `at`, and what scares `mon`
    /// there: the `info` bits so far, `None` to leave the square out.
    // C: mon.c mfndpos
    fn who_is_there(&mut self, walk: &mut Walk, at: Coord) -> Option<u32> {
        let mon = walk.mon;
        let here = self.hero_coord();
        let image = at == self.mux(mon);
        // the hero's image has the Elbereth and the scroll under the hero
        let disp = if self.displaced() && self.mon_sees_hero(walk) && image {
            here
        } else {
            at
        };
        let mut info = 0;
        if self.onscary(disp, mon) {
            if walk.flag & ALLOW_SSM == 0 {
                return None;
            }
            info |= ALLOW_SSM;
        }
        if at == here {
            // right next to the hero it finds her, displaced or not
            let m = &mut self.arena.actors[mon].mon;
            (m.mux, m.muy) = (here.x as i16, here.y as i16);
        }
        if at == here || image {
            return (walk.flag & ALLOW_U != 0).then_some(info | ALLOW_U);
        }
        let Some(mtmp2) = self.m_at(at) else {
            return self.sanctuary_lets(walk, at, info);
        };
        let mmflag = walk.flag | self.mm_aggression(mon, mtmp2);
        if mmflag & ALLOW_M != 0 {
            info |= ALLOW_M;
            if self.arena.actors[mtmp2].tameness > 0 {
                if mmflag & ALLOW_TM == 0 {
                    return None;
                }
                info |= ALLOW_TM;
            }
            return self.sanctuary_lets(walk, at, info);
        }
        walk.flag &= !ALLOW_MDISP; // depends upon the defender
        if self.mm_displacement(mon, mtmp2) == 0 {
            return None;
        }
        self.sanctuary_lets(walk, at, info | ALLOW_MDISP)
    }

    /// `mfndpos`'s temple: from outside of it, only one that enters temples
    /// (`ALLOW_SANCT`) steps to `at` in the hero's sanctuary.
    // C: mon.c mfndpos
    fn sanctuary_lets(&self, walk: &Walk, at: Coord, info: u32) -> Option<u32> {
        // the level's has_temple flag only spares C the look at the rooms
        if self.in_rooms(at, TEMPLE).is_empty()
            || !self.in_rooms(walk.from, TEMPLE).is_empty()
            || !self.in_your_sanctuary(None, at)
        {
            return Some(info);
        }
        (walk.flag & ALLOW_SANCT != 0).then_some(info | ALLOW_SANCT)
    }

    /// `monseeu` of `mfndpos`: the monster sees, and can see the hero.
    // C: mon.c mfndpos
    fn mon_sees_hero(&self, walk: &Walk) -> bool {
        self.arena.actors[walk.mon].mon.mcansee && (!self.invis() || perceives(walk.mdat))
    }

    /// The tests of `mfndpos` on what lies at `at`, on the line to the hero,
    /// on tight diagonals and on traps: the `info` bits, `None` to leave the
    /// square out.
    // C: mon.c mfndpos
    fn what_is_there(&self, walk: &Walk, at: Coord, mut info: u32) -> Option<u32> {
        let (mon, flag) = (walk.mon, walk.flag);
        if self.sobj_at(K::CLOVE_OF_GARLIC, at) {
            if flag & NOGARLIC != 0 {
                return None;
            }
            info |= NOGARLIC;
        }
        if self.sobj_at(K::BOULDER, at) {
            if flag & ALLOW_ROCK == 0 {
                return None;
            }
            info |= ALLOW_ROCK;
        }
        if self.mon_sees_hero(walk) && self.monlineu(mon, at) {
            if flag & NOTONL != 0 {
                return None;
            }
            info |= NOTONL;
        }
        let (from, corner) = (walk.from, Coord::new_unchecked);
        if at.x != from.x
            && at.y != from.y
            && self.bad_rock(walk.mdat, corner(from.x, at.y))
            && self.bad_rock(walk.mdat, corner(at.x, from.y))
            && self.cant_squeeze_thru(mon)
        {
            return None;
        }
        if let Some(trap) = self.trap_at(at) {
            // fixed-destination teleport trap, was used by hero
            if self.fixed_tele_trap(at) && self.hastrack(at) {
                info |= ALLOW_TRAPS;
            } else if !self.m_harmless_trap(mon, trap) {
                if flag & ALLOW_TRAPS == 0 && self.mon_knows_traps(mon, ttyp(trap)) {
                    return None;
                }
                info |= ALLOW_TRAPS;
            }
        }
        Some(info)
    }
}

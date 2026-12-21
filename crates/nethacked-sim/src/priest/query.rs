//! The temple questions of priest.c (card H0): whose temple a square is,
//! whether its priest is in it and its altar still his, the hero's
//! sanctuary; and `move_special`, the walk of shopkeepers and priests.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_core::peace::A_NONE;
use nethacked_data::mondata::{is_minion, is_rider};
use nethacked_dungeon::room::{rtype::TEMPLE, ROOMOFFSET};
use nethacked_types::{Alignment, Coord, Tile};

use crate::events::GameEvent;
use crate::mon_types::MMove;
use crate::monmove::flags::{ALLOW_M, ALLOW_ROCK, NOTONL};
use crate::monmove::online2;
use crate::peace::alignment_type;
use crate::pets::is_room;
use crate::props::effects::dist2;
use crate::shk::{cstr, on_level};
use crate::world::SimulationWorld;

/// C `ALGN_SINNED` (priest.c:9): worse than strayed.
pub(super) const ALGN_SINNED: i32 = -4;

/// C `bogon_is_pname(code)`: a bogus monster's code ('-', '+' or '=') marks
/// a personal name.
// C: do_name.c bogon_is_pname
pub fn bogon_is_pname(code: char) -> bool {
    code != '\0' && "-+=".contains(code)
}

/// C `Amask2align(mask)` of an altar: its god's alignment, `A_NONE` for
/// Moloch's.
pub(super) fn amask2align(align: Alignment) -> i32 {
    match align {
        Alignment::Unaligned => i32::from(A_NONE),
        a => alignment_type(a),
    }
}

impl SimulationWorld {
    /// C `move_special(mtmp, in_his_shop, appr, uondoor, avoid, omx, omy,
    /// ggx, ggy)`: a shopkeeper's or priest's step from `om` toward (or, with
    /// `appr` 0, about) `gg`: 1 moved, 0 did not, -2 died.
    // C: priest.c move_special
    #[allow(clippy::too_many_arguments)]
    pub fn move_special(
        &mut self,
        mtmp: ActorId,
        in_his_shop: bool,
        appr: i32,
        uondoor: bool,
        avoid: bool,
        om: Coord,
        gg: Coord,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if om == gg {
            return 0;
        }
        let (mut avoid, mut appr) = (avoid, appr);
        if self.arena.actors[mtmp].mon.mconf {
            (avoid, appr) = (false, 0);
        }
        let allowflags = self.mon_allowflags(mtmp);
        let mfp = self.mfndpos(mtmp, allowflags);
        let m = &self.arena.actors[mtmp].mon;
        let (isshk, ispriest) = (m.isshk, m.ispriest);
        // perhaps we cannot avoid him
        if isshk && avoid && uondoor && mfp.iter().all(|p| p.info & NOTONL != 0) {
            avoid = false;
        }
        let following = self.eshk(mtmp).is_some_and(|e| e.following);
        let (mut ni, mut ninfo) = (om, 0);
        loop {
            // pick_move
            let mut chcnt = 0;
            for p in &mfp {
                if !(is_room(self.level.get_tile(p.at)) || (isshk && (!in_his_shop || following))) {
                    continue;
                }
                if avoid && p.info & NOTONL != 0 && p.info & ALLOW_M == 0 {
                    continue;
                }
                let nearer = if appr == 0 {
                    chcnt += 1;
                    self.rn2(chcnt) == 0
                } else {
                    dist2(p.at, gg) < dist2(ni, gg)
                };
                if nearer || p.info & ALLOW_M != 0 {
                    (ni, ninfo) = (p.at, p.info);
                }
            }
            // might as well move closer as long it's going to stay lined up
            if ispriest && avoid && ni == om && online2(om, self.hero_coord()) {
                avoid = false;
                continue;
            }
            break;
        }
        if ni == om {
            return 0;
        }
        self.move_special_to(mtmp, in_his_shop, ni, ninfo, events)
    }

    /// The end of `move_special`: break the boulder, attack the monster or
    /// step onto `ni`.
    // C: priest.c move_special
    fn move_special_to(
        &mut self,
        mtmp: ActorId,
        in_his_shop: bool,
        ni: Coord,
        ninfo: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if ninfo & ALLOW_ROCK != 0 {
            self.m_break_boulder(mtmp, ni, events);
            return 1;
        } else if ninfo & ALLOW_M != 0 {
            // mtmp is deciding it would like to attack this turn
            match self.m_move_aggress(mtmp, ni, events) {
                MMove::Died => return -2, // died making the attack
                MMove::Done => return 1,  // attacked and spent this move
                _ => {}
            }
        }
        if self.mon_at(ni).is_some() || ni == self.hero_coord() {
            return 0;
        }
        // C remove_monster, place_monster, newsym: the map is drawn from it
        self.place_monster(mtmp, ni);
        if self.arena.actors[mtmp].mon.isshk && !in_his_shop && self.inhishop(mtmp) {
            let hero = self.hero_coord();
            let lines = self.check_special_room(false, hero, hero);
            events.extend(lines);
        }
        1
    }

    /// C `temple_occupied(array)`: the first temple of the rooms `array`, or 0.
    // C: priest.c temple_occupied
    pub fn temple_occupied(&self, array: &[u8]) -> u8 {
        let temple = |c: u8| {
            let idx = c.checked_sub(ROOMOFFSET).map(usize::from);
            idx.and_then(|i| self.svr_room(i))
                .is_some_and(|r| r.rtype == TEMPLE)
        };
        array.iter().copied().find(|&c| temple(c)).unwrap_or(0)
    }

    /// C `histemple_at(priest, x, y)`: `c` is in the priest's temple, on his
    /// temple's level.
    // C: priest.c histemple_at
    pub fn histemple_at(&self, priest: Option<ActorId>, c: Coord) -> bool {
        let priest = priest.filter(|&p| self.arena.actors[p].mon.ispriest);
        let Some(epri) = priest.and_then(|p| self.arena.actors[p].mon.epri.as_ref()) else {
            return false;
        };
        let here = self.in_rooms(c, TEMPLE).first().copied().unwrap_or(0);
        epri.shroom as u8 == here && on_level(&epri.shrlevel, &self.u_uz())
    }

    /// C `inhistemple(priest)`: a priest in his temple, whose altar is still
    /// his shrine.
    // C: priest.c inhistemple
    pub fn inhistemple(&self, priest: Option<ActorId>) -> bool {
        // make sure we have a priest
        let Some(p) = priest.filter(|&p| self.arena.actors[p].mon.ispriest) else {
            return false;
        };
        // priest must be on right level and in right room
        if !self.histemple_at(Some(p), self.arena.actors[p].coord) {
            return false;
        }
        // temple room must still contain properly aligned altar
        self.has_shrine(Some(p))
    }

    /// C `has_shrine(pri)`: the altar at the priest's shrine is there, of
    /// his god.
    // C: priest.c has_shrine
    pub fn has_shrine(&self, pri: Option<ActorId>) -> bool {
        let pri = pri.filter(|&p| self.arena.actors[p].mon.ispriest);
        let Some(epri) = pri.and_then(|p| self.arena.actors[p].mon.epri.as_ref()) else {
            return false;
        };
        let at = Coord::new_unchecked(epri.shrpos.x as usize, epri.shrpos.y as usize);
        // not modelled: AM_SHRINE, the bit of an altar that is a temple's
        // shrine: the engine's altar has no altarmask (L3)
        match self.level.get_tile(at) {
            Tile::Altar { align } | Tile::HighAltar { align } => {
                i32::from(epri.shralign) == amask2align(*align)
            }
            _ => false,
        }
    }

    /// C `findpriest(roomno)`: the living priest of temple `roomno` who is in it.
    // C: priest.c findpriest
    pub fn findpriest(&self, roomno: u8) -> Option<ActorId> {
        self.fmon().into_iter().find(|&mtmp| {
            let m = &self.arena.actors[mtmp].mon;
            let his = m.epri.as_ref().is_some_and(|e| e.shroom as u8 == roomno);
            !self.deadmonster(mtmp)
                && m.ispriest
                && his
                && self.histemple_at(Some(mtmp), self.arena.actors[mtmp].coord)
        })
    }

    /// C `p_coaligned(priest)`: the priest's god is the hero's.
    // C: priest.c p_coaligned
    pub fn p_coaligned(&self, priest: &ActorRecord) -> bool {
        alignment_type(self.hero_alignment()) == i32::from(self.mon_aligntyp(priest))
    }

    /// C `in_your_sanctuary(mon, x, y)`: `c` (or `mon`'s square) is in the
    /// temple the hero is in, whose peaceful priest serves her god at his
    /// shrine, and she has not sinned. Minions and Riders have none.
    // C: priest.c in_your_sanctuary
    pub fn in_your_sanctuary(&self, mon: Option<ActorId>, c: Coord) -> bool {
        let mut c = c;
        if let Some(mon) = mon {
            if self.mdat(mon).is_some_and(|d| is_minion(d) || is_rider(d)) {
                return false;
            }
            c = self.arena.actors[mon].coord;
        }
        if self.alignment_record <= ALGN_SINNED {
            // sinned or worse
            return false;
        }
        let roomno = self.temple_occupied(cstr(&self.hero_rooms.urooms));
        let here = self.in_rooms(c, TEMPLE).first().copied().unwrap_or(0);
        if roomno == 0 || roomno != here {
            return false;
        }
        let Some(priest) = self.findpriest(roomno) else {
            return false;
        };
        let p = &self.arena.actors[priest];
        self.has_shrine(Some(priest)) && self.p_coaligned(p) && p.is_peaceful
    }
}

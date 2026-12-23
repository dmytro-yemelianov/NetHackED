//! What the hero knows of the level she is on, counted anew (dungeon.c).
//!
//! C keeps the terrain she last saw in `svl.lastseentyp`; here it is the
//! ground of `DungeonLevel::last_seen`, a map symbol (C `cmap_to_type`).

use nethacked_arena::DLevel;
use nethacked_core::QuestProgress;
use nethacked_data::symbols::cmap::*;
use nethacked_dungeon::room::rtype::{DELPHI, SHOPBASE, TEMPLE};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_dungeon::{Posed, SeenGround};
use nethacked_types::{Alignment, Coord, Tile, TrapRecord, TrapType, COLNO, ROWNO};

use crate::dungeon::{MapSeenFeat, MapSeenFlags};
use crate::memory::posed_as;
use crate::walls::SVALL;
use crate::world::SimulationWorld;

/// C `Amask2msa(mask)`: 0 for none or unaligned, 1 to 3 by the god.
// C: align.h Amask2msa
pub(super) fn msa_of(align: Alignment) -> u8 {
    match align {
        Alignment::Unaligned => 0,
        Alignment::Chaotic => 1,
        Alignment::Neutral => 2,
        Alignment::Lawful => 3,
    }
}

/// C's count of a feature, which stops at 3.
fn more(count: &mut u8) {
    *count = (*count + 1).min(3);
}

impl SimulationWorld {
    /// C `svl.lastseentyp[x][y]` as a map symbol; `None` for a square she
    /// never saw.
    pub(super) fn lastseen_sym(&self, at: Coord) -> Option<usize> {
        let saw = self.level.last_seen.get(&at);
        saw.and_then(|s| s.ground.as_ref()).map(|g| g.sym as usize)
    }

    /// C `update_lastseentyp(x, y)`: she knows the ground of the square, or
    /// the furniture a mimic there poses as.
    // C: dungeon.c update_lastseentyp
    pub fn update_lastseentyp(&mut self, x: i32, y: i32) {
        let at = Coord::new_unchecked(x as usize, y as usize);
        let mut now = SeenGround {
            engraving: false, // no line of C's is about engravings here
            ..self.ground_at(at)
        };
        let pose = self.m_at(at).filter(|&mon| {
            let mon = &self.arena.actors[mon];
            self.canseemon(mon)
        });
        if let Some(mon) = pose {
            if let Some(Posed::Furniture(sym)) = posed_as(&self.arena.actors[mon].mon) {
                let altar = (sym as usize == S_altar).then(|| self.mimic_altar(mon));
                (now.sym, now.altar) = (sym, altar);
            }
        }
        let old = self.level.last_seen.get(&at).and_then(|s| s.ground);
        if old.is_none_or(|g| (g.sym, g.altar) != (now.sym, now.altar)) {
            self.level.last_seen.entry(at).or_default().ground = Some(now);
        }
    }

    /// C `update_mapseen_for(x, y)`: counts the level anew at once; the
    /// ground she knows of at the square, C's `lastseentyp` as a map symbol.
    // C: dungeon.c update_mapseen_for
    pub fn update_mapseen_for(&mut self, x: i32, y: i32) -> i32 {
        self.recalc_mapseen(); // whole level
        let at = Coord::new_unchecked(x as usize, y as usize);
        self.lastseen_sym(at).unwrap_or(S_stone) as i32
    }

    /// C `Amask2msa(altarmask_at(x, y))`, or none for an altar of the Astral
    /// Plane that she has not seen from all sides.
    // C: pray.c altarmask_at; part of dungeon.c count_feat_lastseentyp
    fn altar_msa(&self, at: Coord) -> u8 {
        let astral = self.at_level(self.dungeon.topology.astral_level);
        if astral && self.level.seenv(at) != SVALL {
            return 0;
        }
        if let Some(mon) = self.m_at(at) {
            let pose = posed_as(&self.arena.actors[mon].mon);
            if matches!(pose, Some(Posed::Furniture(sym)) if sym as usize == S_altar) {
                return msa_of(self.mimic_altar(mon).0);
            }
        }
        let altar = self.level.get_tile(at).altar_of();
        altar.map_or(0, |(align, _)| msa_of(align))
    }

    /// C `count_feat_lastseentyp(mptr, x, y)`: counts the feature she last
    /// saw at the square; whether it is the way into the castle or into Fort
    /// Ludios (`Some(true)`).
    // C: dungeon.c count_feat_lastseentyp
    #[allow(non_upper_case_globals)] // C names the symbols so
    fn count_feat_lastseentyp(&self, feat: &mut MapSeenFeat, at: Coord) -> Option<bool> {
        let castle = self.Is_stronghold().then_some(false);
        match self.lastseen_sym(at)? {
            S_tree => more(&mut feat.ntree),
            S_fountain => more(&mut feat.nfount),
            S_throne => more(&mut feat.nthrone),
            S_sink => more(&mut feat.nsink),
            S_grave => more(&mut feat.ngrave),
            S_altar => {
                let atmp = self.altar_msa(at);
                if feat.naltar == 0 {
                    feat.msalign = atmp;
                } else if feat.msalign != atmp {
                    feat.msalign = 0;
                }
                more(&mut feat.naltar);
            }
            S_ndoor | S_vodoor | S_hodoor | S_vcdoor | S_hcdoor => {
                if self.at_level(self.dungeon.topology.knox_level) {
                    // the throne is four columns to the left, in line or one
                    // row off, seen or not
                    let throne = |ty: usize| {
                        let c = at.x.checked_sub(4).and_then(|tx| Coord::new(tx, ty));
                        c.filter(|c| c.x > 0)
                            .is_some_and(|c| matches!(self.level.get_tile(c), Tile::Throne { .. }))
                    };
                    let throne = (at.y.saturating_sub(1)..=at.y + 1).any(throne);
                    return throne.then_some(true);
                }
                self.is_drawbridge_wall(at)?;
                return castle;
            }
            S_vcdbridge | S_hcdbridge | S_vodbridge | S_hodbridge => return castle,
            _ => {}
        }
        None
    }

    /// C `recalc_mapseen()`: what she knows of the level she is on, as it
    /// is now. The overview and the way off the level ask for it.
    // C: dungeon.c recalc_mapseen
    pub fn recalc_mapseen(&mut self) {
        let uz = self.u_uz();
        if self.find_mapseen(uz).is_none() {
            return;
        }
        self.reset_mapseen_flags();
        self.track_rooms();
        let mut feat = self.count_rooms();
        if !self.levitation() {
            let at = self.hero_coord();
            self.update_lastseentyp(at.x as i32, at.y as i32);
        }
        let (mut castle, mut ludios) = (false, false);
        for x in 1..COLNO {
            for y in 0..ROWNO {
                match self.count_feat_lastseentyp(&mut feat, Coord::new_unchecked(x, y)) {
                    Some(true) => ludios = true,
                    Some(false) => castle = true,
                    None => {}
                }
            }
        }
        if let Some(mptr) = self.find_mapseen_mut(uz) {
            mptr.feat = feat;
            mptr.flags.ludios |= ludios;
            mptr.flags.castle |= castle;
            mptr.flags.castletune = castle;
        }
        self.note_temples(feat.naltar);
        self.know_bones();
    }

    /// `recalc_mapseen`'s flags: most are set anew, some stay as they are.
    // C: dungeon.c recalc_mapseen
    fn reset_mapseen_flags(&mut self) {
        let uz = self.u_uz();
        let quest = self.In_quest(uz);
        let sokosolved = uz.dnum == self.dungeon.topology.sokoban_dnum && !self.sokoban_rules();
        let bigroom = self.at_level(self.dungeon.topology.bigroom_level);
        let (blind, rogue) = (self.blind(), self.is_rogue_level());
        let qstart = self.at_level(self.dungeon.topology.qstart_level);
        let got_quest = self.quest_state.progress != QuestProgress::Unassigned;
        let mut revive = false;
        if let Some(mptr) = self.find_mapseen_mut(uz) {
            let f = &mut mptr.flags;
            revive = f.notreachable && quest;
            f.notreachable = false; // reached it; Eye of the Aethiopica?
            f.knownbones = false;
            f.sokosolved = sokosolved;
            // bigroom keeps its value when the hero can't see
            if !blind {
                f.bigroom = bigroom;
            } else if f.forgot {
                f.bigroom = false;
            }
            f.roguelevel = rogue;
            f.oracle = false; // from the rooms below
            f.castletune = false;
            f.forgot = false;
            // not modelled: quest_summons, the leader's call at the quest's
            // entrance (u.uevent.qcalled) (M8)
            f.quest_summons = false;
            f.questing = qstart && got_quest;
        }
        if revive {
            // back by the artifact: all the quest's levels are in reach
            let levels = self.dungeon.mapseen.iter_mut();
            for m in levels.filter(|m| m.lev.dnum == uz.dnum) {
                m.flags.notreachable = false;
            }
        }
    }

    /// `recalc_mapseen`: the rooms the hero is in, and whether a shop or a
    /// temple there has no one to tend it.
    // C: dungeon.c recalc_mapseen
    fn track_rooms(&mut self) {
        let uz = self.u_uz();
        let urooms = self.hero_rooms.urooms;
        for uroom in urooms.into_iter().take_while(|&r| r != 0) {
            let ridx = usize::from(uroom - ROOMOFFSET);
            let rtype = self.svr_room(ridx).map_or(0, |r| r.rtype);
            let untended = if rtype >= SHOPBASE {
                let shkp = self.shop_keeper(uroom);
                !shkp.is_some_and(|shkp| self.inhishop(shkp))
            } else {
                rtype == TEMPLE && !self.inhistemple(self.findpriest(uroom))
            };
            let mptr = self.find_mapseen_mut(uz);
            if let Some(room) = mptr.and_then(|m| m.msrooms.get_mut(ridx)) {
                (room.seen, room.untended) = (true, untended);
            }
        }
    }

    /// `recalc_mapseen`: the shops and temples of the rooms she knows of, and
    /// Delphi.
    // C: dungeon.c recalc_mapseen
    fn count_rooms(&mut self) -> MapSeenFeat {
        let mut feat = MapSeenFeat::default();
        let mut oracle = false;
        let uz = self.u_uz();
        let msrooms = self.find_mapseen(uz).map(|m| m.msrooms.clone());
        for (i, known) in msrooms.into_iter().flatten().enumerate() {
            let Some(room) = self.svr_room(i).filter(|_| known.seen) else {
                continue;
            };
            if room.rtype >= SHOPBASE {
                let rtype = room.rtype as u8;
                if known.untended {
                    feat.shoptype = SHOPBASE as u8 - 1;
                } else if feat.nshop == 0 {
                    feat.shoptype = rtype;
                } else if feat.shoptype != rtype {
                    feat.shoptype = 0;
                }
                more(&mut feat.nshop);
            } else if room.rtype == TEMPLE {
                more(&mut feat.ntemple);
            } else if room.orig_rtype == DELPHI {
                oracle = true;
            }
        }
        if let Some(mptr) = self.find_mapseen_mut(uz) {
            mptr.flags.oracle = oracle;
        }
        feat
    }

    /// `recalc_mapseen`: the Valley and the Sanctum by their altar, and the
    /// way down to the Sanctum by the vibrating square.
    // C: dungeon.c recalc_mapseen
    fn note_temples(&mut self, naltar: u8) {
        let uz = self.u_uz();
        let sanctum_level = self.dungeon.topology.sanctum_level;
        if self.at_level(self.dungeon.topology.valley_level) {
            if naltar > 0 {
                self.set_mapseen_flag(uz, |f| f.valley = true);
            }
        } else if self.at_level(sanctum_level) {
            if naltar > 0 {
                self.set_mapseen_flag(uz, |f| f.msanctum = true);
            }
            if self.find_mapseen(uz).is_some_and(|m| m.flags.msanctum) {
                let mut invocat_lvl = uz;
                invocat_lvl.dlevel -= 1;
                self.set_mapseen_flag(invocat_lvl, |f| f.vibrating_square = false);
            }
        } else if self.invocation_lev() {
            let square = |t: &&TrapRecord| t.trap_type == TrapType::VibratingSquare;
            let tseen = self.level.traps.values().find(square).map(|t| t.tseen);
            let known = match tseen {
                Some(tseen) => tseen,
                // no trap implies that invocation has been performed
                None => {
                    let below = self.find_mapseen(sanctum_level);
                    !below.is_some_and(|m| m.flags.msanctum)
                }
            };
            self.set_mapseen_flag(uz, |f| f.vibrating_square = known);
        }
    }

    fn set_mapseen_flag(&mut self, lev: DLevel, set: impl FnOnce(&mut MapSeenFlags)) {
        if let Some(mptr) = self.find_mapseen_mut(lev) {
            set(&mut mptr.flags);
        }
    }

    /// `recalc_mapseen`: she knows of a past hero's death once she has seen
    /// the square he died on.
    // not modelled: level.bonesinfo, the dead of a bones level, which C
    // copies into the entry here (M8)
    // C: dungeon.c recalc_mapseen
    fn know_bones(&mut self) {
        let uz = self.u_uz();
        let seen = |w: &Self, x: i16, y: i16| {
            let at = Coord::new_unchecked(x as usize, y as usize);
            w.lastseen_sym(at).is_some_and(|sym| sym != S_stone)
        };
        let dead = self.find_mapseen(uz).map(|m| {
            let places = m.final_resting_place.iter();
            places
                .map(|b| seen(self, b.frpx, b.frpy))
                .collect::<Vec<_>>()
        });
        let Some(mptr) = self.find_mapseen_mut(uz) else {
            return;
        };
        let places = mptr.final_resting_place.iter_mut();
        for (bp, _) in places.zip(dead.into_iter().flatten()).filter(|(_, s)| *s) {
            bp.bonesknown = true;
            mptr.flags.knownbones = true;
        }
    }
}

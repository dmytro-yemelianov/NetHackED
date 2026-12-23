//! C's chain of `mapseen` (dungeon.c): what is known of each level, and which
//! of them the overview tells of.

use nethacked_arena::DLevel;

use crate::dungeon::{MapSeen, MapSeenFeat};
use crate::world::SimulationWorld;

/// C `OF_INTEREST(feat)`.
// C: dungeon.c OF_INTEREST
pub(super) fn of_interest(feat: &MapSeenFeat) -> bool {
    let counts = [
        feat.nfount,
        feat.nsink,
        feat.nthrone,
        feat.naltar,
        feat.ngrave,
        feat.ntree,
        feat.nshop,
        feat.ntemple,
    ];
    counts.into_iter().any(|n| n != 0)
}

impl SimulationWorld {
    /// C `find_mapseen(lev)`.
    // C: dungeon.c find_mapseen
    pub fn find_mapseen(&self, lev: DLevel) -> Option<&MapSeen> {
        self.dungeon.mapseen.iter().find(|m| m.lev == lev)
    }

    /// [`Self::find_mapseen`] to write.
    pub(super) fn find_mapseen_mut(&mut self, lev: DLevel) -> Option<&mut MapSeen> {
        self.dungeon.mapseen.iter_mut().find(|m| m.lev == lev)
    }

    /// C `find_mapseen_by_str(s)`: the level she named `s`, in any case.
    // C: dungeon.c find_mapseen_by_str
    pub(super) fn find_mapseen_by_str(&self, s: &str) -> Option<&MapSeen> {
        let named = |m: &&MapSeen| {
            let custom = m.custom.as_deref();
            custom.is_some_and(|c| c.to_lowercase() == s.to_lowercase())
        };
        self.dungeon.mapseen.iter().find(named)
    }

    /// C `init_mapseen(lev)`: the level takes its place in the chain, which
    /// is in the order of the dungeons and their levels.
    // C: dungeon.c init_mapseen
    pub fn init_mapseen(&mut self, lev: DLevel) {
        // C empties `lastseentyp` here; a new level's `last_seen` is empty
        let after = |m: &MapSeen| (m.lev.dnum, m.lev.dlevel) > (lev.dnum, lev.dlevel);
        let chain = &mut self.dungeon.mapseen;
        let at = chain.iter().position(after).unwrap_or(chain.len());
        chain.insert(at, MapSeen::new(lev));
    }

    /// C `remdun_mapseen(dnum)`: the levels of the dungeon are out of reach.
    // C: dungeon.c remdun_mapseen
    pub fn remdun_mapseen(&mut self, dnum: i16) {
        let chain = self.dungeon.mapseen.iter_mut();
        for mptr in chain.filter(|m| m.lev.dnum == dnum) {
            mptr.flags.notreachable = true;
        }
    }

    /// `goto_level`'s part of the overview, once the level `uz` is saved: what
    /// she cannot go back to, and the branch she took, unless by magic.
    // C: do.c goto_level
    pub(crate) fn mapseen_left(&mut self, uz: DLevel, newlevel: DLevel, by_way: bool) {
        let newdungeon = uz.dnum != newlevel.dnum;
        let tutorial = self.dungeon.topology.tutorial_dnum;
        if newdungeon && self.lev_in_endgame(newlevel) {
            for dnum in 0..self.dungeon.dungeons.len() as i16 {
                self.remdun_mapseen(dnum);
            }
        } else if newdungeon && uz.dnum == tutorial {
            self.remdun_mapseen(tutorial);
        }
        if by_way && newdungeon {
            self.recbranch_mapseen(uz, newlevel);
        }
    }

    /// C `recbranch_mapseen(source, dest)`: she went from `source` to `dest`,
    /// and knows of the branch between them if it leads that way.
    // C: dungeon.c recbranch_mapseen
    pub fn recbranch_mapseen(&mut self, source: DLevel, dest: DLevel) {
        // not a branch
        if source.dnum == dest.dnum {
            return;
        }
        // we only care about forward branches
        let ends = |a: DLevel, b: DLevel| (source, dest) == (a, b);
        let mut branches = self.dungeon.branches.iter();
        let br = branches.position(|br| ends(br.end1, br.end2) || ends(br.end2, br.end1));
        let forward = |&at: &usize| self.dungeon.branches[at].end1 == source;
        let Some(br) = br.filter(forward) else {
            return;
        };
        // C's impossible(): two branches on a level, or a level without its
        // entry; neither has an effect
        if let Some(mptr) = self.find_mapseen_mut(source) {
            mptr.br = Some(br);
        }
    }

    /// C `mapseen_temple(priest)`: the Valley and the Sanctum are known by
    /// their temple.
    // C: dungeon.c mapseen_temple
    pub(crate) fn mapseen_temple(&mut self) {
        let valley = self.at_level(self.dungeon.topology.valley_level);
        let sanctum = self.at_level(self.dungeon.topology.sanctum_level);
        let uz = self.u_uz();
        let Some(mptr) = self.find_mapseen_mut(uz) else {
            return;
        };
        if valley {
            mptr.flags.valley = true;
        } else if sanctum {
            mptr.flags.msanctum = true;
        }
    }

    /// C `room_discovered(roomno)`: she learns of a room by its line, even
    /// if blind. `roomno` counts from 0.
    // C: dungeon.c room_discovered
    pub(crate) fn room_discovered(&mut self, roomno: usize) {
        let uz = self.u_uz();
        let mptr = self.find_mapseen_mut(uz);
        let room = mptr.and_then(|m| m.msrooms.get_mut(roomno));
        if let Some(room) = room.filter(|r| !r.seen) {
            room.seen = true;
            self.recalc_mapseen();
        }
    }

    /// C `In_endgame(lev)`.
    pub(super) fn lev_in_endgame(&self, lev: DLevel) -> bool {
        lev.dnum == self.dungeon.topology.astral_level.dnum
    }

    /// C `interest_mapseen(mptr)`: whether `#overview` lists the level.
    // C: dungeon.c interest_mapseen
    pub(super) fn interest_mapseen(&self, mptr: &MapSeen) -> bool {
        let (uz, lev, f) = (self.u_uz(), mptr.lev, &mptr.flags);
        let top = &self.dungeon.topology;
        if uz == lev {
            return true;
        }
        if f.notreachable || f.forgot {
            return false;
        }
        // in the tutorial its levels alone, and outside it none of them
        let tutorial = |lev: DLevel| lev.dnum == top.tutorial_dnum;
        if tutorial(uz) || tutorial(lev) {
            return tutorial(uz) && tutorial(lev);
        }
        // a note of its own
        let noted = f.oracle || f.bigroom || f.roguelevel || f.castle || f.valley;
        if noted || f.msanctum || f.vibrating_square || f.quest_summons || f.questing {
            return true;
        }
        // in Sokoban all its levels, outside it those not solved
        let sokoban = |lev: DLevel| lev.dnum == top.sokoban_dnum;
        if sokoban(lev) && (sokoban(uz) || !f.sokosolved) {
            return true;
        }
        if self.lev_in_endgame(uz) {
            return self.lev_in_endgame(lev);
        }
        // features, bones, a name, a way to another dungeon, or the furthest
        // level of its dungeon
        let bones = !mptr.final_resting_place.is_empty() && (f.knownbones || self.wizard());
        of_interest(&mptr.feat)
            || bones
            || mptr.custom.is_some()
            || mptr.br.is_some()
            || lev.dlevel == self.dungeon.def(lev).dunlev_ureached
    }
}

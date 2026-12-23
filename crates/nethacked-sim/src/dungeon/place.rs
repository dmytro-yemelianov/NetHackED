//! C `dungeon.c`: where the special levels and the branches of a dungeon go, with the draws.

use nethacked_arena::DLevel;

use super::proto::{
    Couple, ProtoDungeon, TmpBranch, TmpBranchType, D_ALIGN_MASK, HELLISH, MAZELIKE, ROGUELIKE,
    TOWN,
};
use super::{Branch, BranchType, DFlags, Dungeon, SLevel};
use crate::world::SimulationWorld;

/// C global.h `MAXLEVEL` and `MAXDUNGEON`.
pub(super) const MAXLEVEL: usize = 32;
pub(super) const MAXDUNGEON: usize = 16;

/// C `find_branch(s, pd)`: the branch of the file that leads to the dungeon `s`.
// C: dungeon.c find_branch
fn find_proto_branch(s: &str, pd: &ProtoDungeon) -> usize {
    let at = pd.tmpbranch.iter().position(|br| br.name == s);
    at.unwrap_or_else(|| panic!("find_branch: can't find {s}"))
}

/// The dungeon whose list of branches holds the way to `s`.
// C: dungeon.c parent_dnum
fn parent_dnum(s: &str, pd: &ProtoDungeon) -> usize {
    let mut i = find_proto_branch(s, pd);
    let parents = pd.tmpdungeon.iter().take_while(|dungeon| dungeon.name != s);
    for (pdnum, dungeon) in parents.enumerate() {
        if i < dungeon.branches {
            return pdnum;
        }
        i -= dungeon.branches;
    }
    panic!("parent_dnum: couldn't resolve branch.");
}

/// C `correct_branch_type(tbr)`: the file speaks of up and down, the branch of its ends.
// C: dungeon.c correct_branch_type
fn correct_branch_type(tbr: &TmpBranch) -> BranchType {
    match (tbr.typ, tbr.up) {
        (TmpBranchType::Stair, _) => BranchType::Stair,
        (TmpBranchType::NoUp, true) | (TmpBranchType::NoDown, false) => BranchType::NoEnd1,
        (TmpBranchType::NoUp, false) | (TmpBranchType::NoDown, true) => BranchType::NoEnd2,
        (TmpBranchType::Portal, _) => BranchType::Portal,
    }
}

/// The nth level that is free.
// C: dungeon.c pick_level
fn pick_level(map: &[bool; MAXLEVEL + 1], nth: usize) -> usize {
    let free = (1..=MAXLEVEL).filter(|&i| map[i]).nth(nth);
    free.expect("pick_level:  ran out of valid levels")
}

/// C `branch_val(bp)`: the order of the branches.
fn branch_val(br: &Branch) -> i64 {
    let end = |lev: DLevel| i64::from(lev.dnum) * (MAXLEVEL as i64 + 1) + i64::from(lev.dlevel);
    end(br.end1) * (MAXDUNGEON as i64 + 1) * (MAXLEVEL as i64 + 1) + end(br.end2)
}

impl Dungeon {
    /// C `level_range(dgn, base, randc, chain, pd, &adjusted_base)`: the first level a thing may
    /// have, and how many from it.
    // C: dungeon.c level_range
    fn level_range(
        &self,
        dgn: usize,
        lev: Couple,
        chain: Option<usize>,
        pd: &ProtoDungeon,
    ) -> (i32, i32) {
        let lmax = i32::from(self.dungeons[dgn].num_dunlevs);
        let base = match chain {
            // relative to a special level
            Some(chain) => {
                let level = pd.final_lev[chain].as_ref();
                lev.base
                    + i32::from(
                        level
                            .expect("level_range: empty chain level!")
                            .dlevel
                            .dlevel,
                    )
            }
            // from the end of the dungeon
            None if lev.base < 0 => lmax + lev.base + 1,
            None => lev.base,
        };
        assert!(
            (1..=lmax).contains(&base),
            "level_range: base value out of range"
        );
        let count = match lev.rand {
            -1 => lmax - base + 1,
            0 => 1,
            // not off the end of the dungeon
            rand if base + rand - 1 > lmax => lmax - base + 1,
            rand => rand,
        };
        (base, count)
    }

    /// C `add_level(new_lev)`: the level's place in the chain, by its number in its dungeon.
    // C: dungeon.c add_level
    pub(super) fn add_level(&mut self, new_lev: SLevel) {
        let deeper = |curr: &SLevel| {
            curr.dlevel.dnum == new_lev.dlevel.dnum && curr.dlevel.dlevel > new_lev.dlevel.dlevel
        };
        let at = self.sp_levchn.iter().position(deeper);
        self.sp_levchn
            .insert(at.unwrap_or(self.sp_levchn.len()), new_lev);
    }

    /// C `insert_branch(new_branch, extract_first)`: the list is in the order of the first ends,
    /// then of the second.
    // C: dungeon.c insert_branch
    pub fn insert_branch(&mut self, new_branch: Branch, extract_first: bool) {
        if extract_first {
            let at = self.branches.iter().position(|br| br.id == new_branch.id);
            self.branches.remove(at.expect("insert_branch: not found"));
        }
        let new_val = branch_val(&new_branch);
        let mut prev_val = -1;
        let at = self.branches.iter().position(|curr| {
            let curr_val = branch_val(curr);
            let here = prev_val < new_val && new_val <= curr_val;
            prev_val = curr_val;
            here
        });
        self.branches
            .insert(at.unwrap_or(self.branches.len()), new_branch);
    }
}

impl SimulationWorld {
    /// C `parent_dlevel(s, pd)`: the level of the parent the branch leaves, one without another
    /// branch if there is one.
    // C: dungeon.c parent_dlevel
    fn parent_dlevel(&mut self, s: &str, d: &Dungeon, pd: &ProtoDungeon) -> i32 {
        let dnum = parent_dnum(s, pd);
        let br = &pd.tmpbranch[find_proto_branch(s, pd)];
        let (base, num) = d.level_range(dnum, br.lev, br.chain, pd);
        let j = self.rn2(num as u32) as i32;
        let mut i = j;
        loop {
            i = if i + 1 >= num { 0 } else { i + 1 };
            let lev = DLevel {
                dnum: dnum as i16,
                dlevel: (base + i) as i16,
            };
            if d.branch_at(lev).is_none() || i == j {
                return base + i;
            }
        }
    }

    /// C `add_branch(dgn, child_entry_level, pd)`: the branch to the dungeon `dgn`.
    // C: dungeon.c add_branch
    pub(super) fn add_branch(
        &mut self,
        dgn: usize,
        child_entry_level: i16,
        d: &mut Dungeon,
        pd: &ProtoDungeon,
    ) -> Branch {
        let dname = d.dungeons[dgn].dname.clone();
        let tbr = &pd.tmpbranch[find_proto_branch(&dname, pd)];
        let new_branch = Branch {
            // C's static `branch_id`, of one game
            id: d.branches.len() as i32,
            typ: correct_branch_type(tbr),
            end1: DLevel {
                dnum: parent_dnum(&dname, pd) as i16,
                dlevel: self.parent_dlevel(&dname, d, pd) as i16,
            },
            end2: DLevel {
                dnum: dgn as i16,
                dlevel: child_entry_level,
            },
            end1_up: tbr.up,
        };
        d.insert_branch(new_branch, false);
        new_branch
    }

    /// C `init_level(dgn, proto_index, pd)`: whether the level is in this game at all.
    // not modelled: the debug mode, which leaves out no level and draws nothing here (M8)
    // C: dungeon.c init_level
    pub(super) fn init_level(&mut self, dgn: usize, proto_index: usize, pd: &mut ProtoDungeon) {
        debug_assert_eq!(pd.final_lev.len(), proto_index);
        let tlevel = &pd.tmplevel[proto_index];
        if tlevel.chance <= self.rn2(100) as i32 {
            pd.final_lev.push(None); // no "real" level
            return;
        }
        let align_of = |flags: i32| ((flags & D_ALIGN_MASK) >> 4) as u8;
        let mut align = align_of(tlevel.flags);
        if align == 0 {
            align = align_of(pd.tmpdungeon[dgn].flags);
        }
        let new_level = SLevel {
            dlevel: DLevel {
                dnum: dgn as i16,
                dlevel: 0, // for now
            },
            proto: tlevel.name.clone(),
            boneid: tlevel.boneschar,
            rndlevs: tlevel.rndlevs as u8,
            flags: DFlags {
                town: tlevel.flags & TOWN != 0,
                hellish: tlevel.flags & HELLISH != 0,
                maze_like: tlevel.flags & MAZELIKE != 0,
                rogue_like: tlevel.flags & ROGUELIKE != 0,
                align,
                unconnected: false,
            },
        };
        pd.final_lev.push(Some(new_level));
    }

    /// C `place_level(proto_index, pd)`: gives the levels from `proto_index` on their numbers.
    /// It draws one of the free places and goes on to the next level; when a later one finds no
    /// place, it draws another here. False when no place is left.
    // C: dungeon.c place_level
    pub(super) fn place_level(
        &mut self,
        proto_index: usize,
        d: &Dungeon,
        pd: &mut ProtoDungeon,
    ) -> bool {
        if proto_index == pd.tmplevel.len() {
            return true; // at the end of the levels
        }
        let Some(lev) = pd.final_lev[proto_index].as_ref() else {
            return self.place_level(proto_index + 1, d, pd);
        };
        let dgn = lev.dlevel.dnum as usize;
        let (mut map, npossible) = possible_places(dgn, proto_index, d, pd);
        for left in (1..=npossible).rev() {
            let dlevel = pick_level(&map, self.rn2(left as u32) as usize);
            if let Some(lev) = pd.final_lev[proto_index].as_mut() {
                lev.dlevel.dlevel = dlevel as i16;
            }
            if self.place_level(proto_index + 1, d, pd) {
                return true;
            }
            map[dlevel] = false; // this choice did not work
        }
        false
    }
}

/// C `possible_places(idx, map, pd)`: the levels the file allows, less those that are taken, and
/// how many they are.
// C: dungeon.c possible_places
fn possible_places(
    dgn: usize,
    idx: usize,
    d: &Dungeon,
    pd: &ProtoDungeon,
) -> ([bool; MAXLEVEL + 1], usize) {
    let mut map = [false; MAXLEVEL + 1];
    let proto = &pd.tmplevel[idx];
    let (start, mut count) = d.level_range(dgn, proto.lev, proto.chain, pd);
    for i in start..start + count {
        map[i as usize] = true;
    }
    for placed in pd.final_lev[pd.start..idx].iter().flatten() {
        let taken = &mut map[placed.dlevel.dlevel as usize];
        if *taken {
            *taken = false;
            count -= 1;
        }
    }
    (map, count.max(0) as usize)
}

//! C's questions of a level (dungeon.c). The `Dungeon` methods are C's, for a made dungeon; the
//! `SimulationWorld` methods answer from the engine's constants while it is empty.

use nethacked_arena::DLevel;
use nethacked_core::level_depth;
use nethacked_types::BranchId;

use super::{Branch, Dungeon, DungeonDef};
use crate::world::SimulationWorld;

impl Dungeon {
    /// The dungeon of `lev` (C `svd.dungeons[lev->dnum]`).
    pub fn def(&self, lev: DLevel) -> &DungeonDef {
        &self.dungeons[lev.dnum as usize]
    }

    /// C `depth(lev)`.
    // C: dungeon.c depth
    pub fn depth(&self, lev: DLevel) -> i32 {
        // C's cast to `schar`
        i32::from((self.def(lev).depth_start + i32::from(lev.dlevel) - 1) as i8)
    }

    /// C `builds_up(lev)`.
    // C: dungeon.c builds_up
    pub fn builds_up(&self, lev: DLevel) -> bool {
        let dungeon = self.def(lev);
        if dungeon.num_dunlevs > 1 {
            return dungeon.entry_lev == dungeon.num_dunlevs;
        }
        // a dungeon of one level: whether the branch that leads to it goes up
        self.branches
            .iter()
            .find(|br| br.end2 == lev)
            .is_some_and(|br| br.end1_up) // else C's impossible
    }

    /// C `dunlevs_in_dungeon(lev)`.
    // C: dungeon.c dunlevs_in_dungeon
    pub fn dunlevs_in_dungeon(&self, lev: DLevel) -> i16 {
        self.def(lev).num_dunlevs
    }

    /// C `ledger_no(lev)`.
    // C: dungeon.c ledger_no
    pub fn ledger_no(&self, lev: DLevel) -> i32 {
        i32::from(lev.dlevel) + self.def(lev).ledger_start
    }

    /// C `deepest_lev_reached(noquest)`.
    // C: dungeon.c deepest_lev_reached
    pub fn deepest_lev_reached(&self, noquest: bool) -> i32 {
        let mut ret = 0;
        for (i, dungeon) in self.dungeons.iter().enumerate() {
            let dnum = i as i16;
            if noquest && dnum == self.topology.quest_dnum {
                continue;
            }
            let dlevel = dungeon.dunlev_ureached;
            if dlevel == 0 {
                continue;
            }
            ret = ret.max(self.depth(DLevel { dnum, dlevel }));
        }
        ret
    }

    /// C `Is_branchlev(lev)`: the first branch with an end on `lev`.
    // C: dungeon.c Is_branchlev
    pub fn branch_at(&self, lev: DLevel) -> Option<&Branch> {
        self.branches
            .iter()
            .find(|br| br.end1 == lev || br.end2 == lev)
    }

    /// C `Is_botlevel(lev)`.
    // C: dungeon.c Is_botlevel
    pub fn is_botlevel(&self, lev: DLevel) -> bool {
        lev.dlevel == self.def(lev).num_dunlevs
    }

    /// C `In_hell(lev)`.
    // C: dungeon.c In_hell
    pub fn in_hell(&self, lev: DLevel) -> bool {
        self.def(lev).flags.hellish
    }

    /// C `Invocation_lev(lev)`.
    // C: dungeon.c Invocation_lev
    pub fn invocation_lev(&self, lev: DLevel) -> bool {
        self.in_hell(lev) && lev.dlevel == self.def(lev).num_dunlevs - 1
    }

    /// C `Lcheck(lev, &z)`: `lev` is the level `z` of the topology, if that one is assigned.
    // C: dungeon.h Lcheck
    pub fn is_level(&self, lev: DLevel, z: DLevel) -> bool {
        (z.dnum != 0 || z.dlevel != 0) && lev == z
    }

    /// C `get_level(newlevel, levnum)` from the hero's level `uz`.
    // C: dungeon.c get_level
    pub fn get_level(&self, uz: DLevel, levnum: i32) -> DLevel {
        let mut dnum = uz.dnum;
        let dungeon = self.def(uz);
        let dlevel = if levnum <= 0 {
            i32::from(uz.dlevel)
        } else if levnum > dungeon.depth_start + i32::from(dungeon.num_dunlevs) - 1 {
            i32::from(dungeon.num_dunlevs)
        } else {
            // branch up the tree to a dungeon that holds the depth
            while levnum < self.dungeons[dnum as usize].depth_start {
                let parent = self.branches.iter().find(|br| br.end2.dnum == dnum);
                dnum = parent
                    .expect("get_level: can't find parent dungeon")
                    .end1
                    .dnum;
            }
            levnum - self.dungeons[dnum as usize].depth_start + 1
        };
        DLevel {
            dnum,
            dlevel: dlevel as i16,
        }
    }
}

/// The engine's branch of `dnum`, and its level's number.
pub(crate) fn branch_level(lev: DLevel) -> (BranchId, usize) {
    (BranchId::ALL[lev.dnum as usize], lev.dlevel as usize)
}

/// C's `d_level` of a level the engine keys by its branch.
pub(crate) fn d_level((branch, level): (BranchId, usize)) -> DLevel {
    DLevel {
        dnum: branch as i16,
        dlevel: level as i16,
    }
}

impl SimulationWorld {
    /// The dungeon, once `init_dungeons` has made it.
    pub(crate) fn made_dungeon(&self) -> Option<&Dungeon> {
        self.dungeon.is_made().then_some(&self.dungeon)
    }

    /// C `depth(lev)`: the levels below the surface.
    // C: dungeon.c depth
    pub fn depth(&self, lev: DLevel) -> i32 {
        match self.made_dungeon() {
            Some(d) => d.depth(lev),
            None => {
                let (branch, level) = branch_level(lev);
                level_depth(branch, level)
            }
        }
    }

    /// C `ledger_no(lev)`: the level's number among all levels.
    // C: dungeon.c ledger_no
    pub fn ledger_no(&self, lev: DLevel) -> i32 {
        match self.made_dungeon() {
            Some(d) => d.ledger_no(lev),
            None => crate::mkobj::probs::ledger_no(branch_level(lev)) as i32,
        }
    }

    /// C `Is_stronghold(&u.uz)`: the Castle, which the engine has in a made dungeon only.
    // C: dungeon.h Is_stronghold
    #[allow(non_snake_case)]
    pub fn Is_stronghold(&self) -> bool {
        let castle = |d: &Dungeon| d.is_level(self.u_uz(), d.topology.stronghold_level);
        self.made_dungeon().is_some_and(castle)
    }

    /// C `valley_level` as the engine keys a level, for the ways down from the Castle.
    pub(crate) fn valley_level(&self) -> (BranchId, usize) {
        branch_level(self.dungeon.topology.valley_level)
    }

    /// Whether the engine counts the levels of `branch` from its entry upwards, against C's
    /// numbers, which grow downwards in every dungeon and which a made dungeon has.
    pub(crate) fn counts_up(&self, branch: BranchId) -> bool {
        self.made_dungeon().is_none() && nethacked_core::builds_up(branch)
    }

    /// C `builds_up(lev)`: whether the dungeon of `lev` is entered from below.
    // C: dungeon.c builds_up
    pub fn builds_up(&self, lev: DLevel) -> bool {
        match self.made_dungeon() {
            Some(d) => d.builds_up(lev),
            None => nethacked_core::builds_up(branch_level(lev).0),
        }
    }

    /// C `In_hell(lev)`.
    // C: dungeon.c In_hell
    pub fn in_hell(&self, lev: DLevel) -> bool {
        match self.made_dungeon() {
            Some(d) => d.in_hell(lev),
            None => crate::placement::hellish(branch_level(lev).0),
        }
    }

    /// C `Can_rise_up(x, y, &u.uz)` of a made dungeon.
    // C: dungeon.c Can_rise_up
    pub(crate) fn can_rise_up_made(&self) -> bool {
        let (Some(d), uz) = (self.made_dungeon(), self.u_uz()) else {
            return false;
        };
        let top = &d.topology;
        let at = self.hero_coord();
        // can't rise up from inside the top of the Wizard's tower
        let in_top =
            d.is_level(uz, top.wiz1_level) && self.In_W_tower(at.x as i32, at.y as i32, uz);
        if uz.dnum == top.astral_level.dnum || uz.dnum == top.sokoban_dnum || in_top {
            return false;
        }
        // C stairway_find_special_dir(FALSE): a stair to another dungeon that does not go down
        let way = self
            .level
            .stairs
            .iter()
            .find(|s| s.tolev.0 != uz.dnum && s.up);
        uz.dlevel > 1 || (d.def(uz).entry_lev == 1 && d.ledger_no(uz) != 1 && way.is_some())
    }

    /// C `avoid_ceiling(lev)` of the hero's level: the Quest, whose ceilings are not everywhere,
    /// and where there is none.
    // C: dungeon.c avoid_ceiling
    pub fn avoid_ceiling(&self) -> bool {
        self.In_quest(self.u_uz()) || !self.has_ceiling()
    }

    /// C `Inhell`: [`Self::in_hell`] of the hero's level.
    // C: dungeon.h Inhell
    pub(crate) fn inhell(&self) -> bool {
        self.in_hell(self.u_uz())
    }
}

//! What C's dungeon.c knows of the level the hero is on, card H0.

use nethacked_core::is_sanctum_accessible;
use nethacked_types::{BranchId, Coord, Tile};

use crate::dungeon::d_level;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `dunlevs_in_dungeon(lev)`: how many levels the branch `b` has.
    // C: dungeon.c dunlevs_in_dungeon
    pub(crate) fn dunlevs_in_dungeon(&self, b: BranchId) -> usize {
        self.dungeon.dungeons[b as usize].num_dunlevs as usize
    }

    /// C `dunlev(&u.uz)`: the number of the hero's level in its branch.
    // C: dungeon.c dunlev
    pub(crate) fn dunlev(&self) -> usize {
        self.depth
    }

    /// C `Invocation_lev(&u.uz)`: the level above the sanctum.
    // C: dungeon.c Invocation_lev
    pub(crate) fn invocation_lev(&self) -> bool {
        self.dungeon.invocation_lev(self.u_uz())
    }

    /// C `invocation_pos(x, y)`: the place where the hero opens the way to
    /// the sanctum.
    // C: hack.c invocation_pos
    pub(crate) fn invocation_pos(&self, at: Coord) -> bool {
        self.invocation_lev() && self.vibrating_square == Some(at)
    }

    /// C `Can_dig_down(&u.uz)`: no hard floor, and a level below.
    // C: dungeon.c Can_dig_down
    pub(crate) fn can_dig_down(&self) -> bool {
        !self.level.flags.hardfloor && !self.is_botlevel() && !self.invocation_lev()
    }

    /// C `Can_fall_thru(&u.uz)`: [`Self::can_dig_down`], or the castle, whose
    /// trap doors lead to the Valley.
    // C: dungeon.c Can_fall_thru
    pub(crate) fn can_fall_thru(&self) -> bool {
        self.can_dig_down() || self.Is_stronghold()
    }

    /// C `has_ceiling(&u.uz)`.
    // not modelled: Is_earthlevel, the one plane with a ceiling (M6c)
    // C: dungeon.c has_ceiling
    pub(crate) fn has_ceiling(&self) -> bool {
        !self.in_endgame()
    }

    /// C `On_ladder(x, y)`.
    // C: stairs.c On_ladder
    pub(crate) fn on_ladder(&self, at: Coord) -> bool {
        matches!(self.level.get_tile(at), Tile::Ladder { .. })
    }

    /// C `dng_bottom(lev)`: the lowest level of the branch `b` a hole may
    /// lead to. When the hero has not been past the quest's `qlocate_level` no hole leads past
    /// it; before the invocation none leads to the sanctum.
    // C: trap.c dng_bottom
    pub(crate) fn dng_bottom(&self, b: BranchId) -> usize {
        let (d, bottom) = (&self.dungeon, self.dunlevs_in_dungeon(b));
        let lev = d_level((b, bottom));
        let qlocate = d.topology.qlocate_level.dlevel;
        // C dunlev_reached
        if self.In_quest(lev) && d.def(lev).dunlev_ureached < qlocate {
            return qlocate as usize;
        }
        let shut = d.in_hell(lev) && !is_sanctum_accessible(self.ritual_progress);
        bottom - usize::from(shut)
    }

    /// C `hole_destination()`: the level a new hole leads to, three in
    /// four that it is the next one: C's `dst.dnum` and `dst.dlevel`.
    // C: trap.c hole_destination
    pub(crate) fn hole_destination(&mut self) -> (i16, i16) {
        let (bottom, mut dlevel) = (self.dng_bottom(self.current_branch), self.dunlev());
        while dlevel < bottom {
            dlevel += 1;
            if self.rn2(4) != 0 {
                break;
            }
        }
        (self.current_branch as i16, dlevel as i16)
    }

    /// C `clamp_hole_destination(dlev)`: the furthest level the hero should be
    /// able to fall to.
    // C: trap.c clamp_hole_destination
    pub(crate) fn clamp_hole_destination(&self, (branch, dlevel): (BranchId, usize)) -> usize {
        dlevel.min(self.dng_bottom(branch))
    }
}

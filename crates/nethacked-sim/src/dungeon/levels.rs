//! C `dungeon.c`: which level is which. D1's. The `Dungeon` methods are C's, for a made dungeon;
//! the `SimulationWorld` methods answer from the engine's branches while it is empty.

use nethacked_arena::DLevel;
use nethacked_core::branch_entrance_depth;
use nethacked_types::{BranchId, Coord};

use super::{Branch, Dungeon, SLevel};
use crate::shk::on_level;
use crate::world::SimulationWorld;

impl Dungeon {
    /// C `dname_to_dnum(s)`: the number of the dungeon called `s`; there is one.
    // C: dungeon.c dname_to_dnum
    pub fn dname_to_dnum(&self, s: &str) -> i16 {
        let at = self.dungeons.iter().position(|d| d.dname == s);
        match at {
            Some(dnum) => dnum as i16,
            None => panic!("Couldn't resolve dungeon number for name \"{s}\"."),
        }
    }

    /// Where [`Self::find_level`]'s level is in the chain.
    // C: dungeon.c find_level
    pub(super) fn find_level_at(&self, s: &str) -> Option<usize> {
        let mut levels = self.sp_levchn.iter();
        levels.position(|level| level.proto.eq_ignore_ascii_case(s))
    }

    /// C `find_level(s)`: the special level whose file is `s`, in any case.
    // C: dungeon.c find_level
    pub fn find_level(&self, s: &str) -> Option<&SLevel> {
        self.find_level_at(s).map(|at| &self.sp_levchn[at])
    }

    /// C `find_branch(s, (struct proto_dungeon *) 0)`: the ledger numbers of the two ends of the
    /// branch to the dungeon `s`, whose "The " may be left out.
    // C: dungeon.c find_branch
    pub fn find_branch(&self, s: &str) -> Option<(i32, i32)> {
        let called = |br: &&Branch| {
            let dnam = &self.dungeons[br.end2.dnum as usize].dname;
            let short = dnam
                .get(..4)
                .filter(|the| the.eq_ignore_ascii_case("The "))
                .map(|_| &dnam[4..]);
            dnam.eq_ignore_ascii_case(s) || short.is_some_and(|dnam| dnam.eq_ignore_ascii_case(s))
        };
        let br = self.branches.iter().find(called)?;
        // the first end of Fort Ludios's branch is on no level until its portal is made: C reads
        // the ledger of an unused dungeon, whose fields are 0
        let from = match self.dungeons.get(br.end1.dnum as usize) {
            Some(_) => self.ledger_no(br.end1),
            None => br.end1.dlevel.into(),
        };
        Some((from, self.ledger_no(br.end2)))
    }

    /// C `Is_special(lev)`.
    // C: dungeon.c Is_special
    #[allow(non_snake_case)]
    pub fn Is_special(&self, lev: DLevel) -> Option<&SLevel> {
        self.sp_levchn
            .iter()
            .find(|level| on_level(&lev, &level.dlevel))
    }

    /// C `dungeon_branch(s)`: the branch that leads to the dungeon `s`, its second end.
    // C: dungeon.c dungeon_branch
    pub fn dungeon_branch(&self, s: &str) -> &Branch {
        let dnum = self.dname_to_dnum(s);
        let br = self.branches.iter().find(|br| br.end2.dnum == dnum);
        br.unwrap_or_else(|| panic!("dgn_entrance: can't find entrance to {s}"))
    }

    /// C `On_W_tower_level(lev)`.
    // C: dungeon.c On_W_tower_level
    #[allow(non_snake_case)]
    pub fn On_W_tower_level(&self, lev: DLevel) -> bool {
        let top = &self.topology;
        let wiz = [top.wiz1_level, top.wiz2_level, top.wiz3_level];
        wiz.iter().any(|wiz| on_level(&lev, wiz))
    }

    /// C `maxledgerno()`: the ledger number of the last level of the last dungeon.
    // C: dungeon.c maxledgerno
    pub fn maxledgerno(&self) -> i16 {
        let last = self.dungeons.last();
        last.map_or(0, |d| d.ledger_start as i16 + d.num_dunlevs)
    }

    /// C `ledger_to_dnum(ledgerno)`: the dungeon a ledger number is of.
    // C: dungeon.c ledger_to_dnum
    pub fn ledger_to_dnum(&self, ledgerno: i16) -> i16 {
        let ledger = i32::from(ledgerno);
        let holds = |start: i32, num: i16| start < ledger && ledger <= start + i32::from(num);
        let mut dungeons = self.dungeons.iter();
        match dungeons.position(|d| holds(d.ledger_start, d.num_dunlevs)) {
            Some(dnum) => dnum as i16,
            None => panic!("level number out of range [ledger_to_dnum({ledgerno})]"),
        }
    }

    /// C `ledger_to_dlev(ledgerno)`: the number in its dungeon of the level of a ledger number.
    // C: dungeon.c ledger_to_dlev
    pub fn ledger_to_dlev(&self, ledgerno: i16) -> i16 {
        let dungeon = &self.dungeons[self.ledger_to_dnum(ledgerno) as usize];
        ledgerno - dungeon.ledger_start as i16
    }
}

impl SimulationWorld {
    /// Whether `lev` is of the dungeon `of` a made dungeon has, or of the engine's `branch`.
    fn in_dungeon(&self, lev: DLevel, of: impl Fn(&Dungeon) -> i16, branch: BranchId) -> bool {
        lev.dnum == self.made_dungeon().map_or(branch as i16, of)
    }

    /// C `In_V_tower(lev)`: Vlad's Tower.
    // C: dungeon.c In_V_tower
    #[allow(non_snake_case)]
    pub fn In_V_tower(&self, lev: DLevel) -> bool {
        self.in_dungeon(lev, |d| d.topology.tower_dnum, BranchId::VladsTower)
    }

    /// C `In_W_tower(x, y, lev)`: whether the square of `lev`, the level she is on, is inside the
    /// Wizard's Tower, whose bounds the level's regions of arrival leave out.
    // C: dungeon.c In_W_tower
    #[allow(non_snake_case)]
    pub fn In_W_tower(&self, x: i32, y: i32, lev: DLevel) -> bool {
        if !self.On_W_tower_level(lev) {
            return false;
        }
        // none: C's impossible, "No boundary for Wizard's Tower?"
        let tower = self.level.dndest.and_then(|dest| dest.exclude);
        tower.is_some_and(|tower| {
            let within = |lo: usize, at: i32, hi: usize| (lo as i32..=hi as i32).contains(&at);
            within(tower.x1, x, tower.x2) && within(tower.y1, y, tower.y2)
        })
    }

    /// C `In_W_tower(c.x, c.y, &u.uz)`.
    pub(crate) fn in_w_tower_at(&self, c: Coord) -> bool {
        self.In_W_tower(c.x as i32, c.y as i32, self.u_uz())
    }

    /// C `In_mines(lev)`.
    // C: dungeon.c In_mines
    #[allow(non_snake_case)]
    pub fn In_mines(&self, lev: DLevel) -> bool {
        self.in_dungeon(lev, |d| d.topology.mines_dnum, BranchId::GnomishMines)
    }

    /// C `In_quest(lev)`.
    // C: dungeon.c In_quest
    #[allow(non_snake_case)]
    pub fn In_quest(&self, lev: DLevel) -> bool {
        self.in_dungeon(lev, |d| d.topology.quest_dnum, BranchId::Quest)
    }

    /// C `On_W_tower_level(lev)`: one of the three levels of the Wizard's Tower.
    // C: dungeon.c On_W_tower_level
    #[allow(non_snake_case)]
    pub fn On_W_tower_level(&self, lev: DLevel) -> bool {
        match self.made_dungeon() {
            Some(d) => d.On_W_tower_level(lev),
            None => lev.dnum == BranchId::WizardsTower as i16,
        }
    }

    /// C `Is_special(lev)`; none before the dungeon is made.
    // C: dungeon.c Is_special
    #[allow(non_snake_case)]
    pub fn Is_special(&self, lev: DLevel) -> Option<&SLevel> {
        self.dungeon.Is_special(lev)
    }

    /// C `find_level(s)`; none before the dungeon is made.
    // C: dungeon.c find_level
    pub fn find_level(&self, s: &str) -> Option<&SLevel> {
        self.dungeon.find_level(s)
    }

    /// C `dungeon_branch(s)`; none before the dungeon is made.
    // C: dungeon.c dungeon_branch
    pub fn dungeon_branch(&self, s: &str) -> Option<&Branch> {
        self.made_dungeon().map(|d| d.dungeon_branch(s))
    }

    /// C `at_dgn_entrance(s)`: whether the hero's level has the entrance of the dungeon `s`.
    // C: dungeon.c at_dgn_entrance
    pub fn at_dgn_entrance(&self, s: &str) -> bool {
        match self.dungeon_branch(s) {
            Some(br) => on_level(&self.u_uz(), &br.end1),
            // the one way in that the engine's own levels have and C asks of
            None => {
                s == "The Quest"
                    && self.current_branch == BranchId::DungeonsOfDoom
                    && self.depth == branch_entrance_depth(BranchId::Quest)
            }
        }
    }

    /// C `maxledgerno()`; 0 before the dungeon is made.
    // C: dungeon.c maxledgerno
    pub fn maxledgerno(&self) -> i16 {
        self.dungeon.maxledgerno()
    }

    /// C `ledger_to_dnum(ledgerno)`, of a made dungeon.
    // C: dungeon.c ledger_to_dnum
    pub fn ledger_to_dnum(&self, ledgerno: i16) -> i16 {
        self.dungeon.ledger_to_dnum(ledgerno)
    }

    /// C `ledger_to_dlev(ledgerno)`, of a made dungeon.
    // C: dungeon.c ledger_to_dlev
    pub fn ledger_to_dlev(&self, ledgerno: i16) -> i16 {
        self.dungeon.ledger_to_dlev(ledgerno)
    }

    /// C `single_level_branch(lev)`: C asks for Fort Ludios alone.
    // C: dungeon.c single_level_branch
    pub fn single_level_branch(&self, lev: DLevel) -> bool {
        match self.made_dungeon() {
            Some(d) => on_level(&lev, &d.topology.knox_level),
            None => lev.dnum == BranchId::FortLudios as i16,
        }
    }
}

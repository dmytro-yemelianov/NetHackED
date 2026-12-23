//! What a pick or an axe digs into, and what fills a hole (dig.c), card D1.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::DigTarget;
use nethacked_types::{Coord, Skill, Tile, TrapType, COLNO, ROWNO};

use crate::mtravel::is_pit;
use crate::occupation::Occupation;
use crate::sight::UTrapType;
use crate::world::SimulationWorld;

/// C `enum dig_types` (hack.h:319).
pub(crate) const DIGTYP_UNDIGGABLE: i32 = 0;
pub(crate) const DIGTYP_ROCK: i32 = 1;
pub(crate) const DIGTYP_STATUE: i32 = 2;
pub(crate) const DIGTYP_BOULDER: i32 = 3;
pub(crate) const DIGTYP_DOOR: i32 = 4;
pub(crate) const DIGTYP_TREE: i32 = 5;

/// The target a `DIGTYP_` number names; `None` for `DIGTYP_UNDIGGABLE`.
pub(super) fn dig_target(typ: i32) -> Option<DigTarget> {
    match typ {
        DIGTYP_ROCK => Some(DigTarget::Rock),
        DIGTYP_STATUE => Some(DigTarget::Statue),
        DIGTYP_BOULDER => Some(DigTarget::Boulder),
        DIGTYP_DOOR => Some(DigTarget::Door),
        DIGTYP_TREE => Some(DigTarget::Tree),
        _ => None,
    }
}

impl SimulationWorld {
    /// C `is_pick(obj)`.
    // C: obj.h is_pick
    pub(crate) fn is_pick(&self, obj: ItemId) -> bool {
        self.is_tool_of(obj, Skill::PickAxe)
    }

    /// C `is_axe(obj)`.
    // C: obj.h is_axe
    pub(crate) fn is_axe(&self, obj: ItemId) -> bool {
        self.is_tool_of(obj, Skill::Axe)
    }

    /// The hero is held in a pit (C `u.utrap && u.utraptype == TT_PIT`).
    pub(super) fn held_in_pit(&self) -> bool {
        self.plight.utrap > 0 && self.plight.utraptype == UTrapType::Pit
    }

    /// C `pick_can_reach(pick, x, y)`: the pick reaches the statue or the
    /// boulder at `at`.
    // C: dig.c pick_can_reach
    fn pick_can_reach(&self, pick: ItemId, at: Coord) -> bool {
        // tseen: pit only affects item positioning when it is known
        let trap = self.level.traps.get(&at);
        let target_in_pit = trap.is_some_and(|t| is_pit(t.trap_type) && t.tseen);
        // if hero is in a pit, pick can only reach if the statue is too and
        // the two pits are conjoined or the statue isn't and pick is
        // two-handed; this applies to an adjacent boulder too
        if self.held_in_pit() {
            if target_in_pit {
                return self.conjoined_pits(at, self.hero_coord(), false);
            }
            return self.bimanual(Some(pick));
        }
        // when hero isn't in a pit, a mattock or flying hero w/ pick can
        // reach whether or not the statue is in a pit; a one-handed pick-axe
        // can reach if statue isn't in a pit
        self.bimanual(Some(pick)) || self.flying() || !target_in_pit
    }

    /// C `dig_typ(otmp, x, y)`: what digging into `at` with `obj` digs into,
    /// a `DIGTYP_` number.
    // C: dig.c dig_typ
    pub(crate) fn dig_typ(&self, obj: ItemId, at: Coord) -> i32 {
        let (pick, axe) = (self.is_pick(obj), self.is_axe(obj));
        if !pick && !axe {
            return DIGTYP_UNDIGGABLE;
        }
        let tile = self.level.get_tile(at);
        let tree = matches!(tile, Tile::Tree { .. });
        if axe {
            return match tile {
                t if t.is_closed_door() => DIGTYP_DOOR,
                _ if tree => DIGTYP_TREE, // axe vs tree
                _ => DIGTYP_UNDIGGABLE,
            };
        }
        let arboreal = self.level.flags.arboreal;
        if self.sobj_at(K::STATUE, at) && self.pick_can_reach(obj, at) {
            DIGTYP_STATUE
        } else if self.sobj_at(K::BOULDER, at) && self.pick_can_reach(obj, at) {
            DIGTYP_BOULDER
        } else if tile.is_closed_door() {
            DIGTYP_DOOR
        } else if tree {
            DIGTYP_UNDIGGABLE // pick vs tree
        } else if tile.is_obstructed() && (!arboreal || tile.is_wall()) {
            DIGTYP_ROCK
        } else {
            DIGTYP_UNDIGGABLE
        }
    }

    /// C `is_digging()`: C compares `go.occupation` with its function `dig`,
    /// the engine's occupation has a name.
    // C: dig.c is_digging
    // C: dig.c dig
    pub(crate) fn is_digging(&self) -> bool {
        matches!(self.moveloop.occupation, Some(Occupation::Digging { .. }))
    }

    /// C `holetime()`: when will the hole be finished? A very rough
    /// indication used by the shopkeeper; -1 when none is dug in a shop.
    // C: dig.c holetime
    // `occupation != dig`: is_digging
    pub(crate) fn holetime(&self) -> i32 {
        if !self.is_digging() || self.hero_rooms.ushops[0] == 0 {
            return -1;
        }
        (250 - self.carry.digging.effort) / 20
    }

    /// C `fillholetyp(x, y, fill_if_any)`: the type of the liquid to fill a
    /// hole with, or ROOM if no liquid is nearby.
    // C: dig.c fillholetyp
    pub(crate) fn fillholetyp(&mut self, at: Coord, fill_if_any: bool) -> i32 {
        let (mut pool_cnt, mut moat_cnt, mut lava_cnt) = (0, 0, 0);
        for x in at.x.saturating_sub(1).max(1)..=(at.x + 1).min(COLNO - 1) {
            for y in at.y.saturating_sub(1)..=(at.y + 1).min(ROWNO - 1) {
                let c = Coord::new_unchecked(x, y);
                let tile = self.level.get_tile(c);
                // moats are pools but not vice-versa
                if self.is_moat(c) {
                    moat_cnt += 1;
                } else if tile.is_pool() {
                    pool_cnt += 1;
                } else if tile.is_lava() {
                    lava_cnt += 1;
                }
            }
        }
        if !fill_if_any {
            pool_cnt /= 3; // not as much liquid as the others
        }
        let tile = if (lava_cnt > moat_cnt + pool_cnt && self.rn2(lava_cnt + 1) != 0)
            || (lava_cnt > 0 && fill_if_any)
        {
            Tile::Lava
        } else if moat_cnt > 0 && (self.rn2(moat_cnt + 1) != 0 || fill_if_any) {
            Tile::Moat
        } else if pool_cnt > 0 && (self.rn2(pool_cnt + 1) != 0 || fill_if_any) {
            Tile::Pool
        } else {
            Tile::Room
        };
        tile.typ().into()
    }

    /// The trap at `at` is a hole or a trap door.
    pub(super) fn trap_is(&self, at: Coord, typ: TrapType) -> bool {
        self.trap_at(at) == Some(typ)
    }
}

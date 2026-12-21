//! The squares a hero who walks, runs or travels steps onto (card R1): C hack.c
//! `avoid_moving_on_trap`, `avoid_moving_on_liquid`, `could_move_onto_boulder`,
//! `crawl_destination` and `maybe_smudge_engr`.

use nethacked_data::mondata::{throws_rocks, verysmall};
use nethacked_data::ItemKindId as K;
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::flags::nodiag;
use crate::throw::zap_pos;
use crate::world::SimulationWorld;

/// C `WT_SQUEEZABLE_INV` (weight.h:24): the most a hero who squeezes onto a boulder carries.
const WT_SQUEEZABLE_INV: i64 = 850;

impl SimulationWorld {
    /// A trap the hero has seen at `at` (C `t_at(x, y)->tseen`; the engine has no vibrating
    /// square) stops a runner.
    // not modelled: "You stop in front of %s." of the option `mention_walls` (M8)
    // C: hack.c avoid_moving_on_trap
    pub(crate) fn avoid_moving_on_trap(&self, at: Coord, _msg: bool) -> bool {
        self.trap_seen_at(at)
    }

    /// Water or lava at `at` that the hero has seen stops a runner, unless she steps from
    /// the like (C `levl[x][y].typ` the same), or shift-runs or travels onto all but lava
    /// she would fall in, and knows she will not fall in (she levitates or flies, or wears
    /// water walking boots she knows).
    // not modelled: the walls of water and lava (M6); "You stop at the edge of the %s." of
    // the option `mention_walls` (M8)
    // C: hack.c avoid_moving_on_liquid
    pub(crate) fn avoid_moving_on_liquid(&self, at: Coord, _msg: bool) -> bool {
        let in_air = self.levitation() || self.flying();
        let (here, there) = (
            self.level.get_tile(self.hero_coord()),
            self.level.get_tile(at),
        );
        let (run, travel) = (self.move_ctx.run, self.move_ctx.travel);
        let no_edge = here == there || (run < 2 && (!there.is_lava() || in_air)) || travel;
        let safe = in_air || self.known_lwalking() || (there.is_pool() && self.known_wwalking());
        if no_edge && safe {
            return false;
        }
        // C `levl[x][y].seenv`: the hero remembers the square
        (there.is_pool() || there.is_lava()) && self.level.memory.contains_key(&at)
    }

    /// C `Known_wwalking`: the hero wears water walking boots and knows them.
    // not modelled: a steed (M7)
    // C: hack.c Known_wwalking
    pub(crate) fn known_wwalking(&self) -> bool {
        let boots = self.worn.uarmf;
        boots.is_some_and(|b| {
            self.otyp(b) == Some(K::WATER_WALKING_BOOTS)
                && self.obj_idx(b).is_some_and(|i| self.oc_name_known_at(i))
        })
    }

    /// C `Known_lwalking`: known water walking boots, fire resistance, and boots known to
    /// be fireproof.
    // C: hack.c Known_lwalking
    pub(crate) fn known_lwalking(&self) -> bool {
        let proof = |b| {
            self.arena
                .items
                .get(b)
                .is_some_and(|i| i.proofed && i.obj.rknown)
        };
        self.known_wwalking() && self.fire_resistance() && self.worn.uarmf.is_some_and(proof)
    }

    /// Whether the hero may step onto the boulder at `at` without pushing it: one who
    /// passes walls; a giant, unless the step is a diagonal squeeze; a tiny form; one who
    /// carries next to nothing. C reads the step from `u.dx`, `u.dy`: here it is from the
    /// hero to `at`, which is C's for her step and differs for travel's search only for a
    /// giant.
    // not modelled: a steed (M7)
    // C: hack.c could_move_onto_boulder
    pub fn could_move_onto_boulder(&self, at: Coord) -> bool {
        if self.passes_walls() {
            return true;
        }
        let Some(you) = self.youmonst_data() else {
            return false;
        };
        let hero = self.hero_coord();
        if throws_rocks(you) {
            let diagonal = at.x != hero.x && at.y != hero.y;
            let rock = |x, y| !zap_pos(self.level.get_tile(Coord::new_unchecked(x, y)));
            return !diagonal || !(rock(hero.x, at.y) && rock(at.x, hero.y));
        }
        if verysmall(you) {
            return true;
        }
        // C squeezeablylightinvent()
        self.invent().is_empty() || self.inv_weight() <= -WT_SQUEEZABLE_INV
    }

    /// Whether travel may take the single step to `at` next to the hero: a good place for
    /// her (C `goodpos`), straight; diagonally not for a grid bug, not into an intact or
    /// blocked doorway, and not through a gap too narrow for her.
    // not modelled: `goodpos` asks the hero's form as a monster's (V1)
    // C: hack.c crawl_destination
    pub fn crawl_destination(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let you = self.youmonst_data().cloned();
        // C's `goodpos` for `&youmonst` takes her own square
        if !self.goodpos(at, you.as_ref(), MmFlags::GP_ALLOW_U) {
            return false;
        }
        let hero = self.hero_coord();
        if at.x == hero.x || at.y == hero.y {
            return true;
        }
        if you.as_ref().is_some_and(nodiag) {
            return false;
        }
        if self.passes_walls() {
            return true;
        }
        if matches!(self.level.get_tile(at), Tile::Door { .. })
            && (!self.doorless_door(at) || self.block_door(at, events))
        {
            return false;
        }
        let Some(you) = you else { return true };
        let (c1, c2) = (
            Coord::new_unchecked(hero.x, at.y),
            Coord::new_unchecked(at.x, hero.y),
        );
        !(self.bad_rock(&you, c1)
            && self.bad_rock(&you, c2)
            && self.hero_cant_squeeze_thru(&you, false))
    }

    /// After a step the hero began (C `domove_succeeded`): the engravings she left and
    /// came to wear, when she can reach the floor (C `wipe_engr_at(x, y, rnd(5), FALSE)`).
    // not modelled: a headstone's engraving, which does not wear (graves, M6)
    // C: hack.c maybe_smudge_engr
    pub(crate) fn maybe_smudge_engr(&mut self, (x1, x2): (Coord, Coord)) -> Vec<GameEvent> {
        let mut events = Vec::new();
        if self.can_reach_floor() {
            if self.level.engravings.contains_key(&x1) {
                let cnt = self.rnd(5);
                events.extend(self.wipe_engr_at(x1, cnt, false));
            }
            if x2 != x1 && self.level.engravings.contains_key(&x2) {
                let cnt = self.rnd(5);
                events.extend(self.wipe_engr_at(x2, cnt, false));
            }
        }
        events
    }
}

//! Detecting traps (C `detect.c` `trap_detect`, `display_trap_map`), and the
//! doors and boxes that the map marks as trapped.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::symbols::cmap::{S_arrow_trap, S_trapped_chest, S_trapped_door};
use nethacked_data::ItemKindId as K;
use nethacked_dungeon::Posed;
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::{BrowseGoal, Messages};
use nethacked_types::{Coord, DoorState, Tile};

use super::gold::Detected;
use super::{TER_DETECT, TER_MON, TER_OBJ, TER_TRP};
use crate::events::GameEvent;
use crate::identify::is_box;
use crate::question::BrowseView;
use crate::trap::parts::Part;
use crate::uhitm::Shown;
use crate::world::{say, SimulationWorld};

/// C `ttyp` of the map symbol of a trap (`trap_to_defsym` the other way).
pub(crate) const fn ttyp_of(sym: usize) -> usize {
    sym - S_arrow_trap + 1
}

/// C `TRAPPED_DOOR` and `TRAPPED_CHEST` (trap.h).
const TRAPPED_DOOR: usize = ttyp_of(S_trapped_door);
const TRAPPED_CHEST: usize = ttyp_of(S_trapped_chest);

impl SimulationWorld {
    /// The symbol of the trap that the map shows at `at`, a trapped door's and
    /// chest's too.
    // C: part of display.h glyph_is_trap
    pub(crate) fn shown_trap_sym(&self, at: Coord) -> Option<usize> {
        if at == self.hero_coord() && self.canspotself() {
            return None;
        }
        if self.cansee(at) && self.shown_region(at).is_some() {
            return None;
        }
        match self.glyph_at(at) {
            Shown::Cmap(sym) => Some(sym),
            Shown::Posed(Posed::Furniture(sym)) => Some(sym as usize),
            _ => None,
        }
        .filter(|sym| (S_arrow_trap..=S_trapped_chest).contains(sym))
    }

    /// Whether the map shows the mark of a trapped door or box at `at`, which
    /// is no trap of the level.
    // C: trap.h TRAPPED_DOOR, TRAPPED_CHEST
    pub fn marks_a_trapped_place(&self, at: Coord) -> bool {
        self.shown_trap_sym(at).is_some() && self.remembered_pose(at).is_some()
    }

    /// Whether the trap `ttyp` that the map shows at `at` is a box's.
    // C: detect.c trapped_chest_at
    pub(crate) fn trapped_chest_at(&mut self, ttyp: usize, at: Coord) -> bool {
        if self.shown_trap_sym(at).is_none() {
            return false;
        }
        if ttyp != TRAPPED_CHEST || (self.hallucination() && self.rn2(20) != 0) {
            return false;
        }
        let floor = self.arena.items_at_floor(at);
        let boxed = |id: &ItemId| matches!(self.otyp(*id), Some(K::CHEST | K::LARGE_BOX));
        if floor.iter().any(boxed) {
            return true;
        }
        let trapped = |list: Vec<ItemId>| {
            list.into_iter()
                .any(|id| self.otyp(id).is_some_and(is_box) && self.arena.items[id].trapped)
        };
        let carried = |mon: Option<ActorId>| mon.is_some_and(|m| trapped(self.minvent(m)));
        if at == self.hero_coord() && (trapped(self.invent()) || carried(self.usteed())) {
            return true;
        }
        carried(self.m_at(at).filter(|m| *m != self.player_id))
    }

    /// Whether the trap `ttyp` that the map shows at `at` is a door's.
    // C: detect.c trapped_door_at
    pub(crate) fn trapped_door_at(&mut self, ttyp: usize, at: Coord) -> bool {
        if self.shown_trap_sym(at).is_none() {
            return false;
        }
        if ttyp != TRAPPED_DOOR || (self.hallucination() && self.rn2(20) != 0) {
            return false;
        }
        let Tile::Door { state, .. } = *self.level.get_tile(at) else {
            return false;
        };
        let opened = matches!(
            state,
            DoorState::Broken | DoorState::Open // D_NODOOR is no bit
        );
        !(opened && self.trapped_chest_at(ttyp, at))
    }

    /// The doors with a trap; a secret door has none.
    // C: part of detect.c trap_detect
    fn trapped_doors(&self) -> Vec<Coord> {
        let trapped =
            |at: &Coord| matches!(self.level.get_tile(*at), Tile::Door { trapped: true, .. });
        self.level.doors.iter().copied().filter(trapped).collect()
    }

    /// `detect_obj_traps` of the chains on the map: the lists of objects with
    /// their squares, in C's order for `trap_detect` or `display_trap_map`.
    // C: part of detect.c trap_detect, display_trap_map
    fn object_chains(&self, buried_first: bool) -> Vec<Vec<(ItemId, Coord)>> {
        let mut chains = vec![self.floor_objects(), self.buriedobjlist()];
        if buried_first {
            chains.reverse();
        }
        for (mon, at) in self.detectable_monsters() {
            let pack = self.minvent(mon).into_iter();
            chains.push(pack.map(|obj| (obj, at)).collect());
        }
        chains
    }

    /// The trapped boxes of the pack, last of C's chains.
    // C: part of detect.c trap_detect, display_trap_map
    fn trapped_in_pack(&mut self, show_them: bool, cursed_src: bool) -> bool {
        let (here, pack) = (self.hero_coord(), self.invent());
        self.detect_obj_traps(&pack, here, show_them, cursed_src, false) != 0
    }

    /// `Some(true)`: there is a trap away from the hero, C looks no further;
    /// `Some(false)`: only at her square; `None`: nowhere.
    // C: part of detect.c trap_detect
    fn where_are_traps(&mut self) -> Option<bool> {
        let here = self.hero_coord();
        // floor/ceiling traps
        let mut found = !self.level.traps.is_empty();
        if self.level.traps.keys().any(|at| *at != here) {
            return Some(true);
        }
        // chest traps (might be buried or carried)
        for chain in self.object_chains(false) {
            let mut there = false;
            for (obj, at) in chain {
                if self.detect_obj_traps(&[obj], at, false, false, false) != 0 {
                    there |= at != here;
                    found = true;
                }
            }
            if there {
                return Some(true);
            }
        }
        found |= self.trapped_in_pack(false, false);
        // door traps
        let doors = self.trapped_doors();
        found |= !doors.is_empty();
        match doors.iter().any(|at| *at != here) {
            true => Some(true),
            false => found.then_some(false),
        }
    }

    /// Looks for traps; `cursed_src` shows gold in their place.
    // C: detect.c trap_detect
    pub(super) fn trap_detect(
        &mut self,
        cursed_src: bool,
        events: &mut Vec<GameEvent>,
    ) -> Detected {
        let toe = self.body_part(self.player_id, Part::Toe);
        let toes = makeplural(toe);
        match self.where_are_traps() {
            Some(true) => self.display_trap_map(cursed_src, events),
            // only under me - no separate display required
            Some(false) => say(events, &Messages::toes_itch(&toes, false, self.locale)),
            None => return Detected::Nothing(Messages::toes_itch(&toes, true, self.locale)),
        }
        Detected::Something { known: false }
    }

    /// The map shows the trapped boxes, over them the traps and the doors.
    // C: detect.c display_trap_map
    fn display_trap_map(&mut self, cursed_src: bool, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let _ = self.unconstrain_map();
        let mut shown = false;
        for (obj, at) in self.object_chains(true).into_iter().flatten() {
            let num = self.detect_obj_traps(&[obj], at, true, cursed_src, false);
            shown |= at == here && num != 0;
        }
        shown |= self.trapped_in_pack(true, cursed_src);
        let ftrap: Vec<Coord> = self.level.traps.keys().copied().collect();
        for at in ftrap {
            self.sense_trap(at, None, cursed_src);
            shown |= at == here;
        }
        for at in self.trapped_doors() {
            self.sense_trap(at, Some(S_trapped_door), cursed_src);
            shown |= at == here;
        }
        let feel = self.you_feel();
        say(events, &Messages::feel_traps(feel, cursed_src, self.locale));
        let (layer, goal) = match cursed_src {
            true => (TER_OBJ, BrowseGoal::Gold),
            false => (TER_TRP, BrowseGoal::Trap),
        };
        let hero = if shown { 0 } else { TER_MON };
        let view = BrowseView {
            ter_typ: TER_DETECT | layer | hero,
            ..BrowseView::default()
        };
        self.browse_map(view, goal.text(self.locale));
        self.map_redisplay();
    }
}

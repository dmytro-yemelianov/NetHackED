//! The world a replay starts from: the hero of the trace at the place of its level, with the
//! dungeon of the trace's `level dgn` block where `init_dungeons` would have made it.

use nethacked_arena::DLevel;
use nethacked_data::ItemKindId;
use nethacked_types::BranchId;

use super::super::{Loader, StateLine, TraceEvent};
use super::trace::{LevelTrace, Mark};
use crate::world::SimulationWorld;

/// The lines of a mark's block with this tag and first word.
pub(super) fn lines<'a>(mark: &'a Mark, tag: &'a str, word: &'a str) -> Vec<StateLine> {
    let parsed = mark.block.iter().filter_map(move |e| match e {
        TraceEvent::State { tag: t, text } if t == tag => Some(text),
        _ => None,
    });
    parsed
        .filter(|text| word.is_empty() || text.split(' ').next() == Some(word))
        .map(|text| StateLine::parse(tag, text).unwrap_or_else(|m| panic!("{tag} {text}: {m}")))
        .collect()
}

/// The level's `d_level`: `dnum` and `dlevel` of its block's `level begin`.
pub(super) fn place_of(mark: &Mark) -> DLevel {
    let begin = lines(mark, "level", "begin");
    let begin = begin.first().expect("the block has no level begin");
    DLevel {
        dnum: begin.int("dnum") as i16,
        dlevel: begin.int("dlevel") as i16,
    }
}

impl LevelTrace {
    /// `objects[WAN_NOTHING].oc_dir`, which C's game drew (o_init.c:234) and no line of a
    /// trace holds, told by a new wand's charges: 11 or more is `NODIR` (mkobj.c:1123).
    fn wand_of_nothing_is_nodir(&self, mark: &Mark) -> bool {
        let (w, _) = self.c_world(mark);
        let nothing = Some(ItemKindId::WAN_NOTHING);
        let mut items = w.arena.items.values();
        items.any(|item| w.otyp_of(item) == nothing && item.enchantment >= 11)
    }

    /// The world before the level of `mark`'s block is made: no monster, object or room,
    /// the hero of the header and of the block's `hero` line, C's object looks and the
    /// trace's dungeon. `ident` is the next object number.
    pub(super) fn start_world(&self, mark: &Mark, ident: u32) -> SimulationWorld {
        let mut loader = Loader::new(&self.head);
        for line in lines(mark, "hero", "") {
            loader.apply(&line);
        }
        for line in lines(mark, "level", "looks") {
            loader.apply(&line);
        }
        let mut w = loader.world;
        let place = place_of(mark);
        w.current_branch = BranchId::ALL[place.dnum as usize];
        w.depth = place.dlevel as usize;
        if let Some(game) = self.dungeons.first() {
            w.dungeon = game.dungeon();
        }
        w.level_reached(); // C goto_level, before mklev
                           // C loaded the dungeon's themes before the level: the engine draws no shuffle
        if let Some(d) = w.dungeon.dungeons.get_mut(place.dnum as usize) {
            d.themes_align = mark.align.clone();
        }
        w.ident = ident;
        let nodir = self.wand_of_nothing_is_nodir(mark);
        w.set_wan_nothing_dir(if nodir { 1 } else { 2 });
        w
    }
}

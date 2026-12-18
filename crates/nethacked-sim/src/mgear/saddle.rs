//! Saddling a monster (C steed.c).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{amorphous, humanoid, is_whirly, noncorporeal, unsolid};
use nethacked_data::monsters::MonsterSize;
use nethacked_data::{ItemKindId as K, WornMask};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// C `can_saddle(mtmp)`: whether the monster can wear a saddle.
    // C: steed.c can_saddle
    pub fn can_saddle(&self, mon: ActorId) -> bool {
        let Some(ptr) = self.ruleset.monster_for_actor(&self.arena.actors[mon]) else {
            return false;
        };
        // C steeds[]: S_QUADRUPED, S_UNICORN, S_ANGEL, S_CENTAUR, S_DRAGON, S_JABBERWOCK
        let steed = matches!(ptr.glyph, 'q' | 'u' | 'A' | 'C' | 'D' | 'J');
        steed
            && ptr.size >= MonsterSize::Medium
            && (!humanoid(ptr) || ptr.glyph == 'C')
            && !amorphous(ptr)
            && !noncorporeal(ptr)
            && !is_whirly(ptr)
            && !unsolid(ptr)
    }

    /// C `put_saddle_on_mon(saddle, mtmp)`: the monster wears `saddle`, or a
    /// new one for `None`. Nothing happens to one that cannot, or has one.
    // C: steed.c put_saddle_on_mon
    pub fn put_saddle_on_mon(
        &mut self,
        saddle: Option<ItemId>,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.can_saddle(mon) || self.which_armor(mon, WornMask::W_SADDLE).is_some() {
            // C: impossible("put_saddle_on_mon: saddle obj could get orphaned")
            debug_assert!(saddle.is_none(), "put_saddle_on_mon: an orphaned saddle");
            return;
        }
        let saddle = saddle.unwrap_or_else(|| {
            let saddle = self.mksobj(K::SADDLE, true, false);
            self.fully_identify_obj(saddle);
            // mpickobj can later override identification if out-of-view
            saddle
        });
        let merged = self.mpickobj(mon, saddle, events);
        debug_assert!(!merged, "merged saddle?");
        self.arena.actors[mon].mon.misc_worn_check |= WornMask::W_SADDLE.bits();
        // C: saddle->leashmon = mtmp->m_id; not modelled: leashmon, which only
        // a leash reads (M7)
        self.arena.items[saddle].obj.owornmask = WornMask::W_SADDLE.bits();
        self.update_mon_extrinsics(mon, saddle, true, false, events);
    }
}

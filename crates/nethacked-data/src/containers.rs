//! A generated corpse with its timer recipe (the payload `corpses.rs` builds).
//! Simulation callbacks stay separate.
use nethacked_arena::{EntityArena, ItemId, ItemLocation, ItemRecord};

/// Context read by mkbox_cnts; callers supply their actual generation context.
#[derive(Debug, Clone, Copy)]
pub struct ContainerContext {
    pub hero_level: u32,
    pub level_difficulty: u32,
    pub moves: u64,
    pub in_mklev: bool,
}

/// Base/stack weights stay on each record; the arena computes contained weight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedItem {
    pub item: ItemRecord,
    pub contents: Vec<GeneratedItem>,
    /// Final sampled recipe, retained for inspection. A nonempty operation
    /// stream below is the attachment authority, including cancelled samples.
    pub corpse_timeout: Option<crate::corpses::CorpseTimeoutRecipe>,
    /// Ordered construction instructions. For nonempty streams, the final
    /// recipe above is observational only and must not be installed twice.
    pub corpse_timer_operations: Vec<crate::corpses::CorpseTimerOperation>,
}
impl GeneratedItem {
    /// Attach records to an arena only, with no additional random draws.
    /// Simulation callers must use `SimulationWorld::attach_generated_item`
    /// instead so transient recipes reach the persisted timer owner.
    pub fn attach(mut self, arena: &mut EntityArena, location: ItemLocation) -> ItemId {
        self.item.location = location;
        let id = arena.spawn_item(self.item);
        for child in self.contents {
            child.attach(arena, ItemLocation::InContainer(id));
        }
        id
    }
}

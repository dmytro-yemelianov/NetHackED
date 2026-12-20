//! What a zap of the wand port leaves its caller: its lines, the wand
//! that survived it, a cursed wand's backfire or a refusal.

use crate::GameEvent;
use nethacked_arena::ItemId;

#[derive(Debug)]
pub struct WandOutcome {
    pub events: Vec<GameEvent>,
    pub survivor: Option<ItemId>,
    /// The cursed wand blew up (zap.c:2647): the caller owns the remaining
    /// backfire body (text, damage, retirement, exercise, time). `survivor`
    /// is `None` and no time was spent.
    pub backfire: Option<Backfire>,
    /// The Rust-only backfire preflight refused the zap before any charge,
    /// draw or time; the refusal line is already in `events`.
    pub refusal: Option<WandRefusal>,
}

/// A successful cursed backfire roll after a successful charge. The caller
/// must compose the rest of C `backfire()` (zap.c:2604-2614, 2649-2652).
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backfire {
    /// The exploding wand's generation-checked identity.
    pub wand: ItemId,
    /// The charge after the successful zap (C `otmp->spe` at zap.c:2611).
    pub post_charge: i8,
}

/// Rust-only typed refusal of a zap (C has no such refusal).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WandRefusal {
    /// The backfire-eligible wand could not be retired consistently.
    BackfireRetirement(crate::billing::BillError),
}

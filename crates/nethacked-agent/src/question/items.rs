//! The questions C reads with `getobj` and what each may take: the tool for
//! a squeaky board, what to charge, write on, grease, rub or open.

use nethacked_arena::ItemId;
use nethacked_sim::question::{ItemsAsk, MagicAsk, MagicQuestion, PendingQuestion, UntrapStage};
use nethacked_sim::SimulationWorld;

use super::fit_of;
use crate::getobj::{carried_ids, Fit, ItemQuery};
use crate::session::AgentSession;

/// What quiets a squeaky board.
const UNSQUEAK: ItemQuery = ItemQuery {
    verb: "untrap with",
    fit: unsqueak_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// The scroll of charging's getobj.
// C: read.c seffect_charging
const CHARGE: ItemQuery = ItemQuery {
    verb: "charge",
    fit: charge_ok,
    gold: Fit::ExcludeSelectable,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: true,
};

/// The paper of the magic marker's getobj.
// C: write.c dowrite
const WRITE_ON: ItemQuery = ItemQuery {
    verb: "write on",
    fit: write_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// The armor the blessed scroll of destroy armor lets her choose.
// C: read.c seffect_destroy_armor
const DESTROY: ItemQuery = ItemQuery {
    verb: "destroy",
    fit: armor_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// What the can greases; `-` is her fingers.
// C: apply.c use_grease
const GREASE: ItemQuery = ItemQuery {
    verb: "grease",
    fit: grease_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Suggest,
    allow_count: false,
};

/// What the royal jelly is rubbed on: an egg.
// C: apply.c use_royal_jelly
const RUB_JELLY: ItemQuery = ItemQuery {
    verb: "rub the royal jelly on",
    fit: jelly_ok,
    gold: Fit::Exclude,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

/// What is rubbed on one gray stone.
// C: apply.c use_stone
const RUB_ON: ItemQuery = ItemQuery {
    verb: "rub on the stone",
    fit: crate::filters::any_obj_ok,
    gold: Fit::Suggest,
    prompt_always: true,
    hands: Fit::Exclude,
    allow_count: false,
};

const RUB_ON_STACK: ItemQuery = ItemQuery {
    verb: "rub on the stones",
    ..RUB_ON
};

/// The same of a touchstone she knows.
const RUB_ON_TOUCHSTONE: ItemQuery = ItemQuery {
    fit: touchstone_ok,
    ..RUB_ON
};

const RUB_ON_TOUCHSTONES: ItemQuery = ItemQuery {
    fit: touchstone_ok,
    ..RUB_ON_STACK
};

fn grease_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.grease_ok(id)))
}

fn jelly_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.jelly_ok(id)))
}

fn touchstone_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.touchstone_ok(id)))
}

/// What the stone `id` asks for.
fn stone_query(w: &SimulationWorld, id: ItemId) -> &'static ItemQuery<'static> {
    let one = w.arena.items.get(id).is_none_or(|i| i.quantity == 1);
    match (w.rubs_on_touchstone(id), one) {
        (true, true) => &RUB_ON_TOUCHSTONE,
        (true, false) => &RUB_ON_TOUCHSTONES,
        (false, true) => &RUB_ON,
        (false, false) => &RUB_ON_STACK,
    }
}

/// What lies here refused, the pack's corpses.
// C: eat.c floorfood
const TIN_PICK: ItemQuery = ItemQuery {
    verb: "tin",
    fit: tin_ok,
    ..crate::filters::EAT
};

// C: eat.c use_tin_opener
const OPEN_PICK: ItemQuery = ItemQuery {
    verb: "open",
    fit: tinopen_ok,
    ..crate::filters::EAT
};

fn tin_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.tin_ok(id)))
}

fn tinopen_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.tinopen_ok(id)))
}

fn armor_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.any_worn_armor_ok(id)))
}

fn write_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.write_ok(id)))
}

fn unsqueak_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.unsqueak_ok(id)))
}

fn charge_ok(w: &SimulationWorld, index: usize) -> Fit {
    let id = carried_ids(w).get(index).copied();
    fit_of(id.map(|id| w.charge_ok(id)))
}

impl AgentSession {
    /// The question that C reads with `getobj`, if it is one: the tool for a
    /// squeaky board, what to charge, what to write on. The engine checks
    /// the letter.
    // C: trap.c disarm_squeaky_board, read.c seffect_charging, write.c dowrite
    pub(super) fn item_question(&self) -> Option<&'static ItemQuery<'static>> {
        match &self.world().pending {
            Some(PendingQuestion::Untrap(q)) => {
                matches!(q.stage, UntrapStage::Tool { .. }).then_some(&UNSQUEAK)
            }
            Some(PendingQuestion::Charge(_)) => Some(&CHARGE),
            Some(PendingQuestion::Items(q)) => match q.ask {
                ItemsAsk::InvokeCharge { .. } => Some(&CHARGE),
                ItemsAsk::DestroyArmor { .. } => Some(&DESTROY),
                ItemsAsk::GreaseWhat { .. } => Some(&GREASE),
                ItemsAsk::JellyWhat { .. } => Some(&RUB_JELLY),
                ItemsAsk::StoneWhat { stone } => Some(stone_query(self.world(), stone)),
                ItemsAsk::FloorPick { kit: None } => Some(crate::filters::eat_query(self.world())),
                ItemsAsk::FloorPick { kit } if self.world().is_tin_opener(kit) => Some(&OPEN_PICK),
                ItemsAsk::FloorPick { kit: Some(_) } => Some(&TIN_PICK),
                _ => None,
            },
            Some(PendingQuestion::Magic(MagicQuestion {
                ask: MagicAsk::WriteWhat { paper, .. },
                ..
            })) => (*paper == ItemId::default()).then_some(&WRITE_ON),
            _ => None,
        }
    }
}

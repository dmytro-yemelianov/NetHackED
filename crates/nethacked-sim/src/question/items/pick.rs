//! What `floorfood`, the armor to destroy and `#invoke` ask with `getobj`.

use nethacked_arena::ItemId;
use nethacked_data::{objclass_of, ItemKindId as K};

use crate::WornMask;
use serde::{Deserialize, Serialize};

use crate::question::Getobj;
use crate::untrap::GetobjOk;
use crate::world::SimulationWorld;

/// Which of `floorfood`'s questions of what is here is asked: a refusal goes
/// on to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FloorStep {
    BearTrap,
    IronBars,
    Gold,
    Thing(ItemId),
}

impl SimulationWorld {
    /// C `invoke_ok`: what `#invoke` suggests.
    // C: artifact.c invoke_ok
    pub fn invoke_ok(&self, obj: ItemId) -> GetobjOk {
        let otyp = self.otyp(obj);
        let unique = otyp.is_some_and(|o| objclass_of(o).unique);
        let fake = otyp == Some(K::FAKE_AMULET_OF_YENDOR) && !self.arena.items[obj].obj.known;
        match self.oartifact(obj).is_some() || unique || fake || otyp == Some(K::CRYSTAL_BALL) {
            true => GetobjOk::Suggest,
            false => GetobjOk::Exclude,
        }
    }

    /// C `any_worn_armor_ok`.
    // C: do_wear.c any_worn_armor_ok
    pub fn any_worn_armor_ok(&self, obj: ItemId) -> GetobjOk {
        match self.owornmask(obj).intersects(WornMask::W_ARMOR) {
            true => GetobjOk::Suggest,
            false => GetobjOk::Exclude,
        }
    }
}

/// C `getobj("eat", eat_ok, GETOBJ_NOFLAGS)`, of who eats no gold.
pub(crate) const FLOOR_EAT: Getobj = Getobj {
    word: "eat",
    ok: SimulationWorld::eat_ok,
    gold: GetobjOk::Exclude,
    hands: GetobjOk::Exclude,
    allowcnt: false,
};

/// C `getobj("tin", tin_ok, GETOBJ_NOFLAGS)`.
pub(crate) const FLOOR_TIN: Getobj = Getobj {
    word: "tin",
    ok: SimulationWorld::tin_ok,
    gold: GetobjOk::Exclude,
    hands: GetobjOk::Exclude,
    allowcnt: false,
};

/// C `getobj("open", tinopen_ok, GETOBJ_NOFLAGS)`.
pub(crate) const OPEN_TIN: Getobj = Getobj {
    word: "open",
    ok: SimulationWorld::tinopen_ok,
    gold: GetobjOk::Exclude,
    hands: GetobjOk::Exclude,
    allowcnt: false,
};

/// C `getobj("destroy", any_worn_armor_ok, GETOBJ_PROMPT)`.
pub(crate) const DESTROY_ARMOR: Getobj = Getobj {
    word: "destroy",
    ok: SimulationWorld::any_worn_armor_ok,
    gold: GetobjOk::Exclude,
    hands: GetobjOk::Exclude,
    allowcnt: false,
};

//! What `floorfood`, the armor to destroy and `#invoke` ask with `getobj`.

use nethacked_arena::ItemId;
use nethacked_data::{objclass_of, ItemKindId as K};
use nethacked_types::ItemClass;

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
    /// Food is suggested, the rest may be named.
    // not ported: eat_ok's is_edible and tin_ok (E1, E2)
    fn floor_pick_ok(&self, obj: ItemId) -> GetobjOk {
        match self.arena.items[obj].class {
            ItemClass::Food => GetobjOk::Suggest,
            _ => GetobjOk::ExcludeSelectable,
        }
    }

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

const fn floor(word: &'static str) -> Getobj {
    Getobj {
        word,
        ok: SimulationWorld::floor_pick_ok,
        gold: GetobjOk::ExcludeSelectable,
        allowcnt: false,
    }
}

pub(crate) const FLOOR_EAT: Getobj = floor("eat");
pub(crate) const FLOOR_TIN: Getobj = floor("tin");

/// C `getobj("destroy", any_worn_armor_ok, GETOBJ_PROMPT)`.
pub(crate) const DESTROY_ARMOR: Getobj = Getobj {
    word: "destroy",
    ok: SimulationWorld::any_worn_armor_ok,
    gold: GetobjOk::Exclude,
    allowcnt: false,
};

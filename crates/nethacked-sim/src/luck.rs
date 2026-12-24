//! What gives the hero luck: the artifacts' marks and the luck stones in her
//! pack (C artifact.c `confers_luck`, attrib.c `set_moreluck`).

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::artifacts::{artifact_marks, SPFX_LUCK};
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_types::Buc;

use crate::world::SimulationWorld;

/// C `LUCKADD`: the bonus of a luck stone.
// C: you.h
const LUCKADD: i32 = 3;

impl SimulationWorld {
    /// C `get_artifact(obj)`: its row in the ruleset's artifacts, `None` for
    /// `ART_NONARTIFACT`.
    // C: artifact.c get_artifact
    pub(crate) fn get_artifact(&self, obj: ItemId) -> Option<usize> {
        let id = self.arena.items[obj].artifact_id.as_deref()?;
        self.ruleset.artifacts.iter().position(|a| a.id == id)
    }

    /// C `spec_ability(otmp, abil)`: the artifact has the `SPFX_` ability.
    // C: artifact.c spec_ability
    pub(crate) fn spec_ability(&self, otmp: ItemId, abil: u64) -> bool {
        let arti = self.get_artifact(otmp);
        let marks = arti.and_then(|a| artifact_marks(&self.ruleset.artifacts[a].id));
        marks.is_some_and(|(spfx, ..)| spfx & abil != 0)
    }

    /// C `confers_luck(obj)`.
    // C: artifact.c confers_luck
    pub(crate) fn confers_luck(&self, obj: ItemId) -> bool {
        self.otyp(obj) == Some(K::LUCKSTONE) || self.spec_ability(obj, SPFX_LUCK)
    }

    /// C `stone_luck(include_uncursed)`: 1 when more of her luck items are
    /// blessed than cursed, -1 when fewer, 0 when as many.
    // C: attrib.c stone_luck
    pub(crate) fn stone_luck(&self, include_uncursed: bool) -> i32 {
        let mut bonchance = 0i64;
        for otmp in self.invent() {
            if !self.confers_luck(otmp) {
                continue;
            }
            let item = &self.arena.items[otmp];
            match item.buc {
                Buc::Cursed => bonchance -= i64::from(item.quantity),
                Buc::Uncursed if !include_uncursed => {}
                _ => bonchance += i64::from(item.quantity),
            }
        }
        bonchance.signum() as i32
    }

    /// C `set_moreluck()`: a luck item came, went or changed.
    // C: attrib.c set_moreluck
    pub(crate) fn set_moreluck(&mut self) {
        let luckbon = self.stone_luck(true);
        self.gods.moreluck = if luckbon == 0 && self.carrying(K::LUCKSTONE).is_none() {
            0
        } else if luckbon >= 0 {
            LUCKADD
        } else {
            -LUCKADD
        };
    }

    /// `set_moreluck` when `obj` is a carried luck item, as `bless`, `curse`
    /// and their opposites ask; says whether it is one.
    // C: part of `bless` (mkobj.c)
    pub(crate) fn carried_luck_changed(&mut self, obj: ItemId) -> bool {
        let carried = self.arena.items[obj].location
            == nethacked_arena::ItemLocation::CarriedBy(self.player_id);
        let luck = carried && self.confers_luck(obj);
        if luck {
            self.set_moreluck();
        }
        luck
    }

    /// The step luck takes in [`Self::luck_timeout_period`] turns, to C's
    /// `baseluck`: the day's, the quest leader's death, an Archeologist's fedora.
    // C: part of `nh_timeout` (timeout.c)
    pub fn tick_luck_decay(&mut self) {
        let nostone = self.carrying(K::LUCKSTONE).is_none() && self.stone_luck(true) == 0;
        let time_luck = match self.stone_luck(false) {
            _ if nostone => None,
            1.. => Some(Buc::Blessed),
            0 => Some(Buc::Uncursed),
            _ => Some(Buc::Cursed),
        };
        let fedora = self.role_id == Some(RoleId::Archaeologist)
            && self.worn_in(ArmorSlot::Helmet).and_then(|h| self.otyp(h)) == Some(K::FEDORA);
        let killed = self.quest_state.killed_leader;
        let baseluck = self.clock.luck() - 4 * i32::from(killed) + i32::from(fedora);
        self.player_luck =
            nethacked_core::mines::step_luck_decay(self.player_luck, baseluck, time_luck);
    }
}

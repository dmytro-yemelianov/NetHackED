//! Command-specific observations and operations for the implemented wand slice.
mod fallible;
mod geography;
mod legacy;
mod refs;
mod session;
use crate::object_timers::{ObjectTimerError, ObjectTimerKind, ObjectTimerTarget};
pub use fallible::*;
pub use geography::*;
use legacy::LegacyObjects;
use nethacked_arena::{ActorId, ActorRecord, ItemDefinition, ItemId, ItemRecord};
use nethacked_core::{engraving::Engraving, QuestProgress};
use nethacked_data::{
    ruleset::{MonsterDef, Ruleset},
    ItemKindId, WandDir,
};
use nethacked_types::{Coord, Direction, Tile};
pub(crate) use session::zap_session;
pub use session::Session;

pub struct SelectedObject {
    pub class: nethacked_types::ItemClass,
    pub name: String,
    pub definition: Option<ItemDefinition>,
    pub buc: nethacked_types::Buc,
    pub enchantment: i8,
}

/// An unpaid wand's usage-fee facts (shk.c `check_unpaid_usage`): the
/// shopkeeper of the hero's shop, the fee `cost_per_charge` and whether he
/// says it (`!Deaf && !muteshk`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnpaidUsage {
    pub shopkeeper: ActorId,
    pub fee: i64,
    pub speaks: bool,
}

/// What a monster's death in the zap leaves, for a world that makes it with
/// `mksobj` once the zap is over (a route that cannot, makes it itself).
#[derive(Debug, Clone)]
pub struct KillDrop {
    pub defender: ActorRecord,
    /// The quest artifact of a nemesis (C carries it from the level).
    pub artifact: Option<ItemKindId>,
}

pub trait ObjectFacts {
    fn carried(&self, actor: ActorId) -> Vec<ItemId>;
    fn object(&self, id: ItemId) -> Option<SelectedObject>;
}

pub trait Objects: ObjectFacts {
    fn spend_positive_charge(&mut self, id: ItemId, remaining: i8);
    fn insert_generated(&mut self, item: ItemRecord) -> ItemId;
    /// Whether this route makes a kill's objects itself, after the zap
    /// ([`Self::defer_kill_drop`]). Default: the effect makes them.
    fn defers_kill_drops(&self) -> bool {
        false
    }
    /// Keeps a kill's drop for the route to make. Default: no-op.
    fn defer_kill_drop(&mut self, _drop: KillDrop) {}
    fn timer_target_exists(&self, target: ObjectTimerTarget) -> bool;
    fn frozen(&self, id: ItemId) -> bool;
    /// Whether this route composes the cursed wand backfire (zap.c:2647).
    /// Only routes that can retire the wand afterwards opt in.
    fn backfire_policy(&self) -> bool {
        false
    }
    /// The usage-fee facts of an unpaid wand in the hero's shop
    /// (shk.c:5695-5700). Default: no shop billing on this route.
    fn unpaid_usage(&self, _id: ItemId) -> Option<UnpaidUsage> {
        None
    }
    /// C `ESHK(shkp)->debit += tmp` (shk.c:5732). Default: no-op.
    fn record_usage_debit(&mut self, _shopkeeper: ActorId, _amount: i64) {}
    /// Whether this route applies the source signed charge law (zap.c:2514-2522)
    /// to every valid wand. Default: the unsigned positive-only law.
    fn source_charge_policy(&self) -> bool {
        false
    }
}

pub trait Actors {
    fn actor(&self, id: ActorId) -> Option<ActorRecord>;
    fn at(&self, coord: Coord) -> Option<ActorId>;
    fn damage(&mut self, id: ActorId, damage: u32) -> Option<bool>;
    fn polymorph(&mut self, id: ActorId, definition: &MonsterDef);
    fn make_hostile(&mut self, id: ActorId);
    fn guardians(&self, name: &str, include_sound: bool, ruleset: &Ruleset) -> Vec<ActorId>;
    fn gain_level(&mut self, id: ActorId, hp: u32, level: u32);
    fn genocided(&self, name: &str, glyph: char) -> bool;
}

pub trait WorldClock {
    fn turn(&self) -> u64;
}

pub trait Clock: WorldClock {
    fn hero_act(&mut self);
    fn start_corpse_timer(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
        objects: &impl Objects,
    ) -> Result<u64, ObjectTimerError>;
    fn cancel_corpse_timers(&mut self, target: ObjectTimerTarget);
}

/// Hero observations needed by creation, anger and the existing kill prefix.
pub trait HeroFacts {
    fn role_name(&self) -> &str;
    fn alignment_record(&self) -> i32;
}

pub trait Hero: HeroFacts {
    fn polymorphed(&self) -> bool;
    fn adjust_alignment(&mut self, delta: i32, limit: i32);
    fn record_kill(&mut self);
    fn quest_leader_killed(&self) -> bool;
    fn quest_progress(&self) -> QuestProgress;
    fn mark_quest_leader_killed(&mut self);
    fn defeat_quest_nemesis(&mut self);
    fn adjust_favor(&mut self, delta: i32);
    fn adjust_luck(&mut self, delta: i32);
    fn clear_divine_protection(&mut self);
    fn credit_experience(&mut self, experience: u64);
    fn experience(&self) -> u64;
    fn level_max(&self) -> u32;
    fn constitution(&self) -> i32;
    fn record_level_gain(&mut self, from: u32, hp: i32, energy: i32, experience: u64);
    /// C `near_capacity() >= EXT_ENCUMBER` (zap.c:2636, hack.c:4401).
    /// Default: never overtaxed on this route.
    fn overtaxed(&self) -> bool {
        false
    }
    /// C `exercise(A_WIS, TRUE)` guard for the usage fee (shk.c:5730) and
    /// `weffects` (zap.c:3436; attrib.c:499): `Some(ACURR(A_WIS))` while
    /// `abs(AEXE(A_WIS)) < AVAL`, so the arm draws `rn2(19)`; `None` when
    /// saturated. Default: `None` (no exercise state on this route).
    fn wisdom_exercise(&self) -> Option<i32> {
        None
    }
    /// The TRUE arm's update (attrib.c:509): `AEXE(A_WIS) += gained`; default no-op.
    fn exercise_wisdom(&mut self, _gained: bool) {}
    /// C `Hallucination` (youprop.h:120) for the usage-fee currency
    /// (invent.c:1550). Default: never hallucinating on this route.
    fn hallucinating(&self) -> bool {
        false
    }
    /// C `objects[WAN_NOTHING].oc_dir` of this game (o_init.c:234).
    /// Default: `None`, the catalog's direction.
    fn wand_of_nothing_dir(&self) -> Option<WandDir> {
        None
    }
}

/// Semantic requests preserve the original rand types, ranges and draw order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WandDraw {
    Below(u32),
    SignedDie(i32),
}
impl WandDraw {
    pub fn sample(self, rng: &mut impl rand::Rng) -> u32 {
        match self {
            Self::Below(n) => rng.random_range(0..n),
            Self::SignedDie(n) => rng.random_range(1..=n) as u32,
        }
    }
}
pub trait Random<E> {
    fn sample(&mut self, draw: WandDraw) -> Result<u32, E>;
}
impl<T: rand::Rng> Random<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn sample(&mut self, draw: WandDraw) -> Result<u32, std::convert::Infallible> {
        Ok(draw.sample(self.0))
    }
}

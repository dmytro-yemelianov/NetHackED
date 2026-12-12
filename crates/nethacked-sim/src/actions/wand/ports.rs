//! Command-specific observations and operations for the implemented wand slice.
mod refs;
use crate::billing::{BillCreditor, BillError};
use crate::object_timers::{ObjectTimerError, ObjectTimerKind, ObjectTimerTarget};
use nethacked_arena::{ActorId, ActorRecord, ItemDefinition, ItemId, ItemRecord};
use nethacked_core::{engraving::Engraving, QuestProgress};
use nethacked_data::{
    ruleset::{MonsterDef, Ruleset},
    ItemKindId, RaceId, RoleId, WandDir,
};
use nethacked_types::{BranchId, Coord, Direction, Locale, Tile};

pub struct Session<'a> {
    pub ruleset: &'a Ruleset,
    pub locale: Locale,
    pub branch: BranchId,
    pub depth: usize,
    pub level_difficulty: i32, // C `level_difficulty()` of the level
    pub hero_blind: bool,      // C `Blind` as the command starts
}

pub struct SelectedObject {
    pub class: nethacked_types::ItemClass,
    pub name: String,
    pub definition: Option<ItemDefinition>,
    pub buc: nethacked_types::Buc,
    pub enchantment: i8,
}

/// An unpaid wand's usage-fee facts (shk.c:5695-5700): the live shopkeeper
/// of the shop the hero stands in, and the per-unit price C `get_cost`
/// (shk.c:2877) charges for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnpaidUsage {
    pub shopkeeper: ActorId,
    pub cost: u32,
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
    fn floor_kind(&self, coord: Coord, kind: ItemKindId, ruleset: &Ruleset) -> bool;
    fn has_amulet(&self, actor: ActorId) -> bool;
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
    /// Read-only whole-retirement preflight for a backfire-eligible wand.
    /// Rust-only: C has no such refusal.
    fn backfire_preflight(&self, _id: ItemId) -> Result<(), BillError> {
        Ok(())
    }
    /// The usage-fee facts of an unpaid wand in the hero's shop
    /// (shk.c:5695-5700). Default: no shop billing on this route.
    fn unpaid_usage(&self, _id: ItemId) -> Option<UnpaidUsage> {
        None
    }
    /// C `ESHK(shkp)->debit += tmp` (shk.c:5732). Default: no-op.
    fn record_usage_debit(&mut self, _creditor: BillCreditor, _amount: u32) {}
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
    fn spawn_initialized(&mut self, actor: ActorRecord) -> ActorId;
    fn force_hostile_malign(&mut self, id: ActorId, malign: i32);
    fn gain_level(&mut self, id: ActorId, hp: u32, level: u32);
    fn genocided(&self, name: &str, glyph: char) -> bool;
}

pub trait GeographyFacts {
    fn tile(&self, coord: Coord) -> Tile;
    fn trajectory(&self, origin: Coord, direction: Direction, energy: u32) -> Vec<Coord>;
    fn engraving(&self, coord: Coord) -> Option<Engraving>;
}

/// An effect C may call `learnwand` for, with what its test needs to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disclosure {
    /// A ray left the wand (zap.c `weffects`).
    Ray,
    /// The hero felt for secret doors, with or without success (`zapnodir`).
    SecretDoors,
    /// A wand of wishing was zapped (`zapnodir`): the caller asks for the
    /// wish and spends the hero's time.
    Wishing,
    /// A monster was created (`zapnodir`; makemon.c `create_critters`).
    Created(ActorId),
    /// A wand of striking hit the monster here (`bhitm`).
    Struck(Coord),
    /// The monster here took another form (`bhitm`).
    Polymorphed(Coord),
    /// A wand of striking broke the closed door here (`bhit`).
    DoorBroken(Coord),
    /// A wand of striking destroyed a drawbridge (`zap_map`).
    DrawbridgeDestroyed,
}

pub trait Geography: GeographyFacts {
    /// The zap did what may tell the hero its wand. Default: not recorded.
    fn disclose(&mut self, _shown: Disclosure) {}
    fn reveal_secret_door(&mut self, coord: Coord) -> bool;
    fn collapse_drawbridge(&mut self, coord: Coord);
    fn break_door(&mut self, coord: Coord);
    fn freeze_pool(&mut self, coord: Coord);
    fn erase_engraving(&mut self, coord: Coord);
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
    fn role_id(&self) -> Option<RoleId>;
    fn role_name(&self) -> &str;
    fn race(&self) -> RaceId;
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

/// Borrowed adapter from the existing infallible ports.
pub struct InfalliblePort<'a, T>(pub &'a mut T);

pub trait TryObjectFacts<E> {
    fn carried(&self, actor: ActorId) -> Result<Vec<ItemId>, E>;
    fn object(&self, id: ItemId) -> Result<Option<SelectedObject>, E>;
    fn floor_kind(&self, coord: Coord, kind: ItemKindId, ruleset: &Ruleset) -> Result<bool, E>;
    fn has_amulet(&self, actor: ActorId) -> Result<bool, E>;
}
impl<T: ObjectFacts> TryObjectFacts<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn carried(&self, actor: ActorId) -> Result<Vec<ItemId>, std::convert::Infallible> {
        Ok(self.0.carried(actor))
    }
    fn object(&self, id: ItemId) -> Result<Option<SelectedObject>, std::convert::Infallible> {
        Ok(self.0.object(id))
    }
    fn floor_kind(
        &self,
        coord: Coord,
        kind: ItemKindId,
        ruleset: &Ruleset,
    ) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.floor_kind(coord, kind, ruleset))
    }
    fn has_amulet(&self, actor: ActorId) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.has_amulet(actor))
    }
}

pub trait TryObjects<E>: TryObjectFacts<E> {
    fn source_charge_policy(&self) -> bool {
        false
    }
    /// Whether the algorithm itself samples the source wrest draw
    /// (`rn2(WAND_WREST_CHANCE)`, zap.c:2516) and resolves the signed charge
    /// for every valid wand, instead of delegating to [`Self::charge_attempt`].
    /// Only the infallible production adapter opts in; it is effective only
    /// together with [`Self::source_charge_policy`]. Default: delegate.
    fn prescribes_charge_draw(&self) -> bool {
        false
    }
    fn charge_attempt(
        &mut self,
        _id: ItemId,
        _spe: i8,
        _supported: bool,
    ) -> Result<Option<nethacked_core::artifacts_wands::WandChargeAttempt>, E> {
        Ok(None)
    }
    fn spend_positive_charge(&mut self, id: ItemId, remaining: i8) -> Result<(), E>;
    fn insert_generated(&mut self, item: ItemRecord) -> Result<ItemId, E>;
    /// See [`Objects::defers_kill_drops`]. Default: the effect makes them.
    fn defers_kill_drops(&self) -> bool {
        false
    }
    /// See [`Objects::defer_kill_drop`]. Default: no-op.
    fn defer_kill_drop(&mut self, _drop: KillDrop) -> Result<(), E> {
        Ok(())
    }
    fn timer_target_exists(&self, target: ObjectTimerTarget) -> Result<bool, E>;
    fn frozen(&self, id: ItemId) -> Result<bool, E>;
    /// See [`Objects::backfire_policy`]. Default: no backfire on this route.
    fn backfire_policy(&self) -> bool {
        false
    }
    /// See [`Objects::backfire_preflight`]. The outer error is the authority
    /// failure; the inner one is the typed accounting refusal.
    fn backfire_preflight(&self, _id: ItemId) -> Result<Result<(), BillError>, E> {
        Ok(Ok(()))
    }
    /// See [`Objects::unpaid_usage`]. Default: no shop billing on this route.
    fn unpaid_usage(&self, _id: ItemId) -> Result<Option<UnpaidUsage>, E> {
        Ok(None)
    }
    /// See [`Objects::record_usage_debit`]. Default: no-op.
    fn record_usage_debit(&mut self, _creditor: BillCreditor, _amount: u32) -> Result<(), E> {
        Ok(())
    }
}
impl<T: Objects> TryObjects<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn source_charge_policy(&self) -> bool {
        self.0.source_charge_policy()
    }
    fn prescribes_charge_draw(&self) -> bool {
        true
    }
    fn backfire_policy(&self) -> bool {
        self.0.backfire_policy()
    }
    fn backfire_preflight(
        &self,
        id: ItemId,
    ) -> Result<Result<(), BillError>, std::convert::Infallible> {
        Ok(self.0.backfire_preflight(id))
    }
    fn unpaid_usage(&self, id: ItemId) -> Result<Option<UnpaidUsage>, std::convert::Infallible> {
        Ok(self.0.unpaid_usage(id))
    }
    fn record_usage_debit(
        &mut self,
        creditor: BillCreditor,
        amount: u32,
    ) -> Result<(), std::convert::Infallible> {
        self.0.record_usage_debit(creditor, amount);
        Ok(())
    }
    fn spend_positive_charge(
        &mut self,
        id: ItemId,
        remaining: i8,
    ) -> Result<(), std::convert::Infallible> {
        self.0.spend_positive_charge(id, remaining);
        Ok(())
    }
    fn insert_generated(&mut self, item: ItemRecord) -> Result<ItemId, std::convert::Infallible> {
        Ok(self.0.insert_generated(item))
    }
    fn defers_kill_drops(&self) -> bool {
        self.0.defers_kill_drops()
    }
    fn defer_kill_drop(&mut self, drop: KillDrop) -> Result<(), std::convert::Infallible> {
        self.0.defer_kill_drop(drop);
        Ok(())
    }
    fn timer_target_exists(
        &self,
        target: ObjectTimerTarget,
    ) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.timer_target_exists(target))
    }
    fn frozen(&self, id: ItemId) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.frozen(id))
    }
}

pub trait TryActors<E> {
    fn actor(&self, id: ActorId) -> Result<Option<ActorRecord>, E>;
    fn at(&self, coord: Coord) -> Result<Option<ActorId>, E>;
    fn damage(&mut self, id: ActorId, damage: u32) -> Result<Option<bool>, E>;
    fn polymorph(&mut self, id: ActorId, definition: &MonsterDef) -> Result<(), E>;
    fn make_hostile(&mut self, id: ActorId) -> Result<(), E>;
    fn guardians(
        &self,
        name: &str,
        include_sound: bool,
        ruleset: &Ruleset,
    ) -> Result<Vec<ActorId>, E>;
    fn spawn_initialized(&mut self, actor: ActorRecord) -> Result<ActorId, E>;
    fn force_hostile_malign(&mut self, id: ActorId, malign: i32) -> Result<(), E>;
    fn gain_level(&mut self, id: ActorId, hp: u32, level: u32) -> Result<(), E>;
    fn genocided(&self, name: &str, glyph: char) -> Result<bool, E>;
    /// Acquire a pure genocide predicate at the factory call site. The returned
    /// predicate must use observed facts only, without authority calls, draws or effects.
    /// This keeps the data factories' pure `gone` callbacks separate from
    /// fallible authority acquisition. No predicate is retained across calls.
    fn genocide_filter(&self) -> Result<impl Fn(&str, char) -> bool + '_, E>;
}
impl<T: Actors> TryActors<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn actor(&self, id: ActorId) -> Result<Option<ActorRecord>, std::convert::Infallible> {
        Ok(self.0.actor(id))
    }
    fn at(&self, coord: Coord) -> Result<Option<ActorId>, std::convert::Infallible> {
        Ok(self.0.at(coord))
    }
    fn damage(
        &mut self,
        id: ActorId,
        damage: u32,
    ) -> Result<Option<bool>, std::convert::Infallible> {
        Ok(self.0.damage(id, damage))
    }
    fn polymorph(
        &mut self,
        id: ActorId,
        definition: &MonsterDef,
    ) -> Result<(), std::convert::Infallible> {
        self.0.polymorph(id, definition);
        Ok(())
    }
    fn make_hostile(&mut self, id: ActorId) -> Result<(), std::convert::Infallible> {
        self.0.make_hostile(id);
        Ok(())
    }
    fn guardians(
        &self,
        name: &str,
        include_sound: bool,
        ruleset: &Ruleset,
    ) -> Result<Vec<ActorId>, std::convert::Infallible> {
        Ok(self.0.guardians(name, include_sound, ruleset))
    }
    fn spawn_initialized(
        &mut self,
        actor: ActorRecord,
    ) -> Result<ActorId, std::convert::Infallible> {
        Ok(self.0.spawn_initialized(actor))
    }
    fn force_hostile_malign(
        &mut self,
        id: ActorId,
        malign: i32,
    ) -> Result<(), std::convert::Infallible> {
        self.0.force_hostile_malign(id, malign);
        Ok(())
    }
    fn gain_level(
        &mut self,
        id: ActorId,
        hp: u32,
        level: u32,
    ) -> Result<(), std::convert::Infallible> {
        self.0.gain_level(id, hp, level);
        Ok(())
    }
    fn genocided(&self, name: &str, glyph: char) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.genocided(name, glyph))
    }
    fn genocide_filter(
        &self,
    ) -> Result<impl Fn(&str, char) -> bool + '_, std::convert::Infallible> {
        Ok(|name: &str, glyph: char| self.0.genocided(name, glyph))
    }
}

pub trait TryGeographyFacts<E> {
    fn tile(&self, coord: Coord) -> Result<Tile, E>;
    fn trajectory(&self, origin: Coord, direction: Direction, energy: u32)
        -> Result<Vec<Coord>, E>;
    fn engraving(&self, coord: Coord) -> Result<Option<Engraving>, E>;
}
impl<T: GeographyFacts> TryGeographyFacts<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn tile(&self, coord: Coord) -> Result<Tile, std::convert::Infallible> {
        Ok(self.0.tile(coord))
    }
    fn trajectory(
        &self,
        origin: Coord,
        direction: Direction,
        energy: u32,
    ) -> Result<Vec<Coord>, std::convert::Infallible> {
        Ok(self.0.trajectory(origin, direction, energy))
    }
    fn engraving(&self, coord: Coord) -> Result<Option<Engraving>, std::convert::Infallible> {
        Ok(self.0.engraving(coord))
    }
}

pub trait TryGeography<E>: TryGeographyFacts<E> {
    /// See [`Geography::disclose`]. Default: not recorded.
    fn disclose(&mut self, _shown: Disclosure) -> Result<(), E> {
        Ok(())
    }
    fn reveal_secret_door(&mut self, coord: Coord) -> Result<bool, E>;
    fn collapse_drawbridge(&mut self, coord: Coord) -> Result<(), E>;
    fn break_door(&mut self, coord: Coord) -> Result<(), E>;
    fn freeze_pool(&mut self, coord: Coord) -> Result<(), E>;
    fn erase_engraving(&mut self, coord: Coord) -> Result<(), E>;
}
impl<T: Geography> TryGeography<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn disclose(&mut self, shown: Disclosure) -> Result<(), std::convert::Infallible> {
        self.0.disclose(shown);
        Ok(())
    }
    fn reveal_secret_door(&mut self, coord: Coord) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.reveal_secret_door(coord))
    }
    fn collapse_drawbridge(&mut self, coord: Coord) -> Result<(), std::convert::Infallible> {
        self.0.collapse_drawbridge(coord);
        Ok(())
    }
    fn break_door(&mut self, coord: Coord) -> Result<(), std::convert::Infallible> {
        self.0.break_door(coord);
        Ok(())
    }
    fn freeze_pool(&mut self, coord: Coord) -> Result<(), std::convert::Infallible> {
        self.0.freeze_pool(coord);
        Ok(())
    }
    fn erase_engraving(&mut self, coord: Coord) -> Result<(), std::convert::Infallible> {
        self.0.erase_engraving(coord);
        Ok(())
    }
}

pub trait TryWorldClock<E> {
    fn turn(&self) -> Result<u64, E>;
}
impl<T: WorldClock> TryWorldClock<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn turn(&self) -> Result<u64, std::convert::Infallible> {
        Ok(self.0.turn())
    }
}

pub trait TryClock<E>: TryWorldClock<E> {
    fn hero_act(&mut self) -> Result<(), E>;
    fn start_corpse_timer(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
        objects: &mut impl TryObjects<E>,
    ) -> Result<Result<u64, ObjectTimerError>, E>;
    fn cancel_corpse_timers(&mut self, target: ObjectTimerTarget) -> Result<(), E>;
}
impl<T: Clock> TryClock<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn hero_act(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.hero_act();
        Ok(())
    }
    fn start_corpse_timer(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
        objects: &mut impl TryObjects<std::convert::Infallible>,
    ) -> Result<Result<u64, ObjectTimerError>, std::convert::Infallible> {
        Ok(self
            .0
            .start_corpse_timer(target, kind, due, &LegacyObjects(objects)))
    }
    fn cancel_corpse_timers(
        &mut self,
        target: ObjectTimerTarget,
    ) -> Result<(), std::convert::Infallible> {
        self.0.cancel_corpse_timers(target);
        Ok(())
    }
}

pub trait TryHeroFacts<E> {
    fn role_id(&self) -> Result<Option<RoleId>, E>;
    fn role_name(&self) -> Result<&str, E>;
    fn race(&self) -> Result<RaceId, E>;
    fn alignment_record(&self) -> Result<i32, E>;
}
impl<T: HeroFacts> TryHeroFacts<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn role_id(&self) -> Result<Option<RoleId>, std::convert::Infallible> {
        Ok(self.0.role_id())
    }
    fn role_name(&self) -> Result<&str, std::convert::Infallible> {
        Ok(self.0.role_name())
    }
    fn race(&self) -> Result<RaceId, std::convert::Infallible> {
        Ok(self.0.race())
    }
    fn alignment_record(&self) -> Result<i32, std::convert::Infallible> {
        Ok(self.0.alignment_record())
    }
}

pub trait TryHero<E>: TryHeroFacts<E> {
    fn polymorphed(&self) -> Result<bool, E>;
    fn adjust_alignment(&mut self, delta: i32, limit: i32) -> Result<(), E>;
    fn record_kill(&mut self) -> Result<(), E>;
    fn quest_leader_killed(&self) -> Result<bool, E>;
    fn quest_progress(&self) -> Result<QuestProgress, E>;
    fn mark_quest_leader_killed(&mut self) -> Result<(), E>;
    fn defeat_quest_nemesis(&mut self) -> Result<(), E>;
    fn adjust_favor(&mut self, delta: i32) -> Result<(), E>;
    fn adjust_luck(&mut self, delta: i32) -> Result<(), E>;
    fn clear_divine_protection(&mut self) -> Result<(), E>;
    fn credit_experience(&mut self, experience: u64) -> Result<(), E>;
    fn experience(&self) -> Result<u64, E>;
    fn level_max(&self) -> Result<u32, E>;
    fn constitution(&self) -> Result<i32, E>;
    fn record_level_gain(
        &mut self,
        from: u32,
        hp: i32,
        energy: i32,
        experience: u64,
    ) -> Result<(), E>;
    /// See [`Hero::overtaxed`]. Default: never overtaxed on this route.
    fn overtaxed(&self) -> Result<bool, E> {
        Ok(false)
    }
    /// See [`Hero::wisdom_exercise`]. Default: `None`.
    fn wisdom_exercise(&self) -> Result<Option<i32>, E> {
        Ok(None)
    }
    /// See [`Hero::exercise_wisdom`]. Default: no-op.
    fn exercise_wisdom(&mut self, _gained: bool) -> Result<(), E> {
        Ok(())
    }
    /// See [`Hero::hallucinating`]. Default: never hallucinating.
    fn hallucinating(&self) -> Result<bool, E> {
        Ok(false)
    }
    /// See [`Hero::wand_of_nothing_dir`]. Default: `None`.
    fn wand_of_nothing_dir(&self) -> Result<Option<WandDir>, E> {
        Ok(None)
    }
}
impl<T: Hero> TryHero<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn polymorphed(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.polymorphed())
    }
    fn adjust_alignment(&mut self, delta: i32, limit: i32) -> Result<(), std::convert::Infallible> {
        self.0.adjust_alignment(delta, limit);
        Ok(())
    }
    fn record_kill(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.record_kill();
        Ok(())
    }
    fn quest_leader_killed(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.quest_leader_killed())
    }
    fn quest_progress(&self) -> Result<QuestProgress, std::convert::Infallible> {
        Ok(self.0.quest_progress())
    }
    fn mark_quest_leader_killed(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.mark_quest_leader_killed();
        Ok(())
    }
    fn defeat_quest_nemesis(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.defeat_quest_nemesis();
        Ok(())
    }
    fn adjust_favor(&mut self, delta: i32) -> Result<(), std::convert::Infallible> {
        self.0.adjust_favor(delta);
        Ok(())
    }
    fn adjust_luck(&mut self, delta: i32) -> Result<(), std::convert::Infallible> {
        self.0.adjust_luck(delta);
        Ok(())
    }
    fn clear_divine_protection(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.clear_divine_protection();
        Ok(())
    }
    fn credit_experience(&mut self, experience: u64) -> Result<(), std::convert::Infallible> {
        self.0.credit_experience(experience);
        Ok(())
    }
    fn experience(&self) -> Result<u64, std::convert::Infallible> {
        Ok(self.0.experience())
    }
    fn level_max(&self) -> Result<u32, std::convert::Infallible> {
        Ok(self.0.level_max())
    }
    fn constitution(&self) -> Result<i32, std::convert::Infallible> {
        Ok(self.0.constitution())
    }
    fn record_level_gain(
        &mut self,
        from: u32,
        hp: i32,
        energy: i32,
        experience: u64,
    ) -> Result<(), std::convert::Infallible> {
        self.0.record_level_gain(from, hp, energy, experience);
        Ok(())
    }
    fn overtaxed(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.overtaxed())
    }
    fn wisdom_exercise(&self) -> Result<Option<i32>, std::convert::Infallible> {
        Ok(self.0.wisdom_exercise())
    }
    fn exercise_wisdom(&mut self, gained: bool) -> Result<(), std::convert::Infallible> {
        self.0.exercise_wisdom(gained);
        Ok(())
    }
    fn hallucinating(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.hallucinating())
    }
    fn wand_of_nothing_dir(&self) -> Result<Option<WandDir>, std::convert::Infallible> {
        Ok(self.0.wand_of_nothing_dir())
    }
}

/// Reverse adapter used only by an infallible clock's borrowed timer API.
struct LegacyObjects<'a, T>(&'a mut T);
fn infallible<T>(value: Result<T, std::convert::Infallible>) -> T {
    match value {
        Ok(value) => value,
        Err(error) => match error {},
    }
}
impl<T: TryObjects<std::convert::Infallible>> ObjectFacts for LegacyObjects<'_, T> {
    fn carried(&self, actor: ActorId) -> Vec<ItemId> {
        infallible(self.0.carried(actor))
    }
    fn object(&self, id: ItemId) -> Option<SelectedObject> {
        infallible(self.0.object(id))
    }
    fn floor_kind(&self, coord: Coord, kind: ItemKindId, ruleset: &Ruleset) -> bool {
        infallible(self.0.floor_kind(coord, kind, ruleset))
    }
    fn has_amulet(&self, actor: ActorId) -> bool {
        infallible(self.0.has_amulet(actor))
    }
}
impl<T: TryObjects<std::convert::Infallible>> Objects for LegacyObjects<'_, T> {
    fn spend_positive_charge(&mut self, id: ItemId, remaining: i8) {
        infallible(self.0.spend_positive_charge(id, remaining))
    }
    fn insert_generated(&mut self, item: ItemRecord) -> ItemId {
        infallible(self.0.insert_generated(item))
    }
    fn timer_target_exists(&self, target: ObjectTimerTarget) -> bool {
        infallible(self.0.timer_target_exists(target))
    }
    fn frozen(&self, id: ItemId) -> bool {
        infallible(self.0.frozen(id))
    }
}

/// Semantic requests preserve the original rand types, ranges and draw order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WandDraw {
    Below(u32),
    SignedDie(i32),
    Monster(nethacked_data::monsters::MonsterDraw),
}
impl WandDraw {
    pub fn sample(self, rng: &mut impl rand::Rng) -> u32 {
        match self {
            Self::Below(n) => rng.random_range(0..n),
            Self::SignedDie(n) => rng.random_range(1..=n) as u32,
            Self::Monster(draw) => draw.sample(rng),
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

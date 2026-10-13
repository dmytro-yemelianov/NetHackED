//! Borrowed compatibility adapters. No adapter retains the legacy host.
use super::item_lifetime_legacy::CachedBilling;
use super::wand::{self, ports::*};
use crate::{
    billing::{BillError, BillingState, WholeDisposal},
    object_timers::*,
    progress::HeroProgress,
    world::{LoseHpOutcome, SimulationWorld, StrExerciseOutcome},
    GameEvent,
};
use nethacked_arena::{
    ActorId, ActorRecord, ActorStorage, ItemId, ItemLocation, ItemRecord, ItemStorage,
};
use nethacked_core::{
    energy::{SchedulerState, NORMAL_SPEED},
    engraving::Engraving,
    QuestProgress, QuestState,
};
use nethacked_data::{
    ruleset::{MonsterDef, Ruleset},
    ItemKindId, RaceId, RoleId,
};
use nethacked_dungeon::DungeonLevel;
use nethacked_types::{BranchId, ConductTracker, Coord, Direction, GenocideRegistry, Locale, Tile};
use rand_chacha::ChaCha8Rng;
use std::collections::BTreeSet;

type CachedItems<'a> = ((BranchId, usize), &'a [(ItemId, ItemRecord)]);

struct LegacyObjects<'a> {
    items: &'a mut ItemStorage,
    artifact_history: &'a mut BTreeSet<String>,
    cached: Vec<CachedItems<'a>>,
    // Read-only backfire retirement preflight facts.
    player: ActorId,
    ruleset: &'a Ruleset,
    billing: &'a BillingState,
    unpaid: &'a [(ItemId, u32)],
    cached_billing: Vec<CachedBilling<'a>>,
}
impl ObjectFacts for LegacyObjects<'_> {
    fn carried(&self, actor: ActorId) -> Vec<ItemId> {
        self.items
            .iter()
            .filter_map(|(id, item)| {
                (item.location == ItemLocation::CarriedBy(actor)).then_some(id)
            })
            .collect()
    }
    fn object(&self, id: ItemId) -> Option<SelectedObject> {
        self.items.get(id).map(|item| SelectedObject {
            class: item.class,
            name: item.name.clone(),
            definition: item.definition.clone(),
            buc: item.buc,
            enchantment: item.enchantment,
        })
    }
    fn floor_kind(&self, coord: Coord, kind: ItemKindId, ruleset: &Ruleset) -> bool {
        self.items.iter().any(|(_, item)| {
            item.location == ItemLocation::Floor(coord)
                && ruleset
                    .item(&item.name)
                    .is_some_and(|def| def.id == Some(kind))
        })
    }
    fn has_amulet(&self, actor: ActorId) -> bool {
        self.carried(actor)
            .into_iter()
            .any(|id| self.items.get(id).is_some_and(super::items::is_real_amulet))
    }
}
impl Objects for LegacyObjects<'_> {
    fn spend_positive_charge(&mut self, id: ItemId, remaining: i8) {
        if let Some(item) = self.items.get_mut(id) {
            item.enchantment = remaining;
        }
    }
    fn insert_generated(&mut self, item: ItemRecord) -> ItemId {
        if let Some(id) = &item.artifact_id {
            self.artifact_history.insert(id.clone());
        }
        self.items.insert(item)
    }
    fn timer_target_exists(&self, target: ObjectTimerTarget) -> bool {
        match target {
            ObjectTimerTarget::Active(id) => self.items.contains_key(id),
            ObjectTimerTarget::Cached {
                branch,
                depth,
                item,
            } => self
                .cached
                .iter()
                .find(|(key, _)| *key == (branch, depth))
                .is_some_and(|(_, items)| items.iter().any(|(id, _)| *id == item)),
        }
    }
    fn frozen(&self, id: ItemId) -> bool {
        nethacked_arena::frozen_in_ice_box(&self.items[id], |parent| self.items.get(parent))
    }
    fn backfire_policy(&self) -> bool {
        true
    }
    fn backfire_preflight(&self, id: ItemId) -> Result<(), BillError> {
        super::item_lifetime_legacy::retire_preflight(
            self.player,
            self.ruleset,
            self.items,
            self.billing,
            self.unpaid,
            &self.cached_billing,
            id,
        )
    }
}
struct LegacyActors<'a> {
    actors: &'a mut ActorStorage,
    genocide: &'a GenocideRegistry,
}
impl Actors for LegacyActors<'_> {
    fn actor(&self, id: ActorId) -> Option<ActorRecord> {
        self.actors.get(id).cloned()
    }
    fn at(&self, coord: Coord) -> Option<ActorId> {
        self.actors
            .iter()
            .find_map(|(id, actor)| (actor.coord == coord && !actor.is_dead).then_some(id))
    }
    fn damage(&mut self, id: ActorId, damage: u32) -> Option<bool> {
        let actor = self.actors.get_mut(id)?;
        actor.hp = actor.hp.saturating_sub(damage);
        if actor.hp == 0 {
            actor.is_dead = true;
        }
        Some(actor.is_dead)
    }
    fn polymorph(&mut self, id: ActorId, def: &MonsterDef) {
        if let Some(actor) = self.actors.get_mut(id) {
            actor.species = Some(def.actor_species());
            actor.name = def.name.clone();
            actor.hp = def.base_hp;
            actor.max_hp = def.max_hp;
            actor.ac = def.ac;
            actor.speed = def.speed;
            actor.level = def.level;
        }
    }
    fn make_hostile(&mut self, id: ActorId) {
        if let Some(actor) = self.actors.get_mut(id) {
            actor.is_peaceful = false;
        }
    }
    fn guardians(&self, name: &str, include_sound: bool, ruleset: &Ruleset) -> Vec<ActorId> {
        self.actors
            .iter()
            .filter(|(_, actor)| {
                !actor.is_dead
                    && (actor.name.eq_ignore_ascii_case(name)
                        || (include_sound
                            && ruleset.monster_for_actor(actor).is_some_and(|def| {
                                def.msound == nethacked_data::MonsterSound::Guardian
                            })))
            })
            .map(|(id, _)| id)
            .collect()
    }
    fn spawn_initialized(&mut self, actor: ActorRecord) -> ActorId {
        // Preserve the preexisting restored SlotMap freelist normalization.
        *self.actors = serde_json::from_value(
            serde_json::to_value(&self.actors).expect("actor arena serializes"),
        )
        .expect("serialized actor arena restores");
        self.actors.insert(actor)
    }
    fn force_hostile_malign(&mut self, id: ActorId, malign: i32) {
        if let Some(actor) = self.actors.get_mut(id) {
            actor.is_peaceful = false;
            actor.malign = malign;
        }
    }
    fn gain_level(&mut self, id: ActorId, hp: u32, level: u32) {
        if let Some(actor) = self.actors.get_mut(id) {
            actor.max_hp = actor.max_hp.saturating_add(hp);
            actor.hp = actor.hp.saturating_add(hp);
            actor.level = level;
        }
    }
    fn genocided(&self, name: &str, glyph: char) -> bool {
        nethacked_core::genocide::is_genocided(self.genocide, name, glyph)
    }
}
struct LegacyGeography<'a>(&'a mut DungeonLevel);
impl GeographyFacts for LegacyGeography<'_> {
    fn tile(&self, coord: Coord) -> Tile {
        self.0.get_tile(coord).clone()
    }
    fn trajectory(&self, origin: Coord, dir: Direction, energy: u32) -> Vec<Coord> {
        nethacked_dungeon::trace_beam_path(self.0, origin, dir, energy)
    }
    fn engraving(&self, coord: Coord) -> Option<Engraving> {
        self.0.get_engraving(coord).cloned()
    }
}
impl Geography for LegacyGeography<'_> {
    fn reveal_secret_door(&mut self, coord: Coord) -> bool {
        let tile = self.0.get_tile_mut(coord);
        if matches!(tile, Tile::SecretDoor { .. }) {
            tile.reveal_secret_door();
            true
        } else {
            false
        }
    }
    fn collapse_drawbridge(&mut self, coord: Coord) {
        self.0.set_tile(coord, Tile::Moat);
    }
    fn break_door(&mut self, coord: Coord) {
        self.0.get_tile_mut(coord).break_door();
    }
    fn freeze_pool(&mut self, coord: Coord) {
        self.0.set_tile(coord, Tile::Pool { frozen: true });
    }
    fn erase_engraving(&mut self, coord: Coord) {
        self.0.remove_engraving(coord);
    }
}
struct LegacyClock<'a> {
    scheduler: &'a mut SchedulerState,
    timers: &'a mut ObjectTimerQueue,
}
impl WorldClock for LegacyClock<'_> {
    fn turn(&self) -> u64 {
        self.scheduler.turn
    }
}
impl Clock for LegacyClock<'_> {
    fn hero_act(&mut self) {
        self.scheduler.hero_act(NORMAL_SPEED);
    }
    fn start_corpse_timer(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
        objects: &impl Objects,
    ) -> Result<u64, ObjectTimerError> {
        self.timers.start_at(target, kind, due, |target| {
            objects.timer_target_exists(target)
        })
    }
    fn cancel_corpse_timers(&mut self, target: ObjectTimerTarget) {
        self.timers.cancel(target);
    }
}
struct LegacyHero<'a> {
    polymorphed: bool,
    role_id: Option<RoleId>,
    role_name: &'a str,
    race: RaceId,
    alignment: &'a mut i32,
    conducts: &'a mut ConductTracker,
    quest: &'a mut QuestState,
    favor: &'a mut i32,
    luck: &'a mut i32,
    protection: &'a mut u32,
    progress: &'a mut HeroProgress,
    power: &'a mut u32,
    max_power: &'a mut u32,
}
impl HeroFacts for LegacyHero<'_> {
    fn role_id(&self) -> Option<RoleId> {
        self.role_id
    }
    fn role_name(&self) -> &str {
        self.role_name
    }
    fn race(&self) -> RaceId {
        self.race
    }
    fn alignment_record(&self) -> i32 {
        *self.alignment
    }
}
impl Hero for LegacyHero<'_> {
    fn polymorphed(&self) -> bool {
        self.polymorphed
    }
    fn adjust_alignment(&mut self, delta: i32, limit: i32) {
        *self.alignment = nethacked_core::adjalign(*self.alignment, delta, limit);
    }
    fn record_kill(&mut self) {
        nethacked_core::conducts::record_kill(self.conducts);
    }
    fn quest_leader_killed(&self) -> bool {
        self.quest.killed_leader
    }
    fn quest_progress(&self) -> QuestProgress {
        self.quest.progress
    }
    fn mark_quest_leader_killed(&mut self) {
        self.quest.killed_leader = true;
    }
    fn defeat_quest_nemesis(&mut self) {
        nethacked_core::attack_nemesis(self.quest, 9999);
    }
    fn adjust_favor(&mut self, delta: i32) {
        *self.favor = nethacked_core::religion::clamp_favor(*self.favor + delta);
    }
    fn adjust_luck(&mut self, delta: i32) {
        *self.luck = nethacked_core::mines::clamp_luck(*self.luck + delta);
    }
    fn clear_divine_protection(&mut self) {
        *self.protection = 0;
    }
    fn credit_experience(&mut self, experience: u64) {
        self.progress.exp = self.progress.exp.saturating_add(experience);
    }
    fn experience(&self) -> u64 {
        self.progress.exp
    }
    fn level_max(&self) -> u32 {
        self.progress.level_max
    }
    fn constitution(&self) -> i32 {
        self.progress.attr_base[crate::progress::A_CON]
    }
    fn record_level_gain(&mut self, from: u32, hp: i32, energy: i32, experience: u64) {
        let idx = from as usize;
        if self.progress.hp_increments.len() <= idx {
            self.progress.hp_increments.resize(idx + 1, 0);
            self.progress.en_increments.resize(idx + 1, 0);
        }
        self.progress.hp_increments[idx] = hp;
        self.progress.en_increments[idx] = energy;
        *self.max_power = self.max_power.saturating_add(energy as u32);
        *self.power = self.power.saturating_add(energy as u32);
        self.progress.exp = experience;
        self.progress.level_max = self.progress.level_max.max(from + 1);
    }
}

/// Partitioned entrypoint: authorities supply bounded facts and operations
/// separately, so owner execution never reconstructs a World.
#[allow(clippy::too_many_arguments)]
pub(crate) fn zap_working<'a, G: Geography>(
    player_id: ActorId,
    selection: wand::Selection,
    dir: Direction,
    energy: u32,
    items: &mut ItemStorage,
    artifact_history: &mut BTreeSet<String>,
    cached: Vec<CachedItems<'a>>,
    billing: &BillingState,
    unpaid: &[(ItemId, u32)],
    cached_billing: Vec<CachedBilling<'a>>,
    actors: &mut ActorStorage,
    genocide: &GenocideRegistry,
    geography: &mut G,
    scheduler: &mut SchedulerState,
    timers: &mut ObjectTimerQueue,
    hero_polymorphed: bool,
    role_id: Option<RoleId>,
    role_name: &str,
    hero_race: RaceId,
    alignment: &mut i32,
    conducts: &mut ConductTracker,
    quest: &mut QuestState,
    favor: &mut i32,
    luck: &mut i32,
    protection: &mut u32,
    progress: &mut HeroProgress,
    power: &mut u32,
    max_power: &mut u32,
    rng: &mut ChaCha8Rng,
    ruleset: &Ruleset,
    locale: Locale,
    branch: BranchId,
    depth: usize,
) -> wand::WandOutcome {
    let session = Session {
        ruleset,
        locale,
        branch,
        depth,
    };
    let mut objects = LegacyObjects {
        items,
        artifact_history,
        cached,
        player: player_id,
        ruleset,
        billing,
        unpaid,
        cached_billing,
    };
    let mut actors = LegacyActors { actors, genocide };
    let mut clock = LegacyClock { scheduler, timers };
    let mut hero = LegacyHero {
        polymorphed: hero_polymorphed,
        role_id,
        role_name,
        race: hero_race,
        alignment,
        conducts,
        quest,
        favor,
        luck,
        protection,
        progress,
        power,
        max_power,
    };
    wand::zap_with_survivor(
        selection,
        player_id,
        dir,
        energy,
        &mut objects,
        &mut actors,
        geography,
        &mut hero,
        &mut clock,
        rng,
        &session,
    )
}

/// Typed failure of [`backfire_working`]; never silently swallowed (R-B1-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BackfireError {
    /// No player record: refused before any tail edit.
    MissingPlayer,
    /// The wand cannot be retired consistently. Pre-edit shapes (`StaleItem`
    /// for a missing wand record, `InvalidDefinition` for an unresolvable
    /// name) return before any text or draw. The post-damage shape (the
    /// retirement refused before publication) leaves the explosion text and
    /// damage applied, with no retirement, exercise or time.
    RetirementInconsistent(BillError),
}

/// How a [`backfire_working`] tail ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BackfireEnd {
    /// `Died` / `HeldUnhealthyForm`: no retirement, exercise or time.
    Terminal(LoseHpOutcome),
    /// The hero lived: the wand was retired, STR abused, time spent.
    Returned {
        outcome: LoseHpOutcome,
        disposal: WholeDisposal,
        exercise: StrExerciseOutcome,
    },
}

/// The body of C `backfire()` and its `dozap` continuation (zap.c:2604-2614,
/// 2647-2652) after the algorithm's successful cursed roll: explosion text,
/// `d(spe + 2, 6)`, `losehp(Maybe_Half_Phys(dmg))`, whole retirement without
/// dust, `exercise(A_STR, FALSE)`, then one action's time. `in_use`
/// (zap.c:2609) is not represented. Shared by both production callers.
#[allow(clippy::too_many_arguments)]
pub(crate) fn backfire_working<'a>(
    backfire: wand::Backfire,
    player: ActorId,
    ruleset: &Ruleset,
    locale: Locale,
    items: &mut ItemStorage,
    equipment: &mut super::equipment::EquipmentState,
    wielded: &mut Option<ItemId>,
    timers: &mut ObjectTimerQueue,
    billing: &mut BillingState,
    unpaid: &mut Vec<(ItemId, u32)>,
    cached_billing: Vec<CachedBilling<'a>>,
    actors: &mut ActorStorage,
    hero: &mut nethacked_types::Hero,
    progress: &mut HeroProgress,
    scheduler: &mut SchedulerState,
    rng: &mut ChaCha8Rng,
    events: &mut Vec<GameEvent>,
) -> Result<BackfireEnd, BackfireError> {
    // Unreachable after the algorithm's player read; refused before any edit.
    if !actors.contains_key(player) {
        return Err(BackfireError::MissingPlayer);
    }
    // zap.c:2610 `The(xname(otmp))`: canonical definition name (as the
    // lifetime finalizer); the q>1 plural is Rust-only. English only.
    let object = items
        .get(backfire.wand)
        .ok_or(BackfireError::RetirementInconsistent(BillError::StaleItem))?;
    let name = match &object.definition {
        Some(identity) => ruleset.item_for_definition(identity),
        None => ruleset.item(&object.name),
    }
    .ok_or(BackfireError::RetirementInconsistent(
        BillError::InvalidDefinition,
    ))?
    .name
    .clone();
    let noun = if object.quantity == 1 {
        name
    } else {
        match name.split_once(" of ") {
            Some((head, tail)) => format!("{head}s of {tail}"),
            None => format!("{name}s"),
        }
    };
    events.push(GameEvent::LogMessage {
        text: format!("The {noun} suddenly explodes!"),
    });
    // zap.c:2611 `d(otmp->spe + 2, 6)` over the post-charge spe.
    let mut sum = 0u32;
    for _ in 0..i32::from(backfire.post_charge) + 2 {
        sum += WandDraw::SignedDie(6).sample(rng);
    }
    let raw = sum as i32;
    // zap.c:2612 `Maybe_Half_Phys`: top-level hero inventory, wand included.
    let half = super::equipment::invent_confers_half_physical_damage(items.iter().filter_map(
        |(_, item)| (item.location == ItemLocation::CarriedBy(player)).then_some(item),
    ));
    let actor = actors.get_mut(player).ok_or(BackfireError::MissingPlayer)?;
    let outcome = crate::world::exploding_wand_losehp(hero, actor, raw, half, locale, events);
    if matches!(
        outcome,
        LoseHpOutcome::Died { .. } | LoseHpOutcome::HeldUnhealthyForm
    ) {
        return Ok(BackfireEnd::Terminal(outcome));
    }
    // zap.c:2613 `useupall(otmp)`: whole generation, no dust.
    let disposal = super::item_lifetime_legacy::retire_working(
        player,
        ruleset,
        items,
        equipment,
        wielded,
        &mut hero.quivered_item,
        timers,
        billing,
        unpaid,
        cached_billing,
        backfire.wand,
    )
    .map_err(BackfireError::RetirementInconsistent)?;
    // zap.c:2649: live form after the damage, tier after the retirement.
    let levitating = actors
        .get(player)
        .is_some_and(|actor| actor.intrinsics.levitation);
    let tier = crate::world::hero_encumbrance_parts(items, player, levitating, progress);
    let exercise = crate::world::exercise_str_abuse_parts(
        hero.polymorph.is_some(),
        progress,
        rng,
        tier,
        events,
    );
    // zap.c:2652 ECMD_TIME.
    scheduler.hero_act(NORMAL_SPEED);
    Ok(BackfireEnd::Returned {
        outcome,
        disposal,
        exercise,
    })
}

/// [`zap_working`] over the World's disjoint fields (the legacy caller).
fn zap_world(
    world: &mut SimulationWorld,
    selection: wand::Selection,
    dir: Direction,
    energy: u32,
) -> wand::WandOutcome {
    zap_working(
        world.player_id,
        selection,
        dir,
        energy,
        &mut world.arena.items,
        &mut world.arena.artifact_history,
        world
            .stored_levels
            .iter()
            .map(|(key, stored)| (*key, stored.items.as_slice()))
            .collect(),
        &world.billing,
        &world.unpaid_items,
        world
            .stored_levels
            .iter()
            .map(|(_, l)| (l.items.as_slice(), l.unpaid_items.as_slice()))
            .collect(),
        &mut world.arena.actors,
        &world.genocide_registry,
        &mut LegacyGeography(&mut world.level),
        &mut world.scheduler,
        &mut world.object_timers,
        world.hero.polymorph.is_some(),
        world.role_id,
        &world.role_name,
        world.hero_race,
        &mut world.alignment_record,
        &mut world.conducts,
        &mut world.quest_state,
        &mut world.divine_state.favor,
        &mut world.player_luck,
        &mut world.divine_protection,
        &mut world.progress,
        &mut world.player_pw,
        &mut world.player_max_pw,
        &mut world.rng,
        &world.ruleset,
        world.locale,
        world.current_branch,
        world.depth,
    )
}

/// [`backfire_working`] over the World's disjoint fields (the legacy caller).
fn backfire_world(
    world: &mut SimulationWorld,
    backfire: wand::Backfire,
    events: &mut Vec<GameEvent>,
) -> Result<BackfireEnd, BackfireError> {
    backfire_working(
        backfire,
        world.player_id,
        &world.ruleset,
        world.locale,
        &mut world.arena.items,
        &mut world.equipment,
        &mut world.wielded_item,
        &mut world.object_timers,
        &mut world.billing,
        &mut world.unpaid_items,
        world
            .stored_levels
            .iter()
            .map(|(_, l)| (l.items.as_slice(), l.unpaid_items.as_slice()))
            .collect(),
        &mut world.arena.actors,
        &mut world.hero,
        &mut world.progress,
        &mut world.scheduler,
        &mut world.rng,
        events,
    )
}

pub(super) fn zap(
    world: &mut SimulationWorld,
    selection: wand::Selection,
    dir: Direction,
    energy: u32,
) -> Vec<GameEvent> {
    let wand::WandOutcome {
        mut events,
        survivor,
        backfire,
        refusal,
    } = zap_world(world, selection, dir, energy);
    if refusal.is_some() {
        // The refusal line is already in `events`; nothing was charged.
        return events;
    }
    if let Some(backfire) = backfire {
        // Unreachable while the EQ03 S5 guard holds: nothing edits items or
        // billing between the preflight and the retirement. A line-and-stop
        // would retain the wand (excluded by R-B1-2) and diverge from the
        // facade, which discards the whole action, so this is fatal.
        if let Err(error) = backfire_world(world, backfire, &mut events) {
            panic!("wand backfire tail failed: {error:?}");
        }
        return events;
    }
    match super::item_lifetime_legacy::finalize(world, survivor) {
        Ok(Some(_)) => events.push(GameEvent::LogMessage {
            text: "Your wand turns to dust.".into(),
        }),
        Ok(None) => {}
        Err(_) => events.push(GameEvent::LogMessage {
            text: "The wand cannot be retired: its accounting is inconsistent.".into(),
        }),
    }
    events
}

pub(crate) fn spawn_random_at(
    world: &mut SimulationWorld,
    coord: Coord,
    branch: BranchId,
    depth: usize,
) -> Option<ActorId> {
    let session = Session {
        ruleset: &world.ruleset,
        locale: world.locale,
        branch: world.current_branch,
        depth: world.depth,
    };
    let objects = CreationObjects(&world.arena.items);
    let mut actors = LegacyActors {
        actors: &mut world.arena.actors,
        genocide: &world.genocide_registry,
    };
    let geography = CreationGeography(&world.level);
    let clock = CreationClock(&world.scheduler);
    let hero = CreationHero {
        role_id: world.role_id,
        role_name: &world.role_name,
        race: world.hero_race,
        alignment: world.alignment_record,
    };
    wand::creation::spawn_at(
        coord,
        branch,
        depth,
        world.player_id,
        &objects,
        &mut actors,
        &geography,
        &hero,
        &clock,
        &mut world.rng,
        &session,
    )
}

struct CreationObjects<'a>(&'a ItemStorage);
impl ObjectFacts for CreationObjects<'_> {
    fn carried(&self, actor: ActorId) -> Vec<ItemId> {
        self.0
            .iter()
            .filter_map(|(id, item)| {
                (item.location == ItemLocation::CarriedBy(actor)).then_some(id)
            })
            .collect()
    }
    fn object(&self, id: ItemId) -> Option<SelectedObject> {
        self.0.get(id).map(|item| SelectedObject {
            class: item.class,
            name: item.name.clone(),
            definition: item.definition.clone(),
            buc: item.buc,
            enchantment: item.enchantment,
        })
    }
    fn floor_kind(&self, coord: Coord, kind: ItemKindId, ruleset: &Ruleset) -> bool {
        self.0.iter().any(|(_, item)| {
            item.location == ItemLocation::Floor(coord)
                && ruleset
                    .item(&item.name)
                    .is_some_and(|def| def.id == Some(kind))
        })
    }
    fn has_amulet(&self, actor: ActorId) -> bool {
        self.carried(actor)
            .into_iter()
            .any(|id| self.0.get(id).is_some_and(super::items::is_real_amulet))
    }
}

struct CreationGeography<'a>(&'a DungeonLevel);
impl GeographyFacts for CreationGeography<'_> {
    fn tile(&self, coord: Coord) -> Tile {
        self.0.get_tile(coord).clone()
    }
    fn trajectory(&self, origin: Coord, dir: Direction, energy: u32) -> Vec<Coord> {
        nethacked_dungeon::trace_beam_path(self.0, origin, dir, energy)
    }
    fn engraving(&self, coord: Coord) -> Option<Engraving> {
        self.0.get_engraving(coord).cloned()
    }
}

struct CreationClock<'a>(&'a SchedulerState);
impl WorldClock for CreationClock<'_> {
    fn turn(&self) -> u64 {
        self.0.turn
    }
}
struct CreationHero<'a> {
    role_id: Option<RoleId>,
    role_name: &'a str,
    race: RaceId,
    alignment: i32,
}
impl HeroFacts for CreationHero<'_> {
    fn role_id(&self) -> Option<RoleId> {
        self.role_id
    }
    fn role_name(&self) -> &str {
        self.role_name
    }
    fn race(&self) -> RaceId {
        self.race
    }
    fn alignment_record(&self) -> i32 {
        self.alignment
    }
}

/// F-B1PRE-12 (action-only draws through `zap_working` + `backfire_working`
/// against a cloned RNG oracle) and F-B1PRE-16 (the tail's error contract).
#[cfg(test)]
mod b1_pre_tests {
    use super::*;
    use crate::{billing::WholeDisposal, progress::A_STR};
    use nethacked_data::CharacterConfig;
    use nethacked_types::{Buc, Locale, PolymorphForm};
    use rand::{Rng, SeedableRng};

    fn world() -> SimulationWorld {
        let mut w = SimulationWorld::new_with_character(33, CharacterConfig::default());
        let pid = w.player_id;
        w.locale = Locale::En;
        w.arena.actors.retain(|id, _| id == pid);
        w.arena.items.clear();
        w.unpaid_items.clear();
        w.billing = Default::default();
        w.equipment = Default::default();
        w.object_timers = Default::default();
        w.wielded_item = None;
        w.hero.quivered_item = None;
        w.hero.polymorph = None;
        w.level = DungeonLevel::new_solid(Tile::Room);
        w.arena.actors[pid].coord = Coord::new_unchecked(20, 10);
        set_hp(&mut w, 1000, 1000);
        w.scheduler.turn = 1;
        w.scheduler.hero_energy = 12;
        w.scheduler.hero_speed = 12;
        w
    }

    fn set_hp(w: &mut SimulationWorld, hp: i32, max_hp: i32) {
        let pid = w.player_id;
        w.hero.base_hp = hp;
        w.hero.base_max_hp = max_hp;
        w.arena.actors[pid].hp = hp as u32;
        w.arena.actors[pid].max_hp = max_hp as u32;
    }

    fn wand(w: &mut SimulationWorld, buc: Buc, spe: i8) -> ItemId {
        let mut object = w
            .ruleset
            .create_item_record_by_id(
                ItemKindId::WAN_FIRE,
                ItemLocation::CarriedBy(w.player_id),
                buc,
            )
            .unwrap();
        object.enchantment = spe;
        w.arena.spawn_item(object)
    }

    /// First seed whose gate draw is (or is not) the backfire roll.
    fn gate_seed(backfire: bool) -> ChaCha8Rng {
        (0u64..10_000)
            .map(ChaCha8Rng::seed_from_u64)
            .find(|rng| (WandDraw::Below(100).sample(&mut rng.clone()) == 0) == backfire)
            .expect("bounded seed search")
    }

    /// `rng` advanced by the action-owned draws: optional gate, `dice`
    /// SignedDie(6), optional exercise rn2(2).
    fn oracle(rng: &ChaCha8Rng, gate: bool, dice: usize, exercise: bool) -> ChaCha8Rng {
        let mut rng = rng.clone();
        if gate {
            WandDraw::Below(100).sample(&mut rng);
        }
        for _ in 0..dice {
            WandDraw::SignedDie(6).sample(&mut rng);
        }
        if exercise {
            let _ = rng.random_range(0..2u32);
        }
        rng
    }

    /// Runs the algorithm and, on a backfire, the tail; returns both results.
    fn run(
        w: &mut SimulationWorld,
    ) -> (
        wand::WandOutcome,
        Option<Result<BackfireEnd, BackfireError>>,
    ) {
        let mut outcome = zap_world(w, wand::Selection::First, Direction::East, 6);
        let tail = outcome.backfire.map(|backfire| {
            let mut events = std::mem::take(&mut outcome.events);
            let result = backfire_world(w, backfire, &mut events);
            outcome.events = events;
            result
        });
        (outcome, tail)
    }

    fn explosion() -> GameEvent {
        GameEvent::LogMessage {
            text: "The wand of fire suddenly explodes!".into(),
        }
    }

    #[test]
    fn f_b1_pre_12_positive_backfire_draws_exactly() {
        // positive2 [100,6,6,6,2]; positive1 [100,6,6,2]; spe127 n=128.
        for (spe, dice) in [(2i8, 3usize), (1, 2), (127, 128)] {
            let mut w = world();
            let id = wand(&mut w, Buc::Cursed, spe);
            w.rng = gate_seed(true);
            let expected = oracle(&w.rng, true, dice, true);
            let (outcome, tail) = run(&mut w);
            assert_eq!(
                outcome.backfire,
                Some(wand::Backfire {
                    wand: id,
                    post_charge: spe - 1
                }),
                "spe {spe}"
            );
            assert_eq!(outcome.survivor, None);
            assert_eq!(outcome.refusal, None);
            let Some(Ok(BackfireEnd::Returned {
                outcome: LoseHpOutcome::Survived,
                disposal: WholeDisposal::Unbilled { origin },
                exercise: StrExerciseOutcome::Drawn { .. },
            })) = tail
            else {
                panic!("spe {spe}: {tail:?}");
            };
            assert_eq!(origin, id);
            assert_eq!(outcome.events[0], explosion());
            assert!(w.arena.items.get(id).is_none());
            assert_eq!(w.rng, expected, "spe {spe}: action-only draws");
        }
    }

    #[test]
    fn f_b1_pre_12_terminal_and_polymorphed_skip_the_exercise_draw() {
        // Died: HP 2, spe1 -> d(2,6) >= 2.
        let mut w = world();
        set_hp(&mut w, 2, 50);
        let id = wand(&mut w, Buc::Cursed, 1);
        w.rng = gate_seed(true);
        let expected = oracle(&w.rng, true, 2, false);
        let scheduler = w.scheduler;
        let (outcome, tail) = run(&mut w);
        assert!(matches!(
            tail,
            Some(Ok(BackfireEnd::Terminal(LoseHpOutcome::Died { .. })))
        ));
        assert_eq!(
            outcome.events,
            vec![
                explosion(),
                GameEvent::LogMessage {
                    text: "You die...".into()
                }
            ]
        );
        assert_eq!(w.arena.items[id].enchantment, 0);
        assert_eq!(w.progress.attr_exercise[A_STR], 0);
        assert_eq!(w.scheduler, scheduler);
        assert_eq!(w.rng, expected);

        // Polymorphed: form absorbs, exercise returns before its draw.
        let mut w = world();
        w.hero.polymorph = Some(PolymorphForm {
            monster_id: usize::from(nethacked_data::MonsterSpeciesId::GOBLIN.0),
            hp: 30,
            max_hp: 30,
            duration: 100,
        });
        w.arena.actors[w.player_id].hp = 30;
        w.arena.actors[w.player_id].max_hp = 30;
        wand(&mut w, Buc::Cursed, 1);
        w.rng = gate_seed(true);
        let expected = oracle(&w.rng, true, 2, false);
        let (_, tail) = run(&mut w);
        assert!(matches!(
            tail,
            Some(Ok(BackfireEnd::Returned {
                outcome: LoseHpOutcome::Survived,
                exercise: StrExerciseOutcome::Polymorphed,
                ..
            }))
        ));
        assert_eq!(w.rng, expected);
    }

    #[test]
    fn f_b1_pre_12_non_backfire_and_noncursed_draws() {
        // Cursed, gate roll != 0: exactly one Below(100), then the beam.
        let mut w = world();
        let id = wand(&mut w, Buc::Cursed, 2);
        w.rng = gate_seed(false);
        let expected = oracle(&w.rng, true, 0, false);
        let (outcome, tail) = run(&mut w);
        assert!(outcome.backfire.is_none() && tail.is_none());
        assert_eq!(outcome.survivor, Some(id));
        assert!(matches!(
            outcome.events[0],
            GameEvent::BeamPropagated { .. }
        ));
        assert_eq!(w.rng, expected);

        // Uncursed and blessed: no action-owned draw.
        for buc in [Buc::Uncursed, Buc::Blessed] {
            let mut w = world();
            wand(&mut w, buc, 2);
            w.rng = gate_seed(true);
            let expected = w.rng.clone();
            let (outcome, tail) = run(&mut w);
            assert!(outcome.backfire.is_none() && tail.is_none(), "{buc:?}");
            assert_eq!(w.rng, expected, "{buc:?}");
        }
    }

    #[test]
    fn f_b1_pre_12_refusal_draws_nothing() {
        // Duplicate unpaid tuple (DuplicateLedger, billing.rs:165-173) and a
        // definition-less unknown-name wand (InvalidDefinition, :126-130).
        for (duplicate, error) in [
            (true, BillError::DuplicateLedger),
            (false, BillError::InvalidDefinition),
        ] {
            let mut w = world();
            let id = wand(&mut w, Buc::Cursed, 2);
            if duplicate {
                w.unpaid_items.push((id, 30));
                w.unpaid_items.push((id, 30));
            } else {
                w.arena.items[id].definition = None;
                w.arena.items[id].name = "wand of unknown provenance".into();
                assert!(w.ruleset.item("wand of unknown provenance").is_none());
            }
            w.rng = gate_seed(true);
            let before = serde_json::to_vec(&w).unwrap();
            let (outcome, tail) = run(&mut w);
            assert_eq!(
                outcome.refusal,
                Some(wand::WandRefusal::BackfireRetirement(error.clone())),
                "{error:?}"
            );
            assert!(outcome.backfire.is_none() && outcome.survivor.is_none() && tail.is_none());
            assert_eq!(
                outcome.events,
                vec![GameEvent::LogMessage {
                    text: "You cannot zap that wand: its accounting is inconsistent.".into()
                }]
            );
            assert_eq!(serde_json::to_vec(&w).unwrap(), before, "{error:?}");
        }
    }

    fn retirement_bytes(w: &SimulationWorld) -> Vec<u8> {
        serde_json::to_vec(&(
            &w.arena.items,
            &w.billing,
            &w.unpaid_items,
            &w.equipment,
            w.wielded_item,
            w.hero.quivered_item,
            &w.object_timers,
        ))
        .unwrap()
    }

    #[test]
    fn f_b1_pre_16_post_damage_retirement_error_contract() {
        let mut w = world();
        let id = wand(&mut w, Buc::Cursed, 2);
        w.unpaid_items.push((id, 30));
        w.wielded_item = Some(id);
        w.hero.quivered_item = Some(id);
        w.start_object_timer(ObjectTimerTarget::Active(id), ObjectTimerKind::RotCorpse, 9)
            .unwrap();
        w.rng = gate_seed(true);
        // The algorithm's preflight passes and the gate fires.
        let mut outcome = zap_world(&mut w, wand::Selection::First, Direction::East, 6);
        let backfire = outcome.backfire.take().expect("backfire");
        assert!(outcome.refusal.is_none());
        // Ledger corrupted between the preflight and the retirement.
        w.unpaid_items.push((id, 30));
        let before = retirement_bytes(&w);
        let scheduler = w.scheduler;
        let aexe = w.progress.attr_exercise;
        let expected = oracle(&w.rng, false, 3, false);
        let mut events = Vec::new();
        assert_eq!(
            backfire_world(&mut w, backfire, &mut events),
            Err(BackfireError::RetirementInconsistent(
                BillError::DuplicateLedger
            ))
        );
        assert_eq!(retirement_bytes(&w), before);
        assert_eq!(w.rng, expected, "dice only, no rn2(2)");
        assert_eq!(w.scheduler, scheduler);
        assert_eq!(w.progress.attr_exercise, aexe);
        // Documented tail contract: explosion and damage remain applied.
        assert_eq!(events, vec![explosion()]);
        assert!(w.arena.actors[w.player_id].hp < 1000);

        // Sub-case: missing player record -> refused before any tail edit.
        let mut w = world();
        wand(&mut w, Buc::Cursed, 2);
        w.rng = gate_seed(true);
        let mut outcome = zap_world(&mut w, wand::Selection::First, Direction::East, 6);
        let backfire = outcome.backfire.take().expect("backfire");
        let pid = w.player_id;
        w.arena.actors.remove(pid);
        let before = serde_json::to_vec(&w).unwrap();
        let mut events = Vec::new();
        assert_eq!(
            backfire_world(&mut w, backfire, &mut events),
            Err(BackfireError::MissingPlayer)
        );
        assert!(events.is_empty());
        assert_eq!(serde_json::to_vec(&w).unwrap(), before);
    }
}

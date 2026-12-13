//! Borrowed compatibility adapters. No adapter retains the legacy host.
use super::item_lifetime_legacy::CachedBilling;
use super::wand::{self, ports::*};
use crate::StoredLevel;
use crate::{
    billing::{BillCreditor, BillError, BillingState, WholeDisposal},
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
use nethacked_data::WandDir;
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
    next_link: &'a mut u64,
    cached: Vec<CachedItems<'a>>,
    // Read-only backfire retirement preflight facts.
    player: ActorId,
    ruleset: &'a Ruleset,
    // Read by the backfire preflight; written only by the usage debit.
    billing: &'a mut BillingState,
    unpaid: &'a [(ItemId, u32)],
    cached_billing: Vec<CachedBilling<'a>>,
    // [`ZapPreflight::shop`].
    shop: Option<(ActorId, bool)>,
    /// What the zap's kills leave, for the world to make; `None` makes them
    /// in the effect.
    kill_drops: Option<&'a mut Vec<KillDrop>>,
}
impl ObjectFacts for LegacyObjects<'_> {
    fn carried(&self, actor: ActorId) -> Vec<ItemId> {
        let mut ids: Vec<ItemId> = self
            .items
            .iter()
            .filter_map(|(id, item)| {
                (item.location == ItemLocation::CarriedBy(actor)).then_some(id)
            })
            .collect();
        nethacked_arena::sort_invent(self.items, &mut ids);
        ids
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
        let id = self.items.insert(item);
        nethacked_arena::relink(self.items, self.next_link, id);
        id
    }
    fn defers_kill_drops(&self) -> bool {
        self.kill_drops.is_some()
    }
    fn defer_kill_drop(&mut self, drop: KillDrop) {
        if let Some(drops) = self.kill_drops.as_mut() {
            drops.push(drop);
        }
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
    fn unpaid_usage(&self, id: ItemId) -> Option<UnpaidUsage> {
        let (shopkeeper, dunce_or_tourist) = self.shop?;
        // world.rs `get_unpaid_cost`: the active ledger's base priced through
        // C `get_cost` (shk.c:2877) for the current hero (economy.rs
        // `shop_buy_price`).
        let (_, base) = self.unpaid.iter().find(|(i, _)| *i == id)?;
        Some(UnpaidUsage {
            shopkeeper,
            cost: nethacked_core::buy_price(
                *base,
                super::economy::DEFAULT_CHARISMA,
                dunce_or_tourist,
                false,
                false,
                false,
            ),
        })
    }
    fn record_usage_debit(&mut self, creditor: BillCreditor, amount: u32) {
        crate::billing::add_usage_debit(self.billing, creditor, amount);
    }
    /// Both production routes (the legacy World and the item-effects facade)
    /// apply the source signed charge law (zap.c:2514-2522) to every valid
    /// wand; [`Objects::spend_positive_charge`] writes any signed charge.
    fn source_charge_policy(&self) -> bool {
        true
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
        nethacked_arena::fmon_order(self.actors)
            .into_iter()
            .filter(|id| {
                let actor = &self.actors[*id];
                !actor.is_dead
                    && (actor.name.eq_ignore_ascii_case(name)
                        || (include_sound
                            && ruleset.monster_for_actor(actor).is_some_and(|def| {
                                def.msound == nethacked_data::MonsterSound::Guardian
                            })))
            })
            .collect()
    }
    fn spawn_initialized(&mut self, actor: ActorRecord) -> ActorId {
        nethacked_arena::spawn_newest(self.actors, actor)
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
struct LegacyGeography<'a> {
    level: &'a mut DungeonLevel,
    shown: &'a mut Vec<Disclosure>,
}
impl GeographyFacts for LegacyGeography<'_> {
    fn tile(&self, coord: Coord) -> Tile {
        self.level.get_tile(coord).clone()
    }
    fn trajectory(&self, origin: Coord, dir: Direction, energy: u32) -> Vec<Coord> {
        nethacked_dungeon::trace_beam_path(self.level, origin, dir, energy)
    }
    fn engraving(&self, coord: Coord) -> Option<Engraving> {
        self.level.get_engraving(coord).cloned()
    }
}
impl Geography for LegacyGeography<'_> {
    fn disclose(&mut self, shown: Disclosure) {
        self.shown.push(shown);
    }
    fn reveal_secret_door(&mut self, coord: Coord) -> bool {
        let tile = self.level.get_tile_mut(coord);
        if matches!(tile, Tile::SecretDoor { .. }) {
            tile.reveal_secret_door();
            true
        } else {
            false
        }
    }
    fn collapse_drawbridge(&mut self, coord: Coord) {
        self.level.set_tile(coord, Tile::Moat);
    }
    fn break_door(&mut self, coord: Coord) {
        self.level.get_tile_mut(coord).break_door();
    }
    fn freeze_pool(&mut self, coord: Coord) {
        self.level.set_tile(coord, Tile::Pool { frozen: true });
    }
    fn erase_engraving(&mut self, coord: Coord) {
        self.level.remove_engraving(coord);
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
    preflight: ZapPreflight,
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
        crate::end::more_experienced(self.progress, experience, 0);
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
    fn overtaxed(&self) -> bool {
        self.preflight.overtaxed
    }
    fn wisdom_exercise(&self) -> Option<i32> {
        can_exercise_wisdom(self.progress).then_some(self.preflight.wisdom)
    }
    fn exercise_wisdom(&mut self, gained: bool) {
        usage_fee_wisdom_gain(self.progress, gained);
    }
    fn hallucinating(&self) -> bool {
        self.preflight.hallucinating
    }
    fn wand_of_nothing_dir(&self) -> Option<WandDir> {
        self.preflight.nothing_dir
    }
}

use crate::exercise::AVAL;

/// C `exercise(A_WIS, TRUE)` (attrib.c:488-518) for the zap: the usage fee
/// (shk.c:5730) and `weffects` (zap.c:3436). False when `abs(AEXE(A_WIS)) >=
/// AVAL` (attrib.c:499): no draw, no state change. A_WIS is exercised even
/// while polymorphed (attrib.c:495-497), and it never reports encumbrance
/// (attrib.c:516). The shk.c:5727 guard (hero `Deaf`, shopkeeper `muteshk`)
/// is not modelled: the fee's exercise always runs.
fn can_exercise_wisdom(progress: &HeroProgress) -> bool {
    i32::from(progress.attr_exercise[crate::progress::A_WIS]).abs() < AVAL
}

/// attrib.c:509 TRUE arm: `AEXE(A_WIS) += (rn2(19) > ACURR(A_WIS))`, the
/// comparison already made by the caller over the drawn roll.
fn usage_fee_wisdom_gain(progress: &mut HeroProgress, gained: bool) {
    use crate::progress::A_WIS;
    progress.attr_exercise[A_WIS] += i8::from(gained);
}

/// Facts read before the zap algorithm runs, shared by both production
/// routes: the capacity guard (zap.c:2636-2637), the hero's shop for the
/// usage fee (shk.c:5695-5700) and the fee's currency (invent.c:1550).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ZapPreflight {
    /// `near_capacity() >= EXT_ENCUMBER` (hack.c:4401, hack.h:462).
    pub(crate) overtaxed: bool,
    /// The live shopkeeper of the shop whose interior the hero stands in,
    /// with the dunce/tourist price surcharge (shk.c:2947-2951).
    pub(crate) shop: Option<(ActorId, bool)>,
    /// C `Hallucination` (youprop.h:120, [`SimulationWorld::hallucination`]).
    pub(crate) hallucinating: bool,
    /// C `Blind` ([`SimulationWorld::blind`]), for [`Session::hero_blind`].
    pub(crate) blind: bool,
    /// C `ACURR(A_WIS)`, what `exercise` compares its draw with.
    pub(crate) wisdom: i32,
    /// C `objects[WAN_NOTHING].oc_dir` of this game (o_init.c:234); `None`
    /// on a route without a game's object table (the catalog's direction).
    pub(crate) nothing_dir: Option<WandDir>,
}

/// Computes [`ZapPreflight`] from the split borrows both routes hold.
/// The tier is [`crate::world::hero_encumbrance_parts`] (identical to
/// `hero_encumbrance`, inventory.rs:38-43). The shop predicate restates
/// movement.rs `bump_peaceful`: a `Shop` room under the hero (interior only)
/// and the first live `shopkeeper` actor inside it. The surcharge restates
/// economy.rs `hero_dunce_or_tourist`. The hero's C `Levitation`, `Blind`
/// and `Hallucination` come from the World's predicates.
pub(crate) fn zap_preflight(
    player: ActorId,
    items: &ItemStorage,
    actors: &ActorStorage,
    (load, blind, hallucinating): (crate::exercise::Load, bool, bool),
    progress: &HeroProgress,
    level: &DungeonLevel,
    role_name: &str,
) -> ZapPreflight {
    let hero = actors.get(player);
    let overtaxed = crate::world::hero_encumbrance_parts(items, player, load, progress)
        >= nethacked_core::inventory::EncumbranceTier::Overtaxed;
    let shop = hero.and_then(|hero| {
        let room = level
            .room_at(hero.coord)
            .filter(|room| room.room_type == nethacked_dungeon::RoomType::Shop)?;
        let (shopkeeper, _) = actors.iter().find(|(_, actor)| {
            !actor.is_dead && actor.name == "shopkeeper" && room.contains_inner(actor.coord)
        })?;
        let dunce_cap = items.iter().any(|(_, item)| {
            item.location == ItemLocation::CarriedBy(player)
                && item.name.eq_ignore_ascii_case("dunce cap")
        });
        let dunce_or_tourist = nethacked_core::dunce_or_tourist_surcharge(
            dunce_cap,
            role_name == "Tourist",
            hero.level,
            false,
        );
        Some((shopkeeper, dunce_or_tourist))
    });
    ZapPreflight {
        overtaxed,
        shop,
        hallucinating,
        blind,
        // without bonuses and temporary changes; `zap_world` has them
        wisdom: progress.attr_base[crate::progress::A_WIS].clamp(3, 25),
        nothing_dir: None,
    }
}

/// The [`Session`] of a zap: its level, and what the hero sees as it starts.
fn zap_session<'a>(
    ruleset: &'a Ruleset,
    locale: Locale,
    (branch, depth, level_difficulty): (BranchId, usize, i32),
    (hero_blind, unspotted): (bool, &'a [ActorId]),
) -> Session<'a> {
    Session {
        ruleset,
        locale,
        branch,
        depth,
        level_difficulty,
        hero_blind,
        unspotted,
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
    next_link: &mut u64,
    cached: Vec<CachedItems<'a>>,
    billing: &mut BillingState,
    unpaid: &[(ItemId, u32)],
    cached_billing: Vec<CachedBilling<'a>>,
    actors: &mut ActorStorage,
    genocide: &GenocideRegistry,
    geography: &mut G,
    scheduler: &mut SchedulerState,
    timers: &mut ObjectTimerQueue,
    preflight: ZapPreflight,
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
    session: Session<'_>,
    kill_drops: Option<&mut Vec<KillDrop>>,
) -> wand::WandOutcome {
    let ruleset = session.ruleset;
    let mut objects = LegacyObjects {
        items,
        artifact_history,
        next_link,
        cached,
        player: player_id,
        ruleset,
        billing,
        unpaid,
        cached_billing,
        shop: preflight.shop,
        kill_drops,
    };
    let mut actors = LegacyActors { actors, genocide };
    let mut clock = LegacyClock { scheduler, timers };
    let mut hero = LegacyHero {
        polymorphed: hero_polymorphed,
        preflight,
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

/// The name of `object` by its definition, for the owner route, which has no
/// discoveries to name a look by: C makeplural on the leading noun of an
/// " of " compound. English only.
pub(super) fn definition_noun(ruleset: &Ruleset, object: &ItemRecord) -> Option<String> {
    let def = match &object.definition {
        Some(identity) => ruleset.item_for_definition(identity),
        None => ruleset.item(&object.name),
    };
    let name = &def?.name;
    Some(match name.split_once(" of ") {
        _ if object.quantity == 1 => name.clone(),
        Some((head, tail)) => format!("{head}s of {tail}"),
        None => format!("{name}s"),
    })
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
    explodes: Option<String>,
    player: ActorId,
    (load, half): (crate::exercise::Load, bool),
    ruleset: &Ruleset,
    locale: Locale,
    items: &mut ItemStorage,
    worn: &mut dyn crate::item_lifetime::Unwear,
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
    // zap.c:2610 `The(xname(otmp))`: the line of a caller that knows the look
    let object = items
        .get(backfire.wand)
        .ok_or(BackfireError::RetirementInconsistent(BillError::StaleItem))?;
    let noun = definition_noun(ruleset, object).ok_or(BackfireError::RetirementInconsistent(
        BillError::InvalidDefinition,
    ))?;
    let text = explodes.unwrap_or_else(|| format!("The {noun} suddenly explodes!"));
    events.push(GameEvent::LogMessage { text });
    // zap.c:2611 `d(otmp->spe + 2, 6)` over the post-charge spe.
    let mut sum = 0u32;
    for _ in 0..i32::from(backfire.post_charge) + 2 {
        sum += WandDraw::SignedDie(6).sample(rng);
    }
    let raw = sum as i32;
    // zap.c:2612 `Maybe_Half_Phys`: `half` is C `Half_physical_damage`.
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
        worn,
        timers,
        billing,
        unpaid,
        cached_billing,
        backfire.wand,
    )
    .map_err(BackfireError::RetirementInconsistent)?;
    // zap.c:2649: live form after the damage, tier after the retirement.
    let tier = crate::world::hero_encumbrance_parts(items, player, load, progress);
    let exercise = crate::world::exercise_str_abuse_parts(
        hero.polymorph.is_some(),
        progress,
        rng,
        tier,
        locale,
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

/// [`zap_preflight`] over the World, with the hero's real `ACURR(A_WIS)`.
fn world_preflight(world: &SimulationWorld) -> ZapPreflight {
    ZapPreflight {
        wisdom: world.acurr(crate::Attr::Wis),
        nothing_dir: Some(world.wan_nothing_oc_dir()),
        ..zap_preflight(
            world.player_id,
            &world.arena.items,
            &world.arena.actors,
            (world.load(), world.blind(), world.hallucination()),
            &world.progress,
            &world.level,
            &world.role_name,
        )
    }
}

/// The items of every stored level, by level, for a zap's cached facts.
fn stored_items(levels: &[((BranchId, usize), StoredLevel)]) -> Vec<CachedItems<'_>> {
    levels
        .iter()
        .map(|(key, stored)| (*key, stored.items.as_slice()))
        .collect()
}

/// The items and unpaid lists of every stored level, for a zap's billing.
fn stored_billing(levels: &[((BranchId, usize), StoredLevel)]) -> Vec<CachedBilling<'_>> {
    levels
        .iter()
        .map(|(_, l)| (l.items.as_slice(), l.unpaid_items.as_slice()))
        .collect()
}

/// [`zap_working`] over the World's disjoint fields (the legacy caller).
/// `shown` collects what may tell the hero her wand.
fn zap_world(
    world: &mut SimulationWorld,
    selection: wand::Selection,
    dir: Direction,
    energy: u32,
    shown: &mut Vec<Disclosure>,
) -> wand::WandOutcome {
    let preflight = world_preflight(world);
    let difficulty = world.level_difficulty(world.current_branch, world.depth);
    let mut kill_drops = Vec::new();
    let level = (world.current_branch, world.depth, difficulty);
    let sight = (preflight.blind, &world.unspotted_monsters()[..]);
    let session = zap_session(&world.ruleset, world.locale, level, sight);
    let outcome = zap_working(
        world.player_id,
        selection,
        dir,
        energy,
        &mut world.arena.items,
        &mut world.arena.artifact_history,
        &mut world.arena.next_link,
        stored_items(&world.stored_levels),
        &mut world.billing,
        &world.unpaid_items,
        stored_billing(&world.stored_levels),
        &mut world.arena.actors,
        &world.genocide_registry,
        &mut LegacyGeography {
            level: &mut world.level,
            shown,
        },
        &mut world.scheduler,
        &mut world.object_timers,
        preflight,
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
        session,
        Some(&mut kill_drops),
    );
    // C makes a kill's corpse where the monster dies; here the zap is over
    // first (not modelled: the draws of a later target of the same beam).
    for drop in kill_drops {
        world.leave_kill_drop(drop);
    }
    outcome
}

/// [`backfire_working`] over the World's disjoint fields (the legacy caller).
fn backfire_world(
    world: &mut SimulationWorld,
    backfire: wand::Backfire,
    events: &mut Vec<GameEvent>,
) -> Result<BackfireEnd, BackfireError> {
    let explodes = world.suddenly_explodes(backfire.wand);
    backfire_working(
        backfire,
        Some(explodes),
        world.player_id,
        (world.load(), world.half_physical_damage()),
        &world.ruleset,
        world.locale,
        &mut world.arena.items,
        &mut crate::item_lifetime::WornRefs {
            worn: &mut world.worn,
            props: &mut world.hero_props,
            wizard: world.role_id == Some(nethacked_data::RoleId::Wizard),
        },
        &mut world.object_timers,
        &mut world.billing,
        &mut world.unpaid_items,
        stored_billing(&world.stored_levels),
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
    let mut shown = Vec::new();
    let wand::WandOutcome {
        mut events,
        survivor,
        backfire,
        refusal,
    } = zap_world(world, selection, dir, energy, &mut shown);
    if refusal.is_some() {
        // The refusal line is already in `events`; nothing was charged.
        return events;
    }
    if let Some(backfire) = backfire {
        // Unreachable while the EQ03 S5 guard holds: nothing edits items or
        // billing between the preflight and the retirement. A line-and-stop
        // would retain the wand (excluded by R-B1-2) and diverge from the
        // facade, which discards the whole action, so this is fatal.
        let end = backfire_world(world, backfire, &mut events)
            .unwrap_or_else(|error| panic!("wand backfire tail failed: {error:?}"));
        world.end_after_backfire(&end, &mut events);
        return events;
    }
    world.newexplevel(&mut events);
    // C xkilled -> newexplevel, once per zap.
    if let Some(wand) = survivor {
        if shown.contains(&Disclosure::Wishing) {
            world.zap_wishing(wand, &mut events);
            return events;
        }
        world.zap_discloses(wand, &shown);
        turn_to_dust(world, wand, &mut events);
    }
    events
}

/// zap.c:2677-2679 `if (obj && obj->spe < 0)`: only a surviving negative-charge
/// wand reaches the accepted LIFE finalizer, which emits the dust line itself.
/// The test keeps the others (including definition-less ones the finalizer
/// would refuse before its sign check, world.rs:1001-1003) away from it.
pub(super) fn turn_to_dust(world: &mut SimulationWorld, wand: ItemId, events: &mut Vec<GameEvent>) {
    let object = world.arena.items.get(wand);
    let spent = object.is_some_and(|object| object.enchantment < 0);
    if spent && world.finalize_wand_lifetime(Some(wand), events).is_err() {
        events.push(GameEvent::LogMessage {
            text: "The wand cannot be retired: its accounting is inconsistent.".into(),
        });
    }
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
        branch,
        depth,
        level_difficulty: world.level_difficulty(branch, depth),
        hero_blind: world.blind(),
        unspotted: &[],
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
        let mut ids: Vec<ItemId> = self
            .0
            .iter()
            .filter_map(|(id, item)| {
                (item.location == ItemLocation::CarriedBy(actor)).then_some(id)
            })
            .collect();
        nethacked_arena::sort_invent(self.0, &mut ids);
        ids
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

#[cfg(test)]
mod b1_pre_tests;

#[cfg(test)]
mod p1_pre_tests;

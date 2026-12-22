//! Persisted object timeouts on the scheduler's world clock.
//!
//! NetHack-5.0.0_Released SHA 16ff59115315917b93185d026aeefea06db9b0f4:
//! timeout.c:2222-2291,2467-2482,2660-2725; do.c:1816-1823.
//! Generated corpse recipes install into this owner without additional draws.
//! Selected corpse transfers and absence-only legacy scheduling share this
//! owner. Ordinary rot deletes the body; ordinary Troll revival shares it.

use crate::{GameEvent, SimulationWorld};
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_types::BranchId;
use serde::{Deserialize, Serialize};

mod queue;
mod spots;
pub use queue::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectTimerError {
    MissingObject,
    Duplicate,
    ClockOverflow,
    SerialOverflow,
}

impl SimulationWorld {
    /// Compatibility migration only for saves lacking the entire timer owner.
    /// Iterate active arena, then cached levels/items in their persisted order;
    /// preserve body identity, elapsed age, traits, sex and norevive verbatim.
    pub(crate) fn migrate_absent_corpse_timers(&mut self) -> Result<(), ObjectTimerError> {
        use nethacked_data::corpses::{
            CorpseDefinition as Definition, CorpseTimeoutRecipe as Recipe,
        };
        let mut candidates: Vec<_> = self
            .arena
            .items
            .iter()
            .filter(|(_, item)| {
                item.is_corpse()
                    && !nethacked_arena::frozen_in_ice_box(item, |parent| {
                        self.arena.items.get(parent)
                    })
            })
            .map(|(id, item)| {
                (
                    ObjectTimerTarget::Active(id),
                    self.current_branch,
                    self.depth,
                    item.clone(),
                )
            })
            .collect();
        for ((branch, depth), stored) in &self.stored_levels {
            for (id, item) in &stored.items {
                if item.is_corpse()
                    && !nethacked_arena::frozen_in_ice_box(item, |parent| {
                        stored
                            .items
                            .iter()
                            .find(|(id, _)| *id == parent)
                            .map(|(_, item)| item)
                    })
                {
                    candidates.push((
                        ObjectTimerTarget::Cached {
                            branch: *branch,
                            depth: *depth,
                            item: *id,
                        },
                        *branch,
                        *depth,
                        item.clone(),
                    ));
                }
            }
        }
        let rs = std::sync::Arc::clone(&self.ruleset);
        for (target, branch, depth, item) in candidates {
            let (caller, _) = self.item_birth_context(branch, depth, false);
            let ctx = nethacked_core::corpse_timeout::CorpseTimeoutContext {
                elapsed_age: item.corpse_age,
                moves: caller.moves,
                hero_level: caller.hero_level,
                in_mklev: false,
            };
            let recipe = match rs.corpse_body_definition(&item) {
                Definition::Owned(def) => {
                    nethacked_data::corpses::sample_corpse_timeout(def, ctx, |n| self.rn2(n) as _)
                }
                Definition::OrdinaryUnspecified => Some(Recipe::Rot {
                    sampled_at: ctx.moves,
                    delay: nethacked_core::corpse_timeout::initial_rot_delay(ctx, |n| {
                        self.rn2(n) as _
                    }),
                }),
                Definition::Unresolved => continue,
            };
            let (kind, sampled_at, delay) = match recipe {
                Some(Recipe::Rot { sampled_at, delay }) => {
                    (ObjectTimerKind::RotCorpse, sampled_at, delay)
                }
                Some(Recipe::Revive { sampled_at, delay }) => {
                    (ObjectTimerKind::ReviveMonster, sampled_at, delay)
                }
                // Rider replacement needs its own source family; never generic rot.
                Some(Recipe::UnsupportedRider) | None => continue,
            };
            self.start_object_timer_at(target, kind, sampled_at.checked_add_signed(delay))?;
        }
        Ok(())
    }

    /// C pickup.c:2644–2663,2758–2797 acts on the selected object only.
    /// Moving an enclosing container never changes descendant corpse timers.
    pub(crate) fn corpse_freeze_snapshot(&self, root: ItemId) -> Vec<(ItemId, bool)> {
        let Some(item) = self.arena.items.get(root).filter(|item| item.is_corpse()) else {
            return Vec::new();
        };
        vec![(
            root,
            nethacked_arena::frozen_in_ice_box(item, |parent| self.arena.items.get(parent)),
        )]
    }

    /// C `removed_from_icebox`, and the freezing of an ice box's `in_container`:
    /// only the direct-parent transition; age stays, recipes use the game clock.
    pub(crate) fn apply_corpse_freeze_transitions(&mut self, before: Vec<(ItemId, bool)>) {
        use nethacked_data::corpses::{
            CorpseDefinition as Definition, CorpseTimeoutRecipe as Recipe,
        };
        use nethacked_data::monsters::CorpseThawPolicy;
        let rs = std::sync::Arc::clone(&self.ruleset);
        for (id, was_frozen) in before {
            let Some(item) = self.arena.items.get(id).cloned() else {
                continue;
            };
            let frozen =
                nethacked_arena::frozen_in_ice_box(&item, |parent| self.arena.items.get(parent));
            if frozen == was_frozen {
                continue;
            }
            let target = ObjectTimerTarget::Active(id);
            if frozen {
                self.cancel_object_timers(target);
                // C pickup.c:2648–2663 tests BODY Ice Troll, not saved species.
                if matches!(rs.corpse_body_definition(&item), Definition::Owned(def)
                    if def.corpse_thaw_policy == CorpseThawPolicy::IceTroll)
                {
                    if let Some(traits) = self.arena.items[id].saved_monster_traits.as_mut() {
                        traits.actor.is_cancelled = false;
                    }
                }
                continue;
            }
            let no_revive = match rs.corpse_revival_definition(&item) {
                Definition::Owned(def) => def.corpse_thaw_policy == CorpseThawPolicy::Ordinary,
                Definition::OrdinaryUnspecified => true,
                // Explicitly unsupported original keys: no body/name guess.
                Definition::Unresolved => continue,
            };
            let body = rs.corpse_body_definition(&item);
            if matches!(body, Definition::Unresolved) {
                continue;
            }
            self.arena.items[id].corpse_no_revive = no_revive;
            self.cancel_object_timers(target);
            let (ctx, _) = self.item_birth_context(self.current_branch, self.depth, false);
            let ctx = nethacked_core::corpse_timeout::CorpseTimeoutContext {
                elapsed_age: item.corpse_age,
                moves: ctx.moves,
                hero_level: ctx.hero_level,
                in_mklev: false,
            };
            let recipe = match body {
                Definition::Owned(def) => {
                    nethacked_data::corpses::sample_corpse_timeout(def, ctx, |n| self.rn2(n) as _)
                }
                Definition::OrdinaryUnspecified => Some(Recipe::Rot {
                    sampled_at: ctx.moves,
                    delay: nethacked_core::corpse_timeout::initial_rot_delay(ctx, |n| {
                        self.rn2(n) as _
                    }),
                }),
                Definition::Unresolved => unreachable!("checked supplied body key above"),
            };
            let (kind, sampled_at, delay) = match recipe {
                Some(Recipe::Rot { sampled_at, delay }) => {
                    (ObjectTimerKind::RotCorpse, sampled_at, delay)
                }
                Some(Recipe::Revive { sampled_at, delay }) => {
                    (ObjectTimerKind::ReviveMonster, sampled_at, delay)
                }
                Some(Recipe::UnsupportedRider) | None => continue,
            };
            self.start_object_timer_at(target, kind, sampled_at.checked_add_signed(delay))
                .expect("thawed corpse deadline fits the world clock");
        }
    }

    /// C start_timer: one timer per object/callback pair, moves + delay.
    /// No RNG, age reset or implicit scheduling occurs here.
    pub fn start_object_timer(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        delay: u64,
    ) -> Result<u64, ObjectTimerError> {
        let due = self.scheduler.turn.checked_add(delay);
        self.start_object_timer_at(target, kind, due)
    }

    /// C's signed `long when` permits zero and negative initial rot delays.
    /// Preserve valid past deadlines; reject unrepresentable absolute clocks.
    pub fn start_object_timer_signed(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        delay: i64,
    ) -> Result<u64, ObjectTimerError> {
        let due = self.scheduler.turn.checked_add_signed(delay);
        self.start_object_timer_at(target, kind, due)
    }

    pub(crate) fn start_object_timer_at(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
    ) -> Result<u64, ObjectTimerError> {
        let exists = timer_target_exists(&self.arena, &self.stored_levels);
        self.object_timers.start_at(target, kind, due, exists)
    }

    /// Materialize a sampled tree once, preserving generation order and clock.
    /// No RNG or age mutation occurs here. C mkbox_cnts starts then cancels ice
    /// corpse timers: cancelled entries still consume an insertion identity.
    pub fn attach_generated_item(
        &mut self,
        mut tree: nethacked_data::containers::GeneratedItem,
        location: ItemLocation,
    ) -> Result<ItemId, ObjectTimerError> {
        tree.item.location = location;
        let id = self.arena.spawn_item(tree.item);
        // Explicit compatibility for old handbuilt primitive recipes. A
        // nonempty stream is authoritative; its summary is never replayed.
        if tree.corpse_timer_operations.is_empty() {
            if let Some(recipe) = tree.corpse_timeout {
                let start = nethacked_data::corpses::CorpseTimerOperation::Start(recipe);
                tree.corpse_timer_operations.push(start);
            }
        }
        self.install_corpse_timers(id, tree.corpse_timer_operations)?;
        for child in tree.contents {
            self.attach_generated_item(child, ItemLocation::InContainer(id))?;
        }
        Ok(id)
    }

    /// Cancel without changing the object; overdue timers have zero remaining.
    pub fn stop_object_timer(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
    ) -> Option<u64> {
        let index = self
            .object_timers
            .entries
            .iter()
            .position(|t| t.target == target && t.kind == kind)?;
        Some(
            self.object_timers
                .entries
                .remove(index)
                .due
                .saturating_sub(self.scheduler.turn),
        )
    }

    /// C obj_stop_timers: invalidate every callback on the object.
    pub fn cancel_object_timers(&mut self, target: ObjectTimerTarget) -> usize {
        self.object_timers.cancel(target)
    }

    /// Direct arena removals are supported: stale generations never dispatch.
    pub(crate) fn reconcile_object_timers(&mut self) {
        let exists = timer_target_exists(&self.arena, &self.stored_levels);
        self.object_timers.reconcile(exists);
    }

    pub(crate) fn validate_object_timers(&self) -> Result<(), String> {
        self.object_timers.validate_snapshot()
    }

    pub(crate) fn cache_object_timers(&mut self, branch: BranchId, depth: usize, items: &[ItemId]) {
        self.object_timers
            .cache_active_targets(branch, depth, items);
    }

    pub(crate) fn restore_object_timers(
        &mut self,
        branch: BranchId,
        depth: usize,
        lookup: impl Fn(ItemId) -> Option<ItemId>,
    ) {
        self.object_timers
            .restore_cached_targets(branch, depth, lookup);
    }

    /// C obj_is_local follows the outer container (timeout.c:2560-2580).
    /// Hero inventory/migrating (represented here by Limbo) is global; floor
    /// objects and objects carried by resident monsters are level-local.
    fn timer_object_is_global(&self, item: ItemId) -> bool {
        let mut current = item;
        let mut seen = Vec::new();
        loop {
            if seen.contains(&current) {
                return true;
            }
            seen.push(current);
            let Some(record) = self.arena.items.get(current) else {
                return true;
            };
            match record.location {
                ItemLocation::InContainer(parent) => current = parent,
                ItemLocation::CarriedBy(actor) => return actor == self.player_id,
                ItemLocation::Floor(_) | ItemLocation::Buried(_) => return false,
                ItemLocation::Limbo | ItemLocation::Migrating => return true,
            }
        }
    }

    /// Full C recovery restores globals, then reloads current-level locals (restore.c:811-898).
    /// Other levels are written back while recovering: their same-deadline order reverses once.
    pub(crate) fn restore_saved_object_timers(&mut self) {
        let saved = std::mem::take(&mut self.object_timers.entries);
        let mut global = Vec::new();
        let mut local = Vec::new();
        for timer in saved {
            match timer.target {
                ObjectTimerTarget::Active(item) => {
                    if self.timer_object_is_global(item) {
                        global.push(timer);
                    } else {
                        local.push(timer);
                    }
                }
                ObjectTimerTarget::Spot(_) => local.push(timer),
                ObjectTimerTarget::Cached { .. } | ObjectTimerTarget::CachedSpot { .. } => {
                    self.object_timers.insert(timer);
                }
            }
        }
        for timer in global.into_iter().chain(local) {
            self.object_timers.insert(timer);
        }
    }

    /// Off-level timers retain deadlines until restoration. Consume before
    /// delivery so the eventual callback may reschedule itself.
    pub(crate) fn run_object_timers(&mut self) -> Vec<GameEvent> {
        self.reconcile_object_timers();
        let mut events = Vec::new();
        while let Some(timer) = self.object_timers.pop_due_active(self.scheduler.turn) {
            events.push(GameEvent::ObjectTimerExpired { timer });
            match (timer.kind, timer.target) {
                (ObjectTimerKind::RotCorpse, ObjectTimerTarget::Active(id)) => self.rot_corpse(id),
                (ObjectTimerKind::ReviveMonster, ObjectTimerTarget::Active(id)) => {
                    self.revive_mon(id, &mut events);
                }
                (ObjectTimerKind::ZombifyMon, ObjectTimerTarget::Active(id)) => {
                    self.zombify_mon(id, &mut events);
                }
                (ObjectTimerKind::MeltIceAway, ObjectTimerTarget::Spot(at)) => {
                    self.melt_ice_away(at, timer.due as i64, &mut events);
                }
                // not modelled: rot_organic, a buried object that rots (D2)
                _ => {}
            }
        }
        events
    }

    /// C `rot_corpse`'s end, for a corpse with nothing in it.
    // not modelled: what a corpse holds, buried by rot_organic; the lines and
    // the unwielding for one in a pack (D2)
    // C: dig.c rot_corpse
    pub(crate) fn rot_corpse(&mut self, id: ItemId) {
        let is_corpse = self.arena.items.get(id).is_some_and(|i| i.is_corpse());
        if !is_corpse || !self.arena.items_in_container(id).is_empty() {
            return;
        }
        // C dealloc_obj cancels all remaining object timers; the due
        // entry and expiry envelope already precede this real effect.
        self.cancel_object_timers(ObjectTimerTarget::Active(id));
        self.forget_rot_corpse_references(id);
        self.obfree(id); // a billed corpse stays on the bill
    }
}

/// Whether what a timer is on is still there.
fn timer_target_exists<'a>(
    arena: &'a nethacked_arena::EntityArena,
    cached: &'a [((BranchId, usize), crate::world::StoredLevel)],
) -> impl FnMut(ObjectTimerTarget) -> bool + 'a {
    let left = |key: (BranchId, usize)| cached.iter().find(move |(k, _)| *k == key);
    move |target| match target {
        ObjectTimerTarget::Active(id) => arena.items.contains_key(id),
        ObjectTimerTarget::Cached {
            branch,
            depth,
            item,
        } => left((branch, depth))
            .is_some_and(|(_, stored)| stored.items.iter().any(|(id, _)| *id == item)),
        ObjectTimerTarget::Spot(_) => true,
        ObjectTimerTarget::CachedSpot { branch, depth, .. } => left((branch, depth)).is_some(),
    }
}

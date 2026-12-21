//! The legacy caller's wand backfire tail over the World's disjoint fields.

use super::wand::ports::WandDraw;
use super::{definition_noun, stored_billing, wand, CachedBilling};
use crate::billing::{BillError, BillingState, WholeDisposal};
use crate::item_lifetime::WornRefs;
use crate::object_timers::ObjectTimerQueue;
use crate::progress::HeroProgress;
use crate::world::{LoseHpOutcome, StrExerciseOutcome};
use crate::{GameEvent, SimulationWorld};
use nethacked_arena::{ActorId, ActorStorage, ItemId, ItemStorage};
use nethacked_core::energy::{SchedulerState, NORMAL_SPEED};
use nethacked_data::ruleset::Ruleset;
use nethacked_types::Locale;
use rand_chacha::ChaCha8Rng;

/// [`backfire_working`] over the World's disjoint fields (the legacy
/// caller). The properties a destroyed worn item gave leave the monsters'
/// memory once the world is whole again, as C setnotworn's
/// `monstunseesu_prop` (F149).
// C: zap.c backfire; worn.c setnotworn
pub(super) fn backfire_world(
    world: &mut SimulationWorld,
    backfire: wand::Backfire,
    events: &mut Vec<GameEvent>,
) -> Result<BackfireEnd, BackfireError> {
    let explodes = world.suddenly_explodes(backfire.wand);
    let hero = (world.load(), world.half_physical_damage());
    let wizard = world.role_id == Some(nethacked_data::RoleId::Wizard);
    let mut worn = WornRefs::new(&mut world.worn, &mut world.hero_props, wizard);
    let end = backfire_working(
        backfire,
        Some(explodes),
        world.player_id,
        hero,
        &world.ruleset,
        world.locale,
        &mut world.arena.items,
        &mut worn,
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
    );
    for prop in worn.lost {
        world.monstunseesu_prop(prop);
    }
    end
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
    let disposal = crate::actions::item_lifetime_legacy::retire_working(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_lifetime::Unwear;
    use nethacked_data::{CharacterConfig, ItemKindId as K, Prop, WornMask};

    /// worn.c setnotworn: a ring that goes takes its property along, for
    /// the caller's `monstunseesu_prop` (F149). No action disposes of a
    /// worn ring this way yet (a backfire takes the wand alone).
    #[test]
    fn an_unworn_ring_gives_up_its_property() {
        let mut w = SimulationWorld::new_with_character(33, CharacterConfig::default());
        let ring = w.mksobj(K::RIN_POISON_RESISTANCE, false, false);
        w.setworn(Some(ring), WornMask::W_RINGL);
        let mut worn = WornRefs::new(&mut w.worn, &mut w.hero_props, false);
        worn.setnotworn(&w.arena.items, &w.ruleset, ring);
        assert_eq!(worn.lost, vec![Prop::PoisonRes]);
    }
}

//! The legacy caller's wand backfire tail over the World.

use super::wand::{self, ports::WandDraw};
use crate::world::{LoseHpOutcome, StrExerciseOutcome};
use crate::{GameEvent, SimulationWorld};
use nethacked_core::energy::NORMAL_SPEED;

/// How a [`backfire_world`] tail ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BackfireEnd {
    /// `Died` / `HeldUnhealthyForm`: no retirement, exercise or time.
    Terminal(LoseHpOutcome),
    /// The hero lived: the wand was used up, STR abused, time spent.
    Returned {
        outcome: LoseHpOutcome,
        exercise: StrExerciseOutcome,
    },
}

/// The body of C `backfire()` and its `dozap` continuation (zap.c:2604-2614,
/// 2647-2652) after the algorithm's successful cursed roll: explosion text,
/// `d(spe + 2, 6)`, `losehp(Maybe_Half_Phys(dmg))`, `useupall` (on the bill
/// if the wand is unpaid), `exercise(A_STR, FALSE)`, then one action's time.
// C: zap.c backfire
pub(super) fn backfire_world(
    world: &mut SimulationWorld,
    backfire: wand::Backfire,
    events: &mut Vec<GameEvent>,
) -> BackfireEnd {
    // not modelled: `otmp->in_use = TRUE` (no in_use flag) (M6)
    let text = world.suddenly_explodes(backfire.wand);
    events.push(GameEvent::LogMessage { text });
    // zap.c:2611 `d(otmp->spe + 2, 6)` over the post-charge spe.
    let mut sum = 0u32;
    for _ in 0..i32::from(backfire.post_charge) + 2 {
        sum += WandDraw::SignedDie(6).sample(&mut world.rng);
    }
    let half = world.half_physical_damage();
    let (player, locale) = (world.player_id, world.locale);
    let Some(actor) = world.arena.actors.get_mut(player) else {
        return BackfireEnd::Terminal(LoseHpOutcome::HeldUnhealthyForm);
    };
    let hero = &mut world.hero;
    let outcome =
        crate::world::exploding_wand_losehp(hero, actor, sum as i32, half, locale, events);
    if matches!(
        outcome,
        LoseHpOutcome::Died { .. } | LoseHpOutcome::HeldUnhealthyForm
    ) {
        return BackfireEnd::Terminal(outcome);
    }
    world.useupall(backfire.wand);
    let load = world.load();
    let items = &world.arena.items;
    let tier = crate::world::hero_encumbrance_parts(items, player, load, &world.progress);
    let exercise = crate::world::exercise_str_abuse_parts(
        world.hero.polymorph.is_some(),
        &mut world.progress,
        &mut world.rng,
        tier,
        locale,
        events,
    );
    // zap.c:2652 ECMD_TIME.
    world.scheduler.hero_act(NORMAL_SPEED);
    BackfireEnd::Returned { outcome, exercise }
}

//! The usage fee of an unpaid wand (C shk.c `check_unpaid_usage`).
use super::{message, ports::*};
use crate::GameEvent;
use nethacked_arena::ItemId;
use nethacked_i18n::{hallucinated_currency, Messages, UsageFee, CURRENCIES};

/// C zap.c:2642 `check_unpaid` -> shk.c `check_unpaid_usage` of a wand
/// with charges: after the selection and the preflight, before the charge
/// (zap.c:2645) and the backfire roll (zap.c:2647). The shopkeeper, the fee
/// and whether he speaks come from [`crate::SimulationWorld::wand_usages`].
// C: shk.c check_unpaid_usage
pub(super) fn check_unpaid_usage<E>(
    wid: ItemId,
    objects: &mut impl TryObjects<E>,
    hero: &mut impl TryHero<E>,
    rng: &mut impl Random<E>,
    session: &Session<'_>,
    events: &mut Vec<GameEvent>,
) -> Result<(), E> {
    let Some(usage) = objects.unpaid_usage(wid)? else {
        return Ok(());
    };
    let fee = usage.fee;
    if fee == 0 {
        return Ok(());
    }
    let hey = rng.sample(WandDraw::Below(3))? == 0;
    let ahem = rng.sample(WandDraw::Below(3))? == 0;
    if usage.speaks {
        // invent.c currency: `Hallucination ? ROLL_FROM(currencies)`
        let unit = if hero.hallucinating()? {
            let roll = rng.sample(WandDraw::Below(CURRENCIES.len() as u32))? as usize;
            hallucinated_currency(roll, fee)
        } else {
            nethacked_i18n::currency(fee, session.locale).to_string()
        };
        let line = UsageFee::Usage { hey, ahem };
        events.extend(message(Messages::usage_fee(
            line,
            fee,
            &unit,
            session.locale,
        )));
        exercise_wisdom(hero, rng)?; // you just got info
    }
    objects.record_usage_debit(usage.shopkeeper, fee)
}

/// C `exercise(A_WIS, TRUE)` (attrib.c:499, 509).
pub(super) fn exercise_wisdom<E>(
    hero: &mut impl TryHero<E>,
    rng: &mut impl Random<E>,
) -> Result<(), E> {
    if let Some(wisdom) = hero.wisdom_exercise()? {
        let roll = rng.sample(WandDraw::Below(19))?;
        hero.exercise_wisdom(i64::from(roll) > i64::from(wisdom))?;
    }
    Ok(())
}

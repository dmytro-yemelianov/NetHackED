//! The usage fee of an unpaid wand (C shk.c `check_unpaid_usage`).
use super::{message, ports::*};
use crate::GameEvent;
use nethacked_arena::ItemId;

/// C `currencies[]` (invent.c:1521-1543), verbatim and in order; a
/// hallucinating hero's `currency()` rolls one of them (invent.c:1550).
const CURRENCIES: [&str; 21] = [
    "Altarian Dollar",
    "Ankh-Morpork Dollar",
    "auric",
    "buckazoid",
    "cirbozoid",
    "credit chit",
    "cubit",
    "Flanian Pobble Bead",
    "fretzer",
    "imperial credit",
    "Hong Kong Luna Dollar",
    "kongbuck",
    "nanite",
    "quatloo",
    "simoleon",
    "solari",
    "spacebuck",
    "sporebuck",
    "Triganic Pu",
    "woolong",
    "zorkmid",
];

/// invent.c:1551-1552 `if (amount != 1L) res = makeplural(res)`. For every
/// [`CURRENCIES`] entry C `makeplural` (objnam.c:2836-3022) reaches only its
/// default arm, appending a lowercase "s" (objnam.c:3015-3016): no entry is
/// a compound, as-is or one-off word or ends in a special suffix.
fn currency_plural(unit: &str, amount: u32) -> String {
    if amount == 1 {
        unit.to_string()
    } else {
        format!("{unit}s")
    }
}

/// C zap.c:2642 `check_unpaid` -> shk.c:5687-5733 `check_unpaid_usage` of a
/// wand with `spe` charges: after the selection and the preflight, before the
/// charge (zap.c:2645) and the backfire roll (zap.c:2647). A wand without
/// charges never pays (shk.c:5695-5696).
pub(super) fn check_unpaid_usage<E>(
    wid: ItemId,
    spe: i8,
    objects: &mut impl TryObjects<E>,
    hero: &mut impl TryHero<E>,
    rng: &mut impl Random<E>,
    session: &Session<'_>,
    events: &mut Vec<GameEvent>,
) -> Result<(), E> {
    let Some(usage) = objects.unpaid_usage(wid)? else {
        return Ok(());
    };
    // shk.c:5666-5668: a wand with spe > 1 pays a quarter.
    let fee = if spe > 1 { usage.cost / 4 } else { usage.cost };
    // shk.c:5701-5702: a zero fee returns before any draw.
    if fee == 0 {
        return Ok(());
    }
    // shk.c:5721, 5723: `if (!rn2(3))` for each prefix.
    let hey = rng.sample(WandDraw::Below(3))? == 0;
    let ahem = rng.sample(WandDraw::Below(3))? == 0;
    // shk.c:5729 `verbalize(fmt, arg1, arg2, tmp, currency(tmp))`: the
    // currency is drawn after both prefixes. invent.c:1550 `Hallucination ?
    // ROLL_FROM(currencies) : "zorkmid"`, one `rn2(SIZE(currencies))`
    // (hack.h:1493); invent.c:1551 pluralizes unless the amount is 1.
    let unit = if hero.hallucinating()? {
        CURRENCIES[rng.sample(WandDraw::Below(CURRENCIES.len() as u32))? as usize]
    } else {
        "zorkmid"
    };
    // shk.c:5727 guard (hero Deaf, muteshk) unmodelled: always speaks; debit
    // (:5732) unconditional. `verbalize` adds the quotes (pline.c:476-490).
    // English only.
    events.extend(message(format!(
        "\"{}{}Usage fee, {fee} {}.\"",
        if hey { "Hey!  " } else { "" },
        if ahem { "Ahem.  " } else { "" },
        currency_plural(unit, fee),
    )));
    // shk.c:5730 `exercise(A_WIS, TRUE)`.
    exercise_wisdom(hero, rng)?;
    // shk.c:5732 `debit += tmp`.
    objects.record_usage_debit(
        crate::billing::BillCreditor {
            branch: session.branch,
            depth: session.depth,
            shopkeeper: usage.shopkeeper,
        },
        fee,
    )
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

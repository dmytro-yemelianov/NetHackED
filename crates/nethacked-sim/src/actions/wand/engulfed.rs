//! A zap from inside an engulfer (zap.c `weffects` with `u.uswallow`).

use super::ports::{Disclosure, TryClock, TryGeography};
use nethacked_data::WandDir;
use nethacked_types::Direction;

/// C `weffects` (zap.c:3441-3458): inside an engulfer a zap that has a
/// direction strikes it, and the caller does what the wand does to it.
/// Whether it did; `zap_dig` and `ubuzz` disclose the wand.
// C: part of zap.c weffects
pub(super) fn strikes_engulfer<E>(
    oc_dir: Option<WandDir>,
    dir: Direction,
    geography: &mut impl TryGeography<E>,
    clock: &mut impl TryClock<E>,
) -> Result<bool, E> {
    if oc_dir == Some(WandDir::NoDir) || dir == Direction::None || !geography.engulfed()? {
        return Ok(false);
    }
    if oc_dir == Some(WandDir::Ray) {
        geography.disclose(Disclosure::Ray)?;
    }
    geography.disclose(Disclosure::Engulfer)?;
    clock.hero_act()?;
    Ok(true)
}

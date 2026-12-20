//! The wand of secret door detection's search on the level its route sees
//! (zap.c `zapnodir`'s `findit`, as the engine has it).

use super::ports::TryGeography;
use nethacked_types::{Coord, Locale, COLNO, ROWNO};

/// How many secret doors within three squares of `center` the zap shows.
pub(super) fn reveal_secret_doors<E>(
    center: Coord,
    geography: &mut impl TryGeography<E>,
) -> Result<usize, E> {
    let mut revealed = 0;
    for dy in -3..=3 {
        for dx in -3..=3 {
            let nx = center.x as i32 + dx;
            let ny = center.y as i32 + dy;
            if nx >= 0
                && nx < COLNO as i32
                && ny >= 0
                && ny < ROWNO as i32
                && geography.reveal_secret_door(Coord::new_unchecked(nx as usize, ny as usize))?
            {
                revealed += 1;
            }
        }
    }
    Ok(revealed)
}

/// What the hero is told of the doors the zap showed.
pub(super) fn told(revealed: usize, locale: Locale) -> String {
    if revealed > 0 {
        nethacked_i18n::Messages::secret_doors_found(revealed, locale)
    } else {
        "You feel a tingling sensation, but sense no hidden doors.".into()
    }
}

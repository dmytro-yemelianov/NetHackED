//! The wands that the world flies itself, and the squares a ray comes to.

use nethacked_data::ItemKindId as K;
use nethacked_types::{Coord, Direction, COLNO, ROWNO};

use super::ports::{Disclosure, TryClock, TryGeography};

/// Whether the zap is one of opening, locking or striking with a direction:
/// the caller does all of it once the charge is spent.
// C: part of zap.c weffects
pub(super) fn is_immediate<E>(
    otyp: Option<K>,
    dir: Direction,
    geography: &mut impl TryGeography<E>,
    clock: &mut impl TryClock<E>,
) -> Result<bool, E> {
    let bridge = otyp.is_some_and(|k| super::weffects::BridgeMagic::of(k).is_some());
    if !bridge || dir == Direction::None || geography.engulfed()? {
        return Ok(false);
    }
    geography.disclose(Disclosure::Immediate)?;
    clock.hero_act()?;
    Ok(true)
}

/// The square after `at` in the direction `dir`, if the map has one.
fn next(at: Coord, dir: Direction) -> Option<Coord> {
    let (dx, dy) = dir.delta();
    let (x, y) = (at.x as i32 + dx as i32, at.y as i32 + dy as i32);
    let on_map = (0..COLNO as i32).contains(&x) && (0..ROWNO as i32).contains(&y);
    ((dx, dy) != (0, 0) && on_map).then(|| Coord::new_unchecked(x as usize, y as usize))
}

/// The squares of `path`, a ray's, and the one after its last.
pub(super) fn ray_squares(mut path: Vec<Coord>, from: Coord, dir: Direction) -> Vec<Coord> {
    path.extend(next(path.last().copied().unwrap_or(from), dir));
    path
}

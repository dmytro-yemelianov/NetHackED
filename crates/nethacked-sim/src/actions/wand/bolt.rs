//! The squares a wand's bolt comes to, and the drawbridge it may break.

use nethacked_types::{Coord, DbDir, Direction, Tile, COLNO, ROWNO};

use super::ports::TryGeographyFacts;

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

/// The squares a bolt of striking comes to from `from`: straight on, and no further than the
/// wall or the closed door it strikes. A raised bridge's wall stops it no more once broken.
// C: zap.c bhit
pub(super) fn bolt_squares<E>(
    geography: &impl TryGeographyFacts<E>,
    from: Coord,
    dir: Direction,
    energy: u32,
) -> Result<Vec<Coord>, E> {
    let (mut squares, mut at) = (Vec::new(), from);
    for _ in 0..=energy {
        let Some(c) = next(at, dir) else { break };
        squares.push(c);
        let tile = geography.tile(c)?;
        let gate = tile == Tile::DrawbridgeWall && breaks_drawbridge(geography, c, &tile)?;
        if (tile.is_obstructed() || tile.is_closed_door()) && !gate {
            break;
        }
        at = c;
    }
    Ok(squares)
}

/// Whether striking `tile` at `at` breaks a drawbridge: the span of a lowered one or the
/// portcullis of any, not the spot in front of a raised one.
// C: zap.c zap_map, dbridge.c is_drawbridge_wall
pub(super) fn breaks_drawbridge<E>(
    geography: &impl TryGeographyFacts<E>,
    at: Coord,
    tile: &Tile,
) -> Result<bool, E> {
    if !matches!(tile, Tile::Door { .. } | Tile::DrawbridgeWall) {
        return Ok(matches!(tile, Tile::Drawbridge { open: true, .. }));
    }
    // the bridge on each side opens back towards `at`
    for (side, back) in [
        (Direction::East, DbDir::West),
        (Direction::West, DbDir::East),
        (Direction::North, DbDir::South),
        (Direction::South, DbDir::North),
    ] {
        let Some(c) = next(at, side) else { continue };
        if matches!(geography.tile(c)?, Tile::Drawbridge { dir, .. } if dir == back) {
            return Ok(true);
        }
    }
    Ok(false)
}

//! The `Position` prompt's cursor: pure key handling, no terminal access.

use crate::prompts::key_char;
use crossterm::event::{KeyCode, KeyEvent};
use nethacked_sim::{Coord, COLNO, ROWNO};

/// What one key press does to the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PosStep {
    Moved(Coord),
    Picked(Coord),
    Cancelled,
}

/// C `getpos`: `hjklyubn` and the arrows move one cell, `HJKLYUBN` eight,
/// `.` `,` `;` `:` pick, `Esc` cancels. The cursor stays on the map.
pub fn position_step(cursor: Coord, key: KeyEvent) -> PosStep {
    if key.code == KeyCode::Esc {
        return PosStep::Cancelled;
    }
    let Some(c) = key_char(key) else {
        return PosStep::Moved(cursor);
    };
    if matches!(c, '.' | ',' | ';' | ':') {
        return PosStep::Picked(cursor);
    }
    match step_of(c) {
        Some((dx, dy, n)) => PosStep::Moved(shifted(cursor, dx * n, dy * n)),
        None => PosStep::Moved(cursor),
    }
}

/// Direction and distance of a movement key.
fn step_of(c: char) -> Option<(i32, i32, i32)> {
    let n = if c.is_ascii_uppercase() { 8 } else { 1 };
    let (dx, dy) = match c.to_ascii_lowercase() {
        'h' => (-1, 0),
        'l' => (1, 0),
        'k' => (0, -1),
        'j' => (0, 1),
        'y' => (-1, -1),
        'u' => (1, -1),
        'b' => (-1, 1),
        'n' => (1, 1),
        _ => return None,
    };
    Some((dx, dy, n))
}

fn shifted(at: Coord, dx: i32, dy: i32) -> Coord {
    let x = (at.x as i32 + dx).clamp(0, COLNO as i32 - 1) as usize;
    let y = (at.y as i32 + dy).clamp(0, ROWNO as i32 - 1) as usize;
    Coord::new_unchecked(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn k(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }
    fn at(x: usize, y: usize) -> Coord {
        Coord::new_unchecked(x, y)
    }

    #[test]
    fn cursor_stays_on_the_map() {
        assert_eq!(position_step(at(0, 5), k('h')), PosStep::Moved(at(0, 5)));
        assert_eq!(position_step(at(10, 5), k('L')), PosStep::Moved(at(18, 5)));
        assert_eq!(
            position_step(at(75, 5), k('L')),
            PosStep::Moved(at(COLNO - 1, 5))
        );
        assert_eq!(position_step(at(3, 2), k('K')), PosStep::Moved(at(3, 0)));
    }

    #[test]
    fn cursor_pick_and_cancel() {
        assert_eq!(position_step(at(4, 4), k('.')), PosStep::Picked(at(4, 4)));
        let esc = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!(position_step(at(4, 4), esc), PosStep::Cancelled);
    }
}

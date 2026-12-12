//! Bytes to keys: what crossterm 0.28 makes of them, for the keys the client
//! uses.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

// ---- bytes to keys (what crossterm 0.28 makes of them, for the keys the
// client uses) ----

enum One {
    Key(KeyEvent, usize),
    Skip(usize),
    /// The sequence is not whole yet.
    More,
}

fn key(code: KeyCode, modifiers: KeyModifiers, used: usize) -> One {
    One::Key(KeyEvent::new(code, modifiers), used)
}

/// The keys in `bytes`, how many bytes they took, and whether the rest is
/// the start of a sequence that is not whole yet.
pub(crate) fn parse(bytes: &[u8]) -> (Vec<KeyEvent>, usize, bool) {
    let mut keys = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        match parse_one(&bytes[at..]) {
            One::Key(k, n) => {
                keys.push(k);
                at += n;
            }
            One::Skip(n) => at += n,
            One::More => return (keys, at, true),
        }
    }
    (keys, at, false)
}

fn parse_one(b: &[u8]) -> One {
    let none = KeyModifiers::NONE;
    let ctrl = KeyModifiers::CONTROL;
    match b[0] {
        0x1b => escape(b),
        b'\r' => key(KeyCode::Enter, none, 1),
        b'\t' => key(KeyCode::Tab, none, 1),
        0x7f => key(KeyCode::Backspace, none, 1),
        0 => key(KeyCode::Char(' '), ctrl, 1),
        c @ 0x01..=0x1a => key(KeyCode::Char(char::from(c - 1 + b'a')), ctrl, 1),
        // Ctrl+\ ] ^ _ (C: cmd.c C('_') is #retravel); crossterm's Ctrl+'4'..'7' would read as a count.
        c @ 0x1c..=0x1f => key(KeyCode::Char(char::from(c - 0x1c + b'\\')), ctrl, 1),
        c if c < 0x80 => plain(char::from(c), 1),
        c => {
            let len = match c {
                0xc0..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf7 => 4,
                _ => return One::Skip(1),
            };
            if b.len() < len {
                return One::More;
            }
            match std::str::from_utf8(&b[..len]) {
                Ok(s) => plain(s.chars().next().unwrap_or(' '), len),
                Err(_) => One::Skip(1),
            }
        }
    }
}

fn plain(c: char, used: usize) -> One {
    let mods = if c.is_uppercase() {
        KeyModifiers::SHIFT
    } else {
        KeyModifiers::NONE
    };
    key(KeyCode::Char(c), mods, used)
}

/// A key that starts with Esc: Esc itself, Alt and a key, `ESC [` or
/// `ESC O` sequences.
fn escape(b: &[u8]) -> One {
    let none = KeyModifiers::NONE;
    match b.get(1) {
        // Alone at the end of what was read: the Esc key, as crossterm.
        None | Some(0x1b) => key(KeyCode::Esc, none, 1),
        Some(b'[') => csi(b),
        Some(b'O') => ss3(b),
        Some(_) => match parse_one(&b[1..]) {
            One::Key(k, n) => key(k.code, k.modifiers | KeyModifiers::ALT, n + 1),
            One::Skip(n) => One::Skip(n + 1),
            One::More => One::More,
        },
    }
}

fn arrow(final_byte: u8) -> Option<KeyCode> {
    Some(match final_byte {
        b'A' => KeyCode::Up,
        b'B' => KeyCode::Down,
        b'C' => KeyCode::Right,
        b'D' => KeyCode::Left,
        b'H' => KeyCode::Home,
        b'F' => KeyCode::End,
        _ => return None,
    })
}

fn ss3(b: &[u8]) -> One {
    let Some(&f) = b.get(2) else {
        return One::More;
    };
    let code = match f {
        b'P'..=b'S' => Some(KeyCode::F(f - b'P' + 1)),
        _ => arrow(f),
    };
    match code {
        Some(code) => key(code, KeyModifiers::NONE, 3),
        None => One::Skip(3),
    }
}

fn csi(b: &[u8]) -> One {
    // The Linux console's F1-F5 are `ESC [ [ A..E`; crossterm 0.28.1 parse_csi: `[` then A..E.
    if b.get(2) == Some(&b'[') {
        return match b.get(3) {
            None => One::More,
            Some(f @ b'A'..=b'E') => key(KeyCode::F(f - b'A' + 1), KeyModifiers::NONE, 4),
            Some(_) => One::Skip(4),
        };
    }
    // parameter bytes 0x30-0x3f, intermediates 0x20-0x2f, final 0x40-0x7e
    let Some(end) = b[2..].iter().position(|&c| (0x40..=0x7e).contains(&c)) else {
        return One::More;
    };
    let used = 2 + end + 1;
    let final_byte = b[2 + end];
    let params: Vec<u32> = std::str::from_utf8(&b[2..2 + end])
        .unwrap_or("")
        .split(';')
        .map(|p| p.parse().unwrap_or(0))
        .collect();
    let bits = params.get(1).copied().unwrap_or(1).saturating_sub(1);
    let mut mods = KeyModifiers::NONE;
    for (bit, m) in [
        (1, KeyModifiers::SHIFT),
        (2, KeyModifiers::ALT),
        (4, KeyModifiers::CONTROL),
    ] {
        if bits & bit != 0 {
            mods |= m;
        }
    }
    let code = match final_byte {
        b'~' => match params.first().copied().unwrap_or(0) {
            1 | 7 => Some(KeyCode::Home),
            2 => Some(KeyCode::Insert),
            3 => Some(KeyCode::Delete),
            4 | 8 => Some(KeyCode::End),
            5 => Some(KeyCode::PageUp),
            6 => Some(KeyCode::PageDown),
            n @ 11..=15 => Some(KeyCode::F((n - 10) as u8)),
            n @ 17..=21 => Some(KeyCode::F((n - 11) as u8)),
            n @ 23..=24 => Some(KeyCode::F((n - 12) as u8)),
            _ => None,
        },
        f => arrow(f),
    };
    match code {
        Some(code) => key(code, mods, used),
        None => One::Skip(used),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(bytes: &[u8]) -> Vec<(KeyCode, KeyModifiers)> {
        let (keys, used, more) = parse(bytes);
        assert_eq!(used, bytes.len());
        assert!(!more);
        keys.into_iter().map(|k| (k.code, k.modifiers)).collect()
    }

    const N: KeyModifiers = KeyModifiers::NONE;

    #[test]
    fn letters_controls_and_utf8() {
        assert_eq!(
            keys(b"2d\r"),
            [
                (KeyCode::Char('2'), N),
                (KeyCode::Char('d'), N),
                (KeyCode::Enter, N)
            ]
        );
        assert_eq!(keys(&[3]), [(KeyCode::Char('c'), KeyModifiers::CONTROL)]);
        assert_eq!(keys(&[0x7f]), [(KeyCode::Backspace, N)]);
        assert_eq!(keys(b"Q"), [(KeyCode::Char('Q'), KeyModifiers::SHIFT)]);
        assert_eq!(keys("ї".as_bytes()), [(KeyCode::Char('ї'), N)]);
    }

    #[test]
    fn escape_alone_alt_and_sequences() {
        assert_eq!(keys(b"\x1b"), [(KeyCode::Esc, N)]);
        assert_eq!(keys(b"\x1bn"), [(KeyCode::Char('n'), KeyModifiers::ALT)]);
        assert_eq!(keys(b"\x1b[A"), [(KeyCode::Up, N)]);
        assert_eq!(keys(b"\x1bOD"), [(KeyCode::Left, N)]);
        assert_eq!(
            keys(b"\x1b[5~\x1b[6~"),
            [(KeyCode::PageUp, N), (KeyCode::PageDown, N)]
        );
        assert_eq!(
            keys(b"\x1b[H\x1b[F"),
            [(KeyCode::Home, N), (KeyCode::End, N)]
        );
        assert_eq!(keys(b"\x1b[1;5A"), [(KeyCode::Up, KeyModifiers::CONTROL)]);
        // an unknown sequence is skipped whole
        assert_eq!(keys(b"\x1b[200~x"), [(KeyCode::Char('x'), N)]);
    }

    #[test]
    fn linux_console_function_keys_are_one_key() {
        // crossterm 0.28.1 parse_csi: `[` then A..E is F1..F5
        for (i, f) in b"ABCDE".iter().enumerate() {
            assert_eq!(
                keys(&[0x1b, b'[', b'[', *f]),
                [(KeyCode::F(i as u8 + 1), N)]
            );
        }
        let (k, used, more) = parse(b"\x1b[[");
        assert_eq!((k.len(), used, more), (0, 0, true));
    }

    #[test]
    fn control_backslash_to_underscore_are_no_digits() {
        // C: cmd.c binds C('_') to #retravel; the other three bytes mean no digit.
        for (byte, c) in [(0x1c, '\\'), (0x1d, ']'), (0x1e, '^'), (0x1f, '_')] {
            assert_eq!(keys(&[byte]), [(KeyCode::Char(c), KeyModifiers::CONTROL)]);
        }
    }

    #[test]
    fn a_half_sequence_waits_for_the_rest() {
        let (k, used, more) = parse(b"a\x1b[");
        assert_eq!((k.len(), used, more), (1, 1, true));
        let (k, used, more) = parse(&"ї".as_bytes()[..1]);
        assert_eq!((k.len(), used, more), (0, 0, true));
        let _: Option<KeyEvent> = None;
    }
}

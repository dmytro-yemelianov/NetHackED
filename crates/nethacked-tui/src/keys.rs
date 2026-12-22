//! Pure key helpers for the TUI: the local keys, the help text, the Ukrainian
//! layout map. No terminal or world access, so it is unit-testable.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nethacked_agent::{command_help, default_keymap};
use nethacked_i18n::{t, Locale};

/// Keys the terminal itself answers. None of them is bound by `default_keymap()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalKey {
    Help,
    Language,
    Extended,
    /// Show or hide the turn counter (`T:`) on the status line.
    ToggleTime,
    /// Show or hide the experience points (`Xp:`) on the status line.
    ToggleExp,
}

/// The local key for a C key char (see `prompts::key_char`).
pub fn local_key(c: char) -> Option<LocalKey> {
    match c {
        '?' => Some(LocalKey::Help),
        '{' => Some(LocalKey::Language),
        '#' => Some(LocalKey::Extended),
        'O' => Some(LocalKey::ToggleTime),
        '~' => Some(LocalKey::ToggleExp),
        _ => None,
    }
}

/// Help rows for the local keys: the label and an `nethacked-i18n` key.
pub const LOCAL_HELP: &[(&str, &str)] = &[
    ("?", "help.help"),
    ("#", "help.ext"),
    ("#enhance", "help.enhance"),
    ("#conduct", "help.conducts"),
    ("{", "help.lang"),
    ("O", "help.time"),
    ("~", "help.exp"),
];

/// A C key as the help shows it: `^D`, `M-p`, `h`.
pub fn key_label(c: char) -> String {
    match c as u32 {
        0x7f => "^?".into(),
        0..=0x1f => format!("^{}", char::from(c as u8 + 0x40)),
        0x80..=0xff => format!("M-{}", char::from(c as u8 & 0x7f)),
        _ => c.to_string(),
    }
}

/// One help row per bound key (`default_keymap`, described by `command_help`),
/// then the local keys.
pub fn help_lines(locale: Locale) -> Vec<String> {
    let bound = default_keymap()
        .into_iter()
        .map(|(key, cmd)| format!("{:<9}{}", key_label(key), command_help(&cmd, locale)));
    let local = LOCAL_HELP
        .iter()
        .map(|(label, key)| format!("{label:<9}{}", t(key, locale)));
    bound.chain(local).collect()
}

/// True for keys that dismiss any modal or prompt: Esc, or Ctrl plus any key
/// (so Ctrl-C never selects an item named `c`).
pub fn is_cancel(key: &KeyEvent) -> bool {
    key.code == KeyCode::Esc || key.modifiers.contains(KeyModifiers::CONTROL)
}

/// Maps Ukrainian keyboard layout keys to their QWERTY hardware equivalents.
pub fn map_ukrainian_key(c: char) -> char {
    match c {
        'й' => 'q',
        'Й' => 'Q',
        'ц' => 'w',
        'Ц' => 'W',
        'у' => 'e',
        'У' => 'E',
        'к' => 'r',
        'К' => 'R',
        'е' => 't',
        'Е' => 'T',
        'н' => 'y',
        'Н' => 'Y',
        'г' => 'u',
        'Г' => 'U',
        'ш' => 'i',
        'Ш' => 'I',
        'щ' => 'o',
        'Щ' => 'O',
        'з' => 'p',
        'З' => 'P',
        'х' => '[',
        'Х' => '{',
        'ї' => ']',
        'Ї' => '}',
        'ф' => 'a',
        'Ф' => 'A',
        'і' => 's',
        'І' => 'S',
        'в' => 'd',
        'В' => 'D',
        'а' => 'f',
        'А' => 'F',
        'п' => 'g',
        'П' => 'G',
        'р' => 'h',
        'Р' => 'H',
        'о' => 'j',
        'О' => 'J',
        'л' => 'k',
        'Л' => 'K',
        'д' => 'l',
        'Д' => 'L',
        'ж' => ';',
        'Ж' => ':',
        'є' => '\'',
        'Є' => '"',
        'я' => 'z',
        'Я' => 'Z',
        'ч' => 'x',
        'Ч' => 'X',
        'с' => 'c',
        'С' => 'C',
        'м' => 'v',
        'М' => 'V',
        'и' => 'b',
        'И' => 'B',
        'т' => 'n',
        'Т' => 'N',
        'ь' => 'm',
        'Ь' => 'M',
        'б' => ',',
        'Б' => '<',
        'ю' => '.',
        'Ю' => '>',
        'ґ' => '\\',
        'Ґ' => '|',
        '№' => '#',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }

    #[test]
    fn cancel_is_esc_or_ctrl() {
        assert!(is_cancel(&KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
        assert!(is_cancel(&KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::CONTROL
        )));
        assert!(!is_cancel(&k('c')));
        assert!(!is_cancel(&KeyEvent::new(
            KeyCode::Char('c'),
            KeyModifiers::SHIFT
        )));
    }

    #[test]
    fn local_help_uses_registered_i18n_keys() {
        for (label, key) in LOCAL_HELP {
            assert!(
                nethacked_i18n::ALL_KEYS.contains(key),
                "help row '{label}' uses unregistered i18n key {key}"
            );
        }
    }

    #[test]
    fn every_local_key_has_a_help_row() {
        for c in (0..=0xffu32).filter_map(char::from_u32) {
            if local_key(c).is_some() {
                let label = key_label(c);
                assert!(
                    LOCAL_HELP.iter().any(|(l, _)| *l == label),
                    "local key '{label}' has no help row"
                );
            }
        }
    }

    #[test]
    fn local_keys_never_take_a_bound_key() {
        let bound: Vec<char> = default_keymap().into_iter().map(|(c, _)| c).collect();
        for c in ['?', '{', '#', '~', 'O'] {
            assert!(local_key(c).is_some(), "'{c}' is not a local key");
            assert!(
                !bound.contains(&c),
                "local key '{c}' is bound by the key map"
            );
        }
    }

    #[test]
    fn known_and_knownclass_keys_are_no_local_keys() {
        // C binds `\` (known) and the backtick (knownclass).
        for c in ['\\', '`'] {
            assert_eq!(local_key(c), None, "'{c}' is a local key");
        }
    }

    #[test]
    fn help_lists_every_bound_key() {
        for locale in [Locale::En, Locale::Uk] {
            let lines = help_lines(locale);
            for (key, cmd) in default_keymap() {
                let row = format!("{:<9}{}", key_label(key), command_help(&cmd, locale));
                assert!(lines.contains(&row), "help misses key {key:?} ({cmd:?})");
            }
            for (label, _) in LOCAL_HELP {
                assert!(
                    lines.iter().any(|l| l.starts_with(label)),
                    "no row for {label}"
                );
            }
        }
    }

    #[test]
    fn the_shop_talk_and_travel_keys_are_listed_in_both_languages() {
        let en = help_lines(Locale::En);
        let uk = help_lines(Locale::Uk);
        for key in ['p', '\u{e3}', 'G', 'g', 'H', '_', '\x1f', 'I'] {
            let row = |lines: &[String]| {
                let label = format!("{:<9}", key_label(key));
                lines.iter().find(|l| l.starts_with(&label)).cloned()
            };
            let (en, uk) = (row(&en), row(&uk));
            assert!(
                en.is_some() && uk.is_some() && en != uk,
                "{key:?}: {en:?} {uk:?}"
            );
        }
    }

    #[test]
    fn key_labels() {
        assert_eq!(key_label('\x04'), "^D");
        assert_eq!(key_label('\u{f0}'), "M-p");
        assert_eq!(key_label('h'), "h");
    }

    #[test]
    fn ukrainian_ghe_maps_to_backslash() {
        assert_eq!(map_ukrainian_key('ґ'), '\\');
    }
}

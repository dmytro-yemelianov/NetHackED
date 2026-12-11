//! Key to answer: the pure half of the terminal's prompt handling. No terminal
//! or world access, so it is unit-testable.

use crate::keys::map_ukrainian_key;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nethacked_agent::{direction_for_key, Answer, MenuItem, MenuMode, PromptKind};

/// The C key a press stands for: Ctrl+letter is `letter & 0x1f`, Alt+letter is
/// `letter | 0x80`, arrows are `hjkl`. The Ukrainian layout is mapped first,
/// so `з` is `p` before the modifiers apply.
pub fn key_char(key: KeyEvent) -> Option<char> {
    let c = match key.code {
        KeyCode::Char(c) => map_ukrainian_key(c),
        KeyCode::Left => return Some('h'),
        KeyCode::Down => return Some('j'),
        KeyCode::Up => return Some('k'),
        KeyCode::Right => return Some('l'),
        _ => return None,
    };
    if !c.is_ascii() {
        return Some(c);
    }
    let mut byte = c as u8;
    if key.modifiers.contains(KeyModifiers::CONTROL) && c.is_ascii_alphabetic() {
        byte &= 0x1f;
    }
    if key.modifiers.contains(KeyModifiers::ALT) {
        byte |= 0x80;
    }
    Some(char::from(byte))
}

/// What one key press does inside a prompt.
#[derive(Debug, Clone, PartialEq)]
pub enum PromptStep {
    Answer(Answer),
    /// Draw the `candidates` of an item prompt (`?`).
    ShowCandidates,
    /// Draw all the items of an item prompt (`*`).
    ShowAll,
    Ignore,
}

/// C `getobj`, `getdir`, `yn_function` keys. A `Text` prompt is answered by
/// the line editor, not by one key; a `Position` prompt by `cursor.rs`; a menu
/// of mode `Any` cancels.
pub fn answer_for_key(kind: &PromptKind, key: KeyEvent) -> PromptStep {
    if key.code == KeyCode::Esc {
        return PromptStep::Answer(Answer::Cancel);
    }
    let c = key_char(key);
    match kind {
        PromptKind::Item { .. } => item_step(c),
        PromptKind::Direction => direction_step(c),
        PromptKind::YesNo { choices } => match c.filter(|c| choices.contains(*c)) {
            Some(c) => PromptStep::Answer(Answer::YesNo(c)),
            None => PromptStep::Ignore,
        },
        PromptKind::Text => PromptStep::Ignore,
        PromptKind::Position => PromptStep::Ignore,
        PromptKind::Menu {
            items,
            mode: MenuMode::One,
        } => menu_step(items, c),
        // A page is drawn by the app (`modals::show_page`); the answer is Cancel.
        PromptKind::Menu { .. } | PromptKind::Page { .. } => PromptStep::Answer(Answer::Cancel),
    }
}

/// A menu that takes one item: any character in an item's `keys` picks it.
fn menu_step(items: &[MenuItem], c: Option<char>) -> PromptStep {
    let pick = c.and_then(|c| items.iter().position(|item| item.keys.contains(c)));
    match pick {
        Some(i) => PromptStep::Answer(Answer::Menu(vec![i])),
        None => PromptStep::Ignore,
    }
}

// C: invent.c getobj
fn item_step(c: Option<char>) -> PromptStep {
    match c {
        Some(c) if c.is_ascii_alphabetic() || c == '-' || c == '#' => {
            PromptStep::Answer(Answer::Item(c))
        }
        Some('?') => PromptStep::ShowCandidates,
        Some('*') => PromptStep::ShowAll,
        _ => PromptStep::Ignore,
    }
}

// C: cmd.c getdir
fn direction_step(c: Option<char>) -> PromptStep {
    match c {
        Some('?') => PromptStep::Ignore,
        Some(c) => {
            PromptStep::Answer(direction_for_key(c).map_or(Answer::Cancel, Answer::Direction))
        }
        None => PromptStep::Answer(Answer::Cancel),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_sim::Direction;

    fn k(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }
    fn code(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }
    fn item() -> PromptKind {
        PromptKind::Item {
            verb: "zap".into(),
            candidates: Vec::new(),
            all: Vec::new(),
        }
    }
    fn answer(a: Answer) -> PromptStep {
        PromptStep::Answer(a)
    }

    #[test]
    fn esc_cancels_every_kind() {
        let kinds = [
            item(),
            PromptKind::Direction,
            PromptKind::YesNo {
                choices: "yn".into(),
            },
            PromptKind::Text,
            PromptKind::Position,
            PromptKind::Menu {
                items: Vec::new(),
                mode: nethacked_agent::MenuMode::One,
            },
        ];
        for kind in &kinds {
            assert_eq!(
                answer_for_key(kind, code(KeyCode::Esc)),
                answer(Answer::Cancel)
            );
        }
    }

    #[test]
    fn item_prompt_keys() {
        assert_eq!(answer_for_key(&item(), k('c')), answer(Answer::Item('c')));
        assert_eq!(answer_for_key(&item(), k('-')), answer(Answer::Item('-')));
        assert_eq!(answer_for_key(&item(), k('?')), PromptStep::ShowCandidates);
        assert_eq!(answer_for_key(&item(), k('*')), PromptStep::ShowAll);
        assert_eq!(answer_for_key(&item(), k('5')), PromptStep::Ignore);
    }

    #[test]
    fn direction_prompt_keys() {
        let d = PromptKind::Direction;
        let dir = |x| answer(Answer::Direction(x));
        assert_eq!(answer_for_key(&d, k('l')), dir(Direction::East));
        assert_eq!(
            answer_for_key(&d, code(KeyCode::Right)),
            dir(Direction::East)
        );
        assert_eq!(answer_for_key(&d, k('y')), dir(Direction::NorthWest));
        assert_eq!(answer_for_key(&d, k('.')), dir(Direction::None));
        assert_eq!(answer_for_key(&d, k('s')), dir(Direction::None));
        assert_eq!(answer_for_key(&d, k('<')), dir(Direction::Up));
        assert_eq!(answer_for_key(&d, k('>')), dir(Direction::Down));
        assert_eq!(answer_for_key(&d, k('?')), PromptStep::Ignore);
        assert_eq!(answer_for_key(&d, k('x')), answer(Answer::Cancel));
        assert_eq!(answer_for_key(&d, k(' ')), answer(Answer::Cancel));
        assert_eq!(
            answer_for_key(&d, code(KeyCode::Enter)),
            answer(Answer::Cancel)
        );
    }

    #[test]
    fn yes_no_takes_only_its_choices() {
        let yn = PromptKind::YesNo {
            choices: "yn".into(),
        };
        assert_eq!(answer_for_key(&yn, k('y')), answer(Answer::YesNo('y')));
        assert_eq!(answer_for_key(&yn, k('x')), PromptStep::Ignore);
    }

    #[test]
    fn one_of_menu_takes_its_keys() {
        let item = |text: &str, keys: &str| nethacked_agent::MenuItem {
            text: text.into(),
            keys: keys.into(),
        };
        let menu = PromptKind::Menu {
            items: vec![item("a", "/y"), item("b", "?n")],
            mode: MenuMode::One,
        };
        assert_eq!(answer_for_key(&menu, k('?')), answer(Answer::Menu(vec![1])));
        assert_eq!(answer_for_key(&menu, k('n')), answer(Answer::Menu(vec![1])));
        assert_eq!(answer_for_key(&menu, k('y')), answer(Answer::Menu(vec![0])));
        assert_eq!(answer_for_key(&menu, k('c')), PromptStep::Ignore);
    }

    #[test]
    fn control_and_meta_keys() {
        let with = |c, m| KeyEvent::new(KeyCode::Char(c), m);
        assert_eq!(key_char(with('p', KeyModifiers::CONTROL)), Some('\x10'));
        assert_eq!(key_char(with('p', KeyModifiers::ALT)), Some('\u{f0}'));
        assert_eq!(key_char(with('з', KeyModifiers::ALT)), Some('\u{f0}'));
        assert_eq!(key_char(code(KeyCode::Up)), Some('k'));
        assert_eq!(key_char(code(KeyCode::Enter)), None);
    }

    #[test]
    fn item_prompt_takes_the_hash_letter() {
        assert_eq!(item_step(Some('#')), answer(Answer::Item('#')));
    }

    #[test]
    fn dot_and_s_answer_self() {
        let own = answer(Answer::Direction(Direction::None));
        assert_eq!(direction_step(Some('.')), own);
        assert_eq!(direction_step(Some('s')), own);
    }

    #[test]
    fn direction_keys_come_from_the_generated_table() {
        for (key, dir) in nethacked_data::commands::DIRECTION_KEYS {
            assert_eq!(direction_step(Some(*key)), answer(Answer::Direction(*dir)));
        }
    }
}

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

/// What the user has typed so far into the current prompt: the digits before
/// an item letter (C `getobj`'s count) and the rows ticked in a pick-any menu.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PromptInput {
    pub count: u32,
    pub picked: Vec<bool>,
}

/// C `parse`'s cap on a typed count (`LARGEST_INT`).
const LARGEST_INT: u32 = 32767;

/// C `getobj`, `getdir`, `yn_function` keys, with no state: a count or a tick
/// is lost. A `Text` prompt is answered by the line editor, not by one key; a
/// `Position` prompt by `cursor.rs`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn answer_for_key(kind: &PromptKind, key: KeyEvent) -> PromptStep {
    answer_for_input(kind, key, &mut PromptInput::default())
}

/// `answer_for_key` with the prompt's typed state. Digits before an item
/// letter send `Answer::ItemCount`; in a pick-any menu a row's key ticks it
/// and Enter sends the ticked rows.
pub fn answer_for_input(kind: &PromptKind, key: KeyEvent, input: &mut PromptInput) -> PromptStep {
    if key.code == KeyCode::Esc {
        return PromptStep::Answer(Answer::Cancel);
    }
    let c = key_char(key);
    match kind {
        PromptKind::Item { .. } => item_input_step(key, c, input),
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
        PromptKind::Menu {
            items,
            mode: MenuMode::Any,
        } => pick_any_step(items, key, c, input),
        // A page is drawn by the app (`modals::show_page`); the answer is Cancel.
        PromptKind::Page { .. } => PromptStep::Answer(Answer::Cancel),
    }
}

/// C `getobj`: digits build a count, Backspace takes one off, a letter ends it.
fn item_input_step(key: KeyEvent, c: Option<char>, input: &mut PromptInput) -> PromptStep {
    if key.code == KeyCode::Backspace {
        input.count /= 10;
        return PromptStep::Ignore;
    }
    if let Some(d) = c.and_then(|c| c.to_digit(10)) {
        input.count = (input.count * 10 + d).min(LARGEST_INT);
        return PromptStep::Ignore;
    }
    match item_step(c) {
        PromptStep::Answer(Answer::Item(l)) if input.count > 0 && l.is_ascii_alphabetic() => {
            PromptStep::Answer(Answer::ItemCount(l, input.count))
        }
        step => step,
    }
}

/// A pick-any menu (tty `PICK_ANY`): a row's key ticks it, `.` ticks every row
/// that can be picked, `-` clears, Enter or space sends the ticked rows.
fn pick_any_step(
    items: &[MenuItem],
    key: KeyEvent,
    c: Option<char>,
    input: &mut PromptInput,
) -> PromptStep {
    input.picked.resize(items.len(), false);
    if key.code == KeyCode::Enter {
        return PromptStep::Answer(Answer::Menu(ticked(&input.picked)));
    }
    let Some(c) = c else {
        return PromptStep::Ignore;
    };
    if let Some(i) = items.iter().position(|item| item.keys.contains(c)) {
        input.picked[i] = !input.picked[i];
        return PromptStep::Ignore;
    }
    match c {
        ' ' => PromptStep::Answer(Answer::Menu(ticked(&input.picked))),
        '.' => {
            for (on, item) in input.picked.iter_mut().zip(items) {
                *on = !item.keys.is_empty();
            }
            PromptStep::Ignore
        }
        '-' => {
            input.picked.fill(false);
            PromptStep::Ignore
        }
        _ => PromptStep::Ignore,
    }
}

fn ticked(picked: &[bool]) -> Vec<usize> {
    (0..picked.len()).filter(|i| picked[*i]).collect()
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

    fn input_step(kind: &PromptKind, keys: &[KeyEvent], input: &mut PromptInput) -> PromptStep {
        keys.iter()
            .map(|key| answer_for_input(kind, *key, input))
            .last()
            .unwrap()
    }

    #[test]
    fn digits_before_an_item_letter_send_the_count() {
        let mut input = PromptInput::default();
        let keys = [k('1'), k('2'), k('d')];
        assert_eq!(
            input_step(&item(), &keys, &mut input),
            answer(Answer::ItemCount('d', 12))
        );
    }

    #[test]
    fn backspace_takes_a_digit_off_the_count() {
        let mut input = PromptInput::default();
        let keys = [k('1'), k('2'), code(KeyCode::Backspace), k('d')];
        assert_eq!(
            input_step(&item(), &keys, &mut input),
            answer(Answer::ItemCount('d', 1))
        );
    }

    #[test]
    fn no_digits_is_a_plain_item_and_zero_is_no_count() {
        let mut input = PromptInput::default();
        assert_eq!(
            input_step(&item(), &[k('d')], &mut input),
            answer(Answer::Item('d'))
        );
        let mut input = PromptInput::default();
        assert_eq!(
            input_step(&item(), &[k('0'), k('d')], &mut input),
            answer(Answer::Item('d'))
        );
    }

    #[test]
    fn a_count_is_capped_like_c() {
        let mut input = PromptInput::default();
        let keys = [k('9'), k('9'), k('9'), k('9'), k('9'), k('9'), k('a')];
        assert_eq!(
            input_step(&item(), &keys, &mut input),
            answer(Answer::ItemCount('a', 32767))
        );
    }

    fn any_menu() -> PromptKind {
        let row = |text: &str, keys: &str| MenuItem {
            text: text.into(),
            keys: keys.into(),
        };
        PromptKind::Menu {
            items: vec![
                row("Armor", ""),
                row("leather armor", "a["),
                row("ring", "b="),
            ],
            mode: MenuMode::Any,
        }
    }

    #[test]
    fn pick_any_menu_ticks_rows_and_sends_them_on_enter() {
        let mut input = PromptInput::default();
        let keys = [k('a'), k('b'), k('a'), code(KeyCode::Enter)];
        assert_eq!(
            input_step(&any_menu(), &keys, &mut input),
            answer(Answer::Menu(vec![2]))
        );
    }

    #[test]
    fn pick_any_menu_cannot_pick_a_row_without_keys() {
        let mut input = PromptInput::default();
        let keys = [k(' ')];
        assert_eq!(
            input_step(&any_menu(), &keys, &mut input),
            answer(Answer::Menu(vec![]))
        );
        let mut input = PromptInput::default();
        let keys = [k('.'), code(KeyCode::Enter)];
        assert_eq!(
            input_step(&any_menu(), &keys, &mut input),
            answer(Answer::Menu(vec![1, 2]))
        );
    }

    #[test]
    fn one_of_menu_cannot_pick_a_row_without_keys() {
        let menu = PromptKind::Menu {
            items: vec![MenuItem {
                text: "Fighting Skills".into(),
                keys: String::new(),
            }],
            mode: MenuMode::One,
        };
        assert_eq!(answer_for_key(&menu, k('a')), PromptStep::Ignore);
        assert_eq!(answer_for_key(&menu, k(' ')), PromptStep::Ignore);
    }
}

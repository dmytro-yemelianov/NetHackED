//! Key to answer: the pure half of the terminal's prompt handling. No terminal
//! or world access, so it is unit-testable.

use crate::keys::map_ukrainian_key;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nethacked_agent::{direction_for_key, Answer, MenuStep, MenuWindow, PromptKind};
use nethacked_types::LARGEST_INT;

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
    // C: cmd.c C('_') is #retravel; the bytes 0x1c-0x1f are no digits.
    if key.modifiers.contains(KeyModifiers::CONTROL)
        && (c.is_ascii_alphabetic() || matches!(c, '\\' | ']' | '^' | '_'))
    {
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
    /// `:` in a menu: read a line, then give it to `PromptInput::searched`.
    Search,
    Ignore,
}

/// What the user has typed so far into the current prompt: the digits before
/// an item letter (C `getobj`'s count) and the menu window of a menu prompt
/// (its page, its ticks, the count before a letter).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PromptInput {
    pub count: u32,
    /// Rows per menu page (C `lmax`); 0 means one page for all rows.
    pub per_page: usize,
    window: Option<MenuWindow>,
}

impl PromptInput {
    /// The window of a menu prompt, made on first use and paged for
    /// `per_page` rows; `None` for any other prompt.
    pub fn menu(&mut self, kind: &PromptKind) -> Option<&mut MenuWindow> {
        let PromptKind::Menu { items, mode } = kind else {
            return None;
        };
        let per_page = self.per_page;
        let window = self
            .window
            .get_or_insert_with(|| MenuWindow::new(items.clone(), mode.clone(), per_page));
        window.set_per_page(per_page);
        Some(window)
    }

    /// The line read for [`PromptStep::Search`], `None` for an escape.
    pub fn searched(&mut self, line: Option<&str>) -> PromptStep {
        self.window
            .as_mut()
            .map_or(PromptStep::Ignore, |w| menu_result(w.search(line)))
    }
}

fn menu_result(step: MenuStep) -> PromptStep {
    match step {
        MenuStep::Continue => PromptStep::Ignore,
        MenuStep::Search => PromptStep::Search,
        MenuStep::Done(answer) => PromptStep::Answer(answer),
    }
}

/// The char a key sends to a menu window: Enter and Esc as C reads them, the
/// page keys of the terminal as the paging keys, letters as typed (arrows are
/// no letters here).
fn menu_char(key: KeyEvent) -> Option<char> {
    match key.code {
        KeyCode::Esc => Some('\x1b'),
        KeyCode::Enter => Some('\n'),
        KeyCode::PageDown => Some('>'),
        KeyCode::PageUp => Some('<'),
        KeyCode::Home => Some('^'),
        KeyCode::End => Some('|'),
        KeyCode::Char(_) => key_char(key),
        _ => None,
    }
}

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
    if key.code == KeyCode::Esc && !matches!(kind, PromptKind::Menu { .. }) {
        return PromptStep::Answer(Answer::Cancel);
    }
    let c = key_char(key);
    match kind {
        PromptKind::Item { .. } => item_input_step(key, c, input),
        PromptKind::Direction => direction_step(c),
        // C tty_yn_function (topl.c:400-433): the key is lower-cased unless the
        // allowed set has an upper-case letter. With no choices any key
        // answers and keeps its case (the letter of `#adjust`).
        PromptKind::YesNo { choices } if choices.is_empty() => match (key.code, c) {
            (KeyCode::Enter, _) => PromptStep::Answer(Answer::YesNo('\n')),
            (KeyCode::Char(_), Some(c)) => PromptStep::Answer(Answer::YesNo(c)),
            _ => PromptStep::Ignore,
        },
        PromptKind::YesNo { choices } => {
            let keep_case = choices.chars().any(|c| c.is_ascii_uppercase());
            let c = c.map(|c| if keep_case { c } else { c.to_ascii_lowercase() });
            match c.filter(|c| choices.contains(*c)) {
                Some(c) => PromptStep::Answer(Answer::YesNo(c)),
                None => PromptStep::Ignore,
            }
        }
        PromptKind::Text => PromptStep::Ignore,
        PromptKind::Position => PromptStep::Ignore,
        PromptKind::Menu { .. } => match (input.menu(kind), menu_char(key)) {
            (Some(window), Some(c)) => menu_result(window.key(c)),
            _ => PromptStep::Ignore,
        },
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
        // C: invent.c getobj: only HANDS_SYM '-' returns before the count is used.
        PromptStep::Answer(Answer::Item(l)) if input.count > 0 && l != '-' => {
            PromptStep::Answer(Answer::ItemCount(l, input.count))
        }
        step => step,
    }
}

// C: invent.c getobj
fn item_step(c: Option<char>) -> PromptStep {
    match c {
        Some(c) if c.is_ascii_alphabetic() || matches!(c, '-' | '#' | '$') => {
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
    fn control_and_meta_keys() {
        let with = |c, m| KeyEvent::new(KeyCode::Char(c), m);
        assert_eq!(key_char(with('p', KeyModifiers::CONTROL)), Some('\x10'));
        assert_eq!(key_char(with('p', KeyModifiers::ALT)), Some('\u{f0}'));
        assert_eq!(key_char(with('з', KeyModifiers::ALT)), Some('\u{f0}'));
        assert_eq!(key_char(code(KeyCode::Up)), Some('k'));
        assert_eq!(key_char(code(KeyCode::Enter)), None);
    }

    #[test]
    fn control_punctuation_keeps_its_control_byte() {
        // C: cmd.c C('_') is #retravel; none of 0x1c-0x1f is a digit.
        let ctrl = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL);
        for (c, byte) in [('\\', '\x1c'), (']', '\x1d'), ('^', '\x1e'), ('_', '\x1f')] {
            assert_eq!(key_char(ctrl(c)), Some(byte));
        }
    }

    #[test]
    fn item_prompt_takes_the_hash_letter() {
        assert_eq!(item_step(Some('#')), answer(Answer::Item('#')));
        assert_eq!(item_step(Some('$')), answer(Answer::Item('$')));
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
    fn a_count_before_the_overflow_letter_is_kept() {
        // C: invent.c getobj reads the count for any letter; only '-' returns before it is used.
        let mut input = PromptInput::default();
        assert_eq!(
            input_step(&item(), &[k('2'), k('#')], &mut input),
            answer(Answer::ItemCount('#', 2))
        );
        let mut input = PromptInput::default();
        assert_eq!(
            input_step(&item(), &[k('2'), k('-')], &mut input),
            answer(Answer::Item('-'))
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

    #[test]
    fn yes_no_lowercases_unless_the_choices_have_capitals() {
        let rl = PromptKind::YesNo {
            choices: "rl".into(),
        };
        assert_eq!(answer_for_key(&rl, k('R')), answer(Answer::YesNo('r')));
        assert_eq!(answer_for_key(&rl, k('L')), answer(Answer::YesNo('l')));
        let caps = PromptKind::YesNo {
            choices: "yNa".into(),
        };
        assert_eq!(answer_for_key(&caps, k('N')), answer(Answer::YesNo('N')));
        assert_eq!(answer_for_key(&caps, k('n')), PromptStep::Ignore);
    }

    #[test]
    fn yes_no_with_no_choices_takes_any_key_and_keeps_its_case() {
        let any = PromptKind::YesNo {
            choices: String::new(),
        };
        assert_eq!(answer_for_key(&any, k('Z')), answer(Answer::YesNo('Z')));
        assert_eq!(answer_for_key(&any, k('j')), answer(Answer::YesNo('j')));
        assert_eq!(answer_for_key(&any, k('?')), answer(Answer::YesNo('?')));
        assert_eq!(
            answer_for_key(&any, code(KeyCode::Esc)),
            answer(Answer::Cancel)
        );
        assert_eq!(
            answer_for_key(&any, code(KeyCode::F(1))),
            PromptStep::Ignore
        );
    }

    fn menu(items: Vec<nethacked_agent::MenuItem>, mode: nethacked_agent::MenuMode) -> PromptKind {
        PromptKind::Menu { items, mode }
    }

    fn auto_rows(n: usize) -> Vec<nethacked_agent::MenuItem> {
        (0..n)
            .map(|i| nethacked_agent::MenuItem {
                text: format!("row {i}"),
                keys: "a".into(),
                auto: true,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn a_menu_answers_with_counts_and_tells_escape_from_closing() {
        let kind = menu(auto_rows(3), nethacked_agent::MenuMode::Any);
        let mut input = PromptInput::default();
        let keys = [k('2'), k('b'), k('c'), code(KeyCode::Enter)];
        assert_eq!(
            input_step(&kind, &keys, &mut input),
            answer(Answer::MenuCounts(vec![(1, 2), (2, 0)]))
        );
        let mut input = PromptInput::default();
        assert_eq!(
            input_step(&kind, &[code(KeyCode::Enter)], &mut input),
            answer(Answer::Menu(vec![]))
        );
        let mut input = PromptInput::default();
        assert_eq!(
            input_step(&kind, &[code(KeyCode::Esc)], &mut input),
            answer(Answer::Cancel)
        );
    }

    #[test]
    fn a_menu_with_no_pick_closes_on_any_key() {
        let kind = menu(auto_rows(2), nethacked_agent::MenuMode::None);
        for key in [k('x'), k('a'), code(KeyCode::Enter), k(' ')] {
            let mut input = PromptInput::default();
            assert_eq!(
                answer_for_input(&kind, key, &mut input),
                answer(Answer::Cancel)
            );
        }
    }

    #[test]
    fn a_colon_asks_for_a_line_and_the_line_ticks_the_rows() {
        let kind = menu(auto_rows(3), nethacked_agent::MenuMode::Any);
        let mut input = PromptInput::default();
        assert_eq!(
            answer_for_input(&kind, k(':'), &mut input),
            PromptStep::Search
        );
        assert_eq!(input.searched(Some("ROW 2")), PromptStep::Ignore);
        assert_eq!(
            input_step(&kind, &[code(KeyCode::Enter)], &mut input),
            answer(Answer::Menu(vec![2]))
        );
    }

    #[test]
    fn the_page_keys_of_the_terminal_turn_menu_pages() {
        let kind = menu(auto_rows(5), nethacked_agent::MenuMode::Any);
        let mut input = PromptInput {
            per_page: 2,
            ..PromptInput::default()
        };
        input_step(
            &kind,
            &[code(KeyCode::PageDown), code(KeyCode::PageDown)],
            &mut input,
        );
        assert_eq!(input.menu(&kind).unwrap().page(), 2);
        input_step(&kind, &[code(KeyCode::Home)], &mut input);
        assert_eq!(input.menu(&kind).unwrap().page(), 0);
        input_step(&kind, &[code(KeyCode::End)], &mut input);
        assert_eq!(input.menu(&kind).unwrap().page(), 2);
    }
}

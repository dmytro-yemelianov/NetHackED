//! Key to answer for the menu prompts (tty `process_menu_window`): selectors,
//! group accelerators and paging. No terminal access, so it is unit-testable.

use crate::prompts::{PromptInput, PromptStep};
use crossterm::event::{KeyCode, KeyEvent};
use nethacked_agent::{Answer, MenuItem};

/// The rows on the menu's current page (C `plist[curr_page]`).
fn page_range(len: usize, input: &PromptInput) -> std::ops::Range<usize> {
    if input.per_page == 0 {
        return 0..len;
    }
    let start = (input.page * input.per_page).min(len);
    start..(start + input.per_page).min(len)
}

fn page_count(len: usize, input: &PromptInput) -> usize {
    if input.per_page == 0 {
        1
    } else {
        len.div_ceil(input.per_page).max(1)
    }
}

/// The group accelerators of a row: its keys after the selector (C `gselector`).
fn group_keys(item: &MenuItem) -> &str {
    item.keys
        .char_indices()
        .nth(1)
        .map_or("", |(i, _)| &item.keys[i..])
}

/// C `process_menu_window`'s paging keys. `Some(finish)` when `c` was one;
/// `finish` is set when space on the last page ends the menu.
fn page_key(len: usize, c: char, input: &mut PromptInput) -> Option<bool> {
    let last = page_count(len, input) - 1;
    match c {
        '>' | ' ' if input.page < last => input.page += 1,
        ' ' => return Some(true),
        '>' => {}
        '<' => input.page = input.page.saturating_sub(1),
        '^' => input.page = 0,
        '|' => input.page = last,
        _ => return None,
    }
    Some(false)
}

/// A pick-any menu (tty `PICK_ANY`): a row's selector ticks it on the current
/// page, a group accelerator ticks every row that carries it, `.` ticks every
/// row that can be picked, `-` clears, `>` `<` `^` `|` turn pages, Enter (or
/// space on the last page) sends the ticked rows.
pub(crate) fn pick_any_step(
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
    // C checks the group accelerators first (wintty.c:1742-1747).
    if items.iter().any(|item| group_keys(item).contains(c)) {
        for (on, item) in input.picked.iter_mut().zip(items) {
            if group_keys(item).contains(c) {
                *on = !*on;
            }
        }
        return PromptStep::Ignore;
    }
    let range = page_range(items.len(), input);
    if let Some(i) = range.clone().find(|i| items[*i].keys.starts_with(c)) {
        input.picked[i] = !input.picked[i];
        return PromptStep::Ignore;
    }
    match page_key(items.len(), c, input) {
        Some(true) => return PromptStep::Answer(Answer::Menu(ticked(&input.picked))),
        Some(false) => return PromptStep::Ignore,
        None => {}
    }
    match c {
        '.' => {
            for (on, item) in input.picked.iter_mut().zip(items) {
                *on = !item.keys.is_empty();
            }
        }
        '-' => input.picked.fill(false),
        _ => {}
    }
    PromptStep::Ignore
}

fn ticked(picked: &[bool]) -> Vec<usize> {
    (0..picked.len()).filter(|i| picked[*i]).collect()
}

/// A menu that takes one item (tty `PICK_ONE`): a selector on the current
/// page picks its row, a group accelerator that matches exactly one row picks
/// that row, `>` `<` `^` `|` turn pages.
pub(crate) fn menu_step(
    items: &[MenuItem],
    c: Option<char>,
    input: &mut PromptInput,
) -> PromptStep {
    let Some(c) = c else {
        return PromptStep::Ignore;
    };
    let groups: Vec<usize> = (0..items.len())
        .filter(|i| group_keys(&items[*i]).contains(c))
        .collect();
    if let [only] = groups[..] {
        return PromptStep::Answer(Answer::Menu(vec![only]));
    }
    let pick = page_range(items.len(), input).find(|i| items[*i].keys.starts_with(c));
    if let Some(i) = pick {
        return PromptStep::Answer(Answer::Menu(vec![i]));
    }
    // Space on the last page ends a one-of menu with nothing picked.
    page_key(items.len(), c, input);
    PromptStep::Ignore
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompts::answer_for_key;
    use crossterm::event::KeyModifiers;
    use nethacked_agent::{MenuMode, PromptKind};

    fn k(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE)
    }
    fn code(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }
    fn answer(a: Answer) -> PromptStep {
        PromptStep::Answer(a)
    }
    fn input_step(kind: &PromptKind, keys: &[KeyEvent], input: &mut PromptInput) -> PromptStep {
        keys.iter()
            .map(|key| crate::prompts::answer_for_input(kind, *key, input))
            .last()
            .unwrap()
    }

    #[test]
    fn one_of_menu_takes_its_keys() {
        let item = |text: &str, keys: &str| nethacked_agent::MenuItem {
            text: text.into(),
            keys: keys.into(),
            ..MenuItem::default()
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

    fn any_menu() -> PromptKind {
        let row = |text: &str, keys: &str| MenuItem {
            text: text.into(),
            keys: keys.into(),
            ..MenuItem::default()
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
                ..MenuItem::default()
            }],
            mode: MenuMode::One,
        };
        assert_eq!(answer_for_key(&menu, k('a')), PromptStep::Ignore);
        assert_eq!(answer_for_key(&menu, k(' ')), PromptStep::Ignore);
    }

    fn mrow(text: &str, keys: &str) -> MenuItem {
        MenuItem {
            text: text.into(),
            keys: keys.into(),
            ..MenuItem::default()
        }
    }

    #[test]
    fn a_class_symbol_ticks_every_row_of_its_group() {
        let menu = PromptKind::Menu {
            items: vec![
                mrow("a +1 spear", "a)"),
                mrow("a +0 dagger", "b)"),
                mrow("a +3 small shield", "c["),
            ],
            mode: MenuMode::Any,
        };
        let mut input = PromptInput::default();
        let keys = [k(')'), code(KeyCode::Enter)];
        assert_eq!(
            input_step(&menu, &keys, &mut input),
            answer(Answer::Menu(vec![0, 1]))
        );
    }

    #[test]
    fn a_long_pick_any_menu_pages_like_tty() {
        let items: Vec<MenuItem> = (0..5)
            .map(|i| mrow("x", &format!("{}", (b'a' + i as u8) as char)))
            .collect();
        let menu = PromptKind::Menu {
            items,
            mode: MenuMode::Any,
        };
        let mut input = PromptInput {
            per_page: 2,
            ..PromptInput::default()
        };
        // 'c' is on page 2: ignored on page 1, ticks after '>'.
        input_step(&menu, &[k('c')], &mut input);
        assert!(!input.picked[2]);
        input_step(&menu, &[k('>'), k('c')], &mut input);
        assert_eq!((input.page, input.picked[2]), (1, true));
        input_step(&menu, &[k('<')], &mut input);
        assert_eq!(input.page, 0);
        input_step(&menu, &[k('|')], &mut input);
        assert_eq!(input.page, 2);
        // '>' on the last page stays; space there sends the ticked rows.
        input_step(&menu, &[k('>')], &mut input);
        assert_eq!(input.page, 2);
        assert_eq!(
            input_step(&menu, &[k(' ')], &mut input),
            answer(Answer::Menu(vec![2]))
        );
        // space on an earlier page turns the page instead of ending.
        let mut input = PromptInput {
            per_page: 2,
            ..PromptInput::default()
        };
        assert_eq!(input_step(&menu, &[k(' ')], &mut input), PromptStep::Ignore);
        assert_eq!(input.page, 1);
    }
}

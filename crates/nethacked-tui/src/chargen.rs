//! The choice of a character on the terminal: the engine's questions, one screen each. What is
//! asked and what fits together is the engine's ([`Chooser`]); here are keys and drawing.

use crate::keys::map_ukrainian_key;
use crate::render::screen_offsets;
use crossterm::{
    cursor::MoveTo,
    event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use nethacked_agent::{Chooser, ChooserLine, ChooserStep, ChooserView};
use nethacked_i18n::{Locale, Messages};
use std::io::{self, Stdout, Write};

/// The rows of a window of the menu under its title and blank line, over its footer.
const PAGE: usize = 20;

/// The line of a menu as C's tty draws it: the letter, `+` for a ticked row, and the text.
fn shown(line: &ChooserLine) -> String {
    match line.key {
        Some(key) => format!("{key} {} {}", if line.on { '+' } else { '-' }, line.text),
        None => line.text.clone(),
    }
}

/// The lines of page `page` of `view`, the prompt first, and the number of pages.
pub(crate) fn window(view: &ChooserView, page: usize, locale: Locale) -> (Vec<String>, usize) {
    let pages = view.lines.len().div_ceil(PAGE).max(1);
    let page = page.min(pages - 1);
    let mut out = vec![view.prompt.clone(), String::new()];
    out.extend(view.lines.iter().skip(page * PAGE).take(PAGE).map(shown));
    if pages > 1 {
        out.push(Messages::inventory_page_footer(page + 1, pages, locale));
    }
    (out, pages)
}

fn draw(stdout: &mut Stdout, lines: &[String]) -> io::Result<()> {
    let (ox, oy) = screen_offsets();
    queue!(stdout, Clear(ClearType::All))?;
    for (y, line) in lines.iter().enumerate() {
        let color = if y == 0 { Color::Yellow } else { Color::White };
        queue!(
            stdout,
            MoveTo(ox + 1, oy + y as u16),
            SetForegroundColor(color),
            Print(line),
            ResetColor
        )?;
    }
    stdout.flush()
}

/// The character of a key event, as the chooser reads it: Enter is `\n`, Escape `\x1b`.
/// Ctrl+C and Ctrl+D leave, as Escape does.
pub(crate) fn char_of(key: KeyEvent) -> Option<char> {
    let control = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
        KeyCode::Char('c' | 'd') if control => Some('\x1b'),
        KeyCode::Char(c) => Some(map_ukrainian_key(c)),
        KeyCode::Enter => Some('\n'),
        KeyCode::Esc => Some('\x1b'),
        _ => None,
    }
}

/// One key on the menu: `>`, `<` and, before the last page, space turn its pages.
pub(crate) fn turn(page: usize, pages: usize, key: char) -> Option<usize> {
    match key {
        '>' => Some((page + 1).min(pages - 1)),
        '<' => Some(page.saturating_sub(1)),
        ' ' if page + 1 < pages => Some(page + 1),
        _ => None,
    }
}

fn read_char() -> io::Result<char> {
    loop {
        if let Event::Key(key) = crate::input::read_event()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if let Some(c) = char_of(key) {
                return Ok(c);
            }
        }
    }
}

/// Puts the questions of `chooser` until it is done (true) or left (false).
pub(crate) fn choose(
    stdout: &mut Stdout,
    chooser: &mut Chooser,
    locale: Locale,
) -> io::Result<bool> {
    let mut page = 0;
    loop {
        // C `pline`: what the engine said is read before the next window
        let said = chooser.take_messages();
        if !said.is_empty() {
            let more = format!("{}  --More--", said.join("  "));
            draw(stdout, std::slice::from_ref(&more))?;
            read_char()?;
        }
        let Some(view) = chooser.view() else {
            return Ok(chooser.step() == ChooserStep::Done);
        };
        let (lines, pages) = window(&view, page, locale);
        draw(stdout, &lines)?;
        let key = read_char()?;
        if let Some(to) = turn(page, pages, key) {
            page = to;
            continue;
        }
        let before = view.prompt;
        chooser.key(key);
        if chooser.view().is_some_and(|v| v.prompt != before) {
            page = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chooser(locale: Locale) -> Chooser {
        Chooser::new(7, "Ann", Default::default(), Default::default(), locale)
    }

    /// Every question of the choice is one window with C's letters, in both languages.
    #[test]
    fn the_questions_are_drawn_in_both_languages() {
        for (locale, role) in [(Locale::En, "Pick a role"), (Locale::Uk, "Оберіть")] {
            let mut c = chooser(locale);
            c.key('n');
            let (lines, pages) = window(&c.view().unwrap(), 0, locale);
            assert!(lines[0].starts_with(role), "{lines:?}");
            assert!(lines.iter().any(|l| l.starts_with("w - ")), "{lines:?}");
            assert_eq!(pages, 2, "{lines:?}");
        }
    }

    /// The filter is longer than a screen: its pages turn, and space confirms on the last.
    #[test]
    fn the_filter_turns_its_pages() {
        let mut c = chooser(Locale::En);
        "n~".chars().for_each(|k| {
            c.key(k);
        });
        let view = c.view().unwrap();
        let (_, pages) = window(&view, 0, Locale::En);
        assert_eq!(turn(0, pages, ' '), Some(1));
        assert_eq!(turn(pages - 1, pages, ' '), None);
        assert_eq!(turn(0, pages, '<'), Some(0));
    }

    #[test]
    fn control_c_leaves_and_enter_is_a_newline() {
        let key = |code, m| char_of(KeyEvent::new(code, m));
        assert_eq!(key(KeyCode::Char('c'), KeyModifiers::CONTROL), Some('\x1b'));
        assert_eq!(key(KeyCode::Enter, KeyModifiers::NONE), Some('\n'));
        assert_eq!(key(KeyCode::F(1), KeyModifiers::NONE), None);
    }
}

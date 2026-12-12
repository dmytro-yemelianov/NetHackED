use crate::keys::{help_lines, is_cancel, map_ukrainian_key};
use crate::pager::Pager;
use crate::render::{screen_offsets, VIEW_ROWS};
use crossterm::{
    cursor::MoveTo,
    event::{Event, KeyCode, KeyEventKind},
    execute, queue,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use nethacked_agent::{ItemChoice, MenuItem, MenuWindow};
use nethacked_i18n::{t, Locale, Messages};
use nethacked_sim::SimulationWorld;
use std::io::{self, Stdout, Write};

pub(crate) fn show_conducts_modal(stdout: &mut Stdout, world: &SimulationWorld) -> io::Result<()> {
    let (ox, oy) = screen_offsets();
    execute!(stdout, Clear(ClearType::All))?;
    let loc = world.locale;
    let title = t("tui.conducts_title", loc);

    execute!(
        stdout,
        MoveTo(ox + 2, oy + 1),
        SetForegroundColor(Color::Yellow),
        Print(title),
        ResetColor
    )?;

    let conducts = [
        (t("conduct.pacifist", loc), world.conducts.pacifist),
        (t("conduct.vegan", loc), world.conducts.vegan),
        (t("conduct.vegetarian", loc), world.conducts.vegetarian),
        (t("conduct.atheist", loc), world.conducts.atheist),
        (t("conduct.illiterate", loc), world.conducts.illiterate),
        (t("conduct.genocideless", loc), world.conducts.genocideless),
        (t("conduct.polypileless", loc), world.conducts.polypileless),
        (t("conduct.wishless", loc), world.conducts.wishless),
    ];

    for (idx, (name, active)) in conducts.iter().enumerate() {
        let (status_str, status_color) = if *active {
            (t("tui.conduct_active", loc), Color::Green)
        } else {
            (t("tui.conduct_broken", loc), Color::Red)
        };

        execute!(
            stdout,
            MoveTo(ox + 4, oy + 3 + (idx * 2) as u16),
            SetForegroundColor(Color::White),
            Print(format!("{name:<60} ")),
            SetForegroundColor(status_color),
            Print(status_str),
            ResetColor
        )?;
    }

    let footer = t("tui.return_prompt", loc);
    execute!(
        stdout,
        MoveTo(ox + 4, oy + 20),
        SetForegroundColor(Color::DarkGrey),
        Print(footer),
        ResetColor
    )?;

    loop {
        if let Event::Key(key) = crate::input::read_event()? {
            let code = match key.code {
                KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                other => other,
            };
            if key.kind == KeyEventKind::Press
                && (is_cancel(&key)
                    || matches!(code, KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char(' ')))
            {
                break;
            }
        }
    }
    Ok(())
}

/// Draw `title` and the `rows` of one page, with a page footer when needed.
fn draw_page(
    stdout: &mut Stdout,
    title: &str,
    rows: &[String],
    page: usize,
    locale: Locale,
) -> io::Result<()> {
    let (ox, oy) = screen_offsets();
    // C cuts a text window's line at the screen width (wintty.c:1810).
    let room = crate::render::terminal_size().0.saturating_sub(ox + 2);
    let title = &clip(title, room);
    let pages = Pager::page_count(rows.len());
    let shown = Pager { page }.page_items(rows);
    queue!(
        stdout,
        Clear(ClearType::All),
        MoveTo(ox + 2, oy + 1),
        SetForegroundColor(Color::Cyan),
        Print(title),
        ResetColor
    )?;
    for (idx, row) in shown.iter().enumerate() {
        queue!(
            stdout,
            MoveTo(ox + 2, oy + 3 + idx as u16),
            SetForegroundColor(Color::White),
            Print(clip(row, room)),
            ResetColor
        )?;
    }
    if pages > 1 {
        let footer = Messages::inventory_page_footer(page + 1, pages, locale);
        queue!(
            stdout,
            MoveTo(ox + 2, oy + 23),
            SetForegroundColor(Color::DarkGrey),
            Print(clip(&footer, room)),
            ResetColor
        )?;
    }
    stdout.flush()
}

/// Show `rows` page by page; `>` and `<` turn the page, any other key ends.
fn show_rows(stdout: &mut Stdout, title: &str, rows: &[String], locale: Locale) -> io::Result<()> {
    let mut pager = Pager::default();
    loop {
        draw_page(stdout, title, rows, pager.page, locale)?;
        let Event::Key(key) = crate::input::read_event()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        match key.code {
            KeyCode::Char('>') | KeyCode::PageDown => pager.next(rows.len()),
            KeyCode::Char('<') | KeyCode::PageUp => pager.prev(),
            _ => return Ok(()),
        }
    }
}

/// A `PromptKind::Page`: the lines in a full-screen window; a key turns the
/// page and Escape closes the window (C `process_text_window`). Then the
/// screen is erased (C `tty_dismiss_nhwindow`, `erase_menu_or_text`).
pub(crate) fn show_page(stdout: &mut Stdout, lines: &[String], more: &str) -> io::Result<()> {
    let (cols, rows) = crossterm::terminal::size().unwrap_or((80, 24));
    let room = usize::from(rows.saturating_sub(1)).max(1);
    for chunk in lines.chunks(room) {
        queue!(stdout, Clear(ClearType::All))?;
        for (i, line) in chunk.iter().enumerate() {
            queue!(stdout, MoveTo(0, i as u16), Print(clip(line, cols)))?;
        }
        queue!(
            stdout,
            MoveTo(0, chunk.len() as u16),
            Print(clip(more, cols))
        )?;
        stdout.flush()?;
        if wait_key()? == KeyCode::Esc {
            break;
        }
    }
    queue!(stdout, Clear(ClearType::All))?;
    stdout.flush()
}

/// `text` cut to `cols` characters, so a long line never wraps onto the next row.
fn clip(text: &str, cols: u16) -> String {
    text.chars().take(usize::from(cols)).collect()
}

fn wait_key() -> io::Result<KeyCode> {
    loop {
        if let Event::Key(key) = crate::input::read_event()? {
            if key.kind == KeyEventKind::Press {
                return Ok(key.code);
            }
        }
    }
}

/// Draw lettered items: the inventory (`i`) or the candidates of a prompt.
pub(crate) fn show_item_list(
    stdout: &mut Stdout,
    title: &str,
    items: &[ItemChoice],
    empty: &str,
    locale: Locale,
) -> io::Result<()> {
    let rows: Vec<String> = if items.is_empty() {
        vec![empty.to_string()]
    } else {
        items
            .iter()
            .map(|i| format!("{} - {}", i.letter, i.name))
            .collect()
    };
    show_rows(stdout, title, &rows, locale)
}

/// The key reference: every bound key from the engine's key map, then the local keys.
pub(crate) fn show_help_modal(stdout: &mut Stdout, locale: Locale, seed: u64) -> io::Result<()> {
    let mut rows = help_lines(locale);
    rows.push(String::new());
    rows.push(t("tui.help_quit", locale).to_string());
    rows.push(format!("{}: {}", t("tui.seed", locale), seed));
    show_rows(stdout, t("tui.help_title", locale), &rows, locale)
}

/// A menu drawn over the right side of the map, as tty draws one: a pickable
/// row as `k - text` (`k * text` once ticked, `k # text` with a count), a
/// heading in inverse video, any other row as its bare text. The window holds
/// the page and the ticks.
pub(crate) fn draw_menu_items(
    stdout: &mut Stdout,
    window: &MenuWindow,
    locale: Locale,
) -> io::Result<()> {
    draw_menu_items_at(stdout, window, crate::render::terminal_size(), locale)
}

/// Rows per menu page: C `tty_end_menu`'s `lmax = min(52, rows - 1)`, less the
/// top message line and the footer row this frontend keeps.
pub(crate) fn menu_page_lines() -> usize {
    menu_page_lines_for(crate::render::terminal_size().1)
}

fn menu_page_lines_for(rows: u16) -> usize {
    usize::from(rows.min(24).saturating_sub(2)).clamp(1, 52)
}

/// C `process_menu_window`'s footer: "(n of m)" on a paged menu, "(end) " otherwise.
pub(crate) fn menu_footer(label: Option<(usize, usize)>, locale: Locale) -> String {
    match label {
        Some((page, pages)) => Messages::menu_page_footer(page, pages, locale),
        None => Messages::menu_end_footer(locale).to_string(),
    }
}

/// One menu row as text. `letter` is the one the window shows for it, `None`
/// for a heading or a plain line; `ticked` is `Some(0)` for all of the stack
/// (C `*`), `Some(n)` for a count (C `#`).
pub(crate) fn menu_line(item: &MenuItem, letter: Option<char>, ticked: Option<u32>) -> String {
    match letter {
        Some(k) => {
            let mark = match ticked {
                None => '-',
                Some(0) => '*',
                Some(_) => '#',
            };
            format!("{k} {mark} {}", item.text)
        }
        None => item.text.clone(),
    }
}

/// The footer line, right-aligned to `right` and at least `width` wide.
fn draw_footer(
    stdout: &mut impl Write,
    (right, y): (u16, u16),
    width: usize,
    footer: &str,
) -> io::Result<()> {
    let width = width.max(footer.chars().count() + 1);
    queue!(
        stdout,
        MoveTo(right.saturating_sub(width as u16), y),
        SetForegroundColor(Color::White),
        Print(format!("{footer:<width$}")),
        ResetColor
    )
}

fn draw_menu_items_at(
    stdout: &mut impl Write,
    window: &MenuWindow,
    (cols, rows): (u16, u16),
    locale: Locale,
) -> io::Result<()> {
    let (ox, oy) = crate::render::screen_offsets_for(cols, rows);
    let items = window.items();
    // C `tty_end_menu` cuts a line longer than the screen to `cols - 2`
    // characters (wintty.c:2729-2731); here `cols` is the 80 of the frame.
    let frame = cols.min(80);
    let lines: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            clip(
                &menu_line(item, window.letter(i), window.ticked(i)),
                frame.saturating_sub(2),
            )
        })
        .collect();
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) + 1;
    let left = ox + cols.min(80).saturating_sub(width as u16);
    let page = window.page_range();
    // A page that reaches the status lines takes the whole screen below the
    // top line (C clears the screen for a menu that is not in a corner).
    if page.len() + 2 > usize::from(VIEW_ROWS).saturating_sub(3) {
        queue!(stdout, MoveTo(0, oy + 1), Clear(ClearType::FromCursorDown))?;
    }
    let mut drawn = 0;
    for (i, row) in page.enumerate() {
        drawn = i + 1;
        queue!(stdout, MoveTo(left, oy + 1 + i as u16))?;
        if items[row].heading {
            queue!(stdout, SetAttribute(Attribute::Reverse))?;
        }
        queue!(
            stdout,
            SetForegroundColor(Color::White),
            Print(format!("{:<width$}", lines[row])),
            SetAttribute(Attribute::Reset),
            ResetColor
        )?;
    }
    let footer = clip(
        &menu_footer(window.page_label(), locale),
        frame.saturating_sub(2),
    );
    draw_footer(
        stdout,
        (ox + cols.min(80), oy + 1 + drawn as u16),
        width,
        &footer,
    )?;
    stdout.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_agent::MenuMode;

    #[test]
    fn page_lines_are_clipped_to_the_terminal_width() {
        assert_eq!(clip("abcdef", 4), "abcd");
        assert_eq!(clip("ab", 4), "ab");
        assert_eq!(clip("\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}");
        assert_eq!(clip("abc", 0), "");
    }

    fn row(text: &str, keys: &str) -> MenuItem {
        MenuItem {
            text: text.into(),
            keys: keys.into(),
            ..MenuItem::default()
        }
    }

    fn auto(text: &str) -> MenuItem {
        MenuItem {
            auto: true,
            ..row(text, "a")
        }
    }

    fn window(items: Vec<MenuItem>, mode: MenuMode, size: (u16, u16)) -> MenuWindow {
        MenuWindow::new(items, mode, menu_page_lines_for(size.1))
    }

    fn drawn(window: &MenuWindow, size: (u16, u16)) -> String {
        let mut out = Vec::new();
        draw_menu_items_at(&mut out, window, size, Locale::En).unwrap();
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn menu_survives_a_small_terminal() {
        let items: Vec<MenuItem> = (0..40).map(|_| auto(&"x".repeat(60))).collect();
        for size in [(40, 10), (10, 2), (0, 0), (80, 24)] {
            drawn(&window(items.clone(), MenuMode::Any, size), size);
        }
    }

    #[test]
    fn headings_are_inverse_and_plain_lines_are_bare_text() {
        let heading = MenuItem {
            heading: true,
            ..row("Fighting Skills", "")
        };
        let items = vec![heading, row("", ""), auto("Dagger [Basic]")];
        let text = drawn(&window(items, MenuMode::Any, (80, 24)), (80, 24));
        assert!(text.contains("\x1b[7m"), "inverse before the heading");
        assert!(text.contains("a - Dagger [Basic]"));
        assert_eq!(text.matches("\x1b[7m").count(), 1, "one heading");
    }

    #[test]
    fn ticked_rows_show_c_marks() {
        let ring = row("ring", "b=");
        assert_eq!(menu_line(&ring, Some('b'), Some(0)), "b * ring");
        assert_eq!(menu_line(&ring, Some('b'), Some(3)), "b # ring");
        assert_eq!(menu_line(&ring, Some('b'), None), "b - ring");
        let plain = row("      * Dagger", "");
        assert_eq!(menu_line(&plain, None, None), "      * Dagger");
    }

    #[test]
    fn the_letters_start_again_on_each_page_and_the_footer_says_which() {
        let items: Vec<MenuItem> = (0..60).map(|i| auto(&format!("item{i}"))).collect();
        let mut w = window(items, MenuMode::Any, (80, 24));
        let first = drawn(&w, (80, 24));
        assert!(first.contains("a - item0") && first.contains("(1 of 3)"));
        assert!(!first.contains("item22 "));
        w.key('|');
        let last = drawn(&w, (80, 24));
        assert!(last.contains("item59") && last.contains("(3 of 3)"));
        assert!(last.contains("a - item44"), "a again on the last page");
        assert_eq!(menu_footer(None, Locale::En), "(end) ");
        assert_eq!(menu_footer(None, Locale::Uk), "(кінець) ");
        assert_eq!(menu_footer(Some((1, 2)), Locale::Uk), "(1 з 2)");
    }

    #[test]
    fn a_full_page_takes_the_screen_below_the_top_line() {
        let long: Vec<MenuItem> = (0..30).map(|i| auto(&format!("item{i}"))).collect();
        let short: Vec<MenuItem> = (0..5).map(|i| auto(&format!("item{i}"))).collect();
        let size = (80, 24);
        let clears = |items| drawn(&window(items, MenuMode::Any, size), size).contains("\x1b[J");
        assert!(clears(long));
        assert!(!clears(short));
    }

    /// The text of what `draw_menu_items_at` printed, line by line (the escape
    /// sequences cut out), each with the column it started at.
    fn printed(out: &str) -> Vec<(usize, String)> {
        let mut lines = Vec::new();
        let (mut col, mut text) = (0, String::new());
        let mut chars = out.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '\x1b' {
                text.push(c);
                continue;
            }
            let seq: String =
                std::iter::from_fn(|| chars.next_if(|c| !c.is_ascii_alphabetic())).collect();
            let end = chars.next().unwrap();
            if end == 'H' {
                if !text.is_empty() {
                    lines.push((col, std::mem::take(&mut text)));
                }
                let x: usize = seq
                    .trim_start_matches('[')
                    .split(';')
                    .nth(1)
                    .unwrap()
                    .parse()
                    .unwrap();
                col = x - 1;
            }
        }
        lines.push((col, text));
        lines.retain(|(_, t)| !t.is_empty());
        lines
    }

    #[test]
    fn a_row_of_100_characters_is_cut_not_wrapped() {
        for (text, name) in [("x".repeat(100), "en"), ("ї".repeat(100), "uk")] {
            for size in [(80, 24), (120, 40)] {
                let items = vec![auto(&text), auto("next row")];
                let w = window(items, MenuMode::Any, size);
                let out = drawn(&w, size);
                let (ox, _) = crate::render::screen_offsets_for(size.0, size.1);
                let lines = printed(&out);
                for (col, line) in &lines {
                    let frame_end = usize::from(ox) + 80;
                    assert!(
                        col + line.chars().count() <= frame_end,
                        "{name} {size:?}: {col} {line:?}"
                    );
                }
                assert!(lines.iter().any(|(_, l)| l.starts_with("a - ")
                    && l.contains(&text[..text.char_indices().nth(10).unwrap().0])));
                assert!(
                    lines.iter().any(|(_, l)| l.starts_with("b - next row")),
                    "{name} {size:?}: {lines:?}"
                );
                assert!(lines.iter().all(|(_, l)| l.chars().count() <= 80));
            }
        }
    }
}

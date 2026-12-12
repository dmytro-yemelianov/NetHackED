use crate::keys::{help_lines, is_cancel, map_ukrainian_key};
use crate::pager::Pager;
use crate::render::screen_offsets;
use crossterm::{
    cursor::MoveTo,
    event::{self, Event, KeyCode, KeyEventKind},
    execute, queue,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use nethacked_agent::{ItemChoice, MenuItem};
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
        if let Event::Key(key) = event::read()? {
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
            Print(row),
            ResetColor
        )?;
    }
    if pages > 1 {
        let footer = Messages::inventory_page_footer(page + 1, pages, locale);
        queue!(
            stdout,
            MoveTo(ox + 2, oy + 23),
            SetForegroundColor(Color::DarkGrey),
            Print(footer),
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
        let Event::Key(key) = event::read()? else {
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

/// A `PromptKind::Page`: the lines in a full-screen window; any key closes it
/// and the screen is erased (C `tty_dismiss_nhwindow`, `erase_menu_or_text`).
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
        wait_key()?;
    }
    queue!(stdout, Clear(ClearType::All))?;
    stdout.flush()
}

/// `text` cut to `cols` characters, so a long line never wraps onto the next row.
fn clip(text: &str, cols: u16) -> String {
    text.chars().take(usize::from(cols)).collect()
}

fn wait_key() -> io::Result<()> {
    loop {
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                return Ok(());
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
/// row as `k - text` (`k + text` once ticked), a heading in inverse video,
/// any other row as its bare text (the engine's text already has room for the
/// letter). `picked` is the pick-any menu's
/// ticks, empty for a one-of menu.
pub(crate) fn draw_menu_items(
    stdout: &mut Stdout,
    items: &[MenuItem],
    picked: &[bool],
    page: usize,
) -> io::Result<()> {
    draw_menu_items_at(stdout, items, picked, page, crate::render::terminal_size())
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
pub(crate) fn menu_footer(page: usize, pages: usize) -> String {
    if pages > 1 {
        format!("({} of {})", page + 1, pages)
    } else {
        "(end) ".to_string()
    }
}

/// C tty `add_menu_heading`: an unpickable row that starts a section. The
/// engine marks no heading (`MenuItem` has no flag), so this is a row without
/// keys whose text is neither blank, indented nor a parenthesised legend.
pub(crate) fn is_heading(item: &MenuItem) -> bool {
    item.keys.is_empty()
        && item
            .text
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace() && c != '(')
}

/// One menu row as text.
pub(crate) fn menu_line(item: &MenuItem, ticked: bool) -> String {
    match item.keys.chars().next() {
        Some(k) => format!("{k} {} {}", if ticked { '+' } else { '-' }, item.text),
        None if is_heading(item) => item.text.clone(),
        None => item.text.clone(),
    }
}

fn draw_menu_items_at(
    stdout: &mut impl Write,
    items: &[MenuItem],
    picked: &[bool],
    page: usize,
    (cols, rows): (u16, u16),
) -> io::Result<()> {
    let (ox, oy) = crate::render::screen_offsets_for(cols, rows);
    let lines: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(i, item)| menu_line(item, picked.get(i).copied().unwrap_or(false)))
        .collect();
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) + 1;
    let left = ox + cols.min(80).saturating_sub(width as u16);
    let room = menu_page_lines_for(rows);
    let pages = items.len().div_ceil(room).max(1);
    let page = page.min(pages - 1);
    let shown = lines.iter().zip(items).skip(page * room).take(room);
    let mut drawn = 0;
    for (i, (line, item)) in shown.enumerate() {
        drawn = i + 1;
        queue!(stdout, MoveTo(left, oy + 1 + i as u16))?;
        if is_heading(item) {
            queue!(stdout, SetAttribute(Attribute::Reverse))?;
        }
        queue!(
            stdout,
            SetForegroundColor(Color::White),
            Print(format!("{line:<width$}")),
            SetAttribute(Attribute::Reset),
            ResetColor
        )?;
    }
    let footer = menu_footer(page, pages);
    let width = width.max(footer.chars().count() + 1);
    queue!(
        stdout,
        MoveTo(
            ox + cols.min(80).saturating_sub(width as u16),
            oy + 1 + drawn as u16
        ),
        SetForegroundColor(Color::White),
        Print(format!("{footer:<width$}")),
        ResetColor
    )?;
    stdout.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_lines_are_clipped_to_the_terminal_width() {
        assert_eq!(clip("abcdef", 4), "abcd");
        assert_eq!(clip("ab", 4), "ab");
        assert_eq!(clip("\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}");
        assert_eq!(clip("abc", 0), "");
    }

    #[test]
    fn menu_survives_a_small_terminal() {
        let items: Vec<MenuItem> = (0..40)
            .map(|i| MenuItem {
                keys: format!("{}", (b'a' + (i % 26) as u8) as char),
                text: "x".repeat(60),
                ..MenuItem::default()
            })
            .collect();
        for size in [(40, 10), (10, 2), (0, 0), (80, 24)] {
            draw_menu_items_at(&mut Vec::new(), &items, &[], 0, size).unwrap();
        }
    }

    fn row(text: &str, keys: &str) -> MenuItem {
        MenuItem {
            text: text.into(),
            keys: keys.into(),
            ..MenuItem::default()
        }
    }

    #[test]
    fn headings_are_inverse_and_rows_without_keys_are_not_pickable_text() {
        assert!(is_heading(&row("Fighting Skills", "")));
        assert!(!is_heading(&row("", "")));
        assert!(!is_heading(&row("    Dagger [Basic]", "")));
        assert!(!is_heading(&row("(Skill flagged by \"*\" ...)", "")));
        assert!(!is_heading(&row("Dagger [Basic]", "a")));
        let mut out = Vec::new();
        let items = [row("Fighting Skills", ""), row("Dagger [Basic]", "a")];
        draw_menu_items_at(&mut out, &items, &[], 0, (80, 24)).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("\x1b[7m"), "inverse before the heading");
        assert!(text.contains("a - Dagger [Basic]"));
    }

    #[test]
    fn ticked_rows_show_a_plus() {
        assert_eq!(menu_line(&row("ring", "b="), true), "b + ring");
        assert_eq!(menu_line(&row("ring", "b="), false), "b - ring");
        assert_eq!(
            menu_line(&row("      * Dagger", ""), false),
            "      * Dagger"
        );
    }

    #[test]
    fn unpickable_rows_that_are_not_headings_are_bare_text() {
        let axe = row("      axe                [Unskilled]", "");
        assert_eq!(menu_line(&axe, false), axe.text);
        let dagger = row("  dagger             [Basic]", "a");
        let (a, b) = (menu_line(&dagger, false), menu_line(&axe, false));
        assert_eq!(a, "a -   dagger             [Basic]");
        assert_eq!(a.find("dagger"), b.find("axe"));
    }

    #[test]
    fn a_long_menu_draws_one_page_and_c_footer() {
        let items: Vec<MenuItem> = (0..60)
            .map(|i| {
                row(
                    &format!("item{i}"),
                    &format!("{}", (b'a' + (i % 26) as u8) as char),
                )
            })
            .collect();
        let draw = |page| {
            let mut out = Vec::new();
            draw_menu_items_at(&mut out, &items, &[], page, (80, 24)).unwrap();
            String::from_utf8_lossy(&out).into_owned()
        };
        let first = draw(0);
        assert!(first.contains("item0") && first.contains("(1 of 3)"));
        assert!(!first.contains("item22 "));
        let last = draw(2);
        assert!(last.contains("item59") && last.contains("(3 of 3)"));
        assert!(!last.contains("item0 "));
        assert_eq!(menu_footer(0, 1), "(end) ");
    }
}

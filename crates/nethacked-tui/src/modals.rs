use crate::keys::{help_lines, is_cancel, map_ukrainian_key};
use crate::pager::Pager;
use crate::render::screen_offsets;
use crossterm::{
    cursor::MoveTo,
    event::{self, Event, KeyCode, KeyEventKind},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use nethacked_agent::{ItemChoice, MenuItem};
use nethacked_core::skills::{enhance_skill, skill_damage_bonus, skill_to_hit_bonus};
use nethacked_i18n::{t, Locale, Messages};
use nethacked_sim::SimulationWorld;
use nethacked_types::{SkillClass, SkillLevel};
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

const ENHANCE_SKILLS: [(SkillClass, &str); 7] = [
    (SkillClass::Dagger, "Dagger"),
    (SkillClass::ShortSword, "Short Sword"),
    (SkillClass::LongSword, "Long Sword"),
    (SkillClass::Bow, "Bow"),
    (SkillClass::Crossbow, "Crossbow"),
    (SkillClass::Club, "Club"),
    (SkillClass::BareHanded, "Bare Handed"),
];

fn draw_enhance_modal(stdout: &mut Stdout, world: &SimulationWorld) -> io::Result<()> {
    let (ox, oy) = screen_offsets();
    execute!(stdout, Clear(ClearType::All))?;
    let loc = world.locale;
    let title = Messages::enhance_title(world.hero.skills.available_slots, loc);

    execute!(
        stdout,
        MoveTo(ox + 2, oy + 1),
        SetForegroundColor(Color::Cyan),
        Print(title),
        ResetColor
    )?;

    for (idx, (skill_cls, name)) in ENHANCE_SKILLS.iter().enumerate() {
        let letter = (b'a' + idx as u8) as char;
        let current_lvl = world
            .hero
            .skills
            .skills
            .get(skill_cls)
            .copied()
            .unwrap_or(SkillLevel::Unskilled);
        let to_hit = skill_to_hit_bonus(current_lvl);
        let dmg = skill_damage_bonus(current_lvl);
        let lvl_name = format!("{current_lvl:?}");

        let desc =
            format!("  [{letter}] {name:<14} : {lvl_name:<9} (To-Hit: {to_hit:+2}, Dmg: {dmg:+2})");
        execute!(
            stdout,
            MoveTo(ox + 2, oy + 3 + idx as u16),
            SetForegroundColor(Color::White),
            Print(desc),
            ResetColor
        )?;
    }

    let prompt = t("tui.enhance_prompt", loc);
    execute!(
        stdout,
        MoveTo(ox + 2, oy + 14),
        SetForegroundColor(Color::Yellow),
        Print(prompt),
        ResetColor
    )?;
    Ok(())
}

pub(crate) fn show_enhance_modal(
    stdout: &mut Stdout,
    world: &mut SimulationWorld,
) -> io::Result<()> {
    loop {
        draw_enhance_modal(stdout, world)?;

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if is_cancel(&key) {
                break;
            }
            let code = match key.code {
                KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                other => other,
            };
            match code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char(' ') => break,
                KeyCode::Char(c) if ('a'..='g').contains(&c) => {
                    let idx = (c as u8 - b'a') as usize;
                    if let Some((skill_cls, _)) = ENHANCE_SKILLS.get(idx) {
                        let _ = enhance_skill(&mut world.hero.skills, *skill_cls);
                    }
                }
                _ => {}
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

/// A one-of menu drawn over the right side of the map: `keys[0] - text` per item.
pub(crate) fn draw_menu_items(stdout: &mut Stdout, items: &[MenuItem]) -> io::Result<()> {
    draw_menu_items_at(stdout, items, crate::render::terminal_size())
}

fn draw_menu_items_at(
    stdout: &mut impl Write,
    items: &[MenuItem],
    (cols, rows): (u16, u16),
) -> io::Result<()> {
    let (ox, oy) = crate::render::screen_offsets_for(cols, rows);
    let lines: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "{} - {}",
                item.keys.chars().next().unwrap_or(' '),
                item.text
            )
        })
        .collect();
    let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) + 1;
    let left = ox + cols.min(80).saturating_sub(width as u16);
    let room = rows.min(24).saturating_sub(1) as usize;
    for (i, line) in lines.iter().take(room).enumerate() {
        queue!(
            stdout,
            MoveTo(left, oy + 1 + i as u16),
            SetForegroundColor(Color::White),
            Print(format!("{line:<width$}")),
            ResetColor
        )?;
    }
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
            })
            .collect();
        for size in [(40, 10), (10, 2), (0, 0), (80, 24)] {
            draw_menu_items_at(&mut Vec::new(), &items, size).unwrap();
        }
    }
}

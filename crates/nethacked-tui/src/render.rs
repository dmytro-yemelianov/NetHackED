//! Draws the engine's `Screen` (every map cell as a C glyph, colour and layer),
//! the top line, the status line and the command bar. The terminal computes no
//! glyph and reads no tile.

use crossterm::{
    cursor::MoveTo,
    queue,
    style::{
        Attribute, Color, ContentStyle, Print, PrintStyledContent, ResetColor, SetForegroundColor,
        StyledContent,
    },
};
use nethacked_agent::{AgentSession, Cell, CellKind, Screen};
use nethacked_i18n::{t, t_align, t_hunger_str, t_item};
use nethacked_sim::{Alignment, Coord, HungerState, SimulationWorld};
use std::io::{self, Stdout, Write};

/// Width and height of the classic NetHack screen.
const VIEW_COLS: u16 = 80;
const VIEW_ROWS: u16 = 24;

/// Offsets that centre an 80x24 view on a terminal; a smaller terminal draws
/// from the top-left corner.
pub fn screen_offsets_for(cols: u16, rows: u16) -> (u16, u16) {
    (
        cols.saturating_sub(VIEW_COLS) / 2,
        rows.saturating_sub(VIEW_ROWS) / 2,
    )
}

pub(crate) fn terminal_size() -> (u16, u16) {
    crossterm::terminal::size().unwrap_or((VIEW_COLS, VIEW_ROWS))
}

/// Offsets for the current terminal.
pub(crate) fn screen_offsets() -> (u16, u16) {
    let (cols, rows) = terminal_size();
    screen_offsets_for(cols, rows)
}

/// The width the top line and its messages are packed at.
pub(crate) fn top_width() -> usize {
    terminal_size().0.clamp(20, VIEW_COLS) as usize
}

/// Terminal colour for a C `CLR_*` index (`include/color.h`).
fn color_for(index: u8) -> Color {
    match index {
        0 => Color::DarkGrey,
        1 => Color::DarkRed,
        2 => Color::DarkGreen,
        3 => Color::DarkYellow,
        4 => Color::DarkBlue,
        5 => Color::DarkMagenta,
        6 => Color::DarkCyan,
        9 => Color::Red,
        10 => Color::Green,
        11 => Color::Yellow,
        12 => Color::Blue,
        13 => Color::Magenta,
        14 => Color::Cyan,
        15 => Color::White,
        _ => Color::Grey,
    }
}

/// How a cell is drawn: its C colour, dim when only remembered.
pub fn style_for(cell: &Cell) -> ContentStyle {
    let mut style = ContentStyle::new();
    style.foreground_color = Some(color_for(cell.color));
    if cell.kind == CellKind::Remembered {
        style.attributes.set(Attribute::Dim);
    }
    style
}

/// The map region as text: the top-line row, then the map rows, clipped to a
/// `cols` x `rows` terminal.
#[cfg_attr(not(test), allow(dead_code))]
pub fn screen_lines(screen: &Screen, cols: u16, rows: u16) -> Vec<String> {
    let width = cols.min(VIEW_COLS) as usize;
    let height = rows.min(VIEW_ROWS) as usize;
    let map = screen.rows.iter().map(|r| r.iter().map(|c| c.ch).collect());
    std::iter::once(String::new())
        .chain(map)
        .take(height)
        .map(|line: String| line.chars().take(width).collect())
        .collect()
}

/// Draw everything. `cursor` marks a map cell (a `Position` prompt).
pub(crate) fn render(
    stdout: &mut Stdout,
    session: &AgentSession,
    top: &str,
    seed: u64,
    cursor: Option<Coord>,
) -> io::Result<()> {
    render_at(stdout, session, top, seed, cursor, terminal_size())
}

/// `render` for a terminal of `cols` x `rows`.
fn render_at(
    stdout: &mut impl Write,
    session: &AgentSession,
    top: &str,
    seed: u64,
    cursor: Option<Coord>,
    (cols, rows): (u16, u16),
) -> io::Result<()> {
    let (ox, oy) = screen_offsets_for(cols, rows);
    let (width, height) = (cols.min(VIEW_COLS), rows.min(VIEW_ROWS));
    let world = session.world();
    draw_top(stdout, (ox, oy), width, world, top, seed)?;
    draw_map(stdout, &session.screen(), (ox, oy), (width, height), cursor)?;
    if height > 22 {
        draw_line(
            stdout,
            (ox, oy + 22),
            width,
            &status_line(world),
            Color::Green,
        )?;
    }
    if height > 23 {
        let help = t("tui.cmd_bar", world.locale);
        draw_line(stdout, (ox, oy + 23), width, help, Color::DarkGrey)?;
    }
    stdout.flush()
}

fn draw_top(
    stdout: &mut impl Write,
    at: (u16, u16),
    width: u16,
    world: &SimulationWorld,
    top: &str,
    seed: u64,
) -> io::Result<()> {
    let tag = format!("{}:{}", t("tui.seed", world.locale), seed);
    let banner = banner_line(top, &tag, width as usize);
    queue!(
        stdout,
        MoveTo(at.0, at.1),
        SetForegroundColor(Color::Yellow),
        Print(banner),
        ResetColor
    )
}

/// One plain line padded and cut to `width`.
fn draw_line(
    stdout: &mut impl Write,
    at: (u16, u16),
    width: u16,
    text: &str,
    color: Color,
) -> io::Result<()> {
    let w = width as usize;
    let line: String = text.chars().take(w).collect();
    queue!(
        stdout,
        MoveTo(at.0, at.1),
        SetForegroundColor(color),
        Print(format!("{line:<w$}")),
        ResetColor
    )
}

fn draw_map(
    stdout: &mut impl Write,
    screen: &Screen,
    (ox, oy): (u16, u16),
    (width, height): (u16, u16),
    cursor: Option<Coord>,
) -> io::Result<()> {
    let map_rows = (height as usize).saturating_sub(1).min(22);
    for (y, row) in screen.rows.iter().take(map_rows).enumerate() {
        queue!(stdout, MoveTo(ox, oy + 1 + y as u16))?;
        for (x, cell) in row.iter().take(width as usize).enumerate() {
            let mut style = style_for(cell);
            if cursor == Some(Coord::new_unchecked(x, y)) {
                style.attributes.set(Attribute::Reverse);
            }
            queue!(
                stdout,
                PrintStyledContent(StyledContent::new(style, cell.ch))
            )?;
        }
    }
    Ok(())
}

/// The status line: name, alignment, depth, gold, HP, Pw, AC, hunger, turn,
/// wielded item, afflictions.
fn status_line(world: &SimulationWorld) -> String {
    let locale = world.locale;
    let hero = world.arena.actors.get(world.player_id);
    let (hp, max_hp, ac, name, align) = hero
        .map(|p| (p.hp, p.max_hp, p.ac, p.name.as_str(), p.alignment))
        .unwrap_or((0, 0, 10, "Hero", Alignment::Neutral));
    let align_short: String = t_align(align, locale).chars().take(3).collect();
    let wield = world
        .wielded_item
        .and_then(|id| world.arena.items.get(id))
        .map(|i| t_item(&i.name, locale))
        .unwrap_or_else(|| t("tui.none", locale).to_string());
    format!(
        "{}:{} {}:{:<2} {}:{} {}:{}({}) {}:{}({}) {}:{:<2} {:<6} T:{:<4} {}:{}{}{}",
        name,
        align_short,
        t("dlvl", locale),
        world.depth,
        t("gold", locale),
        world.player_gold,
        t("hp", locale),
        hp,
        max_hp,
        t("pw", locale),
        world.player_pw,
        world.player_max_pw,
        t("ac", locale),
        ac,
        hunger_text(world),
        world.scheduler.turn,
        t("wield", locale),
        wield,
        affliction_tags(world),
        pack_suffix(world),
    )
}

fn hunger_text(world: &SimulationWorld) -> &'static str {
    let code = match world.hunger_state() {
        HungerState::Satiated => "satiated",
        HungerState::Normal => return "",
        HungerState::Hungry => "hungry",
        HungerState::Weak => "weak",
        HungerState::Fainting => "fainting",
        HungerState::Starved => "starved",
    };
    t_hunger_str(code, world.locale)
}

fn affliction_tags(world: &SimulationWorld) -> String {
    let mut tags = Vec::new();
    if let Some(petri) = &world.hero.afflictions.petrification {
        tags.push(format!("[STONE:{}]", petri.turns_remaining));
    }
    if let Some(slime) = &world.hero.afflictions.sliming {
        tags.push(format!("[SLIME:{}]", slime.turns_remaining));
    }
    if world.hero.polymorph.is_some() {
        tags.push("[Poly]".into());
    }
    if world.hero.mount.is_some() {
        tags.push("[Mounted]".into());
    }
    if tags.is_empty() {
        String::new()
    } else {
        format!(" {}", tags.join(" "))
    }
}

fn pack_suffix(world: &SimulationWorld) -> String {
    if world.ruleset_ref.id != "vanilla" {
        format!(" [{}]", world.ruleset.manifest.name)
    } else {
        String::new()
    }
}

/// Message padded (or cut) to exactly `width` columns; the right-aligned seed
/// tag is appended only when it fits without shortening the message (char
/// counts, not bytes). Never wider than `width`.
pub(crate) fn banner_line(message: &str, seed_tag: &str, width: usize) -> String {
    let (m, t) = (message.chars().count(), seed_tag.chars().count());
    if m + t < width {
        format!("{message:<w$}{seed_tag}", w = width - t)
    } else {
        let cut: String = message.chars().take(width).collect();
        format!("{cut:<width$}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_agent::CellKind;

    fn cell(ch: char, kind: CellKind) -> Cell {
        Cell { ch, kind, color: 7 }
    }

    fn screen() -> Screen {
        Screen {
            rows: vec![vec![cell('.', CellKind::Terrain); 80]; 21],
        }
    }

    #[test]
    fn banner_keeps_full_message() {
        assert_eq!(banner_line("hi", "Seed:5", 80).chars().count(), 80);
        assert!(banner_line("hi", "Seed:5", 80).ends_with("Seed:5"));
        let long = "ж".repeat(75);
        assert_eq!(banner_line(&long, "Seed:5", 80), format!("{long:<80}"));
    }

    #[test]
    fn banner_never_exceeds_its_width() {
        let long = "x".repeat(120);
        assert_eq!(banner_line(&long, "Seed:5", 80).chars().count(), 80);
        let uk = "ж".repeat(95);
        assert_eq!(banner_line(&uk, "Seed:5", 40).chars().count(), 40);
    }

    #[test]
    fn remembered_cells_are_dim() {
        let dim = |c: Cell| style_for(&c).attributes.has(Attribute::Dim);
        assert!(dim(cell('.', CellKind::Remembered)));
        assert!(!dim(cell('@', CellKind::Hero)));
    }

    #[test]
    fn offsets_never_underflow() {
        assert_eq!(screen_offsets_for(40, 10), (0, 0));
        assert_eq!(screen_offsets_for(100, 30), (10, 3));
    }

    #[test]
    fn small_terminal_clips_without_panic() {
        let lines = screen_lines(&screen(), 40, 10);
        assert_eq!(lines.len(), 10);
        assert!(lines.iter().all(|l| l.chars().count() <= 40));
    }

    #[test]
    fn narrow_terminal_keeps_every_message() {
        let lines: Vec<String> = (0..5).map(|i| format!("{i}{}", "m".repeat(29))).collect();
        let pages = nethacked_agent::pack_messages(&lines, 40, nethacked_i18n::Locale::En);
        let all = pages.join(" ");
        for line in &lines {
            assert_eq!(all.matches(line.as_str()).count(), 1);
        }
        assert!(pages.iter().all(|p| p.chars().count() <= 40));
    }

    #[test]
    fn blue_and_bright_blue_differ() {
        assert_ne!(color_for(4), color_for(12));
        assert_eq!(color_for(4), Color::DarkBlue);
        assert_ne!(color_for(0), color_for(4));
    }

    #[test]
    fn small_terminals_do_not_crash() {
        let session = AgentSession::new(1).unwrap();
        for size in [(40, 10), (20, 3), (1, 1), (0, 0), (80, 24), (200, 60)] {
            let mut out = Vec::new();
            render_at(
                &mut out,
                &session,
                "hi",
                1,
                Some(Coord::new_unchecked(5, 5)),
                size,
            )
            .unwrap();
        }
        let mut out = Vec::new();
        draw_map(&mut out, &screen(), (0, 0), (40, 10), None).unwrap();
        assert!(!out.is_empty());
    }
}

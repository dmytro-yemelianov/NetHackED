use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
};
use nethacked_dungeon::compute_fov;
use nethacked_i18n::{t, t_align, t_hunger_str, t_item};
use nethacked_sim::{
    Alignment, Coord, DoorState, HungerState, SimulationWorld, Tile, COLNO, ROWNO,
};
use nethacked_types::TrapState;
use std::collections::HashSet;
use std::io::{self, Stdout, Write};

/// Calculate horizontal and vertical offsets to center an 80x24 NetHack viewport on any screen size.
pub(crate) fn screen_offsets() -> (u16, u16) {
    let (term_width, term_height) = crossterm::terminal::size().unwrap_or((80, 24));
    let offset_x = (term_width.saturating_sub(80)) / 2;
    let offset_y = (term_height.saturating_sub(24)) / 2;
    (offset_x, offset_y)
}

pub(crate) fn render(
    stdout: &mut Stdout,
    world: &SimulationWorld,
    message: &str,
    seed: u64,
) -> io::Result<()> {
    let (ox, oy) = screen_offsets();

    let p_coord = world
        .arena
        .actors
        .get(world.player_id)
        .map(|p| p.coord)
        .unwrap_or(Coord::new_unchecked(0, 0));

    let visible: HashSet<Coord> = compute_fov(&world.level, p_coord, 8);

    // Line 0: full-width message banner; the seed tag is added only if it fits.
    let seed_tag = format!("{}:{}", t("tui.seed", world.locale), seed);
    let banner = banner_line(message, &seed_tag);
    queue!(
        stdout,
        MoveTo(ox, oy),
        SetForegroundColor(Color::Yellow),
        Print(banner),
        ResetColor
    )?;

    // Lines 1..=21: 80x21 Dungeon grid
    for y in 0..ROWNO {
        queue!(stdout, MoveTo(ox, oy + (y + 1) as u16))?;
        for x in 0..COLNO {
            let c = Coord::new_unchecked(x, y);
            if !visible.contains(&c) {
                queue!(stdout, Print(" "))?;
                continue;
            }

            // Actor priority
            if let Some(actor_id) = world.actor_at(c) {
                if actor_id == world.player_id {
                    let hero_sym = if world.hero.polymorph.is_some() {
                        "D"
                    } else {
                        "@"
                    };
                    queue!(
                        stdout,
                        SetForegroundColor(Color::White),
                        Print(hero_sym),
                        ResetColor
                    )?;
                    continue;
                } else if let Some(actor) = world.arena.actors.get(actor_id) {
                    let ch = actor
                        .name
                        .chars()
                        .next()
                        .unwrap_or('m')
                        .to_ascii_lowercase();
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Red),
                        Print(ch),
                        ResetColor
                    )?;
                    continue;
                }
            }

            // Trap priority
            if let Some(trap) = world.level.traps.get(&c) {
                if trap.state == TrapState::Revealed {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Cyan),
                        Print("^"),
                        ResetColor
                    )?;
                    continue;
                }
            }

            // Floor items priority
            let floor_items = world.arena.items_at_floor(c);
            if let Some(&item_id) = floor_items.first() {
                if let Some(item) = world.arena.items.get(item_id) {
                    let sym = item.class.symbol();
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Cyan),
                        Print(sym),
                        ResetColor
                    )?;
                    continue;
                }
            }

            // Tile rendering
            match world.level.get_tile(c) {
                Tile::Stone => queue!(stdout, Print(" "))?,
                Tile::Wall { horizontal } => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::DarkGrey),
                        Print(if *horizontal { '-' } else { '|' }),
                        ResetColor
                    )?;
                }
                Tile::Room => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Grey),
                        Print("."),
                        ResetColor
                    )?;
                }
                Tile::Corr => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::DarkGrey),
                        Print("#"),
                        ResetColor
                    )?;
                }
                Tile::Door { state, .. } => {
                    let sym = match state {
                        DoorState::Open => '/',
                        DoorState::Closed | DoorState::Locked => '+',
                        DoorState::Broken => '*',
                        // Empty doorway (C D_NODOOR, rm.h:233), as in 3eed816.
                        DoorState::NoDoor => '.',
                    };
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Yellow),
                        Print(sym),
                        ResetColor
                    )?;
                }
                Tile::SecretDoor { .. } => queue!(stdout, Print(" "))?,
                Tile::Stairs { up } => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Magenta),
                        Print(if *up { '<' } else { '>' }),
                        ResetColor
                    )?;
                }
                Tile::BranchStairs { up, .. } => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Cyan),
                        Print(if *up { '<' } else { '>' }),
                        ResetColor
                    )?;
                }
                Tile::Pit { filled } => {
                    let (sym, col) = if *filled {
                        ('.', Color::Grey)
                    } else {
                        ('0', Color::DarkYellow)
                    };
                    queue!(stdout, SetForegroundColor(col), Print(sym), ResetColor)?;
                }
                Tile::Altar { .. } => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::White),
                        Print("_"),
                        ResetColor
                    )?;
                }
                Tile::HighAltar { .. } => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Yellow),
                        Print("_"),
                        ResetColor
                    )?;
                }
                Tile::Drawbridge { open } => {
                    if *open {
                        queue!(
                            stdout,
                            SetForegroundColor(Color::DarkGrey),
                            Print("."),
                            ResetColor
                        )?;
                    } else {
                        queue!(
                            stdout,
                            SetForegroundColor(Color::DarkYellow),
                            Print("#"),
                            ResetColor
                        )?;
                    }
                }
                Tile::Moat => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Cyan),
                        Print("}"),
                        ResetColor
                    )?;
                }
                Tile::Pool { frozen } => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Blue),
                        Print(if *frozen { '=' } else { '}' }),
                        ResetColor
                    )?;
                }
                Tile::Lava => {
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Red),
                        Print("^"),
                        ResetColor
                    )?;
                }
            }
        }
    }

    // Line 22: Botl Status Line + Afflictions
    let locale = world.locale;
    let player = world.arena.actors.get(world.player_id);
    let (hp, max_hp, ac, _lvl, name, align_enum) = player
        .map(|p| (p.hp, p.max_hp, p.ac, p.level, p.name.as_str(), p.alignment))
        .unwrap_or((0, 0, 10, 1, "Hero", Alignment::Neutral));

    let align_str = t_align(align_enum, locale);
    let align_short: String = align_str.chars().take(3).collect();
    let hunger_code = match world.hunger_state() {
        HungerState::Satiated => "satiated",
        HungerState::Normal => "",
        HungerState::Hungry => "hungry",
        HungerState::Weak => "weak",
        HungerState::Fainting => "fainting",
        HungerState::Starved => "starved",
    };
    let hunger_display = if hunger_code.is_empty() {
        ""
    } else {
        t_hunger_str(hunger_code, locale)
    };
    let none_str = t("tui.none", locale);

    // Affliction tags
    let mut affliction_tags = Vec::new();
    if let Some(petri) = &world.hero.afflictions.petrification {
        affliction_tags.push(format!("[STONE:{}]", petri.turns_remaining));
    }
    if let Some(slime) = &world.hero.afflictions.sliming {
        affliction_tags.push(format!("[SLIME:{}]", slime.turns_remaining));
    }
    if world.hero.polymorph.is_some() {
        affliction_tags.push("[Poly]".into());
    }
    if world.hero.mount.is_some() {
        affliction_tags.push("[Mounted]".into());
    }
    let aff_str = if affliction_tags.is_empty() {
        String::new()
    } else {
        format!(" {}", affliction_tags.join(" "))
    };

    let pack_suffix = if world.ruleset_ref.id != "vanilla" {
        format!(" [{}]", world.ruleset.manifest.name)
    } else {
        String::new()
    };

    let status = format!(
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
        hunger_display,
        world.scheduler.turn,
        t("wield", locale),
        world
            .wielded_item
            .and_then(|id| world.arena.items.get(id))
            .map(|i| t_item(&i.name, locale))
            .unwrap_or_else(|| none_str.to_string()),
        aff_str,
        pack_suffix
    );
    queue!(
        stdout,
        MoveTo(ox, oy + 22),
        SetForegroundColor(Color::Green),
        Print(format!("{status:<80}")),
        ResetColor
    )?;

    // Line 23: Command Bar
    let cmd_help = t("tui.cmd_bar", locale);
    queue!(
        stdout,
        MoveTo(ox, oy + 23),
        SetForegroundColor(Color::DarkGrey),
        Print(format!("{cmd_help:<80}")),
        ResetColor
    )?;

    stdout.flush()
}

/// Message padded (or cut) to exactly 80 columns; the right-aligned seed tag
/// is appended only when it fits without shortening the message (char counts,
/// not bytes). Never wider than 80, so no text is left past the banner.
pub(crate) fn banner_line(message: &str, seed_tag: &str) -> String {
    let (m, t) = (message.chars().count(), seed_tag.chars().count());
    if m + t < 80 {
        format!("{message:<w$}{seed_tag}", w = 80 - t)
    } else {
        let cut: String = message.chars().take(80).collect();
        format!("{cut:<80}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn banner_keeps_full_message() {
        assert_eq!(banner_line("hi", "Seed:5").chars().count(), 80);
        assert!(banner_line("hi", "Seed:5").ends_with("Seed:5"));
        let long = "ж".repeat(75);
        assert_eq!(banner_line(&long, "Seed:5"), format!("{long:<80}"));
    }

    #[test]
    fn banner_never_exceeds_80_columns() {
        // A longer message (e.g. the welcome text) must not spill past column
        // 80, or later 80-column banners leave its tail on screen.
        let long = "x".repeat(120);
        assert_eq!(banner_line(&long, "Seed:5").chars().count(), 80);
        let uk = "ж".repeat(95);
        assert_eq!(banner_line(&uk, "Seed:5").chars().count(), 80);
    }
}

use crate::keys::{is_cancel, map_ukrainian_key, HELP_KEYS};
use crate::pager::Pager;
use crate::render::screen_offsets;
use crossterm::{
    cursor::MoveTo,
    event::{self, Event, KeyCode, KeyEventKind},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use nethacked_core::skills::{enhance_skill, skill_damage_bonus, skill_to_hit_bonus};
use nethacked_i18n::{t, t_item, Locale, Messages};
use nethacked_sim::{Direction, SimulationWorld};
use nethacked_types::{ItemId, SkillClass, SkillLevel};
use std::io::{self, Stdout, Write};

pub(crate) fn prompt_direction(
    stdout: &mut Stdout,
    prompt_msg: &str,
) -> io::Result<Option<Direction>> {
    let (ox, oy) = screen_offsets();
    execute!(
        stdout,
        MoveTo(ox, oy),
        Clear(ClearType::CurrentLine),
        SetForegroundColor(Color::Yellow),
        Print(prompt_msg),
        ResetColor
    )?;

    loop {
        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if is_cancel(&key) {
                return Ok(None);
            }
            let code = match key.code {
                KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                other => other,
            };
            match code {
                KeyCode::Char('h') | KeyCode::Left => return Ok(Some(Direction::West)),
                KeyCode::Char('l') | KeyCode::Right => return Ok(Some(Direction::East)),
                KeyCode::Char('k') | KeyCode::Up => return Ok(Some(Direction::North)),
                KeyCode::Char('j') | KeyCode::Down => return Ok(Some(Direction::South)),
                KeyCode::Char('y') => return Ok(Some(Direction::NorthWest)),
                KeyCode::Char('u') => return Ok(Some(Direction::NorthEast)),
                KeyCode::Char('b') => return Ok(Some(Direction::SouthWest)),
                KeyCode::Char('n') => return Ok(Some(Direction::SouthEast)),
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char(' ') => return Ok(None),
                _ => {}
            }
        }
    }
}

pub(crate) fn show_inventory_modal(
    stdout: &mut Stdout,
    world: &SimulationWorld,
) -> io::Result<Option<ItemId>> {
    let loc = world.locale;
    let carried = world.arena.items_carried_by(world.player_id);
    let mut pager = Pager::default();

    loop {
        let (ox, oy) = screen_offsets();
        queue!(stdout, Clear(ClearType::All))?;
        let title = t("tui.inventory_title", loc);
        queue!(
            stdout,
            MoveTo(ox + 2, oy + 1),
            SetForegroundColor(Color::Cyan),
            Print(title),
            ResetColor
        )?;

        if carried.is_empty() {
            let empty_msg = t("tui.pack_empty", loc);
            queue!(
                stdout,
                MoveTo(ox + 4, oy + 3),
                SetForegroundColor(Color::DarkGrey),
                Print(empty_msg),
                ResetColor
            )?;
        } else {
            for (idx, &item_id) in pager.page_items(&carried).iter().enumerate() {
                let letter = (b'a' + idx as u8) as char;
                if let Some(item) = world.arena.items.get(item_id) {
                    let equipped_tag = if world.wielded_item == Some(item_id) {
                        t("tui.in_hand", loc)
                    } else {
                        ""
                    };
                    let name = t_item(&item.name, loc);
                    let weight_label = t("tui.weight", loc);
                    let desc = format!(
                        "  [{}] {} - {}: {}{}",
                        letter, name, weight_label, item.weight, equipped_tag
                    );
                    queue!(
                        stdout,
                        MoveTo(ox + 2, oy + 3 + idx as u16),
                        SetForegroundColor(Color::White),
                        Print(desc),
                        ResetColor
                    )?;
                }
            }
            let pages = Pager::page_count(carried.len());
            if pages > 1 {
                let footer = Messages::inventory_page_footer(pager.page + 1, pages, loc);
                queue!(
                    stdout,
                    MoveTo(ox + 2, oy + 23),
                    SetForegroundColor(Color::DarkGrey),
                    Print(footer),
                    ResetColor
                )?;
            }
        }
        stdout.flush()?;

        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if is_cancel(&key) {
                    return Ok(None);
                }
                let code = match key.code {
                    KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                    other => other,
                };
                match code {
                    KeyCode::Esc | KeyCode::Char(' ') => return Ok(None),
                    KeyCode::Char('>') | KeyCode::Char('.') | KeyCode::PageDown => {
                        pager.next(carried.len())
                    }
                    KeyCode::Char('<') | KeyCode::Char(',') | KeyCode::PageUp => pager.prev(),
                    KeyCode::Char(c) => {
                        if let Some(idx) = pager.select(c, carried.len()) {
                            return Ok(Some(carried[idx]));
                        }
                    }
                    _ => {}
                }
            }
            // Resize (or any other event) just redraws on the next loop turn.
            _ => {}
        }
    }
}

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

pub(crate) fn show_enhance_modal(
    stdout: &mut Stdout,
    world: &mut SimulationWorld,
) -> io::Result<()> {
    loop {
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

        let all_skills = [
            (SkillClass::Dagger, "Dagger"),
            (SkillClass::ShortSword, "Short Sword"),
            (SkillClass::LongSword, "Long Sword"),
            (SkillClass::Bow, "Bow"),
            (SkillClass::Crossbow, "Crossbow"),
            (SkillClass::Club, "Club"),
            (SkillClass::BareHanded, "Bare Handed"),
        ];

        for (idx, (skill_cls, name)) in all_skills.iter().enumerate() {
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

            let desc = format!(
                "  [{letter}] {name:<14} : {lvl_name:<9} (To-Hit: {to_hit:+2}, Dmg: {dmg:+2})"
            );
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
                    if let Some((skill_cls, _)) = all_skills.get(idx) {
                        let _ = enhance_skill(&mut world.hero.skills, *skill_cls);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

pub(crate) fn show_help_modal(stdout: &mut Stdout, locale: Locale, seed: u64) -> io::Result<()> {
    let (ox, oy) = screen_offsets();
    execute!(stdout, Clear(ClearType::All))?;

    let title = t("tui.help_title", locale);
    execute!(
        stdout,
        MoveTo(ox + 2, oy + 1),
        SetForegroundColor(Color::Cyan),
        Print(title),
        ResetColor
    )?;

    // Three columns rendered from the single-source key list.
    const ROWS: usize = 14;
    for (idx, (c, key)) in HELP_KEYS.iter().enumerate() {
        let desc = t(key, locale);
        let (col, row) = (idx / ROWS, idx % ROWS);
        execute!(
            stdout,
            MoveTo(ox + 1 + col as u16 * 26, oy + 3 + row as u16),
            SetForegroundColor(Color::White),
            Print(format!("{c} {desc}")),
            ResetColor
        )?;
    }
    let quit_line = t("tui.help_quit", locale);
    execute!(
        stdout,
        MoveTo(ox + 1, oy + 3 + ROWS as u16 + 1),
        SetForegroundColor(Color::Yellow),
        Print(quit_line),
        ResetColor
    )?;

    let footer = t("tui.return_prompt", locale);
    execute!(
        stdout,
        MoveTo(ox + 4, oy + 21),
        SetForegroundColor(Color::DarkGrey),
        Print(footer),
        ResetColor
    )?;

    queue!(
        stdout,
        MoveTo(ox + 4, oy + 22),
        SetForegroundColor(Color::DarkGrey),
        Print(format!("{}: {}", t("tui.seed", locale), seed)),
        ResetColor
    )?;
    stdout.flush()?;

    loop {
        if let Event::Key(key) = event::read()? {
            let code = match key.code {
                KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                other => other,
            };
            if key.kind == KeyEventKind::Press
                && (is_cancel(&key)
                    || matches!(
                        code,
                        KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char(' ') | KeyCode::Char('?')
                    ))
            {
                break;
            }
        }
    }
    Ok(())
}

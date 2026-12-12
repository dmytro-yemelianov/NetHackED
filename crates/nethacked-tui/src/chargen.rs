use crate::keys::map_ukrainian_key;
use crate::render::screen_offsets;
use crossterm::{
    cursor::MoveTo,
    event::{Event, KeyCode, KeyEventKind},
    execute,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use nethacked_i18n::{t, Locale};
use nethacked_sim::{Alignment, CharacterConfig, Gender, RaceId, RoleId};
use std::io::{self, Stdout};

pub(crate) fn role_ui_keys(role_id: RoleId) -> (char, &'static str, &'static str, &'static str) {
    match role_id {
        RoleId::Valkyrie => (
            'v',
            "role.valkyrie",
            "role.valkyrie.race",
            "role.valkyrie.desc",
        ),
        RoleId::Wizard => ('w', "role.wizard", "role.wizard.race", "role.wizard.desc"),
        RoleId::Barbarian => (
            'b',
            "role.barbarian",
            "role.barbarian.race",
            "role.barbarian.desc",
        ),
        RoleId::Rogue => ('r', "role.rogue", "role.rogue.race", "role.rogue.desc"),
        RoleId::Knight => ('k', "role.knight", "role.knight.race", "role.knight.desc"),
        RoleId::Monk => ('m', "role.monk", "role.monk.race", "role.monk.desc"),
        RoleId::Healer => ('h', "role.healer", "role.healer.race", "role.healer.desc"),
        RoleId::Tourist => (
            't',
            "role.tourist",
            "role.tourist.race",
            "role.tourist.desc",
        ),
        RoleId::Archaeologist => (
            'a',
            "role.archaeologist",
            "role.archaeologist.race",
            "role.archaeologist.desc",
        ),
    }
}

pub(crate) fn select_character(
    stdout: &mut Stdout,
    locale: Locale,
    ruleset: &nethacked_data::ruleset::Ruleset,
) -> io::Result<Option<CharacterConfig>> {
    let (ox, oy) = screen_offsets();
    execute!(stdout, Clear(ClearType::All))?;

    let border_top =
        "+------------------------------------------------------------------------------+";
    let title_line = format!(
        "|{:^78}|",
        "NetHackED: Classic NetHack 5.0 in Rust & Lean 4"
    );
    let border_mid = format!("+{:-^78}+", " from Yemelianov (Emelyanov Dmytro) ");
    let border_bot =
        "+------------------------------------------------------------------------------+";

    execute!(
        stdout,
        MoveTo(ox, oy),
        SetForegroundColor(Color::Cyan),
        Print(border_top),
        MoveTo(ox, oy + 1),
        SetForegroundColor(Color::Yellow),
        Print(title_line),
        MoveTo(ox, oy + 2),
        SetForegroundColor(Color::Cyan),
        Print(border_mid),
        ResetColor
    )?;

    let header_desc = t("tui.pick_role", locale);

    execute!(
        stdout,
        MoveTo(ox + 2, oy + 4),
        SetForegroundColor(Color::White),
        Print(header_desc),
        ResetColor
    )?;

    let roles: Vec<(String, &str, &str)> = ruleset
        .roles
        .iter()
        .map(|r| {
            let (hotkey, key, race_key, desc_key) = role_ui_keys(r.id);
            (
                format!("[{hotkey}] {}", t(key, locale)),
                t(race_key, locale),
                t(desc_key, locale),
            )
        })
        .collect();

    for (idx, (role_name, align_race, details)) in roles.iter().enumerate() {
        let line = format!("    {role_name:<18} - {align_race:<18} {details}");
        execute!(
            stdout,
            MoveTo(ox, oy + 6 + idx as u16),
            SetForegroundColor(Color::White),
            Print(line),
            ResetColor
        )?;
    }

    let prompt = t("tui.role_prompt", locale);

    execute!(
        stdout,
        MoveTo(ox + 2, oy + 17),
        SetForegroundColor(Color::Green),
        Print(prompt),
        MoveTo(ox, oy + 19),
        SetForegroundColor(Color::Cyan),
        Print(border_bot),
        ResetColor
    )?;

    loop {
        if let Event::Key(key) = crate::input::read_event()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            let code = match key.code {
                KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                other => other,
            };
            match code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(None),
                KeyCode::Char('v') | KeyCode::Enter | KeyCode::Char(' ') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.valkyrie", locale).into(),
                        role: RoleId::Valkyrie,
                        race: RaceId::Human,
                        gender: Gender::Female,
                        alignment: Alignment::Neutral,
                    }));
                }
                KeyCode::Char('w') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.wizard", locale).into(),
                        role: RoleId::Wizard,
                        race: RaceId::Human,
                        gender: Gender::Male,
                        alignment: Alignment::Neutral,
                    }));
                }
                KeyCode::Char('b') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.barbarian", locale).into(),
                        role: RoleId::Barbarian,
                        race: RaceId::Orc,
                        gender: Gender::Male,
                        alignment: Alignment::Chaotic,
                    }));
                }
                KeyCode::Char('r') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.rogue", locale).into(),
                        role: RoleId::Rogue,
                        race: RaceId::Human,
                        gender: Gender::Female,
                        alignment: Alignment::Chaotic,
                    }));
                }
                KeyCode::Char('k') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.knight", locale).into(),
                        role: RoleId::Knight,
                        race: RaceId::Dwarf,
                        gender: Gender::Male,
                        alignment: Alignment::Lawful,
                    }));
                }
                KeyCode::Char('m') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.monk", locale).into(),
                        role: RoleId::Monk,
                        race: RaceId::Human,
                        gender: Gender::Male,
                        alignment: Alignment::Neutral,
                    }));
                }
                KeyCode::Char('h') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.healer", locale).into(),
                        role: RoleId::Healer,
                        race: RaceId::Gnome,
                        gender: Gender::Female,
                        alignment: Alignment::Neutral,
                    }));
                }
                KeyCode::Char('t') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.tourist", locale).into(),
                        role: RoleId::Tourist,
                        race: RaceId::Human,
                        gender: Gender::Male,
                        alignment: Alignment::Neutral,
                    }));
                }
                KeyCode::Char('a') => {
                    return Ok(Some(CharacterConfig {
                        name: t("role.archaeologist", locale).into(),
                        role: RoleId::Archaeologist,
                        race: RaceId::Human,
                        gender: Gender::Female,
                        alignment: Alignment::Lawful,
                    }));
                }
                _ => {}
            }
        }
    }
}

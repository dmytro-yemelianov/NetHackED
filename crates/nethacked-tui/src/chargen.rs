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

/// What the screen offers for a role: its hotkey, its texts, and the race, gender and alignment
/// of the character its key makes.
pub(crate) struct RoleUi {
    pub(crate) hotkey: char,
    name: &'static str,
    race_text: &'static str,
    desc: &'static str,
    race: RaceId,
    gender: Gender,
    alignment: Alignment,
}

pub(crate) fn role_ui(role_id: RoleId) -> RoleUi {
    macro_rules! ui {
        ($key:literal, $n:literal, $race:ident, $gender:ident, $align:ident) => {
            RoleUi {
                hotkey: $key,
                name: concat!("role.", $n),
                race_text: concat!("role.", $n, ".race"),
                desc: concat!("role.", $n, ".desc"),
                race: RaceId::$race,
                gender: Gender::$gender,
                alignment: Alignment::$align,
            }
        };
    }
    match role_id {
        RoleId::Valkyrie => ui!('v', "valkyrie", Human, Female, Neutral),
        RoleId::Wizard => ui!('w', "wizard", Human, Male, Neutral),
        RoleId::Barbarian => ui!('b', "barbarian", Orc, Male, Chaotic),
        RoleId::Rogue => ui!('r', "rogue", Human, Female, Chaotic),
        RoleId::Knight => ui!('k', "knight", Dwarf, Male, Lawful),
        RoleId::Monk => ui!('m', "monk", Human, Male, Neutral),
        RoleId::Healer => ui!('h', "healer", Gnome, Female, Neutral),
        RoleId::Tourist => ui!('t', "tourist", Human, Male, Neutral),
        RoleId::Archaeologist => ui!('a', "archaeologist", Human, Female, Lawful),
        RoleId::Caveman => ui!('c', "caveman", Human, Male, Lawful),
        RoleId::Priest => ui!('p', "priest", Human, Female, Neutral),
        RoleId::Ranger => ui!('g', "ranger", Human, Female, Neutral),
        RoleId::Samurai => ui!('s', "samurai", Human, Male, Lawful),
    }
}

/// The character the key `code` picks: a role's hotkey, or Enter or space for the Valkyrie.
fn pick(code: KeyCode, locale: Locale) -> Option<CharacterConfig> {
    let role = match code {
        KeyCode::Enter | KeyCode::Char(' ') => RoleId::Valkyrie,
        KeyCode::Char(c) => *RoleId::ALL.iter().find(|r| role_ui(**r).hotkey == c)?,
        _ => return None,
    };
    let ui = role_ui(role);
    Some(CharacterConfig {
        name: t(ui.name, locale).into(),
        role,
        race: ui.race,
        gender: ui.gender,
        alignment: ui.alignment,
        ..Default::default()
    })
}

/// The frame and the title of the screen, at its top left (`ox`, `oy`).
fn draw_frame(stdout: &mut Stdout, ox: u16, oy: u16) -> io::Result<()> {
    let title_line = format!(
        "|{:^78}|",
        "NetHackED: Classic NetHack 5.0 in Rust & Lean 4"
    );
    let border_mid = format!("+{:-^78}+", " from Yemelianov (Emelyanov Dmytro) ");

    execute!(
        stdout,
        MoveTo(ox, oy),
        SetForegroundColor(Color::Cyan),
        Print(BORDER),
        MoveTo(ox, oy + 1),
        SetForegroundColor(Color::Yellow),
        Print(title_line),
        MoveTo(ox, oy + 2),
        SetForegroundColor(Color::Cyan),
        Print(border_mid),
        ResetColor
    )?;
    Ok(())
}

/// The roles of `ruleset`, one a line, and the prompt under them.
fn draw_roles(
    stdout: &mut Stdout,
    locale: Locale,
    ruleset: &nethacked_data::ruleset::Ruleset,
    (ox, oy): (u16, u16),
) -> io::Result<()> {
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
            let ui = role_ui(r.id);
            (
                format!("[{}] {}", ui.hotkey, t(ui.name, locale)),
                t(ui.race_text, locale),
                t(ui.desc, locale),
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

    execute!(
        stdout,
        MoveTo(ox + 2, oy + 6 + roles.len() as u16 + 1),
        SetForegroundColor(Color::Green),
        Print(t("tui.role_prompt", locale)),
        MoveTo(ox, oy + 6 + roles.len() as u16 + 3),
        SetForegroundColor(Color::Cyan),
        Print(BORDER),
        ResetColor
    )?;
    Ok(())
}

const BORDER: &str =
    "+------------------------------------------------------------------------------+";

pub(crate) fn select_character(
    stdout: &mut Stdout,
    locale: Locale,
    ruleset: &nethacked_data::ruleset::Ruleset,
) -> io::Result<Option<CharacterConfig>> {
    let (ox, oy) = screen_offsets();
    execute!(stdout, Clear(ClearType::All))?;
    draw_frame(stdout, ox, oy)?;
    draw_roles(stdout, locale, ruleset, (ox, oy))?;
    loop {
        if let Event::Key(key) = crate::input::read_event()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            let code = match key.code {
                KeyCode::Char(c) => KeyCode::Char(map_ukrainian_key(c)),
                other => other,
            };
            if matches!(code, KeyCode::Char('q') | KeyCode::Esc) {
                return Ok(None);
            }
            if let Some(config) = pick(code, locale) {
                return Ok(Some(config));
            }
        }
    }
}

//! A character and an action's arguments as text and JSON give them.

use super::*;
use nethacked_data::choice::{CharacterPicks, Pick};
use nethacked_data::choice_ok::{str2align, str2gend, str2race, str2role, RACE_IDS};
use nethacked_sim::CharacterChoice;
use nethacked_types::Locale;

/// Build a [`CharacterConfig`] from optional string fields. A field that is `random` or `*` is
/// drawn as C draws it, from `seed`. An open field keeps the default where that goes with the
/// others, else takes one that does; with a random role it is drawn too. A combination that
/// C's `ok_role`, `ok_race`, `ok_gend` or `ok_align` refuses is an error.
pub fn parse_character(
    seed: u64,
    name: Option<&str>,
    role: Option<&str>,
    race: Option<&str>,
    gender: Option<&str>,
    alignment: Option<&str>,
) -> Result<CharacterConfig, String> {
    let choice = choose_character(seed, name, role, race, gender, alignment)?;
    config_of(&choice)
}

pub(crate) fn config_of(choice: &CharacterChoice) -> Result<CharacterConfig, String> {
    choice
        .config()
        .ok_or_else(|| "the character could not be chosen".into())
}

/// [`parse_character`] as the finished choice, whose stream has made the draws and is the one
/// the game goes on with.
pub(crate) fn choose_character(
    seed: u64,
    name: Option<&str>,
    role: Option<&str>,
    race: Option<&str>,
    gender: Option<&str>,
    alignment: Option<&str>,
) -> Result<CharacterChoice, String> {
    let mut c = CharacterConfig::default();
    if let Some(n) = name {
        c.name = n.to_string();
    }
    let mut picks = CharacterPicks {
        initrole: field("role", role, role_of)?,
        initrace: field("race", race, str2race)?,
        initgend: field("gender", gender, str2gend)?,
        initalign: field("alignment", alignment, str2align)?,
        ..Default::default()
    };
    if !picks.filter.ok(picks.parts()) {
        let said: Vec<&str> = [alignment, gender, race, role]
            .into_iter()
            .flatten()
            .collect();
        return Err(format!("there is no {} character", said.join(" ")));
    }
    keep_defaults(&mut picks, &c);
    let mut choice = CharacterChoice::new(seed, c.name.clone(), c.pettype, picks);
    choice.genl_player_setup(Locale::En);
    Ok(choice)
}

/// The role that `word` names: C's `str2role`, and the engine's own spelling "Archaeologist".
pub fn role_of(word: &str) -> Pick<nethacked_data::RoleId> {
    str2role(&word.to_ascii_lowercase().replace("archaeo", "archeo"))
}

/// The pick that `text` asks for: none, random, or the one it names. The word must be C's
/// name in full.
fn field<T: Copy>(
    what: &str,
    text: Option<&str>,
    parse: fn(&str) -> Pick<T>,
) -> Result<Pick<T>, String> {
    let Some(text) = text else {
        return Ok(Pick::None);
    };
    if text.eq_ignore_ascii_case("random") || text == "*" {
        return Ok(Pick::Random);
    }
    match parse(text) {
        Pick::Is(x) if text.len() >= 3 => Ok(Pick::Is(x)),
        _ => Err(format!("unknown {what} '{text}'")),
    }
}

/// Fills the open picks: the default of `c` where it goes with the rest, else the role's
/// alignment or, where nothing fits, chance.
fn keep_defaults(picks: &mut CharacterPicks, c: &CharacterConfig) {
    let random_role = matches!(picks.initrole, Pick::Random);
    fill(
        picks,
        random_role,
        |p, v| p.initrole = v,
        |p| p.initrole,
        [c.role],
    );
    fill(
        picks,
        random_role,
        |p, v| p.initrace = v,
        |p| p.initrace,
        RACE_IDS,
    );
    fill(
        picks,
        random_role,
        |p, v| p.initgend = v,
        |p| p.initgend,
        [c.gender, Gender::Male],
    );
    let of_role = picks
        .initrole
        .is()
        .map(|r| nethacked_data::roles::get_role(r).default_alignment);
    let aligns = [of_role.unwrap_or(c.alignment), c.alignment];
    fill(
        picks,
        random_role,
        |p, v| p.initalign = v,
        |p| p.initalign,
        aligns,
    );
}

fn fill<T: Copy, const N: usize>(
    picks: &mut CharacterPicks,
    by_chance: bool,
    set: impl Fn(&mut CharacterPicks, Pick<T>),
    get: impl Fn(&CharacterPicks) -> Pick<T>,
    preferred: [T; N],
) {
    if !matches!(get(picks), Pick::None) {
        return;
    }
    if !by_chance {
        for value in preferred {
            set(picks, Pick::Is(value));
            if picks.filter.ok(picks.parts()) {
                return;
            }
        }
    }
    set(picks, Pick::Random);
}

/// Read an optional non-negative integer; a present non-number is an error.
pub(crate) fn json_number(v: &serde_json::Value, key: &str) -> Result<Option<usize>, String> {
    match v.get(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(n) => n
            .as_u64()
            .map(|n| Some(n as usize))
            .ok_or_else(|| format!("'{key}' must be a non-negative integer")),
    }
}

/// Read an optional string; a present non-string is an error.
fn json_string(v: &serde_json::Value, key: &str) -> Result<Option<String>, String> {
    match v.get(key) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(format!("'{key}' must be a string")),
    }
}

/// Build [`ActionArgs`] from a JSON object (MCP arguments / JSON-RPC params).
///
/// `index` must be a JSON number; `direction`/`text` must be strings; the target
/// comes from `x`/`y` or `target_x`/`target_y`. Wrong types are errors.
pub fn action_args_from_json(
    args: &serde_json::Value,
    player: Option<Coord>,
) -> Result<ActionArgs, String> {
    let action = args
        .get("action")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let has = |k: &str| args.get(k).is_some_and(|v| !v.is_null());
    if action == "cancel_zap_selection"
        && [
            "index",
            "expected_item",
            "direction",
            "target",
            "x",
            "y",
            "target_x",
            "target_y",
            "text",
        ]
        .iter()
        .any(|key| has(key))
    {
        return Err("cancel_zap_selection takes no arguments".into());
    }
    // Bound the new selector before narrowing, including on wasm32. Legacy
    // actions retain their existing numeric conversion and extra-field behavior.
    let (index, expected_item) = if action == "zap_selected" {
        let value = args
            .get("index")
            .filter(|v| !v.is_null())
            .ok_or("zap_selected requires index")?;
        let index = value
            .as_u64()
            .ok_or("'index' must be a non-negative integer")?;
        let index = u32::try_from(index).map_err(|_| "zap_selected index exceeds u32 range")?;
        (
            Some(usize::try_from(index).map_err(|_| "zap_selected index exceeds u32 range")?),
            m3::item_token(args.get("expected_item"))?,
        )
    } else if action == "quivercount" || action == "quiver" {
        let token = m3::item_token(args.get("expected_item"))?;
        (json_number(args, "index")?, token)
    } else {
        (json_number(args, "index")?, None)
    };
    let target = target::pair(args, &action)?;
    Ok(ActionArgs {
        index,
        expected_item,
        direction: json_string(args, "direction")?,
        target,
        text: match args.get("stage") {
            // `stage` takes its JSON as `text`, or as an object under `stage`.
            Some(v) if v.is_object() && action == "stage" => Some(v.to_string()),
            _ => json_string(args, "text")?,
        },
        player,
    })
}

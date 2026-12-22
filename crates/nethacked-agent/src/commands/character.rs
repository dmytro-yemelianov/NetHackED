//! A character and an action's arguments as text and JSON give them.

use super::*;

/// Build a [`CharacterConfig`] from optional string fields; `None` keeps the default.
pub fn parse_character(
    name: Option<&str>,
    role: Option<&str>,
    race: Option<&str>,
    gender: Option<&str>,
    alignment: Option<&str>,
) -> Result<CharacterConfig, String> {
    let mut c = CharacterConfig::default();
    if let Some(n) = name {
        c.name = n.to_string();
    }
    let rs = nethacked_data::ruleset::Ruleset::vanilla();
    if let Some(r) = role {
        c.role = rs
            .roles
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(r))
            .map(|s| s.id)
            .ok_or_else(|| {
                let names: Vec<&str> = rs.roles.iter().map(|s| s.name.as_str()).collect();
                format!("unknown role '{r}'; expected one of: {}", names.join(", "))
            })?;
    }
    if let Some(r) = race {
        c.race = rs
            .races
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(r))
            .map(|s| s.id)
            .ok_or_else(|| {
                let names: Vec<&str> = rs.races.iter().map(|s| s.name.as_str()).collect();
                format!("unknown race '{r}'; expected one of: {}", names.join(", "))
            })?;
    }
    if let Some(g) = gender {
        c.gender = match g.to_lowercase().as_str() {
            "male" => Gender::Male,
            "female" => Gender::Female,
            _ => {
                return Err(format!(
                    "unknown gender '{g}'; expected one of: male, female"
                ))
            }
        };
    }
    if let Some(a) = alignment {
        c.alignment = match a.to_lowercase().as_str() {
            "lawful" => Alignment::Lawful,
            "neutral" => Alignment::Neutral,
            "chaotic" => Alignment::Chaotic,
            _ => {
                return Err(format!(
                    "unknown alignment '{a}'; expected one of: lawful, neutral, chaotic"
                ))
            }
        };
    }
    Ok(c)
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

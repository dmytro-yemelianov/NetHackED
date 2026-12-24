//! The handbook's data (H1) as MCP resources: the committed files of
//! `web/handbook/data`, read-only and apart from the tools that play. Nothing
//! here reads or changes the game.
//!
//! The browser build serves no MCP, so it carries none of the files.

use serde_json::{json, Value};

use crate::rpc::INVALID_PARAMS;

/// The specification's code for a `uri` that names no resource.
const RESOURCE_NOT_FOUND: i64 = -32002;

const SCHEME: &str = "nethacked://handbook/";

/// A file's name, what it holds and its text.
struct File {
    name: &'static str,
    about: &'static str,
    text: &'static str,
}

#[cfg(not(target_arch = "wasm32"))]
macro_rules! file {
    ($name:literal, $about:literal) => {
        File {
            name: $name,
            about: $about,
            text: include_str!(concat!("../../../../web/handbook/data/", $name)),
        }
    };
}

#[cfg(not(target_arch = "wasm32"))]
const FILES: &[File] = &[
    file!("items.json", "Every object type: its numbers and names."),
    file!(
        "monsters.json",
        "Every monster: its numbers, attacks and names."
    ),
    file!("artifacts.json", "Every artifact and its powers."),
    file!(
        "words.json",
        "The words, in English and Ukrainian, for the codes of the other files."
    ),
    file!(
        "ways.json",
        "Where the branches and special levels were seen, and what their files put on them."
    ),
    file!(
        "counts.json",
        "How often monsters and items turned up on generated levels, by depth."
    ),
];

#[cfg(target_arch = "wasm32")]
const FILES: &[File] = &[];

/// `resources/list`: all of them on one page.
pub(super) fn list() -> Value {
    let one = |f: &File| {
        json!({
            "uri": format!("{SCHEME}{}", f.name),
            "name": f.name,
            "description": f.about,
            "mimeType": "application/json",
            "size": f.text.len(),
        })
    };
    json!({ "resources": FILES.iter().map(one).collect::<Vec<_>>() })
}

/// `resources/read` of `params.uri`.
pub(super) fn read(params: &Value) -> Result<Value, (i64, String)> {
    let uri = params.get("uri").and_then(Value::as_str).ok_or((
        INVALID_PARAMS,
        "resources/read requires params.uri".to_string(),
    ))?;
    let named = uri.strip_prefix(SCHEME);
    let file = FILES
        .iter()
        .find(|f| Some(f.name) == named)
        .ok_or_else(|| (RESOURCE_NOT_FOUND, format!("Resource not found: {uri}")))?;
    Ok(json!({ "contents": [
        { "uri": uri, "mimeType": "application/json", "text": file.text }
    ] }))
}

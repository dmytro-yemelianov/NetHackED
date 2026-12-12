//! The text names of M4's naming, dropping and picking actions, for MCP,
//! JSON-RPC, GraphQL and the wasm `step`: `parse_action`'s fallback before
//! M3's. The sim answers each with its not-yet line until its card lands.
//!
//! The item (or the discovery) is `index` or, when `index` is absent, the
//! first word of `text`; the other words carry the rest:
//! - `drop_count`: the count;
//! - `pickup_some`: `index:count` picks (count 0 or absent: all of the
//!   pile's object), e.g. `0:2 3`;
//! - `call_type`, `name_item`: the name, the rest of `text`; empty clears;
//! - `call_floor`: the name, all of `text`; the map square is `x`/`y` (or
//!   `target_x`/`target_y`), none: the square under the hero;
//! - `rename_discovery`: the row's number (its place in C's `disco[]`: the
//!   class's base and the order of discovery; it tells no type), then the
//!   name. A client learns the number from a row of the discoveries list
//!   (`\`, cards D1 and D2);
//! - `adjust`: the letters `from` and `to`, `"a b"` or `"ab"`, then an
//!   optional count of the stack to split off: `"a b 2"`.

use nethacked_sim::{ActionAst, Coord};

use super::m3::parse_m3_action;
use super::ActionArgs;

/// An M4 action by its lower-case text name `n`; any other name goes on to
/// M3's.
pub(super) fn parse_m4_action(n: &str, name: &str, args: &ActionArgs) -> Result<ActionAst, String> {
    let text = args.text.as_deref().unwrap_or("");
    let action = match n {
        // C: do.c dodrop (a count prefix)
        "drop_count" => {
            let (item, rest) = index_then(n, args, text)?;
            ActionAst::DropCount {
                item,
                count: count(n, rest.split_whitespace().next())?,
            }
        }
        // C: pickup.c pickup
        "pickup_some" => ActionAst::PickUpSome {
            picks: text
                .split_whitespace()
                .map(|w| pick(n, w))
                .collect::<Result<_, _>>()?,
        },
        // C: do_name.c docallcmd, docall
        "call_type" => {
            let (item, name) = index_then(n, args, text)?;
            ActionAst::CallType {
                item,
                name: name.into(),
            }
        }
        // C: do_name.c do_oname
        "name_item" => {
            let (item, name) = index_then(n, args, text)?;
            ActionAst::NameItem {
                item,
                name: name.into(),
            }
        }
        // C: do_name.c namefloorobj
        "call_floor" => call_floor(text, args)?,
        // C: o_init.c rename_disco
        "rename_discovery" => {
            let (number, name) = index_then(n, args, text)?;
            let number =
                u16::try_from(number).map_err(|_| format!("{n}: '{number}' is too large"))?;
            ActionAst::RenameDiscovery {
                number,
                name: name.into(),
            }
        }
        // C: invent.c doorganize
        "adjust" => adjust(text)?,
        _ => return parse_m3_action(n, name, args),
    };
    Ok(action)
}

/// The item: `index`, else the first word of `text`; with the rest of `text`
/// (trimmed) after it, or all of `text` when `index` was given.
fn index_then<'a>(
    action: &str,
    args: &ActionArgs,
    text: &'a str,
) -> Result<(usize, &'a str), String> {
    if let Some(i) = args.index {
        return Ok((i, text.trim()));
    }
    let text = text.trim_start();
    let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let item = word
        .parse()
        .map_err(|_| format!("{action}: '{word}' is not an index"))?;
    Ok((item, rest.trim()))
}

fn count(action: &str, word: Option<&str>) -> Result<u32, String> {
    let word = word.ok_or_else(|| format!("{action} requires a count"))?;
    match word.parse::<u32>() {
        Ok(c) if c > 0 => Ok(c),
        _ => Err(format!("{action}: '{word}' is not a count")),
    }
}

fn pick(action: &str, word: &str) -> Result<(usize, u32), String> {
    let (i, c) = word.split_once(':').unwrap_or((word, "0"));
    let bad = || format!("{action}: '{word}' is not index:count");
    Ok((i.parse().map_err(|_| bad())?, c.parse().map_err(|_| bad())?))
}

/// `call_floor`: the name and the optional map square.
fn call_floor(text: &str, args: &ActionArgs) -> Result<ActionAst, String> {
    let at = match args.target {
        Some((x, y)) => Some(Coord::new(x, y).ok_or("call_floor: target off the map")?),
        None => None,
    };
    Ok(ActionAst::CallFloor {
        name: text.into(),
        at,
    })
}

/// `adjust`: two letters, then an optional count.
fn adjust(text: &str) -> Result<ActionAst, String> {
    let (letters, count) = match text.trim().rsplit_once(char::is_whitespace) {
        Some((l, w)) if w.chars().all(|c| c.is_ascii_digit()) && !l.trim().is_empty() => {
            (l, Some(count("adjust", Some(w))?))
        }
        _ => (text, None),
    };
    let mut letters = letters.chars().filter(|c| !c.is_whitespace());
    match (letters.next(), letters.next(), letters.next()) {
        (Some(from), Some(to), None) => Ok(ActionAst::Adjust { from, to, count }),
        _ => Err("adjust requires two inventory letters".into()),
    }
}

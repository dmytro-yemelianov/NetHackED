//! The text names of M3's equipment actions, for MCP, JSON-RPC, GraphQL and
//! the wasm `step`: `parse_action`'s fallback.
//!
//! `takeoff` (C `T`) is here too: the core tells it from `remove` (`R`).
//!
//! The item is `index` or, when `index` is absent, the first word of `text`
//! (the wasm `step` argument is one string: `wieldcount` "2 5"). The other
//! words of `text` carry what `ActionArgs` has no field for:
//! - `puton`: the ring hand, `left` or `right`, optional;
//! - `takeoffall`: the item indices;
//! - `wieldcount`, `quivercount`: the count;
//! - `quiver`, `quivercount`: the item is the `expected_item` token (the
//!   core's `Quiver` takes one), or that token's JSON after the count; a
//!   session ([`with_item_token`]) also takes `index`, or for the wasm
//!   `step` the index after `quivercount`'s count;
//! - `throw`: the direction when `direction` is absent, then the shot limit
//!   (C's count prefix), optional;
//! - `enhance`: the skill, by C's name (`long sword`, `martial arts`) or
//!   C's enum name (`long_sword`).

use nethacked_arena::ItemId;
use nethacked_sim::ActionAst;
use nethacked_types::{RingHand, Skill, SlotId};

use super::{dir_arg, ActionArgs};

/// An M3 action by its lower-case text name `n`; any other name is unknown.
pub(super) fn parse_m3_action(n: &str, name: &str, args: &ActionArgs) -> Result<ActionAst, String> {
    let mut words = args.text.as_deref().unwrap_or("").split_whitespace();
    let mut item = || match args.index {
        Some(i) => Ok(i),
        None => words.next().map_or(Ok(0), |w| number(n, w)),
    };
    let action = match n {
        // C: do_wear.c dotakeoff (`T`); "remove" is doremring (`R`)
        "takeoff" => ActionAst::TakeOff(item()?),
        "puton" => ActionAst::PutOn {
            item: item()?,
            hand: words.next().map(ring_hand).transpose()?,
        },
        "takeoffall" => {
            ActionAst::TakeOffAll(words.map(|w| number(n, w)).collect::<Result<_, _>>()?)
        }
        "wieldhands" => ActionAst::WieldHands,
        "wieldcount" => ActionAst::WieldCount {
            item: item()?,
            count: count(n, words.next())?,
        },
        "quiverempty" => ActionAst::QuiverEmpty,
        // C: wield.c dowieldquiver (`Q`)
        "quiver" => ActionAst::Quiver(token_arg(n, args.expected_item, &mut words)?),
        "quivercount" => {
            let count = count(n, words.next())?;
            let item = token_arg(n, args.expected_item, &mut words)?;
            ActionAst::QuiverCount { item, count }
        }
        "swap" => ActionAst::Swap,
        "twoweapon" => ActionAst::TwoWeapon,
        "throw" => throw(args, item()?, &mut words)?,
        "stage" => {
            return Err("stage needs a session in dev mode (AgentSession::step_named)".into())
        }
        "enhance" => ActionAst::Enhance(skill(args.text.as_deref().unwrap_or(""))?),
        _ => return Err(format!("Unknown action '{name}'")),
    };
    Ok(action)
}

fn throw<'a>(
    args: &ActionArgs,
    item: usize,
    words: &mut impl Iterator<Item = &'a str>,
) -> Result<ActionAst, String> {
    let dir = match &args.direction {
        Some(d) => dir_arg(d)?,
        None => dir_arg(words.next().ok_or("throw requires a direction")?)?,
    };
    let shotlimit = words.next().map(|w| count("throw", Some(w))).transpose()?;
    Ok(ActionAst::Throw {
        item,
        count: None,
        shotlimit,
        dir: Some(dir),
    })
}

/// `quiver`'s and `quivercount`'s item: the `expected_item` token, else the
/// token's JSON left in `text`, for a caller with one string (wasm `step`).
fn token_arg<'a>(
    action: &str,
    expected: Option<SlotId>,
    words: &mut impl Iterator<Item = &'a str>,
) -> Result<SlotId, String> {
    if let Some(item) = expected {
        return Ok(item);
    }
    let rest = words.collect::<Vec<_>>().join(" ");
    let missing = || format!("{action} requires expected_item or index");
    if rest.is_empty() {
        return Err(missing());
    }
    let bad = |_| "'expected_item' must be an item token".to_string();
    let value: serde_json::Value = serde_json::from_str(&rest).map_err(bad)?;
    item_token(Some(&value))?.ok_or_else(missing)
}

/// `args` with the `expected_item` token of `quiver`'s or `quivercount`'s
/// carried index, for a caller with a session (`carried` is its
/// inventory): `index`, or the word after `quivercount`'s count in `text`.
/// Other actions, and a token already given, pass as they are.
pub(crate) fn with_item_token(
    carried: &[ItemId],
    name: &str,
    args: &ActionArgs,
) -> Result<ActionArgs, String> {
    let n = name.trim().to_lowercase();
    if args.expected_item.is_some() || !matches!(n.as_str(), "quiver" | "quivercount") {
        return Ok(args.clone());
    }
    let mut words = args.text.as_deref().unwrap_or("").split_whitespace();
    let typed = match n.as_str() {
        "quivercount" => words.nth(1),
        _ => None,
    };
    let index = match (args.index, typed) {
        (Some(i), _) => i,
        (None, Some(w)) if w.parse::<usize>().is_ok() => number(&n, w)?,
        // token_arg says what is missing, or reads the token's JSON
        _ => return Ok(args.clone()),
    };
    let item = carried
        .get(index)
        .ok_or_else(|| format!("{n}: no carried item at index {index}"))?;
    Ok(ActionArgs {
        expected_item: Some(*item),
        ..args.clone()
    })
}

fn number(action: &str, word: &str) -> Result<usize, String> {
    word.parse()
        .map_err(|_| format!("{action}: '{word}' is not an item index"))
}

fn count(action: &str, word: Option<&str>) -> Result<u32, String> {
    let word = word.ok_or_else(|| format!("{action} requires a count"))?;
    match word.parse::<u32>() {
        Ok(c) if c > 0 => Ok(c),
        _ => Err(format!("{action}: '{word}' is not a count")),
    }
}

fn ring_hand(word: &str) -> Result<RingHand, String> {
    match word.to_lowercase().as_str() {
        "l" | "left" => Ok(RingHand::Left),
        "r" | "right" => Ok(RingHand::Right),
        _ => Err(format!("puton: '{word}' is not a hand (left or right)")),
    }
}

/// A skill by C's `P_NAME` or its enum name, any case.
pub(crate) fn skill(text: &str) -> Result<Skill, String> {
    let want = text.trim().to_lowercase().replace(['_', '-'], " ");
    let want = want.strip_prefix("p ").unwrap_or(&want);
    Skill::ALL
        .into_iter()
        .find(|s| {
            s.name(false) == want
                || s.name(true) == want
                || s.c_name()[2..].to_lowercase().replace('_', " ") == want
        })
        .ok_or_else(|| format!("enhance: unknown skill '{text}'"))
}

/// An `expected_item` token: SlotId's native serde form, two u32 fields.
/// Malformed or normalized tokens are refused, never coerced.
pub(crate) fn item_token(value: Option<&serde_json::Value>) -> Result<Option<SlotId>, String> {
    let token = match value {
        None | Some(serde_json::Value::Null) => return Ok(None),
        Some(token) => token,
    };
    let bad = || "'expected_item' must be an item token".to_string();
    let item: SlotId = serde_json::from_value(token.clone()).map_err(|_| bad())?;
    let canonical = serde_json::to_value(item).map_err(|_| bad())?;
    if token != &canonical {
        return Err(bad());
    }
    Ok(Some(item))
}

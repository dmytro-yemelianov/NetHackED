//! The map square of an action's JSON arguments: `x`/`y` or
//! `target_x`/`target_y`.

use super::json_number;

/// The square the arguments give: `(x, y)` if either is present, else
/// `(target_x, target_y)`. Mixing the two spellings is an error; the unused
/// pair is not validated. A half pair gives no square, except for
/// `call_floor`, which C's `namefloorobj` takes whole or not at all (half a
/// position would name the hero's own square), so there it is an error.
pub(super) fn pair(
    args: &serde_json::Value,
    action: &str,
) -> Result<Option<(usize, usize)>, String> {
    let has = |k: &str| args.get(k).is_some_and(|v| !v.is_null());
    let (xk, yk) = if has("x") || has("y") {
        ("x", "y")
    } else {
        ("target_x", "target_y")
    };
    if (xk == "x") && (has("target_x") || has("target_y")) && !(has("x") && has("y")) {
        return Err("mixed target spellings: use x/y or target_x/target_y".into());
    }
    let x = json_number(args, xk)?;
    let y = json_number(args, yk)?;
    whole_square(action, x, y, (xk, yk))
}

/// `(x, y)` if both are given; `call_floor` with only one is an error (the
/// names are those the caller's front end spells). Shared by MCP and GraphQL.
pub(crate) fn whole_square(
    action: &str,
    x: Option<usize>,
    y: Option<usize>,
    (xk, yk): (&str, &str),
) -> Result<Option<(usize, usize)>, String> {
    if action == "call_floor" && x.is_some() != y.is_some() {
        return Err(format!("call_floor: '{xk}' and '{yk}' go together"));
    }
    Ok(x.zip(y))
}

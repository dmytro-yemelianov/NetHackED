//! A value as the log writes it: the same text as the Lua twin's `show`.

use nethacked_lua::{Lua, Value};

use super::{Handle, Host};

pub fn show(lua: &Lua<Host>, v: &Value) -> String {
    nested(lua, v, &mut Vec::new())
}

fn plain(v: &Value) -> Option<String> {
    Some(match v {
        Value::Nil => "nil".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => float(*f),
        Value::Str(s) => format!("'{}'", String::from_utf8_lossy(s).replace('\n', "\\n")),
        Value::Function(_) => "fn".to_string(),
        _ => return None,
    })
}

/// The floats of the files are halves, thirds and the like.
fn float(f: f64) -> String {
    let mut lua = Lua::<()>::new();
    let text = lua.tostring(&mut (), &Value::Float(f)).unwrap_or_default();
    String::from_utf8_lossy(&text).into_owned()
}

fn key_text(k: &Value) -> String {
    match k {
        Value::Str(s) => String::from_utf8_lossy(s).into_owned(),
        v => plain(v).unwrap_or_default(),
    }
}

fn nested(lua: &Lua<Host>, v: &Value, seen: &mut Vec<Value>) -> String {
    if let Some(s) = plain(v) {
        return s;
    }
    if let Some(h) = lua.userdata::<Handle>(v) {
        return format!("{}#{}", h.kind, h.id);
    }
    if seen.contains(v) {
        return "cycle".to_string();
    }
    seen.push(v.clone());
    let mut parts = Vec::new();
    let mut n = 0;
    loop {
        let item = lua.get(v, &Value::Int(n + 1));
        if item.is_nil() {
            break;
        }
        n += 1;
        parts.push(nested(lua, &item, seen));
    }
    let mut rest = Vec::new();
    let mut key = Value::Nil;
    while let Some((k, val)) = lua.next(v, &key) {
        if !matches!(k, Value::Int(i) if (1..=n).contains(&i)) {
            rest.push((key_text(&k), val));
        }
        key = k;
    }
    rest.sort_by(|a, b| a.0.cmp(&b.0));
    for (k, val) in rest {
        parts.push(format!("{k}={}", nested(lua, &val, seen)));
    }
    seen.pop();
    format!("{{{}}}", parts.join(","))
}

//! The state lines of the monster oracle, parsed (tests/oracle/README.md,
//! *Monster state lines*). The grammar is that of `scripts/oracle/stateline.py`:
//! after the tag, words and `key=value` fields separated by single spaces; a
//! value is an integer (decimal, or `0x` hex), compact JSON or the text itself.

use std::collections::BTreeMap;

use serde_json::Value;

/// The fields of a line, or the merge of the lines of one entity.
pub type Fields = BTreeMap<String, Value>;

/// One state line: `tag`, the leading bare words and numbers, the fields.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StateLine {
    pub tag: String,
    pub words: Vec<String>,
    pub fields: Fields,
}

impl StateLine {
    /// Parses `<tag> <text>` as the trace gives it (`text` is what follows the tag).
    ///
    /// # Errors
    ///
    /// The line is not in the grammar: an unbalanced quote or bracket, a bad
    /// JSON value or a field twice.
    pub fn parse(tag: &str, text: &str) -> Result<Self, String> {
        let mut line = Self {
            tag: tag.to_string(),
            words: Vec::new(),
            fields: Fields::new(),
        };
        for tok in tokens(text)? {
            match tok.split_once('=') {
                Some((key, val)) if is_key(key) => {
                    let v = value(val)?;
                    if line.fields.insert(key.to_string(), v).is_some() {
                        return Err(format!("{key} twice"));
                    }
                }
                _ => line.words.push(tok),
            }
        }
        Ok(line)
    }

    /// The integer field `key`, 0 when absent (a field that is absent is 0).
    pub fn int(&self, key: &str) -> i64 {
        self.fields.get(key).and_then(Value::as_i64).unwrap_or(0)
    }

    /// The `n`th word as a number.
    pub fn word_int(&self, n: usize) -> Result<i64, String> {
        let w = self.words.get(n).ok_or_else(|| format!("no word {n}"))?;
        w.parse()
            .map_err(|_| format!("word {n} is not a number: {w}"))
    }
}

fn is_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Splits on spaces outside double quotes, brackets and braces.
pub(crate) fn tokens(text: &str) -> Result<Vec<String>, String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    let (mut depth, mut quoted, mut esc) = (0i32, false, false);
    for ch in text.chars() {
        if quoted {
            cur.push(ch);
            match (esc, ch) {
                (true, _) => esc = false,
                (false, '\\') => esc = true,
                (false, '"') => quoted = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => quoted = true,
            '[' | '{' => depth += 1,
            ']' | '}' => depth -= 1,
            _ => {}
        }
        if ch == ' ' && depth == 0 {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if quoted || depth != 0 {
        return Err("unbalanced quote or bracket".into());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

/// A value: an integer, JSON (`[`, `{`, `"`) or the text.
pub(crate) fn value(text: &str) -> Result<Value, String> {
    if let Some(hex) = text.strip_prefix("0x") {
        if let Ok(n) = i64::from_str_radix(hex, 16) {
            return Ok(Value::from(n));
        }
    }
    if let Ok(n) = text.parse::<i64>() {
        return Ok(Value::from(n));
    }
    if text.starts_with(['[', '{', '"']) {
        return serde_json::from_str(text).map_err(|e| format!("bad JSON {text:?}: {e}"));
    }
    Ok(Value::from(text))
}

const B64: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz+/";

/// The squares x=0 to 79 of one plane of a `level row` (digit width 2) or of
/// a sight `row` (width 1): a value of `width` base 64 digits, then `{n}` for a run.
pub fn plane(text: &str, width: usize) -> Result<Vec<u32>, String> {
    let (bytes, mut out, mut i) = (text.as_bytes(), Vec::new(), 0);
    while i < bytes.len() {
        let mut v = 0u32;
        for b in bytes.get(i..i + width).ok_or("plane cut short")? {
            let d = B64.bytes().position(|c| c == *b).ok_or("bad plane digit")?;
            v = v * 64 + d as u32;
        }
        i += width;
        if bytes.get(i) == Some(&b'{') {
            let end = text[i..].find('}').ok_or("unclosed run")? + i;
            let n: usize = text[i + 1..end].parse().map_err(|_| "bad run length")?;
            out.extend(std::iter::repeat_n(v, n));
            i = end + 1;
        } else {
            out.push(v);
        }
    }
    Ok(out)
}

/// The value `n` as two base 64 digits.
fn digits(n: u32) -> String {
    let b = B64.as_bytes();
    format!(
        "{}{}",
        b[(n / 64 % 64) as usize] as char,
        b[(n % 64) as usize] as char
    )
}

/// A plane written back: runs of 3 or more as `v{n}`.
pub(crate) fn write_plane(values: &[u32]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < values.len() {
        let run = values[i..].iter().take_while(|v| **v == values[i]).count();
        out += &digits(values[i]);
        if run >= 3 {
            out += &format!("{{{run}}}");
            i += run;
        } else {
            for _ in 1..run {
                out += &digits(values[i]);
            }
            i += run;
        }
    }
    out
}

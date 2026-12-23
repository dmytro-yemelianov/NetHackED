//! Lua patterns, for `string.match` and `string.find` (`tut-1.lua` uses
//! `match`). Every attempt is charged, and the recursion is bounded.

use crate::error::Error;
use crate::state::Lua;
use crate::value::Value;

use super::{opt_int, string};

/// The deepest backtracking and the most captures, as C Lua's.
const MAX_BACKTRACK: usize = 200;
const MAX_CAPTURES: usize = 32;

#[derive(Clone, Copy)]
enum Cap {
    Open(usize),
    Position(usize),
    Closed(usize, usize),
}

struct Matcher<'a> {
    s: &'a [u8],
    p: &'a [u8],
    caps: Vec<Cap>,
    steps: u64,
    depth: usize,
}

/// What a `%` form did.
enum Special {
    /// Matched: go on at this subject and pattern position.
    Next(usize, usize),
    Fail,
    /// An ordinary class: the common path handles it.
    No,
}

type Matched = Result<Option<usize>, &'static str>;

fn class(c: u8, class: u8) -> bool {
    let found = match class.to_ascii_lowercase() {
        b'a' => c.is_ascii_alphabetic(),
        b'c' => c.is_ascii_control(),
        b'd' => c.is_ascii_digit(),
        b'g' => c.is_ascii_graphic(),
        b'l' => c.is_ascii_lowercase(),
        b'p' => c.is_ascii_punctuation(),
        b's' => matches!(c, b' ' | 9..=13),
        b'u' => c.is_ascii_uppercase(),
        b'w' => c.is_ascii_alphanumeric(),
        b'x' => c.is_ascii_hexdigit(),
        _ => return c == class,
    };
    found != class.is_ascii_uppercase()
}

impl Matcher<'_> {
    /// The index past the single item at `p`.
    fn item_end(&self, p: usize) -> Result<usize, &'static str> {
        match self.p[p] {
            b'%' if p + 1 >= self.p.len() => Err("malformed pattern (ends with '%')"),
            b'%' => Ok(p + 2),
            b'[' => {
                let mut i = p + 1;
                if self.p.get(i) == Some(&b'^') {
                    i += 1;
                }
                // a `]` right after the opening is an ordinary character
                loop {
                    let c = *self.p.get(i).ok_or("malformed pattern (missing ']')")?;
                    i += if c == b'%' { 2 } else { 1 };
                    if self.p.get(i) == Some(&b']') {
                        return Ok(i + 1);
                    }
                }
            }
            _ => Ok(p + 1),
        }
    }

    fn in_set(&self, c: u8, p: usize, end: usize) -> bool {
        let mut i = p + 1;
        let negated = self.p[i] == b'^';
        if negated {
            i += 1;
        }
        let last = end - 1;
        while i < last {
            if self.p[i] == b'%' {
                if class(c, self.p[i + 1]) {
                    return !negated;
                }
                i += 2;
            } else if i + 2 < last && self.p[i + 1] == b'-' {
                if (self.p[i]..=self.p[i + 2]).contains(&c) {
                    return !negated;
                }
                i += 3;
            } else {
                if self.p[i] == c {
                    return !negated;
                }
                i += 1;
            }
        }
        negated
    }

    fn single(&self, s: usize, p: usize, end: usize) -> bool {
        let Some(&c) = self.s.get(s) else {
            return false;
        };
        match self.p[p] {
            b'.' => true,
            b'%' => class(c, self.p[p + 1]),
            b'[' => self.in_set(c, p, end),
            x => x == c,
        }
    }

    fn matches(&mut self, s: usize, p: usize) -> Matched {
        self.depth += 1;
        self.steps = self.steps.saturating_sub(1);
        if self.depth > MAX_BACKTRACK || self.steps == 0 {
            return Err("pattern too complex");
        }
        let out = self.match_here(s, p);
        self.depth -= 1;
        out
    }

    fn match_here(&mut self, mut s: usize, mut p: usize) -> Matched {
        loop {
            self.steps = self.steps.saturating_sub(1);
            if p >= self.p.len() {
                return Ok(Some(s));
            }
            match self.p[p] {
                b'(' => return self.open_capture(s, p + 1),
                b')' => return self.close_capture(s, p + 1),
                b'$' if p + 1 == self.p.len() => return Ok((s == self.s.len()).then_some(s)),
                b'%' => match self.special(s, p)? {
                    Special::Next(at, next) => {
                        (s, p) = (at, next);
                        continue;
                    }
                    Special::Fail => return Ok(None),
                    Special::No => {}
                },
                _ => {}
            }
            let end = self.item_end(p)?;
            let first = self.single(s, p, end);
            match self.p.get(end) {
                Some(b'?') => {
                    if first {
                        if let Some(r) = self.matches(s + 1, end + 1)? {
                            return Ok(Some(r));
                        }
                    }
                    p = end + 1;
                }
                Some(b'+') if first => return self.max_expand(s + 1, p, end),
                Some(b'+') => return Ok(None),
                Some(b'*') => return self.max_expand(s, p, end),
                Some(b'-') => return self.min_expand(s, p, end),
                _ if first => {
                    s += 1;
                    p = end;
                }
                _ => return Ok(None),
            }
        }
    }

    /// `%b`, `%f` and back references at `p`.
    fn special(&mut self, s: usize, p: usize) -> Result<Special, &'static str> {
        let next = |at: Option<usize>, p| at.map_or(Special::Fail, |at| Special::Next(at, p));
        Ok(match self.p.get(p + 1) {
            Some(b'b') => next(self.balance(s, p + 2)?, p + 4),
            Some(b'f') => {
                let start = p + 2;
                if self.p.get(start) != Some(&b'[') {
                    return Err("missing '[' after '%f' in pattern");
                }
                let end = self.item_end(start)?;
                let before = if s == 0 { 0 } else { self.s[s - 1] };
                let here = self.s.get(s).copied().unwrap_or(0);
                let edge = !self.in_set(before, start, end) && self.in_set(here, start, end);
                next(edge.then_some(s), end)
            }
            Some(&d) if d.is_ascii_digit() => next(self.back_reference(s, d)?, p + 2),
            _ => Special::No,
        })
    }

    fn max_expand(&mut self, s: usize, p: usize, end: usize) -> Matched {
        let mut n = 0;
        while self.single(s + n, p, end) {
            n += 1;
        }
        self.steps = self.steps.saturating_sub(n as u64);
        for i in (0..=n).rev() {
            if let Some(r) = self.matches(s + i, end + 1)? {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }

    fn min_expand(&mut self, mut s: usize, p: usize, end: usize) -> Matched {
        loop {
            if let Some(r) = self.matches(s, end + 1)? {
                return Ok(Some(r));
            }
            if !self.single(s, p, end) {
                return Ok(None);
            }
            s += 1;
        }
    }

    fn open_capture(&mut self, s: usize, p: usize) -> Matched {
        if self.caps.len() >= MAX_CAPTURES {
            return Err("too many captures");
        }
        let (cap, p) = match self.p.get(p) {
            Some(b')') => (Cap::Position(s), p + 1),
            _ => (Cap::Open(s), p),
        };
        self.caps.push(cap);
        let r = self.matches(s, p)?;
        if r.is_none() {
            self.caps.pop();
        }
        Ok(r)
    }

    fn close_capture(&mut self, s: usize, p: usize) -> Matched {
        let open = self.caps.iter().rposition(|c| matches!(c, Cap::Open(_)));
        let i = open.ok_or("invalid pattern capture")?;
        let Cap::Open(start) = self.caps[i] else {
            return Err("invalid pattern capture");
        };
        self.caps[i] = Cap::Closed(start, s);
        let r = self.matches(s, p)?;
        if r.is_none() {
            self.caps[i] = Cap::Open(start);
        }
        Ok(r)
    }

    fn balance(&mut self, mut s: usize, p: usize) -> Matched {
        if p + 1 >= self.p.len() {
            return Err("malformed pattern (missing arguments to '%b')");
        }
        let (open, close) = (self.p[p], self.p[p + 1]);
        if self.s.get(s) != Some(&open) {
            return Ok(None);
        }
        let mut level = 1;
        s += 1;
        while s < self.s.len() {
            self.steps = self.steps.saturating_sub(1);
            if self.s[s] == close {
                level -= 1;
                if level == 0 {
                    return Ok(Some(s + 1));
                }
            } else if self.s[s] == open {
                level += 1;
            }
            s += 1;
        }
        Ok(None)
    }

    fn back_reference(&mut self, s: usize, digit: u8) -> Matched {
        let n = usize::from(digit - b'0');
        let cap = n.checked_sub(1).and_then(|i| self.caps.get(i).copied());
        let Some(Cap::Closed(from, to)) = cap else {
            return Err("invalid capture index");
        };
        let found = &self.s[from..to];
        Ok(self.s[s..].starts_with(found).then(|| s + found.len()))
    }

    /// The captures, or the whole match when there are none and it is asked.
    fn captures(&self, whole: Option<(usize, usize)>) -> Result<Vec<Value>, &'static str> {
        if let (true, Some((a, b))) = (self.caps.is_empty(), whole) {
            return Ok(vec![Value::str(&self.s[a..b])]);
        }
        self.caps
            .iter()
            .map(|c| match *c {
                Cap::Open(_) => Err("unfinished capture"),
                Cap::Position(at) => Ok(Value::Int(at as i64 + 1)),
                Cap::Closed(a, b) => Ok(Value::str(&self.s[a..b])),
            })
            .collect()
    }
}

/// The bounds of a match, if any, and the matcher that holds its captures.
type Found<'a> = (Option<(usize, usize)>, Matcher<'a>);

/// The first match at or after `from`: its bounds, and the matcher.
fn search<'a>(
    s: &'a [u8],
    p: &'a [u8],
    from: usize,
    steps: u64,
) -> Result<Found<'a>, &'static str> {
    let anchored = p.first() == Some(&b'^');
    let mut m = Matcher {
        s,
        p: if anchored { &p[1..] } else { p },
        caps: Vec::new(),
        steps,
        depth: 0,
    };
    for start in from..=s.len() {
        m.caps.clear();
        if let Some(end) = m.matches(start, 0)? {
            return Ok((Some((start, end)), m));
        }
        if anchored {
            break;
        }
    }
    Ok((None, m))
}

fn find_or_match<H>(lua: &mut Lua<H>, args: &[Value], find: bool) -> Result<Vec<Value>, Error> {
    let name = if find { "find" } else { "match" };
    let s = string(lua, args, 1, name)?;
    let p = string(lua, args, 2, name)?;
    let init = opt_int(lua, args, 3, name, 1)?;
    let len = s.len() as i64;
    let init = if init < 0 {
        (len + init + 1).max(1)
    } else {
        init.max(1)
    };
    if init > len + 1 {
        return Ok(vec![Value::Nil]);
    }
    let from = (init - 1) as usize;
    lua.charge(s.len() as u64 / 64)?;
    if find && args.get(3).is_some_and(Value::truthy) {
        let at = (from..=s.len()).find(|&i| s[i..].starts_with(&p));
        lua.charge((s.len() as u64).saturating_mul(p.len() as u64) / 64)?;
        return Ok(match at {
            Some(i) => vec![Value::Int(i as i64 + 1), Value::Int((i + p.len()) as i64)],
            None => vec![Value::Nil],
        });
    }
    let budget = lua.steps_left.saturating_mul(8).max(1);
    let found = search(&s, &p, from, budget).and_then(|(found, m)| {
        let used = (budget - m.steps) / 8;
        Ok((
            match found {
                Some((a, b)) if find => {
                    let mut out = vec![Value::Int(a as i64 + 1), Value::Int(b as i64)];
                    out.extend(m.captures(None)?);
                    out
                }
                Some(bounds) => m.captures(Some(bounds))?,
                None => vec![Value::Nil],
            },
            used,
        ))
    });
    match found {
        Ok((out, used)) => {
            lua.charge(used)?;
            Ok(out)
        }
        Err(msg) => Err(lua.error_here(msg)),
    }
}

pub(super) fn find<H>(lua: &mut Lua<H>, _: &mut H, args: Vec<Value>) -> Result<Vec<Value>, Error> {
    find_or_match(lua, &args, true)
}

pub(super) fn match_fn<H>(
    lua: &mut Lua<H>,
    _: &mut H,
    args: Vec<Value>,
) -> Result<Vec<Value>, Error> {
    find_or_match(lua, &args, false)
}

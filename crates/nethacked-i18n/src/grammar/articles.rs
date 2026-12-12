//! "a", "an" and "the" (C `objnam.c` `just_an` to `The`, `rumors.c CapitalMon`).

use nethacked_types::generated::grammar::CAPITAL_MONS;

use super::{is_vowel, starts_ci};
use crate::capitalize_first;

/// C: objnam.c just_an: the article of `s`, "", "a " or "an ".
pub fn just_an(s: &str) -> &'static str {
    let b = s.as_bytes();
    let c0 = b.first().map_or(0, u8::to_ascii_lowercase);
    if matches!(b.get(1), None | Some(b' ')) {
        // a single letter: a named fruit or a musical note
        return if b"aefhilmnosx".contains(&c0) {
            "an "
        } else {
            "a "
        };
    }
    let whole = |w: &str| s.eq_ignore_ascii_case(w);
    if starts_ci(s, "the ") || whole("molten lava") || whole("iron bars") || whole("ice") {
        return "";
    }
    // "wun" initial sound
    let one = starts_ci(s, "one") && matches!(b.get(3), None | Some(b'-' | b'_' | b' '));
    // long "u" initial sound
    let long_u = ["eu", "uke", "ukulele", "unicorn", "uranium", "useful"]
        .iter()
        .any(|p| starts_ci(s, p));
    if (is_vowel(c0) && !one && !long_u) || (c0 == b'x' && !is_vowel(b[1])) {
        "an "
    } else {
        "a "
    }
}

/// C: objnam.c an: `s` after its article.
pub fn an(s: &str) -> String {
    if s.is_empty() {
        // not modelled: impossible("Alphabet soup: 'an(%s)'."), a debug line
        return "an []".into();
    }
    format!("{}{s}", just_an(s))
}

/// C: objnam.c An: [`an`], capitalized.
pub fn cap_an(s: &str) -> String {
    capitalize_first(&an(s))
}

/// C: objnam.c the: `s` after "the " where it needs one. For a subject built by
/// `xname`; a monster name goes by `type_is_pname` instead.
pub fn the(s: &str) -> String {
    if s.is_empty() {
        // not modelled: impossible("Alphabet soup: 'the(%s)'."), a debug line
        return "the []".into();
    }
    if starts_ci(s, "the ") {
        return format!("t{}", &s[1..]);
    }
    // not modelled: the fruit option (M8): a fruit's name (fruit_from_name) takes
    // "the" even when capitalized, unless it is an artifact's (artifact_name)
    let insert_the = !s.as_bytes()[0].is_ascii_uppercase() || capital_mon(s) || proper_takes_the(s);
    if insert_the {
        format!("the {s}")
    } else {
        s.into()
    }
}

/// C: objnam.c The: [`the`], capitalized.
pub fn cap_the(s: &str) -> String {
    capitalize_first(&the(s))
}

/// The last part of C `the` (objnam.c:2196-2225): whether a capitalized name,
/// probably a proper one, still needs the article.
fn proper_takes_the(s: &str) -> bool {
    let Some(last) = s.rfind(' ').or_else(|| s.rfind('-')) else {
        return false;
    };
    if !s
        .as_bytes()
        .get(last + 1)
        .is_some_and(u8::is_ascii_uppercase)
    {
        // a capitalized adjective, but not "Unique's corpse"
        return !s.contains('\'');
    }
    if s.find(' ') >= Some(last) {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    let of = lower.find(" of ");
    let named = match (lower.find(" named "), lower.find(" called ")) {
        (Some(named), Some(called)) => Some(named.min(called)),
        (named, called) => named.or(called),
    };
    match (of, named) {
        (Some(of), Some(named)) if of < named => true,
        (Some(_), None) => true,
        // lacks "of" but needs "the"
        (None, None) => s.ends_with("Platinum Yendorian Express Card"),
        _ => false,
    }
}

/// C: rumors.c CapitalMon: whether `word` starts with the capitalized name of a
/// monster that takes "the", as a full word ("Angel", "Angel corpse", not "Angela").
/// Not modelled: the hallucinatory names of the list (bogusmon, M8).
fn capital_mon(word: &str) -> bool {
    word.starts_with(|c: char| c.is_ascii_uppercase())
        && CAPITAL_MONS.iter().any(|nam| {
            word.strip_prefix(nam)
                .is_some_and(|rest| matches!(rest.as_bytes().first(), None | Some(b' ' | b'\'')))
        })
}

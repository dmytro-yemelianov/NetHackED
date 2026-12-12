//! English articles, verbs and plurals (C `objnam.c`: `an`, `the`, `otense`,
//! `vtense`, `makeplural`, `makesingular`): the `grammar` lane's (E1, E2).
//!
//! Pure text functions over C's word lists (`nethacked_types::generated::grammar`),
//! English only. C's `impossible()` line for an empty string is not modelled (a
//! debug line); the text C returns after it is. C's `BUFSZ` limit is not modelled.

mod articles;
mod number;
mod verbs;

pub use articles::{an, cap_an, cap_the, just_an, the};
pub use number::{makeplural, makesingular};
pub use verbs::{otense, vtense};

/// C `s_suffix(s)`: the possessive of a name.
// C: hacklib.c s_suffix
pub fn s_suffix(s: &str) -> String {
    let suffix = match s {
        _ if s.eq_ignore_ascii_case("it") => "s",
        _ if s.eq_ignore_ascii_case("you") => "r",
        _ if s.ends_with('s') => "'",
        _ => "'s",
    };
    format!("{s}{suffix}")
}

/// C `strchr(vowels, c)` (decl.c:111).
fn is_vowel(c: u8) -> bool {
    b"aeiou".contains(&c.to_ascii_lowercase())
}

/// C `!strncmpi(s, prefix, strlen(prefix))`.
fn starts_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// C `!BSTRCMPI(s, eos(s) - strlen(suffix), suffix)` (objnam.c:66).
fn ends_ci(s: &str, suffix: &str) -> bool {
    s.len() >= suffix.len()
        && s.as_bytes()[s.len() - suffix.len()..].eq_ignore_ascii_case(suffix.as_bytes())
}

/// Whether `s` ends in `word`, alone or after a space.
fn ends_word_ci(s: &str, word: &str) -> bool {
    ends_ci(s, word) && (s.len() == word.len() || s.as_bytes()[s.len() - word.len() - 1] == b' ')
}

/// The lower-case byte `back` places before the end of `s` (1 is the last one),
/// 0 before its start.
fn low_at_end(s: &str, back: usize) -> u8 {
    s.len()
        .checked_sub(back)
        .and_then(|i| s.as_bytes().get(i))
        .map_or(0, u8::to_ascii_lowercase)
}

/// C `hacklib.c strcasecpy` (with `chrcasecpy`): `s` from `at` on becomes `src`,
/// each letter in the case of the one it replaces; past the old end, in the case
/// of the letter before it.
fn strcasecpy(s: &mut String, at: usize, src: &str) {
    let old = s.split_off(at);
    let mut last = s.bytes().last().unwrap_or(0);
    for (i, new) in src.bytes().enumerate() {
        let model = old.as_bytes().get(i).copied().unwrap_or(last);
        last = if model.is_ascii_lowercase() {
            new.to_ascii_lowercase()
        } else if model.is_ascii_uppercase() {
            new.to_ascii_uppercase()
        } else {
            new
        };
        s.push(char::from(last));
    }
}

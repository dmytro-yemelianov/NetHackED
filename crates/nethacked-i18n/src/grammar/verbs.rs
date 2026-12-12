//! Present tense verbs (C `objnam.c` `otense`, `vtense`).

use nethacked_types::generated::grammar::SPECIAL_SUBJS;

use super::{ends_ci, is_vowel, low_at_end, starts_ci, strcasecpy};

/// C: objnam.c otense: `verb`, given in the plural, for an object; `plural` is C
/// `is_plural(otmp)`.
pub fn otense(plural: bool, verb: &str) -> String {
    if plural {
        verb.into()
    } else {
        vtense(None, verb)
    }
}

/// C: objnam.c vtense: `verb`, given in the plural, in the third person present
/// for `subj`; for no subject, in the singular.
pub fn vtense(subj: Option<&str>, verb: &str) -> String {
    if subj.is_some_and(looks_plural) {
        verb.into()
    } else {
        singular_verb(verb)
    }
}

/// The subject half of C `vtense` (objnam.c:2580-2628).
fn looks_plural(subj: &str) -> bool {
    if starts_ci(subj, "a ") || starts_ci(subj, "an ") {
        return false;
    }
    // the word before the first " of " and the like, else the whole subject
    let cut = subj.match_indices(' ').map(|(i, _)| i).find(|&i| {
        [" of ", " from ", " called ", " named ", " labeled "]
            .iter()
            .any(|w| starts_ci(&subj[i..], w))
    });
    let head = match cut {
        None | Some(0) => subj,
        Some(i) => &subj[..i],
    };
    // anything in 's' but not "*us" or "*ss", and some of makeplural's results
    let in_s =
        low_at_end(head, 1) == b's' && head.len() > 1 && !b"us".contains(&low_at_end(head, 2));
    if in_s
        || ["eeth", "feet", "ia", "ae"]
            .iter()
            .any(|e| ends_ci(head, e))
    {
        return !SPECIAL_SUBJS.iter().any(|spec| is_special(head, spec));
    }
    // "they" has no telling 's'; "you" behaves as a plural
    subj.eq_ignore_ascii_case("they") || subj.eq_ignore_ascii_case("you")
}

/// Whether `head` is `spec`, alone or after a space ("the invisible erinys").
fn is_special(head: &str, spec: &str) -> bool {
    ends_ci(head, spec)
        && (head.len() == spec.len() || head.as_bytes()[head.len() - spec.len() - 1] == b' ')
}

/// The verb half of C `vtense` (objnam.c:2630-2650, its label `sing`).
fn singular_verb(verb: &str) -> String {
    let mut buf = String::from(verb);
    let len = buf.len();
    let last = low_at_end(verb, 1);
    let before = low_at_end(verb, 2);
    if verb.eq_ignore_ascii_case("are") {
        strcasecpy(&mut buf, 0, "is");
    } else if verb.eq_ignore_ascii_case("have") {
        strcasecpy(&mut buf, len - 2, "s");
    } else if b"zxs".contains(&last)
        || (last == b'h' && b"cs".contains(&before))
        || (len == 2 && last == b'o')
    {
        strcasecpy(&mut buf, len, "es");
    } else if last == b'y' && !is_vowel(before) {
        strcasecpy(&mut buf, len - 1, "ies");
    } else {
        strcasecpy(&mut buf, len, "s");
    }
    buf
}

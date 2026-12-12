//! Plurals and singulars (C `objnam.c` `singplur_lookup` to `badman`).
//!
//! Each rule is in C's order: the first one that fits ends the search. A rule edits
//! the head of the name; what follows a compound (" of ", " named ") is put back.

use nethacked_types::generated::grammar::{
    ALREADY_PLURAL, AS_IS, CH_K, COMPOUNDS, NO_MAN, NO_MEN, ONE_OFF, SPECIAL_SUBJS,
};

use super::{ends_ci, ends_word_ci, is_vowel, low_at_end, starts_ci, strcasecpy};
use crate::capitalize_first;

/// C: objnam.c makeplural. "arrow" to "arrows", "pair of boots" as it is.
pub fn makeplural(oldstr: &str) -> String {
    let oldstr = oldstr.trim_start_matches(' ');
    if oldstr.is_empty() {
        // not modelled: impossible("plural of null?"), a debug line
        return "s".into();
    }
    if let Some(they) = plural_pronoun(oldstr) {
        return in_case_of(oldstr, they);
    }
    // "pair of" stays: "3 pair of boots"
    if starts_ci(oldstr, "pair of ") {
        return oldstr.into();
    }
    let (head, excess) = split_compound(oldstr);
    let mut s = String::from(head.trim_end_matches(' '));
    pluralize(&mut s);
    s + excess
}

/// C: objnam.c makesingular. For a text the user typed; a word it does not know as
/// a plural stays.
pub fn makesingular(oldstr: &str) -> String {
    let oldstr = oldstr.trim_start_matches(' ');
    if oldstr.is_empty() {
        // not modelled: impossible("singular of null?"), a debug line
        return String::new();
    }
    if let Some(it) = singular_pronoun(oldstr) {
        return in_case_of(oldstr, it);
    }
    let (head, excess) = split_compound(oldstr);
    let mut s = String::from(head);
    if !singplur_lookup(&mut s, false, SPECIAL_SUBJS) {
        if low_at_end(&s, 1) == b's' {
            drop_s(&mut s);
        } else {
            singularize_without_s(&mut s);
        }
    }
    s + excess
}

/// C `genders[0..=2]` to `genders[3]` (role.c:688): "he" to "they". "her" is both
/// `him` and `his` and "it" both `he` and `him`; the first wins.
fn plural_pronoun(s: &str) -> Option<&'static str> {
    match s.to_ascii_lowercase().as_str() {
        "he" | "she" | "it" => Some("they"),
        "him" | "her" => Some("them"),
        "his" | "its" => Some("their"),
        _ => None,
    }
}

/// C `genders[3]` to `genders[2]` (role.c:688): "they" to "it".
fn singular_pronoun(s: &str) -> Option<&'static str> {
    match s.to_ascii_lowercase().as_str() {
        "they" | "them" => Some("it"),
        "their" => Some("its"),
        _ => None,
    }
}

/// The pronoun `new`, capitalized if `old` is.
fn in_case_of(old: &str, new: &str) -> String {
    if old.starts_with(|c: char| c.is_ascii_uppercase()) {
        capitalize_first(new)
    } else {
        new.into()
    }
}

/// `s` cut before its first compound.
fn split_compound(s: &str) -> (&str, &str) {
    s.split_at(singplur_compound(s).unwrap_or(s.len()))
}

/// C: objnam.c singplur_compound: where the first compound of `s` starts ("lump of
/// royal jelly", "lurker above").
fn singplur_compound(s: &str) -> Option<usize> {
    s.match_indices([' ', '-'])
        .map(|(i, _)| i)
        .find(|&i| COMPOUNDS.iter().any(|c| starts_ci(&s[i..], c)))
}

/// C: objnam.c singplur_lookup: the words both directions share. True if `s` is
/// done, changed or not.
fn singplur_lookup(s: &mut String, to_plural: bool, alt_as_is: &[&str]) -> bool {
    let len = s.len();
    if AS_IS.iter().chain(alt_as_is).any(|w| ends_ci(s, w)) {
        return true;
    }
    // "aircraft", "hovercraft"
    if len > 5 && ends_ci(s, "craft") {
        return true;
    }
    // not the "lice" and "goose" of one_off[]
    if s.eq_ignore_ascii_case("slice") || s.eq_ignore_ascii_case("mongoose") {
        if to_plural {
            strcasecpy(s, len, "s");
        }
        return true;
    }
    // "foxes", but "muskoxen"
    if to_plural && len > 2 && ends_ci(s, "ox") && !ends_ci(s, "muskox") {
        strcasecpy(s, len, "es");
        return true;
    }
    if ends_ci(s, if to_plural { "man" } else { "men" }) && badman(s, to_plural) {
        if to_plural {
            strcasecpy(s, len, "s");
        }
        return true;
    }
    for &(sing, plur) in ONE_OFF {
        let (same, other) = if to_plural {
            (plur, sing)
        } else {
            (sing, plur)
        };
        if ends_ci(s, same) {
            return true;
        }
        if ends_ci(s, other) {
            strcasecpy(s, len - other.len(), same);
            return true;
        }
    }
    false
}

/// C `makeplural` (objnam.c:2898-3016) on the head `s`.
fn pluralize(s: &mut String) {
    // C `letter` (hacklib.c:69) takes '@' too
    let letter = |c: u8| c == b'@' || c.is_ascii_lowercase();
    if s.len() == 1 || !letter(low_at_end(s, 1)) {
        s.push_str("'s");
        return;
    }
    if singplur_lookup(s, true, ALREADY_PLURAL) || ends_word_ci(s, "ya") {
        return;
    }
    if !plural_of_ending(s) {
        plural_by_last_letter(s);
    }
}

/// The endings of C `makeplural` with a plural of their own, "man" to "index"
/// (objnam.c:2922-2998). True if one fits.
fn plural_of_ending(s: &mut String) -> bool {
    let len = s.len();
    let ends = |w: &str| ends_ci(s, w);
    let before = low_at_end(s, 2);
    // how many letters go, and what comes instead
    let (cut, new) = if ends("man") && !badman(s, true) {
        (2, "en")
    } else if ends("f") && !ends("erf") && (b"lr".contains(&before) || is_vowel(before)) {
        (1, "ves")
    } else if ends("ium") {
        (3, "ia")
    } else if ["alga", "hypha", "larva", "amoeba", "vertebra"]
        .iter()
        .any(|w| ends(w))
    {
        (0, "e")
    } else if len > 3 && ends("us") && !ends("lotus") && !ends("wumpus") {
        (2, "i")
    } else if ends("sis") {
        (2, "es")
    } else if ends("eau") && !ends("bureau") {
        (0, "x")
    } else if ends("matzoh") || ends("matzah") {
        (2, "ot")
    } else if ends("matzo") || ends("matza") {
        (1, "ot")
    } else if len >= 5 && (ends("dex") || ends("dix") || ends("tex")) && !ends("index") {
        (2, "ices")
    } else {
        return false;
    };
    strcasecpy(s, len - cut, new);
    true
}

/// The regular plurals of C `makeplural` (objnam.c:3000-3016).
fn plural_by_last_letter(s: &mut String) {
    let len = s.len();
    let (last, before) = (low_at_end(s, 1), low_at_end(s, 2));
    let hiss = b"zxs".contains(&last)
        || (last == b'h' && (before == b's' || (before == b'c' && !ch_ksound(s))));
    if hiss || (len >= 4 && ends_ci(s, "ato")) || ends_ci(s, "dingo") {
        strcasecpy(s, len, "es");
    } else if last == b'y' && !is_vowel(before) {
        strcasecpy(s, len - 1, "ies");
    } else {
        strcasecpy(s, len, "s");
    }
}

/// C `makesingular` (objnam.c:3080-3133) on a head in 's'.
fn drop_s(s: &mut String) {
    let len = s.len();
    let ends = |w: &str| ends_ci(s, w);
    let before_ves = low_at_end(s, 4);
    // how many letters go, and what comes instead
    let (cut, new) = if ends("ies") {
        // "harpies" and "progenies" are not "pies" and "genies"
        let keeps_ie = ends("cookies")
            || ends_word_ci(s, "pies")
            || ends_word_ci(s, "genies")
            || ends("mbies")
            || ends("yries");
        if keeps_ie {
            (1, "")
        } else {
            (3, "y")
        }
    } else if ends("ves") && (b"lr".contains(&before_ves) || is_vowel(before_ves)) {
        if ends("cloves") || ends("nerves") {
            (1, "")
        } else {
            (3, "f")
        }
    } else if ES_ENDINGS.iter().any(|w| ends(w)) {
        (2, "")
    } else if ends("us") && !ends("tengus") && !ends("hezrous")
        || ends("ss")
        || ends_word_ci(s, "lens")
    {
        return;
    } else {
        (1, "")
    };
    strcasecpy(s, len - cut, new);
}

/// The endings that lose "es", not "s" (C `makesingular`, objnam.c:3108-3117).
const ES_ENDINGS: [&str; 10] = [
    "eses", "oxes", "nxes", "ches", "uses", "shes", "sses", "atoes", "dingoes", "Aleaxes",
];

/// C `makesingular` (objnam.c:3135-3154) on a head not in 's'.
fn singularize_without_s(s: &mut String) {
    let len = s.len();
    if ends_ci(s, "men") && !badman(s, false) {
        strcasecpy(s, len - 2, "an");
    } else if ["matzot", "ae", "eaux"].iter().any(|w| ends_ci(s, w)) {
        s.truncate(len - 1);
    } else if ends_ci(s, "elia") || ends_ci(s, "eria") {
        // "baluchitheria"
        strcasecpy(s, len - 1, "um");
    }
}

/// C: objnam.c ch_ksound: whether the "ch" `s` ends in sounds as "k" ("stomach").
fn ch_ksound(s: &str) -> bool {
    s.len() >= 4 && CH_K.iter().any(|w| ends_ci(s, w))
}

/// C: objnam.c badman: whether `s`, in "man" (to the plural) or "men", is a word
/// whose other number is not in "men" or "man" ("shaman", "specimen").
fn badman(s: &str, to_plural: bool) -> bool {
    let prefixes = if to_plural { NO_MEN } else { NO_MAN };
    s.len() >= 4
        && s.is_char_boundary(s.len() - 3)
        && prefixes.iter().any(|w| ends_word_ci(&s[..s.len() - 3], w))
}

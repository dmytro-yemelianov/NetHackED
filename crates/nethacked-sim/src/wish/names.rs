//! The names a wish accepts: of objects (objnam.c `wishymatch`), of monsters
//! (mondata.c `name_to_monplus`) and of a tin's contents (eat.c).

use nethacked_data::object_tables::{GenderHint, ALT_NAMES};
use nethacked_data::role_tables::ROLE_STATS;
use nethacked_data::{MonGender, MonsterSpeciesId, PMNAMES};
use nethacked_i18n::grammar::makesingular;
use nethacked_types::generated::grammar::TINTXTS;

use super::text::{ends_ci, eq_ci, fuzzymatch, starts_ci, strstri, strsubsti};

/// C `fuzzymatch(u_str, o_str, " -", TRUE)`.
fn same(u_str: &[u8], o_str: &[u8]) -> bool {
    fuzzymatch(u_str, o_str, b" -")
}

/// "foo of bar" as "bar foo"; `None` without an " of ".
fn inverted(s: &[u8]) -> Option<Vec<u8>> {
    let of = strstri(s, " of ")?;
    Some([&s[of + 4..], b" ", &s[..of]].concat())
}

/// C `wishymatch(u_str, o_str, retry_inverted)`: whether the player's `u_str`
/// means the object name `o_str`, whatever the case, the spaces and the
/// hyphens; with `retry_inverted`, "speed boots" means "boots of speed".
// C: objnam.c wishymatch
pub(super) fn wishymatch(u_str: &[u8], o_str: &str, retry_inverted: bool) -> bool {
    let o = o_str.as_bytes();
    if same(u_str, o) {
        return true;
    }
    if retry_inverted {
        let matches = match (inverted(u_str), inverted(o)) {
            (Some(u), None) => same(&u, o),
            (None, Some(o)) => same(u_str, &o),
            _ => false,
        };
        if matches {
            return true;
        }
    }
    other_spelling(u_str, o_str)
}

/// The special cases of C `wishymatch`. The first one `o_str` is of decides,
/// so a "dwarvish iron helm" is no "dwarvish iron helmet".
// C: objnam.c wishymatch
fn other_spelling(u_str: &[u8], o_str: &str) -> bool {
    let o = o_str.as_bytes();
    let has = |o_word: &str| strstri(o, o_word).is_some();
    let asks = |u_word: &str| strstri(u_str, u_word).is_some();
    if let Some(o) = o_str.strip_prefix("dwarvish ") {
        starts_ci(u_str, "dwarven ") && same(&u_str[8..], o.as_bytes())
    } else if let Some(o) = o_str.strip_prefix("elven ") {
        (starts_ci(u_str, "elvish ") && same(&u_str[7..], o.as_bytes()))
            || (starts_ci(u_str, "elfin ") && same(&u_str[6..], o.as_bytes()))
    } else if has("helm") && asks("helmet") {
        // C replaces only a lower-case "helmet" and calls itself without end
        // for "Helmet"; here the word goes in any case
        wishymatch(&strsubsti(u_str, "helmet", "helm"), o_str, true)
    } else if has("gauntlets") && asks("gloves") {
        wishymatch(&strsubsti(u_str, "gloves", "gauntlets"), o_str, true)
    } else if o_str.starts_with("detect ") {
        ends_at_first(u_str, " detection").is_some_and(|what| {
            // "monster detection" is "detect monsters"
            let s: &[u8] = if eq_ci(what, "monster") { b"s" } else { b"" };
            same(&[b"detect ", what, s].concat(), o)
        })
    } else if has(" detection") {
        starts_ci(u_str, "detect ") && {
            let what = String::from_utf8_lossy(&u_str[7..]);
            same((makesingular(&what) + " detection").as_bytes(), o)
        }
    } else if has("ability") {
        ends_at_first(u_str, "abilities")
            .is_some_and(|what| same(&[what, b"ability".as_slice()].concat(), o))
    } else {
        o_str == "aluminum" && eq_ci(u_str, "aluminium")
    }
}

/// What stands before the first `word` of `s`, if that ends it.
fn ends_at_first<'a>(s: &'a [u8], word: &str) -> Option<&'a [u8]> {
    let p = strstri(s, word)?;
    (p + word.len() == s.len()).then(|| &s[..p])
}

/// C `name_to_mon(in_str, gender_name_var)`: the species a text starts with.
// C: mondata.c name_to_mon
pub(crate) fn name_to_mon(
    in_str: &[u8],
    gender_name_var: &mut Option<MonGender>,
) -> Option<MonsterSpeciesId> {
    name_to_monplus(in_str, gender_name_var).map(|(species, _)| species)
}

/// C `name_to_monplus(in_str, remainder_p, gender_name_var)`: the species of
/// the longest name `in_str` starts with ("ettin zombie corpse" is no
/// ettin's), and where the rest of the text starts. `gender_name_var` is
/// `None` for C's -1, not specified.
// C: mondata.c name_to_monplus
pub(super) fn name_to_monplus(
    in_str: &[u8],
    gender_name_var: &mut Option<MonGender>,
) -> Option<(MonsterSpeciesId, usize)> {
    let article = ["a ", "an ", "the "]
        .iter()
        .find(|article| in_str.starts_with(article.as_bytes()));
    let skipped = article.map_or(0, |article| article.len());
    let name = singular_of(&in_str[skipped..]);
    for alt in ALT_NAMES {
        let len = alt.name.len();
        if starts_ci(&name, alt.name) && matches!(name.get(len), None | Some(b' ' | b'\'')) {
            *gender_name_var = Some(match alt.gender {
                GenderHint::Male => MonGender::Male,
                GenderHint::Female => MonGender::Female,
                GenderHint::Neutral => MonGender::Neutral,
            });
            return Some((alt.species, skipped + len));
        }
    }
    let Some((species, gender, len)) = longest_name(&name) else {
        // C's FIXME: some titles have a gender, which is not passed on
        return title_to_mon(&name).map(|(species, len)| (species, skipped + len));
    };
    // a neuter name does not change the gender the player asked for
    if gender_name_var.is_none() || gender != MonGender::Neutral {
        *gender_name_var = Some(gender);
    }
    Some((species, skipped + len))
}

/// The plurals C `name_to_monplus` undoes at the end of the text.
// C: mondata.c name_to_monplus
fn singular_of(name: &[u8]) -> Vec<u8> {
    let (kept, ending) = if let Some(p) = strstri(name, "vortices") {
        (p + 4, "ex")
    } else if name.len() > 3 && ends_ci(name, "ies") && !ends_ci(name, "zombies") {
        (name.len() - 3, "y")
    } else if name.len() > 3 && ends_ci(name, "ves") {
        (name.len() - 3, "f")
    } else {
        (name.len(), "")
    };
    [&name[..kept], ending.as_bytes()].concat()
}

/// The species, its name's gender and the name's length, for the longest name
/// of C's `pmnames[]` that `text` starts with; a text that is all name ends
/// the search.
// C: mondata.c name_to_monplus
fn longest_name(text: &[u8]) -> Option<(MonsterSpeciesId, MonGender, usize)> {
    const GENDERS: [MonGender; 3] = [MonGender::Male, MonGender::Female, MonGender::Neutral];
    let mut found: Option<(MonsterSpeciesId, MonGender, usize)> = None;
    for species in MonsterSpeciesId::all() {
        for (name, gender) in PMNAMES[species.index()].iter().zip(GENDERS) {
            let Some(name) = name else { continue };
            let longer = name.len() > found.map_or(0, |(_, _, len)| len);
            if !longer || !starts_ci(text, name) {
                continue;
            }
            let rest = &text[name.len()..];
            if rest.is_empty() {
                return Some((species, gender, name.len()));
            }
            if ends_word(rest) {
                found = Some((species, gender, name.len()));
            }
        }
    }
    found
}

/// Whether a monster's name may end before `rest`: at a space, or with a
/// plural or possessive ending.
// C: mondata.c name_to_monplus
fn ends_word(rest: &[u8]) -> bool {
    let ending = |e: &str| starts_ci(rest, e) && matches!(rest.get(e.len()), None | Some(b' '));
    rest.starts_with(b" ") || ["s", "'", "'s", "es"].iter().any(|e| ending(e))
}

/// C `title_to_mon(str, 0, title_length)`: the role whose rank title `str`
/// starts with, as the monster that stands for it, and the title's length.
// C: botl.c title_to_mon
fn title_to_mon(text: &[u8]) -> Option<(MonsterSpeciesId, usize)> {
    ROLE_STATS.iter().find_map(|role| {
        let mut titles = role.ranks.iter().flat_map(|r| [Some(r.male), r.female]);
        let title = titles.find_map(|title| title.filter(|title| starts_ci(text, title)))?;
        // C roles[].mnum: the species that has the role's name
        let is_role = |name: &str| name.eq_ignore_ascii_case(role.name);
        let mnum = MonsterSpeciesId::all()
            .find(|m| PMNAMES[m.index()].iter().flatten().any(|n| is_role(n)))?;
        Some((mnum, title.len()))
    })
}

/// C `tin_variety_txt(s, tinvariety)`: the way of cooking `s` starts with, as
/// an index of `tintxts[]`, and how much of `s` it takes.
// C: eat.c tin_variety_txt
pub(super) fn tin_variety_txt(s: &[u8]) -> (usize, Option<i8>) {
    let ways = &TINTXTS[..TINTXTS.len() - 1];
    let way = ways
        .iter()
        .position(|t| starts_ci(s, t.txt) && s.get(t.txt.len()) == Some(&b' '));
    way.map_or((0, None), |k| (ways[k].txt.len() + 1, Some(k as i8)))
}

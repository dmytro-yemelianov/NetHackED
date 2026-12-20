//! The killer names of C end.c `done_in_by` that card Q2 ported: an
//! invisible, a hallucinogen-distorted and a named monster, in Ukrainian.

use nethacked_types::Locale;

use crate::Messages;

/// `name` without `prefix`, and whether it had it.
fn strip<'a>(name: &'a str, prefix: &str) -> (bool, &'a str) {
    name.strip_prefix(prefix)
        .map_or((false, name), |rest| (true, rest))
}

/// A killer name with `done_in_by`'s "invisible ", "hallucinogen-distorted "
/// or " called <name>" in Ukrainian; `None` for a name without them.
pub(crate) fn named_killer_uk(name: &str) -> Option<String> {
    let (the, rest) = strip(name, "the ");
    let (invisible, rest) = strip(rest, "invisible ");
    let (distorted, rest) = strip(rest, "hallucinogen-distorted ");
    let (rest, given) = rest
        .split_once(" called ")
        .map_or((rest, None), |(r, g)| (r, Some(g)));
    if !invisible && !distorted && given.is_none() {
        return None;
    }
    let inner = if the {
        format!("the {rest}")
    } else {
        rest.to_string()
    };
    let mut uk = Messages::killer_name(&inner, Locale::Uk);
    if let Some(given) = given {
        uk = format!("{uk} на ім'я {given}");
    }
    if distorted {
        uk = format!("{uk} у галюцинації");
    }
    if invisible {
        uk = format!("невидимка {uk}");
    }
    Some(uk)
}

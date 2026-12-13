//! A monster's name (C do_name.c `x_monnam` and its wrappers) over the facts of a
//! [`MonsterView`]. Lane `sight` (N1) fills it; X1 wrote the seams, with today's
//! behaviour. The old `mon_nam` at the root of the crate stays until N1 removes it.

use nethacked_types::Locale;

use crate::{capitalize_first, tn, unseen_monster};

/// What the renderers need to know of a monster. The sim builds it
/// (`SimulationWorld::monster_view`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonsterView {
    /// The species' name as the ruleset spells it.
    pub name: String,
    /// The species takes "the" (it is not unique).
    pub article: bool,
    /// The hero sees or senses it (C `canspotmon`).
    pub spotted: bool,
    /// It is tame.
    pub tame: bool,
    /// The name the hero gave it (C `MGIVENNAME`).
    pub given_name: Option<String>,
}

/// C `mon_nam(mon)`: "the jackal", or "it" for a monster the hero cannot spot.
/// Stub (N1): today's name.
// C: do_name.c mon_nam
pub fn mon_nam(view: &MonsterView, locale: Locale) -> String {
    if !view.spotted {
        return unseen_monster(locale).to_string();
    }
    crate::mon_nam(&view.name, view.article, locale)
}

/// C `Monnam(mon)`: [`mon_nam`], capitalised. Stub (N1).
// C: do_name.c Monnam
pub fn monnam_cap(view: &MonsterView, locale: Locale) -> String {
    capitalize_first(&mon_nam(view, locale))
}

/// C `monnam(mon)`: the name with the article of its kind. Stub (N1): as
/// [`mon_nam`].
// C: do_name.c monnam
pub fn monnam(view: &MonsterView, locale: Locale) -> String {
    mon_nam(view, locale)
}

/// C `a_monnam(mon)`: "a jackal". Stub (N1): "a" or "an" before the name in
/// English.
// C: do_name.c a_monnam
pub fn a_monnam(view: &MonsterView, locale: Locale) -> String {
    if !view.spotted || locale != Locale::En {
        return mon_nam(view, locale);
    }
    let n = tn(&view.name, locale);
    let an = n.starts_with(['a', 'e', 'i', 'o', 'u']);
    format!("{} {n}", if an { "an" } else { "a" })
}

/// C `y_monnam(mon)`: "your jackal" for a tame monster, else [`mon_nam`].
/// Stub (N1).
// C: do_name.c y_monnam
pub fn y_monnam(view: &MonsterView, locale: Locale) -> String {
    if !view.spotted || !view.tame {
        return mon_nam(view, locale);
    }
    let n = tn(&view.name, locale);
    match locale {
        Locale::En => format!("your {n}"),
        Locale::Uk => n,
    }
}

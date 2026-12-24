//! The time a spellbook takes to study.

/// The turns of study for a book of a spell of `level` whose type has `delay`
/// (`oc_delay`); none for a level that C has no case for.
// C: spell.c study_book
pub fn study_turns(level: u32, delay: u32) -> Option<u32> {
    let factor = match level {
        1 | 2 => 1,
        3 | 4 => level - 1,
        5 | 6 => level,
        7 => 8,
        _ => return None,
    };
    Some(factor * delay)
}

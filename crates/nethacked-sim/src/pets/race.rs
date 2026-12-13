//! Whether two species are of one race (P1; C mondata.c `same_race`).

use nethacked_data::mondata::*;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::MonsterSpeciesId as M;

use crate::mkobj::species::{big_to_little, little_to_big};

/// C `same_race(pm1, pm2)`: the two are of one race, by the predicates of the
/// hero's races, then by class, and for one class by the table of growth.
// C: mondata.c same_race
pub(crate) fn same_race(pm1: &MonsterDef, pm2: &MonsterDef) -> bool {
    let (let1, let2) = (pm1.glyph, pm2.glyph);
    if std::ptr::eq(pm1, pm2) || (pm1.id.is_some() && pm1.id == pm2.id) {
        return true; // exact match
    }
    // player races have their own predicates; other creatures are less precise
    let kinds: [fn(&MonsterDef) -> bool; 8] = [
        is_human,
        is_elf,
        is_dwarf,
        is_gnome,
        is_orc,
        is_giant,
        is_golem,
        is_mind_flayer,
    ];
    if let Some(kind) = kinds.iter().find(|k| k(pm1)) {
        return kind(pm2);
    }
    if let Some(same) = same_class(pm1, pm2) {
        return same;
    }
    // other critters get steadily messier
    if is_rider(pm1) {
        return is_rider(pm2);
    }
    if is_minion(pm1) {
        return is_minion(pm2);
    }
    // tengu don't match imps (the first test took two tengu)
    if pm1.id == Some(M::TENGU) || pm2.id == Some(M::TENGU) {
        return false;
    }
    if let1 == 'i' {
        return let2 == 'i'; // S_IMP
    } else if let2 == 'i' {
        return false; // minor demons (imps) don't match major demons
    }
    if is_demon(pm1) {
        return is_demon(pm2);
    }
    if let Some(same) = same_undead(pm1, pm2) {
        return same;
    }
    if let1 == let2 && relatives(pm1, pm2) {
        return true;
    }
    // not caught by the little and big ones
    let gargoyle = |p: &MonsterDef| matches!(p.id, Some(M::GARGOYLE | M::WINGED_GARGOYLE));
    if gargoyle(pm1) {
        return gargoyle(pm2);
    }
    let bee = |p: &MonsterDef| matches!(p.id, Some(M::KILLER_BEE | M::QUEEN_BEE));
    if bee(pm1) {
        return bee(pm2);
    }
    // handles the tail
    is_longworm(pm1) && is_longworm(pm2)
}

/// The kobolds, ogres, nymphs, centaurs, unicorns, dragons and nagas, each
/// among their own; `None` for the others.
// C: mondata.c same_race
fn same_class(pm1: &MonsterDef, pm2: &MonsterDef) -> Option<bool> {
    // S_KOBOLD
    let kobold =
        |p: &MonsterDef| p.glyph == 'k' || matches!(p.id, Some(M::KOBOLD_ZOMBIE | M::KOBOLD_MUMMY));
    if kobold(pm1) {
        return Some(kobold(pm2));
    }
    // S_OGRE, S_NYMPH, S_CENTAUR
    if matches!(pm1.glyph, 'O' | 'n' | 'C') {
        return Some(pm2.glyph == pm1.glyph);
    }
    if is_unicorn(pm1) {
        return Some(is_unicorn(pm2));
    }
    // S_DRAGON, S_NAGA
    if matches!(pm1.glyph, 'D' | 'N') {
        return Some(pm2.glyph == pm1.glyph);
    }
    None
}

/// The undead, each kind among its own; one undead and one living are not of
/// a race. `None` when neither is undead, or an undead of no kind.
// C: mondata.c same_race
fn same_undead(pm1: &MonsterDef, pm2: &MonsterDef) -> Option<bool> {
    if is_undead(pm1) {
        // S_ZOMBIE, S_MUMMY, S_VAMPIRE, S_LICH, S_WRAITH, S_GHOST
        return "ZMVLW "
            .contains(pm1.glyph)
            .then_some(pm2.glyph == pm1.glyph);
    }
    is_undead(pm2).then_some(false)
}

/// Monsters that grow into more mature forms: `pm2` is one of the smaller
/// forms of `pm1`, or one of the larger.
// C: mondata.c same_race
fn relatives(pm1: &MonsterDef, pm2: &MonsterDef) -> bool {
    let (Some(m1), Some(m2)) = (pm1.id, pm2.id) else {
        return false;
    };
    let walk = |step: fn(M) -> M| {
        let (mut prv, mut nxt) = (m1, step(m1));
        while nxt != prv {
            if nxt == m2 {
                return true;
            }
            (prv, nxt) = (nxt, step(nxt));
        }
        false
    };
    walk(big_to_little) || walk(little_to_big)
}

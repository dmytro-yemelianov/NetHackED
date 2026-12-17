//! A cursed or greased missile that leaves the hand wrong (dothrow.c
//! `throwit`, its first lines).

use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_sim::{ActionAst, Buc, Direction};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The lines of 100 throws of one `kind` after another.
fn thrown(kind: K, buc: Buc, greased: bool, launcher: Option<K>) -> Vec<String> {
    let mut w = hero();
    if let Some(launcher) = launcher {
        let uwep = carry_spe(&mut w, launcher, Buc::Uncursed, 0);
        w.setworn(Some(uwep), WornMask::W_WEP);
    }
    let mut lines = Vec::new();
    for _ in 0..100 {
        let missile = carry_spe(&mut w, kind, buc, 0);
        w.arena.items[missile].obj.greased = greased;
        let throw = ActionAst::Throw {
            item: index(&w, missile),
            count: Some(1),
            shotlimit: None,
            dir: Some(Direction::East),
        };
        lines.extend(act(&mut w, throw));
    }
    lines
}

fn count(lines: &[String], what: &str) -> usize {
    lines.iter().filter(|l| l.contains(what)).count()
}

// C: dothrow.c:1526-1538: only what is greased or meant to be thrown slips
#[test]
fn grease_makes_anything_slip() {
    let slips = " slips as you throw it!";
    let greased = count(&thrown(K::APPLE, Buc::Uncursed, true, None), slips);
    assert!((5..30).contains(&greased), "one in seven: {greased}");
    assert_eq!(count(&thrown(K::APPLE, Buc::Cursed, false, None), slips), 0);
    assert_eq!(
        count(&thrown(K::DAGGER, Buc::Uncursed, false, None), slips),
        0
    );
    let cursed = count(&thrown(K::DAGGER, Buc::Cursed, false, None), slips);
    assert!((5..30).contains(&cursed), "one in seven: {cursed}");
}

// C: dothrow.c:1529 ammo_and_launcher
#[test]
fn a_greased_arrow_misfires_from_its_bow() {
    let lines = thrown(K::ARROW, Buc::Uncursed, true, Some(K::BOW));
    assert!(count(&lines, " misfires!") > 0, "{lines:?}");
    assert_eq!(count(&lines, "as you throw it"), 0);
}

//! M5b S8: the Ukrainian lines of destruction and erosion take their verbs and
//! count words from the i18n layer (zap.c maybe_destroy_item, trap.c erode_obj
//! and grease_protect).

use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_sim::mhitm_ad::MhitmData;
use nethacked_types::{Attack, AttackType, DamageType, Locale};

use crate::elements_tests::{carry, draw, lines, naked};

fn has_latin(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_alphabetic())
}

/// Fire on three potions in Ukrainian: no English count word or verb is left.
#[test]
fn the_destroyed_potions_line_is_ukrainian() {
    let mut w = naked();
    w.set_locale(Locale::Uk);
    let potions = carry(&mut w, K::POT_FRUIT_JUICE, 3);
    // as `fire_burns_scrolls_and_boils_potions_as_c_counts`: one of the three goes
    let mut tape = vec![draw("rn2", &[5], 4), draw("rnd", &[6], 5)];
    tape.extend([0, 1, 1].map(|r| draw("rn2", &[3], r)));
    tape.push(draw("rn2", &[2], 1));
    w.attach_tape(tape);
    let mut events = Vec::new();
    let pid = w.player_id;
    w.destroy_items(pid, DamageType::Fire, 10, &mut events);
    assert_eq!(w.arena.items[potions].quantity, 2);
    let said = lines(&events);
    let line = said
        .iter()
        .find(|l| l.contains("закипає"))
        .expect("{said:?}");
    assert!(line.contains(": один із них закипає й вибухає!"), "{line}");
    assert!(!line.contains("One of") && !line.contains("boil"), "{line}");
}

/// Grease on armor in Ukrainian: the line starts with a capital and has no English.
#[test]
fn the_grease_line_is_ukrainian() {
    let mut w = naked();
    w.set_locale(Locale::Uk);
    let mail = carry(&mut w, K::PLATE_MAIL, 1);
    w.arena.items[mail].obj.greased = true;
    w.setworn(Some(mail), WornMask::W_ARM);
    let (pid, here) = (w.player_id, w.hero_coord());
    let rustie = w.spawn_monster_by_name("rust monster", here).unwrap();
    let touch = Attack {
        at: AttackType::Touch,
        ad: DamageType::Rust,
        n: 0,
        d: 0,
    };
    w.attach_tape(vec![draw("rn2", &[5], 1), draw("rn2", &[2], 1)]);
    let (mut mhm, mut events) = (MhitmData::default(), Vec::new());
    w.mhitm_adtyping(rustie, &touch, pid, &mut mhm, &mut events);
    let said = lines(&events);
    let line = said
        .iter()
        .find(|l| l.contains("мастила"))
        .expect("{said:?}");
    assert!(line.starts_with("Ваш ") && line.ends_with(" захищає шар мастила!"));
    assert!(!line.contains(" are "), "{line}");
}

/// A cloak that does not rust: the Ukrainian line names the cause in Ukrainian
/// and starts with a capital.
#[test]
fn the_not_affected_line_is_ukrainian() {
    let mut w = naked();
    w.set_locale(Locale::Uk);
    let cloak = carry(&mut w, K::CLOAK_OF_PROTECTION, 1);
    w.setworn(Some(cloak), WornMask::W_ARMC);
    let (pid, here) = (w.player_id, w.hero_coord());
    let rustie = w.spawn_monster_by_name("rust monster", here).unwrap();
    let touch = Attack {
        at: AttackType::Touch,
        ad: DamageType::Rust,
        n: 0,
        d: 0,
    };
    w.attach_tape(vec![draw("rn2", &[5], 1)]);
    let (mut mhm, mut events) = (MhitmData::default(), Vec::new());
    w.mhitm_adtyping(rustie, &touch, pid, &mut mhm, &mut events);
    let said = lines(&events);
    let line = said
        .iter()
        .find(|l| l.contains("не зазнає"))
        .expect("{said:?}");
    assert!(
        line.starts_with("Ваш ") && line.ends_with(" від окиснення."),
        "{line}"
    );
    assert!(!has_latin(line.split(" ").next_back().unwrap()));
}

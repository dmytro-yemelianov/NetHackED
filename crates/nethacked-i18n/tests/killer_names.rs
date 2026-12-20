//! The killer names the sim builds around a name read in Ukrainian.

use nethacked_i18n::{Locale, Messages};

fn uk(name: &str) -> String {
    Messages::killer_name(name, Locale::Uk)
}

#[test]
fn fixed_killers_of_m4_have_a_ukrainian_row() {
    for name in [
        "falling object",
        "colliding with the ceiling",
        "contact-poisoned spellbook",
        "exploding rune",
        "intelligence drain",
        "boomerang",
        "strangulation",
        "elementary physics",
        "blast of lightning",
        "blast of sleep gas",
        "blast of poison gas",
        "blast of disintegration",
    ] {
        assert_ne!(uk(name), name, "no Ukrainian killer name for '{name}'");
    }
}

#[test]
fn killers_with_a_name_inside_are_said_in_ukrainian() {
    assert_eq!(
        uk("throwing a cockatrice corpse bare-handed"),
        "кидання голими руками: труп (кокатрис)"
    );
    assert_eq!(
        uk("wielding a cockatrice corpse bare-handed"),
        "тримання голими руками: труп (кокатрис)"
    );
    assert_eq!(
        uk("touching a cockatrice corpse bare-handed"),
        "дотик голими руками: труп (кокатрис)"
    );
    // F160: eat.c:670 eat_brains, NO_KILLER_PREFIX
    assert_eq!(
        uk("unwisely ate the brain of Death"),
        "необачно з'їдений мозок: Смерть"
    );
    assert_eq!(
        uk("tripping over a cockatrice corpse"),
        "спіткнення об труп (кокатрис)"
    );
    assert_eq!(
        uk("removing gloves while wielding a cockatrice corpse"),
        "зняття: gloves; під час тримання: труп (кокатрис)"
    );
    assert!(
        uk("resistance timing out while wielding a cockatrice corpse")
            .starts_with("закінчення опірності; під час тримання")
    );
    assert_eq!(uk("The jackal's bite"), "шакал (укус)");
}

#[test]
fn a_name_the_tables_lack_stays_as_it_is() {
    assert_eq!(uk("the Wizard of Yendor"), "the Wizard of Yendor");
}

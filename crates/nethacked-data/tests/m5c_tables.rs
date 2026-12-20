//! M5c's tables (X0): the first and last entry of each, against C (read with `sed -n` on the line).

use nethacked_data::shop_tables::*;

fn ends(t: &[&str]) -> (String, String) {
    (t[0].to_string(), t[t.len() - 1].to_string())
}

fn check(t: &[&str], n: usize, first: &str, last: &str) {
    assert_eq!(t.len(), n);
    assert_eq!(ends(t), (first.to_string(), last.to_string()));
}

#[test]
fn shopkeeper_names() {
    // shknam.c:32 .. :181; the `#ifdef` names of other ports are not in.
    check(SHKLIQUORS, 30, "Njezjin", "Zum Loch");
    check(SHKBOOKS, 26, "Skibbereen", "Kesh");
    check(SHKARMORS, 30, "Demirci", "Nallihan");
    assert_eq!(
        (SHKWANDS[0], SHKWANDS[SHKWANDS.len() - 1]),
        ("Yr Wyddgrug", "Dunvegan")
    );
    assert_eq!(SHKRINGS[0], "Feyfer");
    assert_eq!(SHKRINGS[SHKRINGS.len() - 1], "Fauske");
    assert_eq!(SHKFOODS[0], "Djasinga");
    assert_eq!(SHKFOODS[SHKFOODS.len() - 1], "Samoe");
    assert_eq!(SHKWEAPONS[0], "Voulgezac");
    assert_eq!(SHKWEAPONS[SHKWEAPONS.len() - 1], "Labouheyre");
    assert_eq!(SHKTOOLS[0], "Ymla");
    assert_eq!(SHKTOOLS[SHKTOOLS.len() - 1], "Telloc Cyaj");
    assert!(SHKTOOLS.contains(&"-Zlaw"), "a prefix character stays");
    assert!(
        !SHKTOOLS.contains(&"Nivram"),
        "a name under `#ifdef TOS` is not C's here"
    );
    check(SHKLIGHT, 32, "Zarnesti", "Sliven");
    assert_eq!(
        (SHKGENERAL[0], SHKGENERAL[SHKGENERAL.len() - 1]),
        ("Hebiwerie", "Holmavik")
    );
    assert_eq!(
        (SHKHEALTHFOODS[0], SHKHEALTHFOODS[SHKHEALTHFOODS.len() - 1]),
        ("Ga'er", "=Zora")
    );
}

#[test]
fn sound_texts() {
    check(
        THRONE_MSG,
        4,
        "the tones of courtly conversation.",
        "Queen Beruthiel's cats!",
    );
    assert_eq!(THRONE_MSG[2], "Someone shouts \"Off with %s head!\"");
    check(
        ZOO_MSG,
        3,
        "a sound reminiscent of an elephant stepping on a peanut.",
        "Doctor Dolittle!",
    );
    check(
        TEMPLE_MSG,
        4,
        "*someone praising %s.",
        "*a strident plea for donations.",
    );
    check(ORA_MSG, 5, "a strange wind.", "a loud ZOT!");
    check(FOUNTAIN_MSG, 4, "bubbling water.", "a soda fountain!");
    check(SINK_MSG, 3, "a slow drip.", "dishes being washed!");
    check(SWAMP_MSG, 3, "hear mosquitoes!", "hear Donald Duck!");
    check(BARRACKS_MSG, 4, "blades being honed.", "General MacArthur!");
    check(
        SHOP_MSG,
        3,
        "someone cursing shoplifters.",
        "Neiman and Marcus arguing!",
    );
    check(H_SOUNDS, 30 + 5, "beep", "warble");
    check(
        VAMPMSG,
        2,
        "I vant to suck your %s!",
        "I vill come after %s without regret!",
    );
    check(LAUGH_MSG, 4, "giggles.", "laughs.");
    check(
        ARREST_MSG,
        3,
        "Anything you say can be used against you.",
        "Stop in the name of the Law!",
    );
    check(
        WALLTALK,
        8,
        "gripes about its job.",
        "doesn't seem to be interested.",
    );
    check(
        CRANKY_MSG,
        3,
        "Thou wouldst have words, eh?  I'll give thee a word or two!",
        "Pilgrim, I would speak no longer with thee.",
    );
}

#[test]
fn shtypes_stay_by_index() {
    assert_eq!(SHTYPES.len(), 12);
}

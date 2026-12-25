//! The article and the verb of an object in the lines of wielding and
//! throwing: "The dagger", but "Mjollnir" and "The Staff of Aesculapius"
//! (C `objnam.c` `The`, `Tobjnam`, `Yobjnam2`; `zap.c` `hit`).
use nethacked_i18n::objnam::{ObjView, Whose};
use nethacked_i18n::{Hearing, Messages};
use nethacked_types::Locale::{En, Uk};

/// An artifact the hero knows wholly, called by its name.
fn artifact(name: &str) -> ObjView {
    ObjView {
        artifact: true,
        oname: Some(name.into()),
        ..ObjView::plain("long sword", 1)
    }
}

const CARRIED: Whose = Whose {
    carried: true,
    quest_artifact: false,
    overworld_eyes: false,
};
const FLYING: Whose = Whose {
    carried: false,
    ..CARRIED
};

#[test]
fn a_proper_name_takes_no_article() {
    let mjollnir = &artifact("Mjollnir");
    let dagger = &ObjView::plain("dagger", 1);
    let staff = &artifact("The Staff of Aesculapius");
    // zap.c hit, miss
    let hit = |o| Messages::missile_hits(o, None, "the jackal", ".", En);
    assert_eq!(hit(dagger), "The dagger hits the jackal.");
    assert_eq!(hit(mjollnir), "Mjollnir hits the jackal.");
    assert_eq!(hit(staff), "The Staff of Aesculapius hits the jackal.");
    let miss = Messages::missile_misses(mjollnir, None, "the jackal", En);
    assert_eq!(miss, "Mjollnir misses the jackal.");
    // dothrow.c throwit
    let slips = |o| Messages::throw_slips(o, FLYING, false, En);
    assert_eq!(slips(dagger), "The dagger slips as you throw it!");
    assert_eq!(slips(mjollnir), "Mjollnir slips as you throw it!");
    let back = Messages::missile_returns(mjollnir, FLYING, true, En);
    assert_eq!(back, "Mjollnir returns to your hand!");
    let weak = |o| Messages::little_stamina(o, En);
    let want = "You have so little stamina, Mjollnir drops from your grasp.";
    assert_eq!(weak(mjollnir), want);
    let want = "You have so little stamina, the dagger drops from your grasp.";
    assert_eq!(weak(dagger), want);
}

#[test]
fn your_or_the_by_who_has_it() {
    let sword = &ObjView::plain("long sword", 1);
    let daggers = &ObjView::plain("dagger", 3);
    let excalibur = &artifact("Excalibur");
    // wield.c weldmsg
    let welded = |o| Messages::welded_to_hand(o, CARRIED, false, En);
    assert_eq!(welded(sword), "Your long sword is welded to your hand!");
    assert_eq!(welded(daggers), "Your 3 daggers are welded to your hand!");
    assert_eq!(welded(excalibur), "Excalibur is welded to your hand!");
    // wield.c ready_weapon
    let welds = |o| Messages::welds_itself(o, CARRIED, false, false, En);
    let hand = "to your dominant right hand!";
    assert_eq!(welds(sword), format!("The long sword welds itself {hand}"));
    let want = format!("The 3 daggers weld themselves {hand}");
    assert_eq!(welds(daggers), want);
    assert_eq!(welds(excalibur), format!("Excalibur welds itself {hand}"));
    let left = Messages::welds_itself(sword, CARRIED, false, true, En);
    let want = "The long sword welds itself to your dominant left hand!";
    assert_eq!(left, want);
    // wield.c drop_uswapwep
    let drops = |o, twoweap| Messages::uswapwep_drops(o, CARRIED, true, twoweap, En);
    let want = "Your left hand spasms and drops your 3 daggers!";
    assert_eq!(drops(daggers, true), want);
    let want = "Your left hand spasms and drops Excalibur!";
    assert_eq!(drops(excalibur, true), want);
    let want = "Your 3 daggers evade your grasp and drop from your left hand!";
    assert_eq!(drops(daggers, false), want);
    // zap.c bhit: the rock in flight is nobody's
    let rock = &ObjView::plain("rock", 1);
    let skips = |blind, how| Messages::rock_skips(rock, FLYING, false, blind, how, En);
    assert_eq!(skips(false, Hearing::Plainly), "The rock skips.");
    assert_eq!(skips(true, Hearing::Plainly), "You hear the rock skip.");
    assert_eq!(
        skips(true, Hearing::Dreaming),
        "You dream that you hear the rock skip."
    );
    let over = Messages::rock_passes_over(rock, FLYING, "the eel", En);
    assert_eq!(over, "The rock passes over the eel.");
}

#[test]
fn a_ukrainian_name_takes_no_article_and_no_english_verb() {
    let dagger = &ObjView::plain("dagger", 2);
    let lines = [
        Messages::throw_slips(dagger, FLYING, false, Uk),
        Messages::missile_hits(dagger, None, "шакала", ".", Uk),
        Messages::little_stamina(dagger, Uk),
        Messages::welds_itself(dagger, CARRIED, false, false, Uk),
        Messages::welded_to_hand(dagger, CARRIED, false, Uk),
        Messages::not_suitable_weapon(dagger, CARRIED, true, Uk),
        Messages::resists_held_second(dagger, CARRIED, Uk),
        Messages::uswapwep_drops(dagger, CARRIED, true, false, Uk),
        Messages::rock_skips(dagger, FLYING, true, false, Hearing::Plainly, Uk),
    ];
    for line in lines {
        let english = line.contains(|c: char| c.is_ascii_alphabetic());
        assert!(!english, "{line}");
    }
}

//! The state of C that M7b's cards read: what it starts as and what it says.

use nethacked_data::MonsterSpeciesId as M;
use nethacked_sim::helpless::NoMoveMsg;
use nethacked_sim::mvitals::{G_GENOD, G_NOCORPSE};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};

// C: eat.c cpostfx (ge.eatmbuf)
#[test]
fn the_end_of_mimicking_names_the_race_or_the_form() {
    for (form, orange, line) in [
        (None, false, "You now prefer mimicking a human again."),
        (
            Some(M::NEWT),
            true,
            "You suddenly dread being peeled and mimic a newt again!",
        ),
    ] {
        let mut w = SimulationWorld::new_with_seed(11);
        w.hero.afflictions.transient.helpless = 1;
        w.moveloop.nomovemsg = Some(NoMoveMsg::PreferMimic { form, orange });
        let events = w.step_player_action(ActionAst::Wait);
        let said = |e: &GameEvent| matches!(e, GameEvent::LogMessage { text } if text == line);
        assert!(events.iter().any(said), "{events:?}");
    }
}

// C: read.c do_genocide, insight.c num_genocides
#[test]
fn a_genocide_is_a_flag_of_the_species_and_survives_a_save() {
    let mut w = SimulationWorld::new_with_seed(11);
    assert!(w.genocideless());
    w.genocide(M::NEWT);
    assert_eq!(w.mvflags(M::NEWT), G_GENOD | G_NOCORPSE);
    w.moveloop.glow.warntype_obj = 0x40;
    let saved = serde_json::to_string(&w).unwrap();
    let w: SimulationWorld = serde_json::from_str(&saved).unwrap();
    assert_eq!((w.num_genocides(), w.moveloop.glow.warntype_obj), (1, 0x40));
    assert_eq!(w.genocided_names(), ["newt"]);
}

// C: artifact.c artifact_origin, discover_artifact
#[test]
fn an_artifact_keeps_how_it_came_and_is_discovered_once() {
    use nethacked_types::{ArtiExist, ArtiInfo, ONAME_KNOW_ARTI, ONAME_WISH};
    let mut arti = ArtiExist::default();
    arti.insert("ART_STING");
    assert_eq!(arti.len(), 1);
    arti.origin("ART_STING", ONAME_WISH | ONAME_KNOW_ARTI);
    let wished = ArtiInfo {
        exists: true,
        found: true,
        wish: true,
        ..Default::default()
    };
    arti.insert("ART_STING");
    assert_eq!(arti.info("ART_STING"), wished);
    arti.discover("ART_STING");
    arti.discover("ART_STING");
    assert_eq!(arti.discovered(), ["ART_STING"]);
    arti.remove("ART_STING");
    assert!(!arti.contains("ART_STING"));
}

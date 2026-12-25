//! Card A1 of M7b: what the replayed scenes of `af-*` do not reach of an
//! artifact in her hands: its name by engraving, a wish denied, Stormbringer
//! at a peaceful neighbour, and what no longer blasts her.

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld};
use nethacked_types::Direction;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index, lines};
use walk::{at, spawn};

/// The hero with `kind` in her hand, which took no roll that matters.
fn wielding(kind: K) -> SimulationWorld {
    let mut w = hero();
    let id = carry_spe(&mut w, kind, Buc::Uncursed, 0);
    w.set_uwep(Some(id));
    w
}

// C: uhitm.c attack_checks (override_confirmation), known_hitum
#[test]
fn stormbringer_does_not_spare_a_peaceful_one() {
    for (kind, attacks) in [(K::ART_STORMBRINGER, true), (K::RUNESWORD, false)] {
        let mut w = wielding(kind);
        let mon = spawn(&mut w, M::GNOME, at(11, 5));
        w.arena.actors[mon].is_peaceful = true;
        let said = act(&mut w, ActionAst::Move(Direction::East));
        let bloodthirsty = said.contains(&"Your bloodthirsty blade attacks!".to_string());
        assert_eq!(bloodthirsty, attacks, "{said:?}");
        assert!(w.pending.is_none());
    }
}

// C: do_name.c do_oname, oname; artifact.c restrict_name
#[test]
fn a_name_that_an_artifact_bears_slips_or_makes_it() {
    let named = |kind, name: &str| {
        let mut w = hero();
        let id = carry_spe(&mut w, kind, Buc::Uncursed, 0);
        let item = index(&w, id);
        let said = act(
            &mut w,
            ActionAst::NameItem {
                item,
                name: name.into(),
            },
        );
        let item = &w.arena.items[id];
        (said, item.obj.oname.clone(), item.artifact_id.clone())
    };
    let (_, _, made) = named(K::ELVEN_DAGGER, "sting");
    assert_eq!(made.as_deref(), Some("ART_STING"));
    let (said, name, made) = named(K::WAR_HAMMER, "Mjollnir");
    assert!(said.iter().any(|l| l.contains("slips")), "{said:?}");
    assert_ne!(name.as_deref(), Some("Mjollnir"));
    assert_eq!(made, None);
    // no artifact is made of this type: any name will do
    let (_, name, made) = named(K::DAGGER, "Mjollnir");
    assert_eq!((name.as_deref(), made), (Some("Mjollnir"), None));
}

// C: artifact.c retouch_object, the silver of a weapon in a hand it burns
#[test]
fn silver_burns_a_hand_that_hates_it() {
    let mut w = hero();
    let sabre = carry_spe(&mut w, K::SILVER_SABER, Buc::Uncursed, 0);
    w.plight.ulycn = Some(usize::from(M::WEREWOLF.0));
    let index = index(&w, sabre);
    let hp = w.arena.actors[w.player_id].hp;
    let events: Vec<GameEvent> = w.step_player_action(ActionAst::Wield(index));
    let said = lines(&events);
    assert!(
        said.iter()
            .any(|l| l == "You can't handle your silver saber!"),
        "{said:?}"
    );
    assert_eq!(w.uwep(), None);
    assert!(w.arena.actors[w.player_id].hp < hp);
}

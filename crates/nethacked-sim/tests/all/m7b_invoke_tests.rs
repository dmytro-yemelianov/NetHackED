//! Card A2 of M7b: what the replayed scenes of `iv-*` do not reach of the
//! powers of artifacts, the furies and the player monsters of the endgame.

use nethacked_arena::{ActorSpecies, ItemLocation};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::{ActionAst, Buc, DiscoClass, DiscoLine, SimulationWorld};
use nethacked_types::BranchId;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index, lines};
use walk::{at, spawn};

/// The lines, and whether the turn passed.
fn invoke(w: &mut SimulationWorld, kind: K) -> (Vec<String>, bool) {
    let id = carry_spe(w, kind, Buc::Uncursed, 0);
    let (item, turn) = (index(w, id), w.scheduler.turn);
    let said = act(w, ActionAst::Invoke(item));
    (said, w.scheduler.turn > turn)
}

/// A hero in the air by the power of the Heart of Ahriman.
fn aloft() -> (SimulationWorld, nethacked_arena::ItemId) {
    let mut w = hero();
    w.role_id = Some(nethacked_data::RoleId::Barbarian); // it is made for her
    let heart = carry_spe(&mut w, K::ART_HEART_OF_AHRIMAN, Buc::Uncursed, 0);
    let item = index(&w, heart);
    act(&mut w, ActionAst::Invoke(item));
    assert!(w.levitation());
    (w, heart)
}

// C: invent.c getobj, artifact.c invoke_ok
#[test]
fn an_ordinary_thing_is_silly_to_invoke_and_takes_no_time() {
    let (said, took) = invoke(&mut hero(), K::DAGGER);
    assert_eq!(said, ["That is a silly thing to invoke."]);
    assert!(!took);
}

// C: artifact.c touch_artifact, end.c done
#[test]
fn a_blast_that_kills_her_gives_no_power() {
    let mut w = hero();
    let me = w.player_id;
    w.arena.actors[me].hp = 1;
    let (said, _) = invoke(&mut w, K::ART_HEART_OF_AHRIMAN);
    assert!(said.contains(&"You die...".into()), "{said:?}");
    assert!(!w.levitation());
}

// C: do.c drop, artifact.c finesse_ahriman
#[test]
fn the_heart_leaves_her_and_she_comes_down() {
    let (mut w, heart) = aloft();
    let item = index(&w, heart);
    act(&mut w, ActionAst::Drop(item));
    assert!(!w.levitation());
    let here = w.hero_coord();
    assert!(matches!(w.arena.items[heart].location, ItemLocation::Floor(c) if c == here));
}

// C: do.c dodown
#[test]
fn coming_down_at_will_tires_the_heart() {
    let (mut w, heart) = aloft();
    let before = w.scheduler.turn as i64;
    act(&mut w, ActionAst::Descend);
    assert!(!w.levitation());
    assert_eq!(w.uprop(Prop::Levitation).extrinsic, 0);
    assert!(w.arena.items[heart].obj.age > before);
}

// C: attrib.c uchangealign, makemon.c summon_furies, mon.c adj_erinys
#[test]
fn a_changed_side_brings_every_fury_down_on_the_abuser() {
    let erinyes = |abuse: u32, astral: bool| {
        let mut w = hero();
        if astral {
            w.dungeon.topology.astral_level = w.u_uz();
        }
        w.gods.ualign_abuse = abuse;
        let helm = carry_spe(&mut w, K::HELM_OF_OPPOSITE_ALIGNMENT, Buc::Cursed, 0);
        let item = index(&w, helm);
        act(&mut w, ActionAst::Wear(item));
        let fury = Some(ActorSpecies::Vanilla(M::ERINYS.c_name().into()));
        (w.arena.actors.values())
            .filter(|a| a.species == fury)
            .count()
    };
    assert_eq!(erinyes(50, false), 1); // rn2(50) is always below it
    assert_eq!(erinyes(0, true), 3); // until no more can be born
}

// C: sounds.c domonnoise, mplayer.c mplayer_talk
#[test]
fn a_rival_on_the_planes_has_a_word_for_her() {
    let word = |branch| {
        let mut w = hero();
        let mon = spawn(&mut w, M::WIZARD, at(11, 5));
        w.arena.actors[mon].is_peaceful = false;
        w.current_branch = branch;
        let mut events = Vec::new();
        w.domonnoise(mon, &mut events);
        lines(&events).join(" ")
    };
    assert!(word(BranchId::ElementalPlanes).contains("\"Talk? -- "));
    assert!(!word(BranchId::DungeonsOfDoom).contains("Talk?"));
}

// C: o_init.c dodiscovered, doclassdisco; artifact.c disp_artifact_discoveries
#[test]
fn a_discovered_artifact_is_listed_with_its_side_and_type() {
    let mut w = hero();
    assert!(!w.discovered_classes().contains(&DiscoClass::Artifacts));
    w.arena.artiexist.discover("ART_EXCALIBUR");
    assert!(w.discovered_classes().contains(&DiscoClass::Artifacts));
    let row = DiscoLine::Artifact("  Excalibur [lawful long sword]".into());
    assert!(w.dodiscovered().contains(&row));
    assert!(w.doclassdisco(DiscoClass::Artifacts).contains(&row));
}

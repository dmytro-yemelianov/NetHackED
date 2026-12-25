//! The hero in a scene: face, hands, hunger, conditions and the pack.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{CharacterConfig, Gender, RaceId, RoleId};
use nethacked_scene::{Condition, Hunger, Scene, RACES, ROLES};
use nethacked_sim::{EndHow, Killer};
use nethacked_types::Alignment;

fn hero(role: RoleId, race: RaceId, gender: Gender, alignment: Alignment) -> AgentSession {
    let config = CharacterConfig {
        role,
        race,
        gender,
        alignment,
        ..CharacterConfig::default()
    };
    AgentSession::new_with_character(42, config).unwrap()
}

fn valkyrie() -> AgentSession {
    hero(
        RoleId::Valkyrie,
        RaceId::Human,
        Gender::Female,
        Alignment::Neutral,
    )
}

fn scene(session: &AgentSession) -> Scene {
    let scene = SceneTracker::new().translate_session(session, &[], &[]);
    assert_eq!(scene.check(), Ok(()));
    scene
}

#[test]
fn the_face_is_the_role_race_and_gender() {
    let face = scene(&valkyrie()).hero.face.expect("a face");
    assert_eq!(
        (face.key.as_str(), face.female),
        ("hero:valkyrie:human", true)
    );
    let elf = hero(
        RoleId::Wizard,
        RaceId::Elf,
        Gender::Male,
        Alignment::Chaotic,
    );
    let face = scene(&elf).hero.face.expect("a face");
    assert_eq!((face.key.as_str(), face.female), ("hero:wizard:elf", false));
    // The engine spells this role otherwise than C and the contract.
    let digger = hero(
        RoleId::Archaeologist,
        RaceId::Dwarf,
        Gender::Male,
        Alignment::Lawful,
    );
    let face = scene(&digger).hero.face.expect("a face");
    assert_eq!(face.key, "hero:archeologist:dwarf");
}

/// Every role and race of the engine has a face the contract knows.
#[test]
fn every_role_and_race_has_a_face() {
    use RoleId::*;
    let roles = [
        Valkyrie,
        Wizard,
        Barbarian,
        Rogue,
        Knight,
        Monk,
        Healer,
        Tourist,
        Archaeologist,
    ];
    let races = [
        RaceId::Human,
        RaceId::Elf,
        RaceId::Dwarf,
        RaceId::Gnome,
        RaceId::Orc,
    ];
    let all = roles.map(|r| (r, RaceId::Human));
    for (role, race) in all.into_iter().chain(races.map(|r| (Wizard, r))) {
        let s = hero(role, race, Gender::Female, Alignment::Neutral);
        let key = scene(&s).hero.face.expect("a face").key;
        let words: Vec<&str> = key.split(':').collect();
        assert_eq!((words.len(), words[0]), (3, "hero"), "{key}");
        assert!(
            ROLES.contains(&words[1]) && RACES.contains(&words[2]),
            "{key}"
        );
    }
}

#[test]
fn a_polymorphed_hero_shows_the_form_and_only_a_forms_own_hands() {
    let mut s = valkyrie();
    for (name, handed) in [("jackal", false), ("dwarf", true)] {
        let found = s.world().ruleset.monsters.iter().find(|d| d.name == name);
        let id = found.and_then(|d| d.id).expect("a species of C");
        s.world_mut().hero.set_form(usize::from(id.0), 5, 100);
        let hero = scene(&s).hero;
        let face = hero.face.expect("a face");
        assert_eq!((face.key, face.female), (format!("mon:{name}"), true));
        assert_eq!(hero.hands.is_some(), handed, "{name}");
    }
}

/// A Valkyrie starts with a wielded spear and a worn small shield
/// (u_init.c `Valkyrie[]`).
#[test]
fn the_hands_hold_what_is_wielded_and_worn() {
    let mut s = valkyrie();
    let w = s.world();
    assert!(w.uwep().is_some() && w.worn_in(ArmorSlot::Shield).is_some());
    let hands = scene(&s).hero.hands.expect("hands");
    let main = hands.main.expect("a weapon");
    assert!(main.key.starts_with("obj:weapon:"), "{main:?}");
    assert!(hands.off.expect("a shield").key.starts_with("obj:armor:"));
    assert_eq!(hands.gloves, None);
    s.world_mut().set_uwep(None);
    let hands = scene(&s).hero.hands.expect("bare hands are still hands");
    assert_eq!(hands.main, None);
}

/// The alternate weapon is in the off hand only while two-weaponing.
#[test]
fn a_weapon_kept_ready_is_not_in_the_off_hand() {
    let mut s = valkyrie();
    let w = s.world_mut();
    let shield = w.worn_in(ArmorSlot::Shield).expect("a shield");
    w.setnotworn(shield);
    assert!(w.uswapwep().is_some() && !w.worn().twoweap());
    assert_eq!(scene(&s).hero.hands.expect("hands").off, None);
}

#[test]
fn the_pack_is_the_inventory_the_game_shows() {
    let s = valkyrie();
    let rows = scene(&s).hud.inventory;
    let shown: Vec<(String, String)> = s
        .inventory_rows()
        .into_iter()
        .filter(|r| !r.heading)
        .map(|r| (r.letter.expect("a letter"), r.text))
        .collect();
    let told: Vec<(String, String)> = rows.into_iter().map(|r| (r.letter, r.text)).collect();
    assert!(!told.is_empty());
    assert_eq!(told, shown);
}

#[test]
fn trouble_shows_as_fields() {
    let mut s = valkyrie();
    let plain = scene(&s).hud;
    assert_eq!(plain.hunger, Hunger::NotHungry);
    assert!(plain.conditions.is_empty());
    s.world_mut().hero.afflictions.transient.confused = 5;
    s.world_mut().hero.afflictions.transient.stunned = 5;
    let hud = scene(&s).hud;
    assert_eq!(hud.conditions, [Condition::Stunned, Condition::Confused]);
    // The fields and the words of the status line say the same.
    let words: Vec<&str> = hud.conditions.iter().map(|c| c.words()[0]).collect();
    assert_eq!(s.status().conditions, words);
}

/// C `done`: a death ends the game, and one who quits leaves it alive.
#[test]
fn only_a_death_makes_the_hero_dead() {
    let dead = |how: Option<EndHow>| {
        let mut session = valkyrie();
        if let Some(how) = how {
            session.world_mut().end_game(how, Killer::an("jackal"));
            assert!(session.world().game_end().is_some());
        }
        scene(&session).hero.dead
    };
    assert!(dead(Some(EndHow::Died)) && dead(Some(EndHow::Starving)));
    assert!(dead(Some(EndHow::Genocided)));
    assert!(!dead(None) && !dead(Some(EndHow::Quit)) && !dead(Some(EndHow::Escaped)));
}

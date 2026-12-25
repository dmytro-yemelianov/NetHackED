//! C's thirteen roles, their `allow` sets and the tables keyed by a role.

use nethacked_data::choice::{CharacterPicks, Pick};
use nethacked_data::roles::{role_stats, Gender, RaceId, RoleId, ROLES};
use nethacked_data::ruleset::Ruleset;
use nethacked_data::{get_pantheon_for_role, role_kits};
use nethacked_types::Alignment;

#[test]
fn every_table_keyed_by_a_role_covers_the_thirteen() {
    let rules = Ruleset::vanilla();
    assert_eq!(RoleId::ALL.len(), 13);
    for role in RoleId::ALL {
        let stats = role_stats(&format!("{role:?}")).expect("C stats");
        let spec = ROLES.iter().find(|r| r.id == role).expect("a spec");
        assert_eq!(spec.initial_alignment_record, stats.initial_record);
        assert!(role.allowed().aligns.contains(&spec.default_alignment));
        assert!(!role_kits(role).is_empty(), "{role:?} kit");
        assert!(!get_pantheon_for_role(role).lawful.name.is_empty());
        let def = rules.role(role).expect("in the rules");
        assert!(def.quest.is_some(), "{role:?} quest");
        assert!(rules.original_monster_for_role(role).is_some());
    }
}

#[test]
fn race_gender_and_alignment_are_allowed_as_in_c() {
    // role.c roles[]: a Valkyrie is female; a Knight human and lawful.
    assert_eq!(RoleId::Valkyrie.allowed().genders, [Gender::Female]);
    assert_eq!(RoleId::Knight.allowed().races, [RaceId::Human]);
    assert_eq!(RoleId::Knight.allowed().aligns, [Alignment::Lawful]);
    assert!(RoleId::Wizard.allowed().overlaps(&RaceId::Elf.allowed()));
    assert!(!RoleId::Knight.allowed().overlaps(&RaceId::Orc.allowed()));
    assert_eq!(CharacterPicks::default().initrole, Pick::None);
}

/// C `artilist[]`: the attacks, powers, target and price of an artifact (artilist.h).
#[test]
fn an_artifact_carries_the_rest_of_its_row() {
    use nethacked_data::artifacts::{artifact_powers, vanilla_artifacts};
    use nethacked_types::DamageType;
    let excalibur = artifact_powers("ART_EXCALIBUR");
    let attack = excalibur.attack.expect("it hits harder");
    assert_eq!((attack.ad, attack.n, attack.d), (DamageType::Phys, 5, 10));
    assert_eq!(excalibur.defense.map(|a| a.ad), Some(DamageType::DrainLife));
    assert_eq!((excalibur.cost, excalibur.invoke), (4000, None));
    assert!(vanilla_artifacts().iter().all(|a| a.powers.cost > 0));
}

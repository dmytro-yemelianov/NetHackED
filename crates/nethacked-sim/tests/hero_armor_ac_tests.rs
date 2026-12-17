//! Integration tests for hero Armor Class (AC) calculated from worn armor data.
//!
//! NetHack 5.0 C reference:
//! - `ARM_BONUS(obj)` (`include/hack.h:1526-1528`): `a_ac + spe - min(erosion, a_ac)`.
//! - `find_ac(void)` (`src/do_wear.c:2473-2507`): hero base AC 10, subtract ARM_BONUS
//!   for each worn slot (suit, cloak, helm, boots, shield, gloves, shirt) and divine
//!   protection `u.ublessed`.

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_core::ActionAst;
use nethacked_data::{create_item_record, CharacterConfig, ItemKindId, RoleId};
use nethacked_sim::{Alignment, Direction, SimulationWorld, Tile};
use nethacked_types::{Buc, ItemClass};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

#[test]
fn test_fresh_valkyrie_starts_with_plus_three_small_shield_at_ac_6() {
    // C u_init.c:163: Valkyrie starts with a +3 small shield (a_ac = 1), worn
    // (ini_inv_use_obj); find_ac: 10 - (1 + 3) = 6.
    let sim = SimulationWorld::new_with_character(
        42,
        CharacterConfig {
            role: RoleId::Valkyrie,
            ..CharacterConfig::default()
        },
    );

    let player = sim.arena.actors.get(sim.player_id).unwrap();
    assert_eq!(player.ac, 6, "Fresh Valkyrie with a +3 small shield");

    let carried_armor_count = sim
        .arena
        .items_carried_by(sim.player_id)
        .into_iter()
        .filter_map(|id| sim.arena.items.get(id))
        .filter(|it| it.class == ItemClass::Armor)
        .count();
    assert_eq!(carried_armor_count, 1, "her small shield is her only armor");
}

/// A new Valkyrie without her kit's armor (C's +3 small shield): AC 10.
fn naked_valkyrie() -> SimulationWorld {
    let mut sim = one_hero::with(
        42,
        CharacterConfig {
            role: RoleId::Valkyrie,
            ..CharacterConfig::default()
        },
    );
    for id in sim.arena.items_carried_by(sim.player_id) {
        if sim.arena.items[id].class == ItemClass::Armor {
            sim.arena.destroy_item(id);
        }
    }
    sim.setworn(None, nethacked_sim::WornMask::W_ARMOR);
    sim.recompute_hero_ac();
    sim
}

#[test]
fn test_fresh_rogue_starts_with_plus_one_leather_armor_at_ac_7() {
    // C u_init.c:136: Rogue starts with +1 leather armor (a_ac = 2, spe = 1).
    // find_ac: 10 - (2 + 1) = 7.
    let sim = SimulationWorld::new_with_character(
        42,
        CharacterConfig {
            role: RoleId::Rogue,
            ..CharacterConfig::default()
        },
    );

    let player = sim.arena.actors.get(sim.player_id).unwrap();
    assert_eq!(
        player.ac, 7,
        "Fresh Rogue carrying +1 leather armor should start at AC 7"
    );
    let armor = sim
        .arena
        .items_carried_by(sim.player_id)
        .into_iter()
        .filter_map(|id| sim.arena.items.get(id))
        .find(|it| it.class == ItemClass::Armor)
        .expect("Rogue carries leather armor");
    assert_eq!(armor.enchantment, 1, "C u_init.c:136 spe = 1");
}

#[test]
fn test_fresh_wizard_starts_with_cloak_at_ac_9() {
    // C u_init.c:169: Wizard starts with cloak of magic resistance (a_ac = 1).
    // find_ac: 10 - 1 = 9.
    let sim = SimulationWorld::new_with_character(
        42,
        CharacterConfig {
            role: RoleId::Wizard,
            ..CharacterConfig::default()
        },
    );

    let player = sim.arena.actors.get(sim.player_id).unwrap();
    assert_eq!(
        player.ac, 9,
        "Fresh Wizard carrying cloak should start at AC 9"
    );
}

#[test]
fn test_leather_armor_plus_zero_reduces_ac_to_8() {
    let mut sim = naked_valkyrie();
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().ac, 10);

    // Spawn leather armor in hero's inventory
    let _armor_id = sim.arena.spawn_item(create_item_record(
        ItemKindId::LEATHER_ARMOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));
    wear_fixture_armor(&mut sim);
    sim.recompute_hero_ac();

    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        8,
        "Leather armor (+0) has a_ac 2, reducing AC from 10 to 8"
    );
}

#[test]
fn test_small_shield_plus_two_with_leather_armor() {
    let mut sim = naked_valkyrie();

    // Leather armor (+0, a_ac = 2): ARM_BONUS = 2
    let _armor_id = sim.arena.spawn_item(create_item_record(
        ItemKindId::LEATHER_ARMOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    ));

    // +2 Small shield (a_ac = 1, spe = 2): ARM_BONUS = 1 + 2 = 3
    let shield_rec = ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "small shield".into(),
        class: ItemClass::Armor,
        weight: 30,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 2,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    };
    sim.arena.spawn_item(shield_rec);

    wear_fixture_armor(&mut sim);
    sim.recompute_hero_ac();

    // find_ac = 10 - 2 (suit) - 3 (shield) = 5
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        5,
        "10 - ARM_BONUS(leather armor) - ARM_BONUS(+2 small shield) = 10 - 2 - 3 = 5"
    );
}

#[test]
fn test_two_helmets_do_not_stack() {
    let mut sim = naked_valkyrie();

    // First helmet (+0, a_ac = 1): ARM_BONUS = 1 -> AC becomes 9
    let helm1 = ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "helmet".into(),
        class: ItemClass::Armor,
        weight: 30,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    };
    sim.arena.spawn_item(helm1);
    wear_fixture_armor(&mut sim);
    sim.recompute_hero_ac();
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().ac, 9);

    // Second helmet (+0, a_ac = 1) also in inventory: should NOT stack!
    let helm2 = ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: "helmet".into(),
        class: ItemClass::Armor,
        weight: 30,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(sim.player_id),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 50,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    };
    sim.arena.spawn_item(helm2);
    wear_fixture_armor(&mut sim);
    sim.recompute_hero_ac();

    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        9,
        "Carrying two helmets must not stack; only the first helmet per slot counts"
    );
}

#[test]
fn test_erosion_capping_in_arm_bonus() {
    let mut sim = naked_valkyrie();

    // Leather armor with erosion 2 (a_ac = 2):
    // min(erosion, a_ac) = 2, so ARM_BONUS = 2 + 0 - 2 = 0
    let mut armor = create_item_record(
        ItemKindId::LEATHER_ARMOR,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    );
    // C MAX_ERODE = 3 (include/obj.h:129); erosion 2 on a_ac 2 hits the cap.
    armor.erosion = 2;
    sim.arena.spawn_item(armor);
    wear_fixture_armor(&mut sim);
    sim.recompute_hero_ac();

    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        10,
        "Erosion 2 on +0 leather armor (a_ac 2) reduces bonus to 0, leaving AC at 10"
    );

    // With spe +1, bonus is 2 + 1 - 2 = 1, AC becomes 9
    let mut enchanted_eroded_armor = create_item_record(
        ItemKindId::CHAIN_MAIL,
        ItemLocation::CarriedBy(sim.player_id),
        Buc::Uncursed,
    );
    // Drop the leather armor so chain mail is the only suit
    let carried = sim.arena.items_carried_by(sim.player_id);
    for id in carried {
        if sim
            .arena
            .items
            .get(id)
            .map(|i| i.class == ItemClass::Armor)
            .unwrap_or(false)
        {
            sim.arena.destroy_item(id);
        }
    }
    enchanted_eroded_armor.enchantment = 1;
    enchanted_eroded_armor.erosion = 3; // C MAX_ERODE (include/obj.h:129)
    sim.arena.spawn_item(enchanted_eroded_armor);
    wear_fixture_armor(&mut sim);
    sim.recompute_hero_ac();

    // Chain mail a_ac = 5, spe = 1, min(3, 5) = 3 -> bonus = 5 + 1 - 3 = 3 -> AC 10 - 3 = 7
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        7,
        "Erosion 3 (MAX_ERODE) on +1 chain mail leaves bonus 3"
    );
}

#[test]
fn test_divine_protection_lowers_hero_ac() {
    let mut sim = naked_valkyrie();
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().ac, 10);

    sim.divine_protection = 3;
    // C do_wear.c:2500: u.ublessed counts with `HProtection & INTRINSIC`.
    use nethacked_data::props::intrinsic::FROMOUTSIDE;
    sim.set_intrinsic(nethacked_data::Prop::Protection, FROMOUTSIDE);
    sim.recompute_hero_ac();

    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        7,
        "Divine protection of 3 lowers hero AC by 3 (from 10 to 7)"
    );
}

#[test]
fn test_dropping_armor_restores_ac() {
    let mut sim = SimulationWorld::new_with_character(
        42,
        CharacterConfig {
            role: RoleId::Rogue,
            ..CharacterConfig::default()
        },
    );
    // Rogue starts with +1 leather armor carried (C u_init.c:136) -> AC 7
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().ac, 7);

    // Find the index of the leather armor in carried inventory
    let carried = sim.arena.items_carried_by(sim.player_id);
    let armor_idx = carried
        .iter()
        .position(|&id| sim.arena.items.get(id).unwrap().class == ItemClass::Armor)
        .unwrap();

    // Suit transfers require completing removal first.
    remove_fixture_suit(&mut sim);
    // Drop the leather armor
    sim.step_player_action(ActionAst::Drop(armor_idx));

    // AC should be back to base 10
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        10,
        "Dropping worn leather armor must restore base AC to 10"
    );
}

#[test]
fn test_container_transfer_updates_ac() {
    let mut sim = SimulationWorld::new_with_character(
        42,
        CharacterConfig {
            role: RoleId::Rogue,
            ..CharacterConfig::default()
        },
    );
    // Rogue has sack and +1 leather armor (C u_init.c:136) -> AC 7
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().ac, 7);

    let carried = sim.arena.items_carried_by(sim.player_id);
    let sack_idx = carried
        .iter()
        .position(|&id| sim.arena.items.get(id).unwrap().is_container)
        .unwrap();
    let armor_idx = carried
        .iter()
        .position(|&id| sim.arena.items.get(id).unwrap().class == ItemClass::Armor)
        .unwrap();

    remove_fixture_suit(&mut sim);
    // Put leather armor into sack
    sim.step_player_action(ActionAst::PutInContainer {
        item_index: armor_idx,
        container_index: sack_idx,
    });

    // Armor is now InContainer, not CarriedBy, so it is no longer worn
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        10,
        "Armor inside container is not worn; AC should be 10"
    );

    // Take leather armor back out of sack
    let carried_after = sim.arena.items_carried_by(sim.player_id);
    let sack_idx_after = carried_after
        .iter()
        .position(|&id| sim.arena.items.get(id).unwrap().is_container)
        .unwrap();

    sim.step_player_action(ActionAst::TakeFromContainer {
        container_index: sack_idx_after,
        item_index: 0,
    });

    wear_fixture_armor(&mut sim);
    sim.recompute_hero_ac();

    // Armor is back in carried inventory -> AC 7
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        7,
        "Taking armor out of container into inventory makes it worn; AC should be 7"
    );
}

#[test]
fn test_sacrificing_worn_armor_raises_ac_immediately() {
    // Hero AC is recomputed at the end of every player action, so destroying
    // the worn leather armor on an altar (C find_ac, do_wear.c:2473) takes effect
    // within the same step.
    let mut sim = SimulationWorld::new_with_character(
        42,
        CharacterConfig {
            role: RoleId::Rogue,
            ..CharacterConfig::default()
        },
    );
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().ac, 7);
    let p_coord = sim.arena.actors.get(sim.player_id).unwrap().coord;
    sim.level.set_tile(
        p_coord,
        Tile::Altar {
            align: Alignment::Chaotic,
        },
    );
    let carried = sim.arena.items_carried_by(sim.player_id);
    let armor_idx = carried
        .iter()
        .position(|&id| sim.arena.items.get(id).unwrap().class == ItemClass::Armor)
        .unwrap();

    sim.step_player_action(ActionAst::Sacrifice(armor_idx));

    assert!(sim
        .arena
        .items_carried_by(sim.player_id)
        .into_iter()
        .all(|id| sim.arena.items.get(id).unwrap().class != ItemClass::Armor));
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        10,
        "Sacrificed armor no longer counts toward AC"
    );
}

#[test]
fn test_firing_quivered_armor_updates_ac() {
    let mut sim = SimulationWorld::new_with_character(
        42,
        CharacterConfig {
            role: RoleId::Rogue,
            ..CharacterConfig::default()
        },
    );
    assert_eq!(sim.arena.actors.get(sim.player_id).unwrap().ac, 7);
    let armor_id = sim
        .arena
        .items_carried_by(sim.player_id)
        .into_iter()
        .find(|&id| sim.arena.items.get(id).unwrap().class == ItemClass::Armor)
        .unwrap();

    remove_fixture_suit(&mut sim);
    sim.step_player_action(ActionAst::Quiver(armor_id));
    sim.step_player_action(ActionAst::Fire(Direction::East));

    assert!(!sim
        .arena
        .items_carried_by(sim.player_id)
        .contains(&armor_id));
    assert_eq!(
        sim.arena.actors.get(sim.player_id).unwrap().ac,
        10,
        "Fired armor leaves the inventory and stops counting toward AC"
    );
}

// Explicit equipment setup for AC arithmetic tests; carrying alone no longer
// implies wearing. The suit command/timing path has separate public tests.
fn wear_fixture_armor(sim: &mut SimulationWorld) {
    sim.setworn(None, nethacked_sim::WornMask::W_ARMOR);
    for id in sim.arena.items_carried_by(sim.player_id) {
        let item = sim.arena.items.get(id).unwrap();
        if item.class != ItemClass::Armor {
            continue;
        }
        let slot = sim
            .ruleset
            .item(&item.name)
            .and_then(|def| def.armor.as_ref())
            .map(|armor| armor.slot)
            .or_else(|| nethacked_core::armor_slot(&item.name));
        if let Some(slot) = slot {
            if sim.worn_in(slot).is_none() {
                sim.setworn(Some(id), nethacked_sim::worn::armor_mask(slot));
            }
        }
    }
}

fn remove_fixture_suit(sim: &mut SimulationWorld) {
    if let Some(id) = sim.worn_in(nethacked_core::ac::ArmorSlot::Suit) {
        let index = sim
            .arena
            .items_carried_by(sim.player_id)
            .iter()
            .position(|item| *item == id)
            .unwrap();
        sim.step_player_action(ActionAst::Remove(index));
        while sim.dressing().is_some() {
            sim.step_player_action(ActionAst::Wait);
        }
    }
}

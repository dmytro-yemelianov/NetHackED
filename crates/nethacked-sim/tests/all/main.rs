//! The one test binary of nethacked-sim: a module per file. Run a test by
//! `cargo test -p nethacked-sim --test all <file>::<test>`.

#![allow(clippy::duplicate_mod)] // each module takes the shared files of support/ by its own `#[path]`

mod accessory_tests;
mod actor_identity_tests;
mod actor_sex_tests;
mod adjust_tests;
mod affliction_timer_tests;
mod appraisal_tests;
mod attribute_tests;
mod b1_pre_backfire_tests;
mod belongings_tests;
mod blessing_tests;
mod by_use_tests;
mod by_zap_tests;
mod choice_tests;
mod corpse_birth_tests;
mod corpse_lifecycle_tests;
mod corpse_recipe_attachment;
mod corpse_revival_tests;
mod corpse_transfer_tests;
mod creation_sites_tests;
mod death_tests;
mod discover_tests;
mod discoveries_tests;
mod dochug_tests;
mod dogmove_tests;
mod door_diagonal_tests;
mod drop_line_tests;
mod encumbrance_tests;
mod end_tests;
mod eq02_amulet_slot_tests;
mod eq03_zap_halfphys_tests;
mod equipment_occupation_tests;
mod exercise_status_tests;
mod find_tests;
mod gr1_ident_tests;
mod gr2_unicorn_tests;
mod gr3_kill_line_tests;
mod growth_tests;
mod hard_book_tests;
mod he02_zap_exercise_tests;
mod hero_armor_ac_tests;
mod hero_attribute_damage_tests;
mod hero_attribute_hit_tests;
mod hero_capacity_tests;
mod hero_weapon_damage_tests;
mod hunger_tests;
mod ice_box_tests;
mod identify_scroll_tests;
mod integrity_tests;
mod invent_show_tests;
mod item_definition_identity_tests;
mod item_initialization_tests;
mod killer_names;
mod kit_tests;
mod level_persistence_tests;
mod look_lines_tests;
mod m4_gate1;
mod m4_seams;
mod m4_seams_wave2;
mod m5_gate1;
mod m5_i1_wand_ports_tests;
mod m5_i2_owner_commands_tests;
mod m5_i2_wand_fallibility_tests;
mod m5_i2_wand_owner_tests;
mod m5_i2_wand_shared_tests;
mod m5_i3_lifetime_tests;
mod m5_i4_extension_tests;
mod m5_seams;
mod makemon_tests;
mod map_object_tests;
mod mgear_tests;
mod mkobj_tests;
mod mksobj_tests;
mod monnam_tests;
mod monster_attack_tests;
mod monster_creation_wand_tests;
mod monster_energy_tests;
mod monster_generation_tests;
mod monster_group_tests;
mod monster_hp_tests;
mod mpickup_tests;
mod mwield_tests;
mod naming_tests;
mod natural_hp_regeneration_tests;
mod no_true_names_tests;
mod o_init_tests;
mod object_timer_tests;
mod objnam_forms_tests;
mod objnam_tests;
mod observe_tests;
mod occupation_tests;
mod oracle_attributes;
mod oracle_dice;
mod oracle_door;
mod oracle_experience;
mod oracle_loader;
mod oracle_turns;
mod owner_persistence_tests;
mod pager_tests;
mod peacefulness_tests;
mod pickup_tests;
mod pile_order_tests;
mod placement_tests;
mod postmov_tests;
mod prop_effects_tests;
mod props_tests;
mod purse_tests;
mod reach_tests;
mod reachability_tests;
mod review_props_tests;
mod review_theft_tests;
mod review_wear_tests;
mod ring_bonus_tests;
mod round_tests;
mod ruleset_world_tests;
mod save_load_tests;
mod saved_monster_traits_tests;
mod see_nearby_tests;
mod selected_wand_tests;
mod shape_tests;
mod sight_tests;
mod simulation_tests;
mod skills_tests;
mod sortloot_tests;
mod stacks_tests;
mod step_tests;
mod swap_tests;
mod t19_json_tests;
mod tame_tests;
mod target_tests;
mod throw_slip_tests;
mod throw_tests;
mod travel_tests;
mod wake_tests;
mod wand_billing_tests;
mod wand_lifetime_tests;
mod wand_of_nothing_recharge;
mod weapons_repair_tests;
mod wear_tests;
mod wield_tests;
mod wish_parse_tests;
mod wish_tests;
mod worn_property_tests;
mod worn_tests;

/// A file of this folder that no `mod` line names is not built: its tests never run.
// F131
#[test]
fn every_test_file_is_named_by_a_mod_line() {
    let main = include_str!("main.rs");
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/all");
    let missing: Vec<String> = std::fs::read_dir(dir)
        .expect("the test folder")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|f| f.strip_suffix(".rs").map(str::to_string))
        .filter(|stem| stem != "main" && !main.contains(&format!("\nmod {stem};")))
        .collect();
    assert!(
        missing.is_empty(),
        "no `mod` line in main.rs for: {missing:?}"
    );
}

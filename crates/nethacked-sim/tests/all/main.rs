//! The one test binary of nethacked-sim: a module per file. Run a test by
//! `cargo test -p nethacked-sim --test all <file>::<test>`.

#![allow(clippy::duplicate_mod)] // each module takes the shared files of support/ by its own `#[path]`

mod accessory_tests;
mod actor_identity_tests;
mod actor_sex_tests;
mod adjust_tests;
mod affliction_timer_tests;
mod afflictions_tests;
mod attribute_tests;
mod bars_tests;
mod belongings_tests;
mod blessing_tests;
mod blow_line_tests;
mod by_use_tests;
mod by_zap_tests;
mod c1_chat_tests;
mod cast_branch_tests;
mod cast_spell_tests;
mod cast_tests;
mod charging_tests;
mod choice_tests;
mod corpse_birth_tests;
mod corpse_lifecycle_tests;
mod corpse_recipe_attachment;
mod corpse_revival_tests;
mod corpse_transfer_tests;
mod creation_sites_tests;
mod cutover_tests;
mod death_tests;
mod delayed_killer_tests;
mod detect_tests;
mod dig_falls_tests;
mod dig_tests;
mod dig_zap_tests;
mod discover_tests;
mod discoveries_tests;
mod dochug_tests;
mod dogmove_tests;
mod door_diagonal_tests;
mod drawbridge_tests;
mod drop_line_tests;
mod e1_teleport_tests;
mod elements_tests;
mod encumbrance_tests;
mod end_tests;
mod ending_tests;
mod engrave_tests;
mod engulf_inside_tests;
mod engulf_tests;
mod eq02_amulet_slot_tests;
mod eq03_zap_halfphys_tests;
mod equipment_occupation_tests;
mod exercise_status_tests;
mod explode_tests;
mod f1_fountain_tests;
mod f2_sit_tests;
mod fight_command_tests;
mod find_tests;
mod flight_draw_tests;
mod form_fight_tests;
mod form_gear_tests;
mod form_words_tests;
mod gate0_engine_tests;
mod gate2_i2;
mod glob_shrink_tests;
mod gods_tests;
mod gr1_ident_tests;
mod gr20_engine_tests;
mod gr23_engine_tests;
mod gr26_tests;
mod gr2_unicorn_tests;
mod gr32_tests;
mod gr3_kill_line_tests;
mod growth_tests;
mod hard_book_tests;
mod he02_zap_exercise_tests;
mod hear_tests;
mod helpless_reason_tests;
mod hero_armor_ac_tests;
mod hero_attribute_damage_tests;
mod hero_attribute_hit_tests;
mod hero_capacity_tests;
mod hero_marks_tests;
mod hero_weapon_damage_tests;
mod hunger_tests;
mod ice_box_tests;
mod identify_scroll_tests;
mod integrity_tests;
mod invent_show_tests;
mod item_calls_tests;
mod item_definition_identity_tests;
mod item_initialization_tests;
mod kick_tests;
mod kick_tree_tests;
mod killer_names;
mod kit_tests;
mod leash_tests;
mod level_persistence_tests;
mod level_shop_tests;
mod levels_c2;
mod levels_c3;
mod levels_i1;
mod levels_i1_load;
mod levels_l1;
mod levels_l2;
mod levels_l3;
mod levels_l4;
mod levels_m1;
mod levels_m2;
mod levels_r1;
mod levels_v1;
mod light_tests;
mod limbo_tests;
mod lock_tests;
mod look_lines_tests;
mod loot_shop_tests;
mod loot_tests;
mod m4_gate1;
mod m4_seams;
mod m4_seams_wave2;
mod m5_gate1;
mod m5_i2_wand_shared_tests;
mod m5_seams;
mod m5b_gate1;
mod m5b_gate2;
mod m5b_globals;
mod m5b_seams;
mod m5c_gate1_tests;
mod m5c_gate2_tests;
mod m5c_query_tests;
mod m5c_seams;
mod m6a_gate1;
mod m6a_gate2;
mod m6a_seams;
mod m6b_q1_being_tests;
mod m6b_q1_quest_tests;
mod m6c_r1_tests;
mod m6c_x1_tests;
mod m7a_state_tests;
mod m7a_y2_tests;
mod m7a_y3_tests;
mod m7b_artifact_tests;
mod m7b_choice_tests;
mod m7b_food_tests;
mod m7b_invoke_tests;
mod m7b_new_game_tests;
mod m7b_pack_tests;
mod m7b_questions_tests;
mod m7b_repair_tests;
mod m7b_role_tests;
mod m7b_slippery_tests;
mod m7b_y2_blows_tests;
mod m7b_y2_detect_tests;
mod m7b_y2_invoke_tests;
mod m7b_y2_rest_tests;
mod m7b_y3_tests;
mod m7c_y3_rest_tests;
mod m7c_y3_tests;
mod m7c_y4_tests;
mod makemon_tests;
mod map_object_tests;
mod mattackm_tests;
mod mattacku_tests;
mod mgear_tests;
mod minion_tests;
mod missile_tests;
mod mklev_fill_tests;
mod mklev_furnish_tests;
mod mklev_tests;
mod mkobj_tests;
mod mksobj_tests;
mod mkundead_tests;
mod mon_calls_tests;
mod monnam_tests;
mod monster_attack_tests;
mod monster_command_tests;
mod monster_creation_wand_tests;
mod monster_energy_tests;
mod monster_generation_tests;
mod monster_group_tests;
mod monster_hp_tests;
mod mpickup_tests;
mod muse_misc_tests;
mod muse_tests;
mod music_tests;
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
mod odd_blow_tests;
mod oracle_attacks;
mod oracle_attributes;
mod oracle_dice;
mod oracle_door;
mod oracle_endgame;
mod oracle_experience;
mod oracle_levels;
mod oracle_loader;
mod oracle_magic;
mod oracle_shops;
mod oracle_terrain;
mod oracle_turns;
mod p1_pay_tests;
mod p2_sell_tests;
mod pager_tests;
mod passive_gaze_tests;
mod peacefulness_tests;
mod pickup_tests;
mod pile_order_tests;
mod placement_tests;
mod planes_tests;
mod polyself_tests;
mod postmov_tests;
mod potion_dip_tests;
mod prop_effects_tests;
mod props_tests;
mod purse_tests;
mod q1_calls_tests;
mod q1_planes_tests;
mod q1_water_tests;
mod q2_dust_tests;
mod q2_engulf_zap_tests;
mod q2_markers_tests;
mod q2_ports_tests;
mod q3_calls_tests;
mod q4_left_tests;
mod q4_pose_tests;
mod q4_questions_tests;
mod r1_gas_tests;
mod ray_tests;
mod reach_tests;
mod reachability_tests;
mod review_props_tests;
mod review_theft_tests;
mod review_wear_tests;
mod ring_bonus_tests;
mod round_tests;
mod ruleset_world_tests;
mod run_travel_tests;
mod s10_calls_tests;
mod s10_findings_tests;
mod s10_review_tests;
mod s10_tree_tests;
mod s8_uk_element_lines_tests;
mod save_load_tests;
mod saved_monster_traits_tests;
mod scroll_tests;
mod seduce_tests;
mod see_nearby_tests;
mod seen_state_tests;
mod selected_wand_tests;
mod shape_tests;
mod shared_helpers_tests;
mod shk_bill_left_tests;
mod shk_keeper_tests;
mod shop_bill_tests;
mod shop_damage_tests;
mod shop_door_break_tests;
mod sight_kept_tests;
mod sight_tests;
mod simulation_tests;
mod skills_tests;
mod sortloot_tests;
mod spell_menu_tests;
mod splev_lua_host_tests;
mod splev_lua_tests;
mod splev_map_tests;
mod splev_selection_tests;
mod stacks_tests;
mod state_tests;
mod steed_tests;
mod step_calls_tests;
mod step_tests;
mod swap_tests;
mod t19_json_tests;
mod tame_tests;
mod target_tests;
mod temple_tests;
mod theft_tests;
mod throw_slip_tests;
mod throw_tests;
mod tip_tests;
mod tool_question_tests;
mod tools_reach_tests;
mod tools_t1_tests;
mod tools_t3_tests;
mod touch_tests;
mod trap_make_tests;
mod trap_tests;
mod travel_tests;
mod untrap_tests;
mod up_fixes_2_tests;
mod vault_tests;
mod wake_tests;
mod walls_tests;
mod wand_backfire_tests;
mod wand_of_nothing_recharge;
mod water_tests;
mod weapons_repair_tests;
mod wear_tests;
mod were_tests;
mod wield_tests;
mod wish_parse_tests;
mod wish_tests;
mod wizard_tests;
mod worm_tests;
mod worn_property_tests;
mod worn_tests;
mod x1_state_tests;
mod y1_form_tests;
mod y1_question_tests;
mod y3_shop_pickup_tests;
mod y4_room_calls_tests;
mod y4_shop_calls_tests;

/// A file of this folder that no `mod` line names is not built: its tests never run.
/// A `mod` line in a comment, or with a `cfg` that is false, or a file whose top carries
/// `#![cfg(..)]`, builds nothing either.
// F131, GR8-5
fn strip_comments(src: &str) -> String {
    let mut out = String::new();
    let (mut chars, mut depth) = (src.chars().peekable(), 0);
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('/', Some('*')) => {
                chars.next();
                depth += 1;
            }
            ('*', Some('/')) if depth > 0 => {
                chars.next();
                depth -= 1;
            }
            ('/', Some('/')) if depth == 0 => while chars.next_if(|&c| c != '\n').is_some() {},
            (c, _) if depth == 0 => out.push(c),
            ('\n', _) => out.push('\n'),
            _ => {}
        }
    }
    out
}

/// True when `attrs` holds a `cfg` or `cfg_attr` other than `cfg(test)` and a feature of the crate.
fn has_false_cfg(attrs: &str, features: &[String]) -> bool {
    let mut rest: String = attrs.split_whitespace().collect();
    rest = rest.replace("cfg(test)", "");
    for f in features {
        rest = rest.replace(&format!("cfg(feature=\"{f}\")"), "");
    }
    rest.contains("cfg")
}

/// The stems of `files` ((stem, text) pairs) that `main` does not build.
fn unbuilt_stems(main: &str, files: &[(String, String)], features: &[String]) -> Vec<String> {
    let main = strip_comments(main);
    files
        .iter()
        .filter(|(stem, text)| {
            let line = format!("mod {stem};");
            // the attributes of a `mod` line: what lies between it and the statement before it
            let named = main.match_indices(&line).any(|(at, _)| {
                let before = &main[..at];
                before.chars().next_back().is_none_or(char::is_whitespace) && {
                    let start = before.rfind([';', '}']).map_or(0, |k| k + 1);
                    !has_false_cfg(&before[start..], features)
                }
            });
            let top = strip_comments(text);
            let inner: String = top
                .lines()
                .filter(|l| l.trim_start().starts_with("#!["))
                .collect();
            !named || has_false_cfg(&inner, features)
        })
        .map(|(stem, _)| stem.clone())
        .collect()
}

#[test]
fn every_test_file_is_named_by_a_mod_line() {
    let main = include_str!("main.rs");
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/all");
    let files: Vec<(String, String)> = std::fs::read_dir(dir)
        .expect("the test folder")
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .filter_map(|p| {
            Some((
                p.file_stem()?.to_str()?.to_string(),
                std::fs::read_to_string(&p).ok()?,
            ))
        })
        .filter(|(stem, _)| stem != "main")
        .collect();
    let features: Vec<String> = include_str!("../../Cargo.toml")
        .split("[features]")
        .nth(1)
        .unwrap_or("")
        .lines()
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .filter_map(|l| Some(l.split('=').next()?.trim().to_string()))
        .filter(|f| !f.is_empty())
        .collect();
    let missing = unbuilt_stems(main, &files, &features);
    assert!(
        missing.is_empty(),
        "no live `mod` line in main.rs, or a false cfg at the top of the file, for: {missing:?}"
    );
}

#[test]
fn the_f131_check_sees_a_mod_line_that_builds_nothing() {
    let feat = vec!["oracle".to_string()];
    let f = |t: &str| vec![("a".to_string(), t.to_string())];
    assert!(unbuilt_stems("mod a;\n", &f(""), &feat).is_empty());
    assert!(unbuilt_stems("#[cfg(test)]\nmod a;\n", &f(""), &feat).is_empty());
    assert!(unbuilt_stems("#![cfg(test)]\nmod a;\n", &f("#![cfg(test)]\n"), &feat).is_empty());
    assert_eq!(unbuilt_stems("mod b;\n", &f(""), &feat), ["a"]);
    assert_eq!(unbuilt_stems("// mod a;\n", &f(""), &feat), ["a"]);
    assert_eq!(unbuilt_stems("/* mod a;\n*/\n", &f(""), &feat), ["a"]);
    assert_eq!(
        unbuilt_stems("#[cfg(any())]\nmod a;\n", &f(""), &feat),
        ["a"]
    );
    assert_eq!(
        unbuilt_stems("#[cfg(any())] mod a;\n", &f(""), &feat),
        ["a"]
    );
    assert_eq!(
        unbuilt_stems(
            "mod a;\n",
            &f("// c\n#![cfg(any())]\n#[test]\nfn t() {}\n"),
            &feat
        ),
        ["a"]
    );
    assert!(unbuilt_stems("mod a;\n", &f("// #![cfg(any())]\n"), &feat).is_empty());
    assert!(unbuilt_stems(
        "#[cfg(feature = \"oracle\")]\nmod a;\n",
        &f("#![cfg(feature = \"oracle\")]\n"),
        &feat
    )
    .is_empty());
    assert_eq!(
        unbuilt_stems("mod a;\n", &f("#![cfg(feature = \"nope\")]\n"), &feat),
        ["a"]
    );
}

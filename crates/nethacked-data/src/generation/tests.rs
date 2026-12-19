use super::*;

fn ctx(depth: i32, ulevel: i32) -> MonsterGenContext {
    MonsterGenContext {
        level_difficulty: depth,
        hero_level: ulevel,
        in_hell: false,
        align: DungeonAlign::None,
        temperature: 0,
    }
}

fn never(_: usize, _: &MonsterDef) -> bool {
    false
}

// C: makemon.c rndmonst_adj, monmin_difficulty and monmax_difficulty
#[test]
fn candidates_stay_in_the_c_difficulty_window_and_skip_uncommon() {
    let rs = Ruleset::vanilla();
    for (depth, ulevel) in [(1, 1), (5, 3), (12, 10), (30, 20)] {
        let found = rndmonst_candidates(&rs, &ctx(depth, ulevel), 0, 0, never);
        assert!(!found.is_empty());
        for (m, weight) in found {
            let m = &rs.monsters[m];
            let d = m.difficulty as i32;
            let window = depth / 6..=(depth + ulevel) / 2;
            assert!(window.contains(&d), "{} d{d}", m.name);
            for flag in ["nogen", "uniq", "hell"] {
                assert!(!has(m, flag), "{}", m.name);
            }
            assert!(m.id.unwrap() < MonsterSpeciesId::LONG_WORM_TAIL);
            assert_eq!(weight, m.frequency, "an unaligned, temperate place");
        }
    }
}

#[test]
fn those_that_are_gone_are_no_candidates() {
    let rs = Ruleset::vanilla();
    let rats = |_: usize, d: &MonsterDef| d.glyph == 'r';
    let found = rndmonst_candidates(&rs, &ctx(1, 1), 0, 0, rats);
    assert!(found.iter().all(|(m, _)| rs.monsters[*m].glyph != 'r'));
    assert!(rndmonst_candidates(&rs, &ctx(1, 1), 0, 0, |_, _| true).is_empty());
}

// C: makemon.c uncommon, G_NOHELL
#[test]
fn gehennom_has_its_own() {
    let rs = Ruleset::vanilla();
    let mut place = ctx(40, 20);
    let ids = |place: &MonsterGenContext| -> Vec<MonsterSpeciesId> {
        let found = rndmonst_candidates(&rs, place, 0, 0, never);
        found
            .iter()
            .filter_map(|(m, _)| rs.monsters[*m].id)
            .collect()
    };
    assert!(!ids(&place).contains(&MonsterSpeciesId::PIT_FIEND));
    place.in_hell = true;
    let hell = ids(&place);
    assert!(hell.contains(&MonsterSpeciesId::PIT_FIEND));
    let lawful = |id: &MonsterSpeciesId| rs.monster_by_id(*id).unwrap().maligntyp > 0;
    assert!(!hell.iter().any(lawful));
}

// C: makemon.c temperature_shift
#[test]
fn a_hot_level_is_likelier_to_have_those_that_resist_fire() {
    let rs = Ruleset::vanilla();
    let shift = |id, heat| temperature_shift(rs.monster_by_id(id).unwrap(), heat);
    use MonsterSpeciesId as M;
    assert_eq!([1, 0, -1].map(|h| shift(M::HELL_HOUND, h)), [3, 0, 0]);
    assert_eq!([1, 0, -1].map(|h| shift(M::WINTER_WOLF, h)), [0, 0, 3]);
    assert_eq!([1, 0, -1].map(|h| shift(M::JACKAL, h)), [0, 0, 0]);
}

// C: makemon.c rndmonst_adj, one rn2(totalweight) for each candidate
#[test]
fn the_reservoir_draws_once_for_each_candidate() {
    let mut asked = Vec::new();
    let mut answers = [0, 4, 7].into_iter();
    let chosen = reservoir(&[(5, 2), (8, 3), (9, 4)], |n| {
        asked.push(n);
        Ok::<_, ()>(answers.next().unwrap())
    });
    assert_eq!((chosen, asked), (Ok(Some(5)), vec![2, 5, 9]));
    let last = reservoir(&[(5, 2), (8, 3)], |_| Ok::<_, ()>(2));
    assert_eq!(last, Ok(Some(8)));
    assert_eq!(reservoir(&[], |_| Err(())), Ok(None));
    assert_eq!(reservoir(&[(5, 2)], |_| Err(())), Err(()));
}

// C: makemon.c init_mongen_order
#[test]
fn a_class_goes_from_the_weakest_to_the_strongest() {
    let rs = Ruleset::vanilla();
    for class in ['a', 'L', '&', '@', 'D', '\''] {
        let order = mongen_order(&rs, class);
        let hard: Vec<u32> = order.iter().map(|m| rs.monsters[*m].difficulty).collect();
        assert!(!order.is_empty() && hard.is_sorted(), "{class}: {hard:?}");
    }
    // equal difficulties in the order the oracle's qsort leaves them
    // (makemon.c:1824), not the order of the index
    let named = |class| -> Vec<String> {
        let order = mongen_order(&rs, class);
        order.iter().map(|m| rs.monsters[*m].name.clone()).collect()
    };
    let golems = named('\'');
    assert_eq!(
        golems[..4],
        ["paper golem", "straw golem", "gold golem", "rope golem"]
    );
    assert_eq!(named('&')[..2], ["djinni", "incubus"]); // the amorous demon
    let riders = &named('&')[18..21];
    assert_eq!(riders, ["Famine", "Death", "Pestilence"]);
    assert_eq!(mclass_maxf(&rs, '@'), 3); // the nurse
    assert_eq!(
        mclass_maxf(&rs, ';'),
        0,
        "sea monsters never come by chance"
    );
}

// C: makemon.c is_home_elemental, wrong_elem_type
#[test]
fn a_plane_has_only_those_that_can_live_there() {
    use MonsterSpeciesId as M;
    let rs = Ruleset::vanilla();
    let wrong = |id, plane| wrong_elem_type(rs.monster_by_id(id).unwrap(), Some(plane));
    for (home, plane) in [
        (M::AIR_ELEMENTAL, EndgamePlane::Air),
        (M::FIRE_ELEMENTAL, EndgamePlane::Fire),
        (M::EARTH_ELEMENTAL, EndgamePlane::Earth),
        (M::WATER_ELEMENTAL, EndgamePlane::Water),
    ] {
        assert!(!wrong(home, plane));
        assert!(wrong(M::STALKER, plane), "an E of no plane");
        let other = if plane == EndgamePlane::Air {
            EndgamePlane::Fire
        } else {
            EndgamePlane::Air
        };
        assert!(wrong(home, other));
    }
    assert!(!wrong(M::GIANT_EEL, EndgamePlane::Water) && wrong(M::JACKAL, EndgamePlane::Water));
    assert!(!wrong(M::RED_DRAGON, EndgamePlane::Fire) && wrong(M::JACKAL, EndgamePlane::Fire));
    for fine in [M::RED_DRAGON, M::FLOATING_EYE, M::GHOST, M::FOG_CLOUD] {
        assert!(!wrong(fine, EndgamePlane::Air), "{fine:?}");
    }
    assert!(
        wrong(M::LURKER_ABOVE, EndgamePlane::Air),
        "a trapper flies, but not there"
    );
    assert!(!wrong(M::JACKAL, EndgamePlane::Earth));
}

#[test]
fn mkobj_follows_the_c_weights() {
    let mut n = 0u32;
    let mut rn2 = move |m: u32| {
        n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (n >> 8) % m
    };
    let mut counts = std::collections::HashMap::new();
    for _ in 0..20_000 {
        let id = mkobj_kind(None, ObjectTable::Dungeon, &mut rn2).unwrap();
        let a = &ITEM_CATALOG[id.index()];
        assert!(!a.artifact && a.prob > 0, "{}", a.name);
        *counts.entry(a.class).or_insert(0u32) += 1;
    }
    // mkobjprobs: food 20%, amulets 1%.
    let food = counts[&ItemClass::Food] as f64 / 20_000.0;
    let amulet = counts[&ItemClass::Amulet] as f64 / 20_000.0;
    assert!((0.18..0.22).contains(&food), "food {food}");
    assert!((0.005..0.015).contains(&amulet), "amulet {amulet}");
    // A zero-probability kind (the Amulet of Yendor) never comes out.
    for _ in 0..5_000 {
        let id = mkobj_kind(Some(ItemClass::Amulet), ObjectTable::Dungeon, &mut rn2).unwrap();
        assert_ne!(id, ItemKindId::AMULET_OF_YENDOR);
    }
}

#[test]
fn align_shift_matches_c_formula() {
    let rs = Ruleset::vanilla();
    let lawful = rs.monster_by_id(MonsterSpeciesId::ALIGNED_CLERIC).unwrap();
    // aligned cleric: maligntyp 0 -> lawful (0+20)/8 = 2, neutral 20/4 = 5, chaotic 20/8 = 2
    assert_eq!(align_shift(lawful, DungeonAlign::Lawful), 2);
    assert_eq!(align_shift(lawful, DungeonAlign::Neutral), 5);
    assert_eq!(align_shift(lawful, DungeonAlign::Chaotic), 2);
    assert_eq!(align_shift(lawful, DungeonAlign::None), 0);
}

//! M5a C3: what a monster comes with (C makemon.c `m_initweap`, `m_initinv`,
//! `mongets`, muse.c `rnd_*_item`), by the sheet. The packs of every species,
//! object by object, are those of the trace `makemon-all` in `makemon_tests`;
//! here are the branches that no trace takes.

use std::collections::{BTreeMap, BTreeSet};

use nethacked_arena::{ActorId, CorpseSpecies, ItemId};
use nethacked_data::{objclass, ItemKindId as K, MonsterSpeciesId as M};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::SimulationWorld;
use nethacked_types::{BranchId, Buc, Coord, ItemClass, Tile};

#[path = "support/pack.rs"]
mod pack;
use pack::hero;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const THERE: Coord = Coord::new_unchecked(40, 10);

fn make_with(w: &mut SimulationWorld, species: M, flags: MmFlags) -> ActorId {
    let mut all = w.ruleset.monsters.iter();
    let m = all.position(|d| d.id == Some(species)).unwrap();
    let mon = w.makemon(Some(m), Some(THERE), flags, &mut Vec::new());
    mon.unwrap_or_else(|| panic!("no {species:?}"))
}

/// A new `species`, what `see` finds in its pack (the last thing it got
/// first), and both are gone again.
fn pack_of<T>(
    w: &mut SimulationWorld,
    species: M,
    see: impl FnOnce(&SimulationWorld, &[ItemId]) -> T,
) -> T {
    let mon = make_with(w, species, MmFlags::NONE);
    let things = w.arena.items_carried_by(mon);
    let seen = see(w, &things);
    w.arena.items.clear();
    w.arena.actors.remove(mon);
    seen
}

/// C `objects[otmp->otyp].oc_class`.
fn class_of(w: &SimulationWorld, id: ItemId) -> Option<ItemClass> {
    w.otyp(id).map(|k| objclass(k.obj_index()).class)
}

fn kinds_of(w: &SimulationWorld, things: &[ItemId]) -> BTreeSet<K> {
    things.iter().filter_map(|id| w.otyp(*id)).collect()
}

/// The kinds that `n` of `species` bring, and how many brought each.
fn kinds(w: &mut SimulationWorld, species: M, n: usize) -> BTreeMap<K, usize> {
    let mut out = BTreeMap::new();
    for _ in 0..n {
        for k in pack_of(w, species, kinds_of) {
            *out.entry(k).or_insert(0) += 1;
        }
    }
    out
}

/// Each kind is brought by this many in a hundred, give or take six.
fn shares(species: M, per_cent: &[(K, usize)]) {
    shares_for(&mut hero(), species, per_cent);
}

fn shares_for(w: &mut SimulationWorld, species: M, per_cent: &[(K, usize)]) {
    const N: usize = 1000;
    let found = kinds(w, species, N);
    for (kind, share) in per_cent {
        let count = found.get(kind).copied().unwrap_or(0);
        let got = count * 100 / N;
        let near = got.abs_diff(*share) <= 6 && (count > 0) == (*share > 0);
        assert!(near, "{species:?} {kind:?}: {got} % for {share} %");
    }
}

// ---- m_initweap ----

// C: makemon.c m_initweap, makemon.c:185-200
#[test]
fn a_soldier_has_armor_and_a_weapon() {
    let mut w = hero();
    for _ in 0..300 {
        let classes = pack_of(&mut w, M::SOLDIER, |w, things| {
            let class = |id: &ItemId| class_of(w, *id);
            things.iter().filter_map(class).collect::<Vec<_>>()
        });
        for class in [ItemClass::Weapon, ItemClass::Armor] {
            assert!(classes.contains(&class), "{class:?}: {classes:?}");
        }
    }
    // a polearm in a third of them; two others in the rest
    shares(
        M::SOLDIER,
        &[
            (K::SPEAR, 33),
            (K::SHORT_SWORD, 33),
            (K::PARTISAN, 3),
            (K::DAGGER, 17),
            (K::LANCE, 0),
            (K::DWARVISH_MATTOCK, 0),
        ],
    );
}

// C: makemon.c m_initweap, makemon.c:252-261, 310-311, 377-379, 408-437
#[test]
fn elves_hobbits_orcs_and_kops_have_the_things_of_their_kind() {
    shares(
        M::ELVEN_MONARCH,
        &[(K::PICK_AXE, 67), (K::CRYSTAL_BALL, 2), (K::ELVEN_BOW, 33)],
    );
    shares(
        M::WARRIOR,
        &[(K::BOW, 33), (K::ARROW, 33), (K::LEATHER_CLOAK, 33)],
    );
    shares(
        M::HOBBIT,
        &[
            (K::ELVEN_MITHRIL_COAT, 10),
            (K::DWARVISH_CLOAK, 10),
            (K::SLING, 33),
            (K::FLINT, 8),
            (K::ROCK, 25),
        ],
    );
    shares(
        M::KEYSTONE_KOP,
        &[(K::CREAM_PIE, 25), (K::CLUB, 17), (K::RUBBER_HOSE, 17)],
    );
    shares(
        M::URUK_HAI,
        &[
            (K::ORCISH_HELM, 50),
            (K::ORCISH_BOW, 33),
            (K::ORCISH_ARROW, 33),
            (K::URUK_HAI_SHIELD, 33),
            (K::SCIMITAR, 0),
        ],
    );
    // a captain is of either tribe
    shares(
        M::ORC_CAPTAIN,
        &[
            (K::ORCISH_CHAIN_MAIL, 17),
            (K::URUK_HAI_SHIELD, 17),
            (K::ORCISH_DAGGER, 0),
        ],
    );
    shares(M::ORC_SHAMAN, &[(K::ORCISH_DAGGER, 0), (K::SCIMITAR, 0)]);
}

// C: makemon.c m_initweap, makemon.c:448-466, 485-494
#[test]
fn trolls_have_polearms_and_a_skeleton_seldom_a_knife() {
    let bones = [(K::LEATHER_ARMOR, 25), (K::KNIFE, 17), (K::SHORT_SWORD, 8)];
    shares(M::SKELETON, &bones);
    shares(
        M::TROLL,
        &[
            (K::RANSEUR, 13),
            (K::PARTISAN, 13),
            (K::GLAIVE, 13),
            (K::SPETUM, 13),
        ],
    );
    shares(M::OGRE_TYRANT, &[(K::BATTLE_AXE, 33), (K::CLUB, 67)]);
}

// C: makemon.c m_initweap, makemon.c:533-564
#[test]
fn a_strong_monster_has_the_heavier_weapon() {
    shares(
        M::GNOME,
        &[
            (K::DART, 7),
            (K::CROSSBOW, 7),
            (K::CROSSBOW_BOLT, 7),
            (K::BOW, 7),
            (K::DAGGER, 7),
            (K::AKLYS, 7),
            (K::TWO_HANDED_SWORD, 0),
        ],
    );
    shares(
        M::IRON_GOLEM,
        &[
            (K::BATTLE_AXE, 8),
            (K::TWO_HANDED_SWORD, 8),
            (K::BOW, 8),
            (K::LONG_SWORD, 8),
            (K::LUCERN_HAMMER, 8),
            (K::AKLYS, 0),
        ],
    );
}

// C: makemon.c m_initthrow, makemon.c:153 rn1(oquan, 3)
#[test]
fn a_stack_of_darts_is_one_object() {
    let mut w = hero();
    let mut sizes = BTreeSet::new();
    for _ in 0..600 {
        pack_of(&mut w, M::KOBOLD, |w, things| {
            let dart = |id: &&ItemId| w.otyp(**id) == Some(K::DART);
            let darts: Vec<_> = things.iter().filter(dart).collect();
            assert!(darts.len() <= 1, "{darts:?}");
            for id in darts {
                let quan = w.arena.items[*id].quantity;
                assert_eq!(w.weight(*id), quan, "one a dart");
                sizes.insert(quan);
            }
        });
    }
    assert_eq!((sizes.first(), sizes.last()), (Some(&3), Some(&14)));
}

// C: makemon.c m_initthrow, makemon.c:156
#[test]
fn the_arrows_of_an_orc_are_poisoned() {
    let mut w = hero();
    for _ in 0..200 {
        pack_of(&mut w, M::URUK_HAI, |w, things| {
            for id in things {
                if w.otyp(*id) == Some(K::ORCISH_ARROW) {
                    assert!(w.arena.items[*id].poisoned);
                }
            }
        });
    }
}

// ---- m_initinv ----

/// C `ARM_BONUS(obj)`.
fn arm_bonus(w: &SimulationWorld, id: ItemId) -> i32 {
    let item = &w.arena.items[id];
    let def = w.ruleset.items.iter().find(|d| d.id == w.otyp(id));
    let a_ac = def.and_then(|d| d.armor.as_ref()).unwrap().base_ac;
    let worn = i32::from(item.erosion.max(item.obj.oeroded2));
    a_ac + i32::from(item.enchantment) - worn.min(a_ac)
}

// C: makemon.c m_initinv, makemon.c:640-672: `mac < 10` before each round
#[test]
fn a_soldier_stops_dressing_at_his_armor_class() {
    let mut w = hero();
    for (species, rank) in [(M::SOLDIER, 3), (M::SERGEANT, 0), (M::CAPTAIN, -3)] {
        let mut full = 0;
        for _ in 0..2000 {
            pack_of(&mut w, species, |w, things| {
                let armor = |id: &&ItemId| class_of(w, **id) == Some(ItemClass::Armor);
                let mut mac = rank;
                for (n, id) in things.iter().rev().filter(armor).enumerate() {
                    assert!(n == 0 || mac < 10, "{species:?} has {mac} and goes on");
                    mac += arm_bonus(w, *id);
                }
                full += usize::from(mac >= 10);
            });
        }
        assert!(full > 0, "no {species:?} reached it");
    }
}

// C: makemon.c m_initinv, makemon.c:596-708
#[test]
fn guards_have_whistles_and_officers_bugles() {
    let mut w = hero();
    for _ in 0..50 {
        pack_of(&mut w, M::GUARD, |w, things| {
            let whistle = things
                .iter()
                .find(|id| w.otyp(**id) == Some(K::TIN_WHISTLE));
            assert_eq!(w.arena.items[*whistle.unwrap()].buc, Buc::Cursed);
        });
    }
    shares(M::WATCHMAN, &[(K::TIN_WHISTLE, 67), (K::K_RATION, 0)]);
    shares(M::WATCH_CAPTAIN, &[(K::TIN_WHISTLE, 0), (K::C_RATION, 0)]);
    shares(
        M::SERGEANT,
        &[(K::K_RATION, 33), (K::C_RATION, 50), (K::BUGLE, 33)],
    );
    shares(M::SOLDIER, &[(K::K_RATION, 33), (K::BUGLE, 0)]);
}

// C: makemon.c m_initinv, makemon.c:709-741
#[test]
fn shopkeepers_and_priests_have_the_things_of_their_trade() {
    shares(
        M::SHOPKEEPER,
        &[
            (K::SKELETON_KEY, 100),
            (K::WAN_STRIKING, 100),
            (K::POT_HEALING, 75),
            (K::WAN_MAGIC_MISSILE, 25),
        ],
    );
    shares(
        M::ALIGNED_CLERIC,
        &[
            (K::MACE, 100),
            (K::SMALL_SHIELD, 100),
            (K::ROBE, 86),
            (K::CLOAK_OF_PROTECTION, 10),
            (K::CLOAK_OF_MAGIC_RESISTANCE, 5),
            (K::GOLD_PIECE, 100),
        ],
    );
}

// C: makemon.c quest_mon_represents_role, makemon.c:264-269, 721-731
#[test]
fn the_leader_of_a_monk_and_of_a_priest_is_dressed_as_one() {
    let robe = |role: &str, species, robes, maces| {
        let mut w = hero();
        w.role_name = role.into();
        w.role_id = nethacked_data::RoleId::ALL
            .into_iter()
            .find(|r| format!("{r:?}") == role);
        shares_for(&mut w, species, &[(K::ROBE, robes), (K::MACE, maces)]);
    };
    robe("Monk", M::GRAND_MASTER, 91, 0);
    robe("Valkyrie", M::GRAND_MASTER, 0, 0);
    robe("Priest", M::ARCH_PRIEST, 86, 100);
    robe("Monk", M::ARCH_PRIEST, 91, 0); // any leader will do
}

// C: makemon.c m_initinv, makemon.c:743-784, 797-801
#[test]
fn each_class_carries_its_own() {
    shares(
        M::WATER_NYMPH,
        &[(K::MIRROR, 50), (K::POT_OBJECT_DETECTION, 50)],
    );
    shares(M::MINOTAUR, &[(K::WAN_DIGGING, 13)]);
    shares(M::MASTER_LICH, &[(K::ATHAME, 7), (K::WAN_NOTHING, 1)]);
    shares(M::ARCH_LICH, &[(K::ATHAME, 22), (K::QUARTERSTAFF, 11)]);
    shares(M::HUMAN_MUMMY, &[(K::MUMMY_WRAPPING, 86)]);
    shares(M::NAZGUL, &[(K::RIN_INVISIBILITY, 100)]);
    shares(M::ICE_DEVIL, &[(K::SPEAR, 25)]);
    shares(M::ASMODEUS, &[(K::WAN_COLD, 100), (K::WAN_FIRE, 100)]);
}

// C: makemon.c m_initinv, makemon.c:747-758
#[test]
fn a_giant_has_threes_and_fours_of_gems() {
    let mut w = hero();
    let mut found = 0;
    for _ in 0..100 {
        pack_of(&mut w, M::HILL_GIANT, |w, things| {
            let gem = |id: &&ItemId| class_of(w, **id) == Some(ItemClass::Gem);
            for id in things.iter().filter(gem) {
                let item = &w.arena.items[*id];
                // the same gem twice is one stack
                assert!(item.quantity >= 3, "{}", item.quantity);
                assert_ne!(w.otyp(*id), Some(K::LUCKSTONE));
                found += 1;
            }
        });
    }
    assert!(found > 0);
}

// C: makemon.c m_initinv, makemon.c:786-794
#[test]
fn a_quantum_mechanic_may_have_the_box_with_the_cat() {
    let mut w = hero();
    let mut boxes = 0;
    for _ in 0..400 {
        pack_of(&mut w, M::QUANTUM_MECHANIC, |w, things| {
            let large = |id: &&ItemId| w.otyp(**id) == Some(K::LARGE_BOX);
            let Some(id) = things.iter().find(large) else {
                return;
            };
            boxes += 1;
            assert_eq!(w.arena.items[*id].enchantment, 1, "SchroedingersBox");
            let inside = w.arena.items_in_container(*id);
            let [cat] = inside[..] else {
                panic!("{inside:?}");
            };
            let housecat = CorpseSpecies::Vanilla(M::HOUSECAT.c_name().into());
            assert_eq!(w.otyp(cat), Some(K::CORPSE));
            assert_eq!(w.arena.items[cat].corpse_species, Some(housecat));
            assert!(w.object_timers.entries().is_empty(), "it won't rot");
            assert_eq!(w.weight(*id), 350 + 200, "the box and the cat");
        });
    }
    assert!((5..45).contains(&boxes), "one in twenty: {boxes}");
}

// C: makemon.c m_initinv, makemon.c:803-816
#[test]
fn a_gnome_of_the_dark_mines_holds_a_lit_candle() {
    let is_candle = |k: Option<K>| matches!(k, Some(K::TALLOW_CANDLE | K::WAX_CANDLE));
    for (mines, lit, share) in [(true, false, 50), (true, true, 50), (false, false, 17)] {
        let mut w = hero();
        w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
        w.level.lit = Some(vec![vec![lit; 21]; 80]);
        assert_eq!(w.level.lit_at(THERE), lit);
        if mines {
            (w.current_branch, w.in_mklev) = (BranchId::GnomishMines, true);
        }
        let mut candles = 0;
        for _ in 0..1000 {
            pack_of(&mut w, M::GNOME, |w, things| {
                for id in things.iter().filter(|id| is_candle(w.otyp(**id))) {
                    let item = &w.arena.items[*id];
                    assert_eq!((item.quantity, item.obj.lamplit), (1, !lit));
                    candles += 1;
                }
            });
        }
        let near = share / 2..share * 2;
        assert!(near.contains(&candles), "{candles} of 1000 for {share}");
    }
}

// C: makemon.c m_initinv, makemon.c:796 d(level_difficulty(), 30)
#[test]
fn a_leprechaun_carries_gold() {
    let mut w = hero();
    w.depth = 4;
    let mut most = 0;
    for _ in 0..300 {
        let purse = pack_of(&mut w, M::LEPRECHAUN, |w, things| {
            let gold = |id: &&ItemId| w.otyp(**id) == Some(K::GOLD_PIECE);
            let purse: Vec<_> = things.iter().filter(gold).collect();
            assert_eq!(purse.len(), 1);
            w.arena.items[*purse[0]].quantity
        });
        assert!((4..=120).contains(&purse), "{purse}");
        most = most.max(purse);
    }
    assert!(most > 60, "four dice: {most}");
}

// ---- mongets ----

/// What `mongets` makes of `otyp` for `species`, `n` times.
fn given(species: M, otyp: K, n: usize) -> Vec<(Buc, i8, bool, u8)> {
    let mut w = hero();
    let mon = make_with(&mut w, species, MmFlags::NO_MINVENT);
    let one = |_| {
        let id = w.mongets(mon, otyp, &mut Vec::new()).expect("a new thing");
        let item = &w.arena.items[id];
        let eroded = item.erosion.max(item.obj.oeroded2);
        let out = (item.buc, item.enchantment, item.proofed, eroded);
        w.arena.items.clear();
        out
    };
    (0..n).map(one).collect()
}

// C: makemon.c mongets, makemon.c:2193-2197
#[test]
fn what_mongets_gives_a_demon_is_never_blessed() {
    let blessed = |species| {
        let all = given(species, K::LONG_SWORD, 600);
        all.iter().filter(|t| t.0 == Buc::Blessed).count()
    };
    assert_eq!(blessed(M::BALROG), 0);
    assert!(blessed(M::HILL_ORC) > 0);
}

// C: makemon.c mongets, makemon.c:2198-2204
#[test]
fn what_mongets_gives_a_lawful_minion_is_good() {
    let mut ki_rin = given(M::KI_RIN, K::LONG_SWORD, 600).into_iter();
    assert!(ki_rin.all(|(buc, spe, proofed, eroded)| {
        buc != Buc::Cursed && spe >= 0 && proofed && eroded == 0
    }));
    let mut orc = given(M::HILL_ORC, K::LONG_SWORD, 600).into_iter();
    assert!(orc.any(|(buc, spe, ..)| buc == Buc::Cursed && spe < 0));
}

// C: makemon.c mongets, makemon.c:2205-2207 and 2221-2226
#[test]
fn heroes_and_princes_have_good_weapons() {
    let spe = |species, kind| -> BTreeSet<i8> {
        let all = given(species, kind, 600);
        all.into_iter().map(|t| t.1).collect()
    };
    assert_eq!(spe(M::SAMURAI, K::LONG_SWORD), (3..=6).collect());
    assert!(spe(M::SAMURAI, K::DAGGER).contains(&0));
    assert_eq!(spe(M::OGRE_TYRANT, K::CLUB).first(), Some(&1));
    assert_eq!(spe(M::OGRE_TYRANT, K::HELMET).first(), Some(&0));
    assert!(spe(M::OGRE, K::HELMET).first() < Some(&0));
}

// C: makemon.c mongets, makemon.c:2209-2219
#[test]
fn the_things_of_the_invocation_come_as_c_has_them() {
    for (kind, buc) in [
        (K::CANDELABRUM_OF_INVOCATION, Buc::Uncursed),
        (K::BELL_OF_OPENING, Buc::Uncursed),
        (K::SPE_BOOK_OF_THE_DEAD, Buc::Cursed),
    ] {
        let all = given(M::HILL_ORC, kind, 100);
        assert!(all.iter().all(|t| t.0 == buc), "{kind:?}");
    }
}

// C: mkobj.c mksobj, may_generate_eroded: not in the hero's first moment, but
// on a level that is being made
#[test]
fn gear_of_a_first_level_monster_may_be_eroded() {
    let mut w = hero();
    let mut eroded = |in_mklev| {
        w.in_mklev = in_mklev;
        let worn = |w: &SimulationWorld, things: &[ItemId]| {
            let item = |id: &ItemId| &w.arena.items[*id];
            let bad = things.iter().map(item);
            bad.filter(|i| i.erosion + i.obj.oeroded2 > 0).count()
        };
        (0..600)
            .map(|_| pack_of(&mut w, M::CAPTAIN, worn))
            .sum::<usize>()
    };
    assert_eq!(eroded(false), 0);
    assert!(eroded(true) > 0);
}

// ---- rnd_offensive_item, rnd_defensive_item, rnd_misc_item ----

/// The answers of `ask` for one `species`, 4000 times.
fn answers(
    w: &mut SimulationWorld,
    species: M,
    mut ask: impl FnMut(&mut SimulationWorld, ActorId) -> Option<K>,
) -> BTreeMap<Option<K>, usize> {
    let mon = make_with(w, species, MmFlags::NO_MINVENT);
    let mut out = BTreeMap::new();
    for _ in 0..4000 {
        *out.entry(ask(w, mon)).or_insert(0) += 1;
    }
    w.arena.actors.remove(mon);
    out
}

// C: muse.c rnd_offensive_item
#[test]
fn only_the_dangerous_attack_with_death_and_fire() {
    let mut w = hero();
    let captain = answers(&mut w, M::CAPTAIN, |w, m| w.rnd_offensive_item(m));
    for kind in [
        K::WAN_DEATH,
        K::WAN_STRIKING,
        K::POT_ACID,
        K::POT_CONFUSION,
        K::POT_BLINDNESS,
        K::POT_SLEEPING,
        K::POT_PARALYSIS,
        K::WAN_MAGIC_MISSILE,
        K::WAN_SLEEP,
        K::WAN_FIRE,
        K::WAN_COLD,
        K::WAN_LIGHTNING,
    ] {
        assert!(captain.contains_key(&Some(kind)), "{kind:?}: {captain:?}");
    }
    assert!(!captain.contains_key(&Some(K::SCR_EARTH)), "no helmet");
    let hill_orc = answers(&mut w, M::HILL_ORC, |w, m| w.rnd_offensive_item(m));
    for kind in [K::WAN_DEATH, K::WAN_SLEEP, K::WAN_LIGHTNING] {
        assert!(
            !hill_orc.contains_key(&Some(kind)),
            "{kind:?}: {hill_orc:?}"
        );
    }
    let xorn = answers(&mut w, M::XORN, |w, m| w.rnd_offensive_item(m));
    assert!(xorn.contains_key(&Some(K::SCR_EARTH)), "through walls");
    let jackal = answers(&mut w, M::JACKAL, |w, m| w.rnd_offensive_item(m));
    assert_eq!(jackal.into_keys().collect::<Vec<_>>(), [None]);
}

// C: muse.c rnd_defensive_item
#[test]
fn pestilence_heals_by_sickness_and_a_sphere_uses_nothing() {
    let mut w = hero();
    let pestilence = answers(&mut w, M::PESTILENCE, |w, m| w.rnd_defensive_item(m));
    assert!(pestilence.contains_key(&Some(K::POT_SICKNESS)));
    assert!(!pestilence.contains_key(&Some(K::POT_FULL_HEALING)));
    let captain = answers(&mut w, M::CAPTAIN, |w, m| w.rnd_defensive_item(m));
    for kind in [
        K::WAN_TELEPORTATION,
        K::SCR_TELEPORTATION,
        K::WAN_CREATE_MONSTER,
        K::SCR_CREATE_MONSTER,
        K::POT_FULL_HEALING,
        K::WAN_DIGGING,
    ] {
        assert!(captain.contains_key(&Some(kind)), "{kind:?}: {captain:?}");
    }
    assert!(!captain.contains_key(&None));
    let eye = answers(&mut w, M::FLOATING_EYE, |w, m| w.rnd_defensive_item(m));
    assert!(!eye.contains_key(&Some(K::WAN_DIGGING)) && eye.contains_key(&None));
    let sphere = answers(&mut w, M::FLAMING_SPHERE, |w, m| w.rnd_defensive_item(m));
    assert_eq!(sphere.into_keys().collect::<Vec<_>>(), [None], "explodes");
}

// C: muse.c rnd_defensive_item, muse.c:1235 and 1262
#[test]
fn magic_to_leave_is_rarer_where_it_fails() {
    let share = |w: &mut SimulationWorld, kinds: &[K]| {
        let all = answers(w, M::CAPTAIN, |w, m| w.rnd_defensive_item(m));
        let of = |k: &K| all.get(&Some(*k)).copied().unwrap_or(0);
        kinds.iter().map(of).sum::<usize>()
    };
    let teleports = [K::WAN_TELEPORTATION, K::SCR_TELEPORTATION];
    let mut w = hero();
    let (free, dig) = (share(&mut w, &teleports), share(&mut w, &[K::WAN_DIGGING]));
    // four of eleven, and one of eleven
    assert!((1300..1620).contains(&free), "{free}");
    assert!((290..440).contains(&dig), "{dig}");
    w.level.no_teleport = true;
    let held = share(&mut w, &teleports); // 2/11 + 2/11 * 4/11
    assert!((870..1110).contains(&held), "{held}");
    w.level.no_teleport = false;
    w.level.flags.sokoban_rules = true;
    let dig = share(&mut w, &[K::WAN_DIGGING]); // 1/41
    assert!((60..140).contains(&dig), "{dig}");
}

// C: muse.c rnd_misc_item
#[test]
fn only_the_weak_change_their_shape_and_the_dead_are_not_saved() {
    let mut w = hero();
    let mut misc = |species| answers(&mut w, species, |w, m| w.rnd_misc_item(m));
    let hill_orc = misc(M::HILL_ORC);
    for kind in [
        K::POT_POLYMORPH,
        K::WAN_POLYMORPH,
        K::AMULET_OF_LIFE_SAVING,
        K::POT_SPEED,
        K::WAN_SPEED_MONSTER,
        K::POT_INVISIBILITY,
        K::WAN_MAKE_INVISIBLE,
        K::POT_GAIN_LEVEL,
    ] {
        assert!(hill_orc.contains_key(&Some(kind)), "{kind:?}: {hill_orc:?}");
    }
    let lich = misc(M::LICH);
    for kind in [K::POT_POLYMORPH, K::AMULET_OF_LIFE_SAVING] {
        assert!(!lich.contains_key(&Some(kind)), "{kind:?}: {lich:?}");
    }
}

// C: muse.c rnd_misc_item, muse.c:2682
#[test]
fn a_peaceful_monster_does_not_hide_from_a_hero() {
    let mut w = hero();
    let mon = make_with(&mut w, M::HILL_ORC, MmFlags::NO_MINVENT);
    w.arena.actors[mon].is_peaceful = true;
    let hides = [K::POT_INVISIBILITY, K::WAN_MAKE_INVISIBLE];
    for _ in 0..1000 {
        let kind = w.rnd_misc_item(mon);
        assert!(!kind.is_some_and(|k| hides.contains(&k)), "{kind:?}");
    }
}

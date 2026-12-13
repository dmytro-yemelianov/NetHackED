//! G2: weapons in a monster's hand (C weapon.c). The calls of the traces come
//! first; below them the lines of C that no trace reaches
//! (`tests/oracle/coverage.tsv`), each with its place in C.

#[path = "support/gear.rs"]
mod gear;
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/replay.rs"]
mod replay;
use gear::{blind_hero, give, give_worn, monster, said, worn};
use nethacked_arena::{ActorId, ActorSex, ActorSpecies, CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_sim::mgear::*;
use nethacked_sim::mon_types::Launcher;
use nethacked_sim::oracle::Draw;
use nethacked_sim::{Buc, SimulationWorld};
use pack_hero::hero;

/// Every trace with a call of C `mon_wield_item`.
const WIELD: [&str; 10] = [
    "items-wield",
    "items-wield-giant",
    "items-wield-silver",
    "items-wield-throw",
    "items-wear",
    "items-wear-mithril",
    "items-wear-magic",
    "items-meat-metal",
    "items-pickup",
    "death-belongings",
];

#[test]
fn every_recorded_mon_wield_item_agrees() {
    let r = replay::replay("mon_wield_item", &WIELD);
    assert_eq!(r.calls, 516);
    assert_eq!(r.differed, Vec::<String>::new());
}

fn check(w: &mut SimulationWorld, mon: ActorId, wants: u8) {
    w.arena.actors[mon].mon.weapon_check = wants;
}

/// The monster, wanting `wants`, tries to wield: whether it took time, and
/// what the hero is told.
fn wield(w: &mut SimulationWorld, mon: ActorId, wants: u8) -> (bool, Vec<String>) {
    check(w, mon, wants);
    let mut took = false;
    let lines = said(w, |w, ev| took = w.mon_wield_item(mon, ev));
    (took, lines)
}

/// A monster next to the hero, alone, with new uncursed objects in its pack.
fn armed(w: &mut SimulationWorld, name: &str, kinds: &[K]) -> (ActorId, Vec<ItemId>) {
    let hero = w.player_id;
    w.arena.actors.retain(|id, _| id == hero);
    let mon = monster(w, name, 11);
    let mut ids = Vec::new();
    for kind in kinds {
        w.makeknown(*kind);
        ids.push(give(w, mon, *kind, Buc::Uncursed, 0));
    }
    (mon, ids)
}

/// C `obj->corpsenm`, by the C name of the species.
fn of_species(w: &mut SimulationWorld, obj: ItemId, species: &str) {
    let species = CorpseSpecies::Vanilla(species.into());
    let item = &mut w.arena.items[obj];
    if item.corpse_species.is_some() {
        item.corpse_species = Some(species.clone());
    }
    item.obj.corpsenm = Some(species);
}

/// The monster believes the hero on the square `x`, 5.
fn aims_at(w: &mut SimulationWorld, mon: ActorId, x: usize) {
    let m = &mut w.arena.actors[mon].mon;
    (m.mux, m.muy) = (x as i16, 5);
}

// C: weapon.c:729-737, 885-894, 929
#[test]
fn an_orc_wields_its_best_weapon() {
    let mut w = hero();
    let kinds = [K::ORCISH_DAGGER, K::TWO_HANDED_SWORD, K::SCIMITAR];
    let (orc, ids) = armed(&mut w, "hill orc", &kinds);
    let (took, lines) = wield(&mut w, orc, NEED_HTH_WEAPON);
    assert!(took);
    assert_eq!(lines, ["The hill orc wields a two-handed sword!"]);
    let m = &w.arena.actors[orc].mon;
    assert_eq!((m.mw, m.weapon_check), (Some(ids[1]), NEED_WEAPON));
    assert_eq!(worn(&w, ids[1]), WornMask::W_WEP.bits());
    // it has the best one already: no time, no word
    assert_eq!(wield(&mut w, orc, NEED_HTH_WEAPON), (false, vec![]));
    assert_eq!(w.arena.actors[orc].mon.weapon_check, NEED_WEAPON);
}

// C: weapon.c:710, 733
#[test]
fn a_shield_forbids_a_two_handed_sword() {
    let mut w = hero();
    let (orc, ids) = armed(&mut w, "hill orc", &[K::TWO_HANDED_SWORD, K::SCIMITAR]);
    give_worn(
        &mut w,
        orc,
        K::SMALL_SHIELD,
        Buc::Uncursed,
        0,
        WornMask::W_ARMS,
    );
    assert_eq!(w.select_hwep(orc), Some(ids[1]));
    // a weak monster has no use for it either
    let (kobold, ids) = armed(&mut w, "kobold", &[K::TWO_HANDED_SWORD]);
    assert_eq!(w.select_hwep(kobold), None);
    assert_eq!(
        w.arena.items[ids[0]].location,
        ItemLocation::CarriedBy(kobold)
    );
    assert_eq!(wield(&mut w, kobold, NEED_HTH_WEAPON), (false, vec![]));
    assert_eq!(w.arena.actors[kobold].mon.weapon_check, NEED_WEAPON);
}

// C: weapon.c:734-735, 575-576; mondata.c mon_hates_silver
#[test]
fn a_silver_weapon_is_refused_by_a_demon() {
    let mut w = hero();
    let (devil, ids) = armed(&mut w, "horned devil", &[K::SILVER_SABER, K::DAGGER]);
    assert_eq!(w.select_hwep(devil), Some(ids[1]));
    let (orc, ids) = armed(&mut w, "hill orc", &[K::SILVER_SABER, K::DAGGER]);
    assert_eq!(w.select_hwep(orc), Some(ids[0]));
    // a vampire in the shape of an orc hates it still
    let vampire = Some(ActorSpecies::Vanilla("VAMPIRE".into()));
    w.arena.actors[orc].mon.cham = vampire;
    assert_eq!(w.select_hwep(orc), Some(ids[1]));
}

// C: weapon.c:721-722
#[test]
fn a_giant_prefers_a_club() {
    let mut w = hero();
    let kinds = [K::TWO_HANDED_SWORD, K::CLUB];
    let (giant, ids) = armed(&mut w, "stone giant", &kinds);
    assert_eq!(w.select_hwep(giant), Some(ids[1]));
    let (orc, ids) = armed(&mut w, "hill orc", &kinds);
    assert_eq!(w.select_hwep(orc), Some(ids[0]));
}

// C: weapon.c:723-724
#[test]
fn the_balrog_takes_its_whip_to_an_armed_hero() {
    let mut w = hero();
    let (balrog, ids) = armed(&mut w, "Balrog", &[K::BROADSWORD, K::BULLWHIP]);
    assert_eq!(w.select_hwep(balrog), Some(ids[0]));
    let dagger = pack_hero::carry_spe(&mut w, K::DAGGER, Buc::Uncursed, 0);
    w.setworn(Some(dagger), WornMask::W_WEP);
    assert_eq!(w.select_hwep(balrog), Some(ids[1]));
}

// C: weapon.c:713-719
#[test]
fn an_artifact_comes_before_everything_else() {
    let mut w = hero();
    let (orc, ids) = armed(
        &mut w,
        "hill orc",
        &[K::TSURUGI, K::LONG_SWORD, K::TWO_HANDED_SWORD],
    );
    w.arena.items[ids[1]].artifact_id = Some("ART_EXCALIBUR".into());
    assert_eq!(w.select_hwep(orc), Some(ids[1]));
    w.arena.items[ids[1]].artifact_id = None;
    w.arena.items[ids[0]].artifact_id = Some("ART_TSURUGI_OF_MURAMASA".into());
    assert_eq!(w.select_hwep(orc), Some(ids[0]));
    // two hands, and one holds a shield
    give_worn(
        &mut w,
        orc,
        K::SMALL_SHIELD,
        Buc::Uncursed,
        0,
        WornMask::W_ARMS,
    );
    assert_eq!(w.select_hwep(orc), Some(ids[1]));
}

// C: weapon.c:485-488, 730-732
#[test]
fn only_a_cockatrice_corpse_is_a_weapon_and_only_in_gloves() {
    let mut w = hero();
    let (orc, ids) = armed(&mut w, "hill orc", &[K::CORPSE, K::DAGGER]);
    let gloves = give(&mut w, orc, K::LEATHER_GLOVES, Buc::Uncursed, 0);
    of_species(&mut w, ids[0], "COCKATRICE");
    assert_eq!(w.select_hwep(orc), Some(ids[1]), "bare hands");
    w.arena.items[gloves].obj.owornmask = WornMask::W_ARMG.bits();
    w.arena.actors[orc].mon.misc_worn_check |= WornMask::W_ARMG.bits();
    assert_eq!(w.select_hwep(orc), Some(ids[0]), "gloves");
    of_species(&mut w, ids[0], "NEWT");
    assert_eq!(w.select_hwep(orc), Some(ids[1]), "the corpse of a newt");
}

// C: weapon.c:817-847
#[test]
fn a_digger_takes_a_pick_and_a_woodcutter_an_axe() {
    let all = [K::PICK_AXE, K::DWARVISH_MATTOCK, K::BATTLE_AXE, K::AXE];
    let (pick, mattock, battle, axe) = (Some(0), Some(1), Some(2), Some(3));
    // wanted, carried, with a shield: what it takes
    let cases: [(u8, &[usize], bool, Option<usize>); 14] = [
        (NEED_PICK_AXE, &[0, 1], false, pick),
        (NEED_PICK_AXE, &[1], false, mattock),
        (NEED_PICK_AXE, &[1], true, None),
        (NEED_AXE, &[2, 3], false, battle),
        (NEED_AXE, &[2, 3], true, axe),
        (NEED_AXE, &[3], false, axe),
        (NEED_AXE, &[2], true, None),
        (NEED_PICK_OR_AXE, &[0, 1, 2, 3], false, mattock),
        (NEED_PICK_OR_AXE, &[0, 2, 3], false, battle),
        (NEED_PICK_OR_AXE, &[0, 1, 2, 3], true, pick),
        (NEED_PICK_OR_AXE, &[1, 2, 3], true, axe),
        (NEED_PICK_OR_AXE, &[3, 0], false, pick),
        (NEED_PICK_OR_AXE, &[3], false, axe),
        (7, &[0, 1, 2, 3], false, None), // C: impossible()
    ];
    for (wants, carried, shield, want) in cases {
        let mut w = hero();
        let (dwarf, _) = armed(&mut w, "dwarf", &[]);
        if shield {
            give_worn(
                &mut w,
                dwarf,
                K::SMALL_SHIELD,
                Buc::Uncursed,
                0,
                WornMask::W_ARMS,
            );
        }
        for i in carried {
            w.makeknown(all[*i]);
            give(&mut w, dwarf, all[*i], Buc::Uncursed, 0);
        }
        let (took, lines) = wield(&mut w, dwarf, wants);
        assert_eq!(took, want.is_some(), "{wants} {carried:?} {shield}");
        let held = w.arena.actors[dwarf].mon.mw.and_then(|id| w.otyp(id));
        assert_eq!(held, want.map(|i| all[i]), "{wants} {carried:?} {shield}");
        // it only wants to dig
        assert!(lines
            .iter()
            .all(|l| l.starts_with("The dwarf wields a") && l.ends_with('.')));
    }
}

// C: weapon.c:807-808
#[test]
fn who_wants_no_weapon_takes_none() {
    let mut w = hero();
    let (orc, _) = armed(&mut w, "hill orc", &[K::SCIMITAR]);
    assert_eq!(wield(&mut w, orc, NO_WEAPON_WANTED), (false, vec![]));
    let m = &w.arena.actors[orc].mon;
    assert_eq!((m.mw, m.weapon_check), (None, NO_WEAPON_WANTED));
}

// C: weapon.c:861-884
#[test]
fn a_welded_weapon_costs_the_turn() {
    // what is welded, what it wants instead, the two lines
    let cases = [
        (
            (K::DAGGER, Buc::Cursed, NEED_HTH_WEAPON, K::SCIMITAR),
            [
                "The hill orc tries to wield a scimitar.",
                "The hill orc's dagger is welded to his hand!",
            ],
        ),
        (
            (K::TWO_HANDED_SWORD, Buc::Cursed, NEED_PICK_AXE, K::PICK_AXE),
            [
                "Since the hill orc's weapon is welded to his hands,",
                "the hill orc cannot wield that pick-axe.",
            ],
        ),
    ];
    for ((held, buc, wants, other), want) in cases {
        let mut w = hero();
        let (orc, _) = armed(&mut w, "hill orc", &[]);
        w.arena.actors[orc].sex = Some(ActorSex::Male);
        w.makeknown(held);
        w.makeknown(other);
        let mw = give_worn(&mut w, orc, held, buc, 0, WornMask::W_WEP);
        give(&mut w, orc, other, Buc::Uncursed, 0);
        let (took, lines) = wield(&mut w, orc, wants);
        assert!(took);
        assert_eq!(lines, want);
        let m = &w.arena.actors[orc].mon;
        assert_eq!((m.mw, m.weapon_check), (Some(mw), NO_WEAPON_WANTED));
        assert!(w.arena.items[mw].obj.bknown);
    }
}

// C: weapon.c:862, 880: the hero learns nothing of what she does not see
#[test]
fn a_blind_hero_does_not_learn_of_the_weld() {
    let mut w = hero();
    let (orc, _) = armed(&mut w, "hill orc", &[K::SCIMITAR]);
    let mw = give_worn(&mut w, orc, K::DAGGER, Buc::Cursed, 0, WornMask::W_WEP);
    blind_hero(&mut w);
    assert_eq!(wield(&mut w, orc, NEED_HTH_WEAPON), (true, vec![]));
    assert!(!w.arena.items[mw].obj.bknown);
    assert_eq!(w.arena.actors[orc].mon.weapon_check, NO_WEAPON_WANTED);
}

// C: weapon.c:868-869 mhis, mondata.c:1191-1207
#[test]
fn the_pronoun_of_a_welded_monster() {
    for (draw, his) in [(0, "his"), (1, "her"), (2, "its"), (3, "their")] {
        let mut w = hero();
        let (orc, _) = armed(&mut w, "hill orc", &[K::SCIMITAR]);
        w.arena.actors[orc].sex = Some(ActorSex::Female);
        give_worn(&mut w, orc, K::DAGGER, Buc::Cursed, 0, WornMask::W_WEP);
        let sober = wield(&mut w, orc, NEED_HTH_WEAPON).1;
        assert!(sober[1].ends_with("welded to her hand!"), "{sober:?}");
        w.hero.afflictions.transient.hallucinating = 100;
        w.attach_tape(vec![Draw {
            func: "rn2".into(),
            args: vec![4],
            result: draw,
            site: "pronoun_gender".into(),
        }]);
        let lines = wield(&mut w, orc, NEED_HTH_WEAPON).1;
        assert!(lines[1].contains(&format!("welded to {his} ")), "{lines:?}");
    }
}

// C: weapon.c:899-916
#[test]
fn a_cursed_weapon_welds_itself() {
    for (kind, want) in [
        (
            K::SCIMITAR,
            "The scimitar welds itself to the hill orc's hand!",
        ),
        (
            K::TWO_HANDED_SWORD,
            "The two-handed sword welds itself to the hill orc's hands!",
        ),
    ] {
        let mut w = hero();
        let (orc, ids) = armed(&mut w, "hill orc", &[kind]);
        w.arena.items[ids[0]].buc = Buc::Cursed;
        let (took, lines) = wield(&mut w, orc, NEED_HTH_WEAPON);
        assert!(took);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[1], want);
        assert!(w.arena.items[ids[0]].obj.bknown);
    }
}

// C: weapon.c:592-604, 895-897
#[test]
fn an_aklys_is_tied_to_the_hand() {
    let mut w = hero();
    let (orc, ids) = armed(&mut w, "hill orc", &[K::AKLYS, K::DAGGER]);
    aims_at(&mut w, orc, 10);
    assert_eq!(w.select_rwep(orc), (Some(ids[0]), Launcher::Item(ids[0])));
    let (took, lines) = wield(&mut w, orc, NEED_RANGED_WEAPON);
    assert!(took);
    let want = [
        "The hill orc wields an aklys!",
        "The hill orc secures the tether on the aklys.",
    ];
    assert_eq!(lines, want);
    // BOLT_LIM / 2 squares is as far as it flies
    aims_at(&mut w, orc, 15);
    assert_eq!(w.select_rwep(orc).0, Some(ids[0]));
    aims_at(&mut w, orc, 16);
    assert_eq!(w.select_rwep(orc), (Some(ids[1]), Launcher::NoneNeeded));
    assert!(w.autoreturn_weapon(ids[0]).is_some());
    assert!(w.autoreturn_weapon(ids[1]).is_none());
}

// C: weapon.c:560-584
#[test]
fn a_polearm_is_for_a_hero_two_squares_away() {
    let mut w = hero();
    let (orc, ids) = armed(&mut w, "hill orc", &[K::HALBERD, K::DAGGER]);
    aims_at(&mut w, orc, 8);
    assert_eq!(w.select_rwep(orc), (Some(ids[0]), Launcher::Item(ids[0])));
    aims_at(&mut w, orc, 7);
    assert_eq!(w.select_rwep(orc), (Some(ids[1]), Launcher::NoneNeeded));
    // its weapon is welded and it knows
    aims_at(&mut w, orc, 10);
    give_worn(&mut w, orc, K::MACE, Buc::Cursed, 0, WornMask::W_WEP);
    check(&mut w, orc, NO_WEAPON_WANTED);
    assert_eq!(w.select_rwep(orc), (Some(ids[1]), Launcher::NoneNeeded));
    check(&mut w, orc, NEED_WEAPON);
    assert_eq!(w.select_rwep(orc).0, Some(ids[0]));
}

// C: weapon.c:562-565
#[test]
fn snickersnee_strikes_from_afar() {
    let mut w = hero();
    let (orc, ids) = armed(&mut w, "hill orc", &[K::HALBERD]);
    let sword = give_worn(&mut w, orc, K::KATANA, Buc::Uncursed, 0, WornMask::W_WEP);
    aims_at(&mut w, orc, 10);
    assert_eq!(w.select_rwep(orc).0, Some(ids[0]));
    w.arena.items[sword].artifact_id = Some("ART_SNICKERSNEE".into());
    assert_eq!(w.select_rwep(orc), (Some(sword), Launcher::Item(sword)));
}

// C: weapon.c:543-547
#[test]
fn a_kop_throws_pies_and_a_giant_boulders() {
    let mut w = hero();
    let kinds = [K::DAGGER, K::CREAM_PIE, K::BOULDER, K::EGG];
    for (name, want) in [
        ("Keystone Kop", 1),
        ("stone giant", 2),
        ("hill orc", 0),
        // a cockatrice's egg comes before them all
        ("cockatrice egg", 3),
    ] {
        let egg = name == "cockatrice egg";
        let (mon, ids) = armed(&mut w, if egg { "stone giant" } else { name }, &kinds);
        of_species(&mut w, ids[3], if egg { "COCKATRICE" } else { "NEWT" });
        assert_eq!(
            w.select_rwep(mon),
            (Some(ids[want]), Launcher::NoneNeeded),
            "{name}"
        );
    }
}

// C: weapon.c:631-665
#[test]
fn arrows_need_the_best_bow() {
    let mut w = hero();
    let (orc, ids) = armed(&mut w, "hill orc", &[K::ARROW, K::DART]);
    assert_eq!(w.select_rwep(orc), (Some(ids[1]), Launcher::NoneNeeded));
    for bow in [K::ORCISH_BOW, K::BOW, K::ELVEN_BOW, K::YUMI] {
        let bow = give(&mut w, orc, bow, Buc::Uncursed, 0);
        assert_eq!(w.select_rwep(orc), (Some(ids[0]), Launcher::Item(bow)));
    }
    // a welded sword leaves no hand for the bow
    give_worn(&mut w, orc, K::SCIMITAR, Buc::Cursed, 0, WornMask::W_WEP);
    check(&mut w, orc, NO_WEAPON_WANTED);
    // nor for a dart: its oc_skill is negative too (648-650)
    assert_eq!(w.select_rwep(orc).0, None);
    let dagger = give(&mut w, orc, K::DAGGER, Buc::Uncursed, 0);
    assert_eq!(w.select_rwep(orc).0, Some(dagger));
}

// C: weapon.c:641-647
#[test]
fn bolts_need_a_crossbow_and_rocks_a_sling() {
    for (missile, launcher) in [(K::CROSSBOW_BOLT, K::CROSSBOW), (K::ROCK, K::SLING)] {
        let mut w = hero();
        let (orc, ids) = armed(&mut w, "hill orc", &[missile]);
        assert_eq!(w.select_rwep(orc).0, None, "{missile:?}");
        let launcher = give(&mut w, orc, launcher, Buc::Uncursed, 0);
        assert_eq!(w.select_rwep(orc), (Some(ids[0]), Launcher::Item(launcher)));
        // the propellor is what the monster takes in hand
        assert!(wield(&mut w, orc, NEED_RANGED_WEAPON).0);
        assert_eq!(w.arena.actors[orc].mon.mw, Some(launcher));
    }
}

// C: weapon.c:615-625
#[test]
fn a_gem_flies_from_a_sling_unless_the_monster_likes_it() {
    let mut w = hero();
    let (kobold, ids) = armed(&mut w, "kobold", &[K::DART, K::RUBY, K::SLING]);
    let gems = w.ruleset.monster("kobold").unwrap();
    assert!(!nethacked_data::mondata::likes_gems(gems));
    assert_eq!(
        w.select_rwep(kobold),
        (Some(ids[1]), Launcher::Item(ids[2]))
    );
    let (dwarf, ids) = armed(&mut w, "dwarf", &[K::DART, K::RUBY, K::SLING]);
    let gems = w.ruleset.monster("dwarf").unwrap();
    assert!(nethacked_data::mondata::likes_gems(gems));
    assert_eq!(w.select_rwep(dwarf), (Some(ids[0]), Launcher::NoneNeeded));
}

// C: weapon.c:657-670
#[test]
fn a_cursed_loadstone_is_not_thrown() {
    let mut w = hero();
    let (dwarf, ids) = armed(&mut w, "dwarf", &[K::LOADSTONE, K::LOADSTONE, K::SLING]);
    let launcher = Launcher::Item(ids[2]);
    w.arena.items[ids[1]].buc = Buc::Cursed; // the first in the pack
    assert_eq!(w.select_rwep(dwarf), (Some(ids[0]), launcher));
    w.arena.items[ids[0]].buc = Buc::Cursed;
    assert_eq!(w.select_rwep(dwarf), (None, Launcher::NoneNeeded));
}

// C: weapon.c:661-665
#[test]
fn an_artifact_or_a_welded_dagger_is_not_thrown() {
    let mut w = hero();
    let (orc, ids) = armed(&mut w, "hill orc", &[K::KNIFE, K::ELVEN_DAGGER]);
    assert_eq!(w.select_rwep(orc).0, Some(ids[1]));
    w.arena.items[ids[1]].artifact_id = Some("ART_STING".into());
    assert_eq!(w.select_rwep(orc).0, Some(ids[0]));
    w.arena.items[ids[1]].artifact_id = None;
    w.arena.items[ids[1]].buc = Buc::Cursed;
    w.arena.items[ids[1]].obj.owornmask = WornMask::W_WEP.bits();
    w.arena.actors[orc].mon.mw = Some(ids[1]);
    assert_eq!(w.select_rwep(orc).0, Some(ids[0]));
}

// C: weapon.c:680-688
#[test]
fn every_monster_knows_how_to_throw_a_dagger() {
    let mut w = hero();
    let kinds = [
        K::DAGGER,
        K::DART,
        K::CREAM_PIE,
        K::AKLYS,
        K::BOULDER,
        K::SCIMITAR,
    ];
    let (_, ids) = armed(&mut w, "hill orc", &kinds);
    let throws: Vec<bool> = ids.iter().map(|id| w.monmightthrowwep(*id)).collect();
    assert_eq!(throws, [true, true, true, false, false, false]);
}

// C: weapon.c:751-778
#[test]
fn who_has_no_hands_drops_the_weapon() {
    let mut w = hero();
    let (jackal, ids) = armed(&mut w, "jackal", &[K::ORCISH_DAGGER]);
    assert!(said(&mut w, |w, ev| w.possibly_unwield(jackal, true, ev)).is_empty());
    w.arena.items[ids[0]].obj.owornmask = WornMask::W_WEP.bits();
    w.arena.actors[jackal].mon.mw = Some(ids[0]);
    let at = w.arena.actors[jackal].coord;
    let lying = pack_hero::new_object(
        &mut w,
        K::ORCISH_DAGGER,
        ItemLocation::Floor(at),
        Buc::Uncursed,
        0,
    );
    let lines = said(&mut w, |w, ev| w.possibly_unwield(jackal, true, ev));
    assert_eq!(lines, ["The jackal drops an orcish dagger."]);
    let m = &w.arena.actors[jackal].mon;
    assert_eq!((m.mw, m.weapon_check), (None, NO_WEAPON_WANTED));
    // it merges with the one that lay there
    let floor = w.arena.items_at_floor(at);
    assert_eq!(floor.len(), 1, "{floor:?}");
    assert_eq!(w.arena.items[floor[0]].quantity, 2);
    assert!(floor[0] == lying || floor[0] == ids[0]);
    assert_eq!(worn(&w, floor[0]), 0);
}

// C: weapon.c:756-760, 792-793
#[test]
fn a_robbed_monster_looks_for_a_weapon() {
    let mut w = hero();
    let (orc, _) = armed(&mut w, "hill orc", &[]);
    let mask = WornMask::W_WEP;
    let dagger = give_worn(&mut w, orc, K::DAGGER, Buc::Uncursed, 0, mask);
    // it holds it still: it thinks again
    check(&mut w, orc, NO_WEAPON_WANTED);
    w.possibly_unwield(orc, false, &mut Vec::new());
    let m = &w.arena.actors[orc].mon;
    assert_eq!((m.mw, m.weapon_check), (Some(dagger), NEED_WEAPON));
    // welded, and it knows
    w.arena.items[dagger].buc = Buc::Cursed;
    check(&mut w, orc, NO_WEAPON_WANTED);
    w.possibly_unwield(orc, false, &mut Vec::new());
    assert_eq!(w.arena.actors[orc].mon.weapon_check, NO_WEAPON_WANTED);
    // gone
    w.arena.items[dagger].location = ItemLocation::Limbo;
    w.possibly_unwield(orc, false, &mut Vec::new());
    let m = &w.arena.actors[orc].mon;
    assert_eq!((m.mw, m.weapon_check), (None, NEED_WEAPON));
}

/// Sunsword in the pack of an orc.
fn sunsword(w: &mut SimulationWorld) -> (ActorId, ItemId) {
    let (orc, ids) = armed(w, "hill orc", &[K::LONG_SWORD]);
    w.arena.items[ids[0]].artifact_id = Some("ART_SUNSWORD".into());
    (orc, ids[0])
}

// C: weapon.c:918-923, 1819-1824
#[test]
fn sunsword_shines_while_it_is_wielded() {
    for (buc, how) in [
        (Buc::Blessed, "brilliantly"),
        (Buc::Uncursed, "brightly"),
        (Buc::Cursed, "dimly"),
    ] {
        let mut w = hero();
        let (orc, sword) = sunsword(&mut w);
        w.arena.items[sword].buc = buc;
        let (took, lines) = wield(&mut w, orc, NEED_HTH_WEAPON);
        assert!(took);
        let want = format!(" shines {how} in the hill orc's hand!");
        assert!(lines.last().unwrap().ends_with(&want), "{lines:?}");
        assert!(w.arena.items[sword].obj.lamplit);
        let lines = said(&mut w, |w, ev| w.mwepgone(orc, ev));
        let want = " in the hill orc's hand stops shining.";
        assert_eq!(lines.len(), 1);
        assert!(lines[0].ends_with(want), "{lines:?}");
        assert!(!w.arena.items[sword].obj.lamplit);
    }
}

// C: weapon.c:924-927
#[test]
#[ignore = "waits for lane sight (S1): canseemon of an invisible monster"]
fn an_unseen_hand_takes_sunsword() {
    let mut w = hero();
    let (orc, sword) = sunsword(&mut w);
    w.arena.actors[orc].mon.minvis = true;
    let (took, lines) = wield(&mut w, orc, NEED_HTH_WEAPON);
    assert!(took);
    assert_eq!(lines, ["Light begins shining nearby."]);
    assert!(w.arena.items[sword].obj.lamplit);
}

// C: weapon.c:894, 902, 913, 921, 924, 927 and 764 in Ukrainian
#[test]
fn the_lines_are_ukrainian_too() {
    let mut w = hero();
    w.set_locale(nethacked_types::Locale::Uk);
    let (orc, ids) = armed(&mut w, "hill orc", &[K::AKLYS]);
    aims_at(&mut w, orc, 10);
    w.arena.items[ids[0]].buc = Buc::Cursed;
    let mut lines = wield(&mut w, orc, NEED_RANGED_WEAPON).1;
    give(&mut w, orc, K::SCIMITAR, Buc::Uncursed, 0);
    lines.extend(wield(&mut w, orc, NEED_HTH_WEAPON).1);
    give(&mut w, orc, K::PICK_AXE, Buc::Uncursed, 0);
    lines.extend(wield(&mut w, orc, NEED_PICK_AXE).1);
    assert_eq!(lines.len(), 7, "{lines:?}");
    for line in &lines {
        let latin = line.chars().filter(char::is_ascii_alphabetic).count();
        assert_eq!(latin, 0, "{line}");
    }
}

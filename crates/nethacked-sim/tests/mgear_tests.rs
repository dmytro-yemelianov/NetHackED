//! G1: a monster's armor, its pack and its saddle (C worn.c, steal.c, steed.c).
//! The calls of the traces come first; below them the lines of C that no trace
//! reaches (`tests/oracle/coverage.tsv`), each with its place in C.

use nethacked_arena::{ActorId, HowLost, ItemId, ItemLocation, MSpeed};
use nethacked_data::{ItemKindId as K, MResist, WornMask};
use nethacked_sim::oracle::Draw;
use nethacked_sim::{Buc, SimulationWorld};

#[path = "support/gear.rs"]
mod gear;
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/replay.rs"]
mod replay;
use gear::{give, give_worn, monster, said, worn};
use pack_hero::hero;

/// Every trace with a call of C `m_dowear`.
const WEAR: [&str; 14] = [
    "items-wear",
    "items-wear-mithril",
    "items-wear-magic",
    "items-meat-metal",
    "items-pickup",
    "items-wield",
    "items-wield-giant",
    "items-wield-silver",
    "items-wield-throw",
    "death-belongings",
    "death-lifesaving",
    "death-vampire",
    "makemon-random",
    "makemon-all",
];

#[test]
fn every_recorded_m_dowear_agrees() {
    let r = replay::replay("m_dowear", &WEAR);
    assert_eq!(r.calls, 775);
    assert_eq!(r.differed, Vec::<String>::new());
    // the rest needs the sight and the names of lane `sight`
    let stubs: Vec<&str> = r.held_back.keys().map(String::as_str).collect();
    assert!(stubs.iter().all(|s| ["cansee", "monster_view"].contains(s)));
    assert!(r.agreed >= 761);
}

/// The monster dresses in its turn; what the hero is told. It is over at once.
fn dress(w: &mut SimulationWorld, mon: ActorId) -> Vec<String> {
    let lines = said(w, |w, ev| w.m_dowear(mon, false, ev));
    let m = &mut w.arena.actors[mon].mon;
    (m.mfrozen, m.mcanmove) = (0, true);
    lines
}

// C: worn.c:924-960
#[test]
fn the_message_names_old_and_new_armor() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let pot = give(&mut w, orc, K::DENTED_POT, Buc::Uncursed, 0);
    let first = dress(&mut w, orc);
    assert_eq!(first, ["The hill orc puts on a dented pot."]);
    let helm = give(&mut w, orc, K::DWARVISH_IRON_HELM, Buc::Uncursed, 0);
    w.makeknown(K::DWARVISH_IRON_HELM);
    let lines = said(&mut w, |w, ev| w.m_dowear(orc, false, ev));
    let want = "The hill orc removes a dented pot and puts on a dwarvish iron helm.";
    assert_eq!(lines, [want]);
    assert_eq!(worn(&w, pot), 0);
    assert_eq!(worn(&w, helm), WornMask::W_ARMH.bits());
    let m = &w.arena.actors[orc].mon;
    assert_eq!(m.misc_worn_check, WornMask::W_ARMH.bits());
    // a pot comes off in no time, a helm takes 1 turn
    assert_eq!((m.mfrozen, m.mcanmove), (1, false));
}

// C: worn.c:941-949
#[test]
fn a_better_one_of_the_same_look_is_another() {
    for (kind, look) in [
        (K::ORCISH_HELM, "an orcish helm"),
        (K::DENTED_POT, "a dented pot"),
    ] {
        let mut w = hero();
        w.makeknown(kind);
        let orc = monster(&mut w, "hill orc", 11);
        give_worn(&mut w, orc, kind, Buc::Uncursed, 0, WornMask::W_ARMH);
        give(&mut w, orc, kind, Buc::Uncursed, 2);
        let (_, name) = look.split_once(' ').unwrap();
        let want = format!("The hill orc removes {look} and puts on another {name}.");
        assert_eq!(dress(&mut w, orc), [want]);
    }
}

// C: worn.c:913-918, 956-960
#[test]
fn a_suit_under_a_cloak_takes_two_turns_more() {
    for (cloak, delay) in [(false, 3 + 1), (true, 3 + 1 + 2)] {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        // leather armor takes 3 turns, a mithril-coat 1
        let mask = WornMask::W_ARM;
        give_worn(&mut w, orc, K::LEATHER_ARMOR, Buc::Uncursed, 0, mask);
        if cloak {
            let mask = WornMask::W_ARMC;
            give_worn(&mut w, orc, K::ORCISH_CLOAK, Buc::Uncursed, 0, mask);
        }
        give(&mut w, orc, K::DWARVISH_MITHRIL_COAT, Buc::Uncursed, 0);
        w.m_dowear(orc, false, &mut Vec::new());
        assert_eq!(w.arena.actors[orc].mon.mfrozen, delay, "cloak {cloak}");
    }
}

// C: worn.c:924, makemon-all: nothing is said and no time passes
#[test]
fn a_new_monster_dresses_at_once_and_silently() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let mail = give(&mut w, orc, K::PLATE_MAIL, Buc::Uncursed, 0);
    let helm = give(&mut w, orc, K::ORCISH_HELM, Buc::Uncursed, 0);
    let lines = said(&mut w, |w, ev| w.m_dowear(orc, true, ev));
    assert!(lines.is_empty(), "{lines:?}");
    let m = &w.arena.actors[orc].mon;
    assert_eq!((m.mfrozen, m.mcanmove), (0, true));
    assert_eq!(worn(&w, mail), WornMask::W_ARM.bits());
    assert_eq!(worn(&w, helm), WornMask::W_ARMH.bits());
}

// C: worn.c:771-775
#[test]
fn a_mummy_wears_its_wrapping() {
    for (creation, wears) in [(true, true), (false, false)] {
        let mut w = hero();
        let mummy = monster(&mut w, "human mummy", 11);
        let wrapping = give(&mut w, mummy, K::MUMMY_WRAPPING, Buc::Uncursed, 0);
        w.m_dowear(mummy, creation, &mut Vec::new());
        assert_eq!(worn(&w, wrapping) != 0, wears, "creation {creation}");
    }
}

// C: worn.c:850-852: the only cloak for what is bigger than a human
#[test]
fn a_giant_wears_a_wrapping_but_no_other_cloak() {
    let mut w = hero();
    let giant = monster(&mut w, "hill giant", 11);
    let wrapping = give(&mut w, giant, K::MUMMY_WRAPPING, Buc::Uncursed, 0);
    let cloak = give(&mut w, giant, K::CLOAK_OF_PROTECTION, Buc::Uncursed, 3);
    let mail = give(&mut w, giant, K::PLATE_MAIL, Buc::Uncursed, 0);
    let shirt = give(&mut w, giant, K::T_SHIRT, Buc::Uncursed, 0);
    w.m_dowear(giant, true, &mut Vec::new());
    assert_eq!(worn(&w, wrapping), WornMask::W_ARMC.bits());
    assert_eq!([cloak, mail, shirt].map(|id| worn(&w, id)), [0, 0, 0]);
}

// C: worn.c:1364-1367
#[test]
fn a_hobbit_wears_elven_mithril() {
    let mut w = hero();
    let hobbit = monster(&mut w, "hobbit", 11);
    let dwarvish = give(&mut w, hobbit, K::DWARVISH_MITHRIL_COAT, Buc::Uncursed, 0);
    let elven = give(&mut w, hobbit, K::ELVEN_MITHRIL_COAT, Buc::Uncursed, 0);
    w.m_dowear(hobbit, true, &mut Vec::new());
    assert_eq!(worn(&w, dwarvish), 0, "too big for a hobbit");
    assert_eq!(worn(&w, elven), WornMask::W_ARM.bits());
    assert_eq!(w.racial_exception(hobbit, elven), 1);
    assert_eq!(w.racial_exception(hobbit, dwarvish), 0);
    let gnome = monster(&mut w, "gnome", 9);
    assert_eq!(w.racial_exception(gnome, elven), 0);
}

// C: worn.c:815-816
#[test]
fn a_monster_in_a_cursed_helm_keeps_it() {
    for (buc, changes) in [(Buc::Cursed, false), (Buc::Uncursed, true)] {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        let pot = give_worn(&mut w, orc, K::DENTED_POT, buc, 0, WornMask::W_ARMH);
        let better = give(&mut w, orc, K::DWARVISH_IRON_HELM, Buc::Uncursed, 5);
        dress(&mut w, orc);
        assert_eq!(worn(&w, better) != 0, changes, "{buc:?}");
        assert_eq!(worn(&w, pot) == 0, changes, "{buc:?}");
    }
}

// C: worn.c:817-840
#[test]
fn an_amulet_gives_way_only_from_guarding() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let strangling = give(&mut w, orc, K::AMULET_OF_STRANGULATION, Buc::Uncursed, 0);
    let guarding = give(&mut w, orc, K::AMULET_OF_GUARDING, Buc::Uncursed, 0);
    dress(&mut w, orc);
    let amulet = |w: &SimulationWorld| w.which_armor(orc, WornMask::W_AMUL);
    assert_eq!(amulet(&w), Some(guarding));
    let guarding2 = give(&mut w, orc, K::AMULET_OF_GUARDING, Buc::Uncursed, 0);
    dress(&mut w, orc);
    assert_eq!(amulet(&w), Some(guarding), "another can't be any better");
    let saving = give(&mut w, orc, K::AMULET_OF_LIFE_SAVING, Buc::Uncursed, 0);
    dress(&mut w, orc);
    assert_eq!(amulet(&w), Some(saving));
    let reflection = give(&mut w, orc, K::AMULET_OF_REFLECTION, Buc::Uncursed, 0);
    dress(&mut w, orc);
    assert_eq!(amulet(&w), Some(saving), "no better one than life-saving");
    let rest = [strangling, guarding, guarding2, reflection];
    assert_eq!(rest.map(|id| worn(&w, id)), [0; 4]);
}

// C: worn.c:853-857
#[test]
fn an_invisible_monster_avoids_the_wrapping_that_shows_it() {
    let wears = |minvis: bool, creation: bool| {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        w.arena.actors[orc].mon.minvis = minvis;
        w.arena.actors[orc].mon.perminvis = minvis;
        let wrapping = give(&mut w, orc, K::MUMMY_WRAPPING, Buc::Uncursed, 0);
        w.m_dowear(orc, creation, &mut Vec::new());
        let m = &w.arena.actors[orc].mon;
        assert_eq!(m.invis_blkd, worn(&w, wrapping) != 0);
        (worn(&w, wrapping) != 0, m.minvis)
    };
    assert_eq!(wears(true, false), (false, true));
    assert_eq!(wears(false, false), (true, false));
    assert_eq!(wears(true, true), (true, false), "a new one wears it");
}

// C: worn.c:862-870
#[test]
fn priests_and_horns_refuse_helms() {
    let wears = |name: &str, priest: bool, kind: K| {
        let mut w = hero();
        let mon = monster(&mut w, name, 11);
        w.arena.actors[mon].mon.ispriest = priest;
        let helm = give(&mut w, mon, kind, Buc::Uncursed, 0);
        w.m_dowear(mon, true, &mut Vec::new());
        worn(&w, helm) != 0
    };
    assert!(wears("hill orc", false, K::HELM_OF_OPPOSITE_ALIGNMENT));
    assert!(!wears("hill orc", true, K::HELM_OF_OPPOSITE_ALIGNMENT));
    assert!(wears("hill orc", true, K::DWARVISH_IRON_HELM));
    assert!(!wears("horned devil", false, K::DWARVISH_IRON_HELM));
    assert!(
        wears("horned devil", false, K::ELVEN_LEATHER_HELM),
        "flimsy"
    );
    assert!(
        !wears("minotaur", false, K::ELVEN_LEATHER_HELM),
        "an animal"
    );
}

// C: worn.c:783-801
#[test]
fn hands_and_shape_decide_the_slots() {
    let slots = |name: &str, two_hander: bool| {
        let mut w = hero();
        let mon = monster(&mut w, name, 11);
        for kind in [
            K::SMALL_SHIELD,
            K::LOW_BOOTS,
            K::LEATHER_GLOVES,
            K::PLATE_MAIL,
            K::T_SHIRT,
        ] {
            give(&mut w, mon, kind, Buc::Uncursed, 0);
        }
        if two_hander {
            let sword = K::TWO_HANDED_SWORD;
            give_worn(&mut w, mon, sword, Buc::Uncursed, 0, WornMask::W_WEP);
        }
        w.m_dowear(mon, true, &mut Vec::new());
        w.arena.actors[mon].mon.misc_worn_check
    };
    let bits = |masks: &[WornMask]| masks.iter().fold(0, |a, m| a | m.bits());
    use WornMask as W;
    let all = [W::W_ARMU, W::W_ARMS, W::W_ARMG, W::W_ARMF, W::W_ARM];
    assert_eq!(slots("hill orc", false), bits(&all));
    let no_shield = bits(&[W::W_ARMU, W::W_ARMG, W::W_ARMF, W::W_ARM]);
    assert_eq!(slots("hill orc", true), no_shield);
    // a centaur has no boots, and it is too big for a suit or a shirt
    let hands = bits(&[W::W_ARMS, W::W_ARMG]);
    assert_eq!(slots("plains centaur", false), hands);
    assert_eq!(slots("jackal", false), 0);
    assert_eq!(slots("kobold zombie", false), 0, "no mind, no mummy");
}

// C: worn.c:907-910, 951-954, 973
#[test]
fn a_dunce_cap_glows_black_and_is_cursed() {
    let mut w = hero();
    w.makeknown(K::DUNCE_CAP);
    let orc = monster(&mut w, "hill orc", 11);
    let cap = give(&mut w, orc, K::DUNCE_CAP, Buc::Uncursed, 0);
    assert_eq!(
        dress(&mut w, orc),
        [
            "The hill orc puts on a dunce cap.",
            "The hill orc's dunce cap glows black for a moment."
        ]
    );
    assert_eq!(w.arena.items[cap].buc, Buc::Cursed);
}

// C: worn.c:974-989
#[test]
fn gold_dragon_scale_mail_shines_on_who_wears_it() {
    for (buc, kind, how) in [
        (Buc::Blessed, K::GOLD_DRAGON_SCALE_MAIL, "radiantly"),
        (Buc::Uncursed, K::GOLD_DRAGON_SCALE_MAIL, "brilliantly"),
        (Buc::Cursed, K::GOLD_DRAGON_SCALE_MAIL, "brightly"),
        (Buc::Cursed, K::GOLD_DRAGON_SCALES, "dimly"),
    ] {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        let mail = give(&mut w, orc, kind, buc, 0);
        let lines = dress(&mut w, orc);
        let scales = kind == K::GOLD_DRAGON_SCALES;
        let name = if scales {
            "set of gold dragon scales"
        } else {
            "gold dragon scale mail"
        };
        let want = format!("The hill orc's {name} begins to shine {how}.");
        assert_eq!(lines[1], want);
        assert!(w.arena.items[mail].obj.lamplit);
        // better armor, and the light goes out (worn.c:964-968)
        w.arena.items[mail].buc = Buc::Uncursed;
        let better = give(&mut w, orc, K::PLATE_MAIL, Buc::Uncursed, 9);
        dress(&mut w, orc);
        assert_eq!(worn(&w, better), WornMask::W_ARM.bits());
        assert!(!w.arena.items[mail].obj.lamplit);
    }
}

// C: worn.c:717-737
#[test]
fn armor_class_counts_worn_armor() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let bare = w.find_mac(orc);
    assert_eq!(bare, 10);
    let mail = give(&mut w, orc, K::PLATE_MAIL, Buc::Uncursed, 2);
    assert_eq!(w.find_mac(orc), bare, "carried, not worn");
    w.m_dowear(orc, true, &mut Vec::new());
    assert_eq!(w.find_mac(orc), bare - 7 - 2);
    // the erosion takes from the armor, not from its enchantment
    w.arena.items[mail].erosion = 2;
    assert_eq!(w.find_mac(orc), bare - 5 - 2);
    let mask = WornMask::W_AMUL;
    give_worn(&mut w, orc, K::AMULET_OF_GUARDING, Buc::Uncursed, 0, mask);
    assert_eq!(w.find_mac(orc), bare - 5 - 2 - 2);
    w.arena.items[mail].enchantment = 120;
    assert_eq!(w.find_mac(orc), -99, "AC_MAX");
}

// C: worn.c:1014-1034, steed.c:146
#[test]
fn which_armor_asks_the_hero_too() {
    let mut w = hero();
    let pid = w.player_id;
    assert_eq!(w.which_armor(pid, WornMask::W_ARMH), None);
    let helm = pack_hero::carry_spe(&mut w, K::ORCISH_HELM, Buc::Uncursed, 0);
    w.setworn(Some(helm), WornMask::W_ARMH);
    assert_eq!(w.which_armor(pid, WornMask::W_ARMH), Some(helm));
    assert_eq!(w.which_armor(pid, WornMask::W_ARMS), None);
}

// ---- what the gear gives (worn.c:579-712) ----

fn extrinsics(w: &SimulationWorld, mon: ActorId) -> MResist {
    w.arena.actors[mon].mon.mextrinsics
}

// C: worn.c:629-631, 646-679
#[test]
fn a_resistance_stays_while_another_thing_gives_it() {
    let mut w = hero();
    let orc = monster(&mut w, "human", 11);
    let uncursed = Buc::Uncursed;
    let smock = give_worn(&mut w, orc, K::ALCHEMY_SMOCK, uncursed, 0, WornMask::W_ARMC);
    let green = K::GREEN_DRAGON_SCALES; // poison resistance
    let scales = give_worn(&mut w, orc, green, uncursed, 0, WornMask::W_ARM);
    for id in [smock, scales] {
        w.update_mon_extrinsics(orc, id, true, true, &mut Vec::new());
    }
    let both = MResist(MResist::POISON.0 | MResist::ACID.0);
    assert_eq!(extrinsics(&w, orc), both);
    w.extract_from_minvent(orc, smock, true, true, &mut Vec::new());
    assert_eq!(extrinsics(&w, orc), MResist::POISON, "the scales give it");
    w.extract_from_minvent(orc, scales, true, true, &mut Vec::new());
    assert_eq!(extrinsics(&w, orc), MResist::default());
    // the other way round: the smock is the second source
    for id in [smock, scales] {
        w.arena.set_location(id, ItemLocation::CarriedBy(orc));
    }
    w.arena.items[smock].obj.owornmask = WornMask::W_ARMC.bits();
    w.arena.items[scales].obj.owornmask = WornMask::W_ARM.bits();
    w.arena.actors[orc].mon.mextrinsics = both;
    w.extract_from_minvent(orc, scales, true, true, &mut Vec::new());
    assert_eq!(extrinsics(&w, orc), both);
}

// C: worn.c:598-600, 635-637, 698-701
#[test]
fn a_cloak_of_invisibility_and_a_wrapping_change_who_is_seen() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let cloak = give(&mut w, orc, K::CLOAK_OF_INVISIBILITY, Buc::Uncursed, 0);
    w.m_dowear(orc, true, &mut Vec::new());
    assert!(w.arena.actors[orc].mon.minvis);
    assert!(!w.arena.actors[orc].mon.perminvis);
    w.extract_from_minvent(orc, cloak, true, true, &mut Vec::new());
    assert!(!w.arena.actors[orc].mon.minvis);
    // invisible for good, but for the wrapping
    w.mon_set_minvis(orc, false);
    let wrapping = give(&mut w, orc, K::MUMMY_WRAPPING, Buc::Uncursed, 0);
    w.m_dowear(orc, true, &mut Vec::new());
    assert!(!w.arena.actors[orc].mon.minvis);
    w.mon_set_minvis(orc, false);
    assert!(!w.arena.actors[orc].mon.minvis, "still blocked");
    w.extract_from_minvent(orc, wrapping, true, true, &mut Vec::new());
    assert!(w.arena.actors[orc].mon.minvis);
    // C: worn.c:483, the cursed potion
    w.mon_set_minvis(orc, true);
    let m = &w.arena.actors[orc].mon;
    assert_eq!((m.minvis, m.perminvis), (false, false));
}

// C: worn.c:994-997; canseemon does not look at `minvis` before S1
#[test]
#[ignore = "waits for lane sight (S1): canseemon of an invisible monster"]
fn a_cloak_of_invisibility_hides_the_orc_and_is_known() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    give(&mut w, orc, K::CLOAK_OF_INVISIBILITY, Buc::Uncursed, 0);
    let lines = dress(&mut w, orc);
    assert_eq!(lines[1], "Suddenly you cannot see the hill orc.");
    assert!(w.oc_name_known(K::CLOAK_OF_INVISIBILITY));
}

// ---- mon_adjust_speed (worn.c:488-559) ----

#[test]
fn speed_goes_up_and_down_by_steps() {
    use MSpeed::{Fast, Normal, Slow};
    let faster = "The hill orc is suddenly moving faster.";
    let much_faster = "The hill orc is suddenly moving much faster.";
    let slower = "The hill orc seems to be moving slower.";
    let slowing = "The hill orc is slowing down.";
    // (permspeed, adjust, boots) -> (permspeed, mspeed, line)
    for (perm, adjust, boots, want_perm, want, line) in [
        (Normal, 2, false, Fast, Fast, None), // C: a new monster
        (Slow, 1, false, Normal, Normal, Some(faster)), // C: worn.c:504
        (Normal, 1, false, Fast, Fast, Some(faster)),
        (Fast, 1, false, Fast, Fast, None),
        (Fast, -1, false, Normal, Normal, Some(slower)), // C: worn.c:511
        (Normal, -1, false, Slow, Slow, Some(slower)),
        (Normal, -2, false, Slow, Slow, None), // C: worn.c:517
        (Fast, -3, false, Normal, Normal, Some(slowing)), // C: worn.c:521
        (Slow, -3, false, Slow, Slow, Some(slowing)),
        (Fast, -4, false, Normal, Normal, None), // C: worn.c:527
        (Slow, 0, true, Slow, Fast, Some(much_faster)), // C: worn.c:541
        (Normal, 0, true, Normal, Fast, Some(faster)),
        (Normal, -1, true, Slow, Fast, Some(faster)), // C: mspeed == MFAST
    ] {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        let m = &mut w.arena.actors[orc].mon;
        (m.permspeed, m.mspeed) = (perm, perm);
        if boots {
            let mask = WornMask::W_ARMF;
            give_worn(&mut w, orc, K::SPEED_BOOTS, Buc::Uncursed, 0, mask);
        }
        let lines = said(&mut w, |w, ev| w.mon_adjust_speed(orc, adjust, None, ev));
        let m = &w.arena.actors[orc].mon;
        assert_eq!(
            (m.permspeed, m.mspeed),
            (want_perm, want),
            "{perm:?} {adjust}"
        );
        assert_eq!(lines.first().map(String::as_str), line, "{perm:?} {adjust}");
    }
}

// C: worn.c:536-538, 556-558
#[test]
fn who_sees_the_speed_change_knows_the_wand() {
    let mut w = hero();
    let wand = pack_hero::carry_spe(&mut w, K::WAN_SLOW_MONSTER, Buc::Uncursed, 5);
    let orc = monster(&mut w, "hill orc", 11);
    w.arena.actors[orc].mon.msleeping = true;
    let slow =
        |w: &mut SimulationWorld, mon| said(w, |w, ev| w.mon_adjust_speed(mon, -1, Some(wand), ev));
    assert!(slow(&mut w, orc).is_empty(), "it sleeps");
    let lichen = monster(&mut w, "brown mold", 9);
    assert!(slow(&mut w, lichen).is_empty(), "it never moves");
    let other = monster(&mut w, "gnome", 12);
    gear::blind_hero(&mut w);
    assert!(slow(&mut w, other).is_empty(), "she is blind");
    assert!(!w.oc_name_known(K::WAN_SLOW_MONSTER));
    w.hero.afflictions.transient.blinded = 0;
    w.arena.actors[orc].mon.msleeping = false;
    assert!(slow(&mut w, orc).is_empty(), "slow already");
    assert!(!w.oc_name_known(K::WAN_SLOW_MONSTER));
    let m = &mut w.arena.actors[orc].mon;
    (m.permspeed, m.mspeed) = (MSpeed::Fast, MSpeed::Fast);
    let line = "The hill orc seems to be moving slower.";
    assert_eq!(slow(&mut w, orc), [line]);
    assert!(w.oc_name_known(K::WAN_SLOW_MONSTER));
}

// C: worn.c:601-606, 638-643: `silently`
#[test]
fn speed_boots_put_on_at_creation_say_nothing() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let boots = give(&mut w, orc, K::SPEED_BOOTS, Buc::Uncursed, 0);
    let high = give(&mut w, orc, K::HIGH_BOOTS, Buc::Uncursed, 3);
    let lines = said(&mut w, |w, ev| w.m_dowear(orc, true, ev));
    assert!(lines.is_empty(), "{lines:?}");
    assert!(!w.in_mklev);
    assert_eq!(worn(&w, high), 0, "a monster prefers speed (extra_pref)");
    assert_eq!(w.arena.actors[orc].mon.mspeed, MSpeed::Fast);
    let lines = said(&mut w, |w, ev| {
        w.extract_from_minvent(orc, boots, true, false, ev)
    });
    assert_eq!(lines, ["The hill orc seems to be moving slower."]);
    assert_eq!(w.arena.actors[orc].mon.mspeed, MSpeed::Normal);
}

// ---- the pack (steal.c:618, worn.c:1374, do.c:893) ----

fn draw(func: &str, arg: i64, result: i64) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "test c.c:1".into(),
    }
}

/// A new object that is nowhere, as the callers of `mpickobj` hand it over.
fn free(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    pack_hero::new_object(w, kind, ItemLocation::Limbo, buc, 0)
}

fn take(w: &mut SimulationWorld, mon: ActorId, obj: ItemId) -> bool {
    w.mpickobj(mon, obj, &mut Vec::new())
}

// C: steal.c:676, mkobj.c:2654-2664
#[test]
fn what_a_monster_takes_merges_or_heads_its_pack() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let [arrows, dagger] = [K::ORCISH_ARROW, K::DAGGER].map(|k| free(&mut w, k, Buc::Uncursed));
    assert!(!take(&mut w, orc, arrows));
    assert!(!take(&mut w, orc, dagger));
    assert_eq!(w.minvent(orc), [dagger, arrows]);
    let more = free(&mut w, K::ORCISH_ARROW, Buc::Uncursed);
    w.arena.items[more].quantity = 3;
    assert!(take(&mut w, orc, more));
    assert!(w.arena.items.get(more).is_none());
    assert_eq!(w.arena.items[arrows].quantity, 4);
    assert_eq!(
        w.minvent(orc),
        [dagger, arrows],
        "the stack keeps its place"
    );
}

// C: steal.c:655-675
#[test]
fn only_a_pet_keeps_what_the_hero_knew() {
    let after = |tame: bool, seen: bool, lost: HowLost| {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        w.arena.actors[orc].is_tame = tame;
        if !seen {
            gear::blind_hero(&mut w);
        }
        let wand = free(&mut w, K::WAN_SLEEP, Buc::Uncursed);
        w.arena.items[wand].obj.bknown = true;
        w.arena.items[wand].obj.how_lost = lost;
        take(&mut w, orc, wand);
        let obj = &w.arena.items[wand].obj;
        (obj.dknown && obj.bknown, obj.how_lost)
    };
    let (thrown, dropped) = (HowLost::Thrown, HowLost::Dropped);
    assert_eq!(after(false, true, thrown), (true, HowLost::Stolen));
    assert_eq!(after(false, false, dropped), (false, HowLost::None));
    let stolen = HowLost::Stolen;
    assert_eq!(after(false, true, stolen), (true, stolen));
    assert_eq!(after(true, false, thrown), (true, thrown));
}

// C: steal.c:641-643
#[test]
fn what_a_monster_takes_is_off_the_bill() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let sack = free(&mut w, K::SACK, Buc::Uncursed);
    let inside = ItemLocation::InContainer(sack);
    let apple = pack_hero::new_object(&mut w, K::APPLE, inside, Buc::Uncursed, 0);
    w.unpaid_items.extend([(sack, 2), (apple, 7)]);
    take(&mut w, orc, sack);
    assert!(!w.is_unpaid(sack) && !w.is_unpaid(apple));
}

// C: steal.c:648-653, 682-683
#[test]
fn a_lamp_goes_out_in_an_engulfer() {
    for (name, lit) in [("fog cloud", false), ("hill orc", true)] {
        let mut w = hero();
        let mon = monster(&mut w, name, 11);
        let lamp = free(&mut w, K::OIL_LAMP, Buc::Uncursed);
        w.arena.items[lamp].obj.lamplit = true;
        take(&mut w, mon, lamp);
        assert_eq!(w.arena.items[lamp].obj.lamplit, lit, "{name}");
    }
}

// C: steal.c:675, invent.c carry_obj_effects, timeout.c attach_fig_transform_timeout
#[test]
fn a_cursed_figurine_draws_its_time() {
    for (kind, buc, draws) in [
        (K::FIGURINE, Buc::Cursed, 1),
        (K::FIGURINE, Buc::Uncursed, 0),
        (K::STATUE, Buc::Cursed, 0),
    ] {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        let obj = w.mksobj(kind, true, false);
        w.arena.items[obj].buc = buc;
        w.attach_tape(vec![draw("rnd", 9000, 5)]);
        take(&mut w, orc, obj);
        assert_eq!(1 - w.tape_left(), draws, "{kind:?} {buc:?}");
    }
}

// C: worn.c:1398-1400, 1404-1415
#[test]
fn what_leaves_the_pack_is_neither_worn_nor_lit() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let mail = give(&mut w, orc, K::GOLD_DRAGON_SCALE_MAIL, Buc::Uncursed, 0);
    w.m_dowear(orc, true, &mut Vec::new());
    assert!(w.arena.items[mail].obj.lamplit);
    w.arena.actors[orc].mon.misc_worn_check |= WornMask::W_ARMH.bits();
    w.extract_from_minvent(orc, mail, true, true, &mut Vec::new());
    let item = &w.arena.items[mail];
    assert_eq!((item.obj.owornmask, item.obj.lamplit), (0, false));
    assert_eq!(item.location, ItemLocation::Limbo);
    // C: check_gear_next_turn's I_SPECIAL
    let check = w.arena.actors[orc].mon.misc_worn_check;
    assert_eq!(check, WornMask::W_ARMH.bits() | 0x2000_0000);
    // what it only carried changes nothing
    let spare = give(&mut w, orc, K::ORCISH_HELM, Buc::Uncursed, 0);
    w.arena.actors[orc].mon.misc_worn_check = 0;
    w.extract_from_minvent(orc, spare, true, true, &mut Vec::new());
    assert_eq!(w.arena.actors[orc].mon.misc_worn_check, 0);
}

// C: worn.c:1411-1413, do.c:893-921
#[test]
fn a_crysknife_that_nobody_holds_is_a_worm_tooth() {
    for (fixed, roll, tooth) in [
        (false, None, true),
        (true, Some(0), true),
        (true, Some(9), false),
    ] {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        let wep = WornMask::W_WEP;
        let knife = give_worn(&mut w, orc, K::CRYSKNIFE, Buc::Uncursed, 0, wep);
        w.arena.items[knife].proofed = fixed;
        if let Some(roll) = roll {
            w.attach_tape(vec![draw("rn2", 10, roll)]);
        }
        w.extract_from_minvent(orc, knife, true, true, &mut Vec::new());
        assert_eq!(
            w.otyp(knife) == Some(K::WORM_TOOTH),
            tooth,
            "{fixed} {roll:?}"
        );
        assert_eq!(w.arena.items[knife].proofed, !tooth);
        let m = &w.arena.actors[orc].mon;
        assert_eq!((m.mw, m.weapon_check), (None, 1), "NEED_WEAPON");
    }
}

// C: worn.c:1038-1051
#[test]
fn armor_that_is_lost_lies_under_the_monster() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let mail = give(&mut w, orc, K::PLATE_MAIL, Buc::Uncursed, 0);
    w.m_dowear(orc, true, &mut Vec::new());
    w.m_lose_armor(orc, mail, false, &mut Vec::new());
    let at = w.arena.actors[orc].coord;
    assert_eq!(w.arena.items_at_floor(at), [mail]);
    assert_eq!(worn(&w, mail), 0);
    assert_eq!(w.find_mac(orc), 10);
}

// ---- the saddle (steed.c:26-33, 142-163) ----

#[test]
fn only_a_steed_can_be_saddled() {
    for (name, can) in [
        ("pony", true),
        ("white unicorn", true),
        ("plains centaur", true),
        ("gray dragon", true),
        ("jabberwock", true),
        ("ki-rin", true),
        ("Aleax", false), // S_ANGEL, but a humanoid
        ("rothe", true),
        ("jackal", false),
        ("hill orc", false),
        ("baby gray dragon", true),
    ] {
        let mut w = hero();
        let mon = monster(&mut w, name, 11);
        assert_eq!(w.can_saddle(mon), can, "{name}");
    }
}

// C: steed.c:145-162
#[test]
fn a_pony_gets_a_saddle_once() {
    for seen in [true, false] {
        let mut w = hero();
        let pony = monster(&mut w, "pony", 11);
        if !seen {
            gear::blind_hero(&mut w);
        }
        w.put_saddle_on_mon(None, pony, &mut Vec::new());
        let [saddle] = w.minvent(pony)[..] else {
            panic!("one saddle")
        };
        assert_eq!(w.otyp(saddle), Some(K::SADDLE));
        assert_eq!(worn(&w, saddle), WornMask::W_SADDLE.bits());
        assert_eq!(w.which_armor(pony, WornMask::W_SADDLE), Some(saddle));
        let check = w.arena.actors[pony].mon.misc_worn_check;
        assert_eq!(check, WornMask::W_SADDLE.bits());
        // mpickobj overrides what fully_identify_obj tells if it is out of view
        assert_eq!(w.arena.items[saddle].obj.bknown, seen);
        w.put_saddle_on_mon(None, pony, &mut Vec::new());
        assert_eq!(w.minvent(pony), [saddle], "it has one");
    }
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    w.put_saddle_on_mon(None, orc, &mut Vec::new());
    assert!(w.minvent(orc).is_empty());
}

#[test]
fn a_saddle_at_hand_is_the_one_it_wears() {
    let mut w = hero();
    let horse = monster(&mut w, "horse", 11);
    let saddle = free(&mut w, K::SADDLE, Buc::Cursed);
    w.put_saddle_on_mon(Some(saddle), horse, &mut Vec::new());
    assert_eq!(w.which_armor(horse, WornMask::W_SADDLE), Some(saddle));
}

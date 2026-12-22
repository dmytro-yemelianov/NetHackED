//! G3: what a monster picks up and eats (C mon.c, dogmove.c). The calls of the
//! traces come first; below them the lines of C that no trace reaches
//! (`tests/oracle/coverage.tsv`), each with its place in C.

#[path = "support/gear.rs"]
mod gear;
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/replay.rs"]
mod replay;
use gear::{blind_hero, give_worn, monster, of_species, said, tape};
use nethacked_arena::{ActorId, ItemId, ItemLocation, MApType};
use nethacked_data::mondata::{corpse_eater, metallivorous};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId as Pm, Prop, WornMask};
use nethacked_sim::mgear::EatResult::{Ate, Died, Nothing};
use nethacked_sim::oracle::{CallArgs, CallOutcome, CallRet};
use nethacked_sim::{Buc, SimulationWorld};
use pack_hero::{hero, new_object};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// Every trace with a call of C `mpickstuff`.
const PICK_UP: [&str; 10] = [
    "items-meat-corpse",
    "items-meat-cube",
    "items-meat-metal",
    "items-pickup",
    "items-wear",
    "items-wear-mithril",
    "items-wear-mummy",
    "items-wield-throw",
    "pet-cat",
    "pet-dog",
];

/// What other lanes fill: none is left, so a meal that differs fails.
const STUBS: [&str; 0] = [];

#[test]
fn every_recorded_mpickstuff_agrees() {
    let r = replay::replay("mpickstuff", &PICK_UP);
    r.agrees_but_for(&STUBS);
}

/// The part of C `postmov` (monmove.c:1659-1684) in which the monster eats
/// and picks up: the traces record no call of the eaters by themselves.
fn eats(w: &mut SimulationWorld, a: &CallArgs) -> CallOutcome {
    let (mon, mut mmoved) = (a.mon.expect("postmov has a monster"), a.int("mmoved"));
    let mut ev = Vec::new();
    if mmoved == 1 && a.int("can_tunnel") != 0 {
        w.rnd(12); // mdig_tunnel (dig.c:1418): it digs nothing in a room
    }
    let m = &w.arena.actors[mon];
    let (can, at) = (m.mon.mcanmove, m.coord);
    if matches!(mmoved, 1 | 3) && can && !w.arena.items_at_floor(at).is_empty() {
        let ptr = w.ruleset.monster_for_actor(m).expect("a species").clone();
        if metallivorous(&ptr) && w.meatmetal(mon, &mut ev) == Died {
            return CallOutcome::new(CallRet::Int(2), ev); // MMOVE_DIED
        }
        if ptr.id == Some(Pm::GELATINOUS_CUBE) {
            assert_ne!(w.meatobj(mon, &mut ev), Died);
        }
        if corpse_eater(&ptr) {
            assert_ne!(w.meatcorpse(mon, &mut ev), Died);
        }
        if w.mpickstuff(mon, &mut ev) {
            mmoved = 3; // MMOVE_DONE
        }
    }
    CallOutcome::new(CallRet::Int(mmoved), ev)
}

#[test]
fn every_recorded_meal_agrees() {
    let traces = ["items-meat-metal", "items-meat-cube", "items-meat-corpse"];
    let r = replay::replay_with("postmov", &traces, eats);
    r.agrees_but_for(&STUBS);
}

/// An uncursed object on the floor under the monster, at the top of its pile.
fn lay(w: &mut SimulationWorld, mon: ActorId, kind: K) -> ItemId {
    let at = w.arena.actors[mon].coord;
    w.makeknown(kind);
    new_object(w, kind, ItemLocation::Floor(at), Buc::Uncursed, 0)
}

/// A corpse of the species there.
fn lay_corpse(w: &mut SimulationWorld, mon: ActorId, species: &str) -> ItemId {
    let id = lay(w, mon, K::CORPSE);
    of_species(w, id, species);
    id
}

/// What lies under the monster, newest first.
fn floor(w: &SimulationWorld, mon: ActorId) -> Vec<Option<K>> {
    let pile = w.arena.items_at_floor(w.arena.actors[mon].coord);
    pile.into_iter().map(|id| w.otyp(id)).collect()
}

fn pack(w: &SimulationWorld, mon: ActorId) -> Vec<Option<K>> {
    w.minvent(mon).into_iter().map(|id| w.otyp(id)).collect()
}

/// The draw of C `obj_resists`; 50 resists nothing.
const FRAIL: (&str, i64, i64) = ("rn2", 100, 50);

// ---- mpickgold, mpickstuff (mon.c:1826-1910) ----

// C: mon.c:1826-1843
#[test]
fn a_monster_takes_the_gold_and_merges_it() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    assert!(said(&mut w, |w, ev| w.mpickgold(orc, ev)).is_empty());
    for _ in 0..2 {
        let gold = lay(&mut w, orc, K::GOLD_PIECE);
        w.arena.items[gold].quantity = 10;
        lay(&mut w, orc, K::DAGGER);
        let lines = said(&mut w, |w, ev| w.mpickgold(orc, ev));
        assert_eq!(lines, ["The hill orc picks up some gold."]);
    }
    assert_eq!(pack(&w, orc), [Some(K::GOLD_PIECE)]);
    assert_eq!(w.arena.items[w.minvent(orc)[0]].quantity, 20);
    assert_eq!(floor(&w, orc), [Some(K::DAGGER); 2]);
    // a coin of another metal is money
    lay(&mut w, orc, K::GOLD_PIECE);
    w.set_oc_material(K::GOLD_PIECE, Material::Silver);
    let lines = said(&mut w, |w, ev| w.mpickgold(orc, ev));
    assert_eq!(lines, ["The hill orc picks up some money."]);
}

// C: mon.c:1836-1837
#[test]
fn a_vault_guard_takes_the_gold_without_a_word() {
    let mut w = hero();
    let guard = monster(&mut w, "guard", 11);
    w.arena.actors[guard].mon.isgd = true;
    lay(&mut w, guard, K::GOLD_PIECE);
    assert!(said(&mut w, |w, ev| w.mpickgold(guard, ev)).is_empty());
    assert_eq!(pack(&w, guard), [Some(K::GOLD_PIECE)]);
}

// C: mon.c:1864-1908
#[test]
fn a_monster_takes_one_stack_a_turn_from_the_top() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    lay(&mut w, orc, K::DAGGER);
    lay(&mut w, orc, K::ORCISH_HELM);
    let mut took = false;
    let lines = said(&mut w, |w, ev| took = w.mpickstuff(orc, ev));
    assert!(took);
    assert_eq!(lines, ["The hill orc picks up an orcish helm."]);
    assert_eq!(pack(&w, orc), [Some(K::ORCISH_HELM)]);
    assert_eq!(floor(&w, orc), [Some(K::DAGGER)]);
    // it looks at its gear at its next move (I_SPECIAL)
    let i_special = 0x2000_0000;
    let check = w.arena.actors[orc].mon.misc_worn_check;
    assert_eq!(check & i_special, i_special);
}

// C: mon.c:1892: cansee(mtmp->mx, mtmp->my)
#[test]
fn an_unseen_pick_up_says_nothing() {
    let mut w = hero();
    blind_hero(&mut w);
    let orc = monster(&mut w, "hill orc", 12);
    lay(&mut w, orc, K::DAGGER);
    lay(&mut w, orc, K::GOLD_PIECE);
    assert!(said(&mut w, |w, ev| w.mpickgold(orc, ev)).is_empty());
    let mut took = false;
    assert!(said(&mut w, |w, ev| took = w.mpickstuff(orc, ev)).is_empty());
    assert!(took);
    assert_eq!(pack(&w, orc), [Some(K::DAGGER), Some(K::GOLD_PIECE)]);
}

// C: mon.c:1895, objnam.c distant_name: from two squares away she sees a kind,
// not the thing itself
#[test]
fn the_hero_does_not_learn_what_was_picked_up() {
    let mut w = hero();
    let far = nethacked_sim::Coord::new_unchecked(8, 5); // three squares away
    w.arena.actors[w.player_id].coord = far;
    let orc = monster(&mut w, "hill orc", 11);
    let at = w.arena.actors[orc].coord;
    let pot = new_object(
        &mut w,
        K::POT_HEALING,
        ItemLocation::Floor(at),
        Buc::Blessed,
        0,
    );
    w.arena.items[pot].obj.dknown = false;
    let lines = said(&mut w, |w, ev| {
        w.mpickstuff(orc, ev);
    });
    assert_eq!(lines, ["The hill orc picks up a potion."]);
    let item = &w.arena.items[pot].obj;
    assert!(!item.dknown && !item.bknown && !item.known);
    assert!(!w.oc_name_known(K::POT_HEALING));
}

// C: mon.c:1875-1882
#[test]
fn only_a_nymph_takes_every_corpse() {
    for (name, species, takes) in [
        ("hill orc", "NEWT", false),
        ("hill orc", "LIZARD", true),
        ("hill orc", "COCKATRICE", true),
        ("hill orc", "ACID_BLOB", true),
        ("water nymph", "NEWT", true),
    ] {
        let mut w = hero();
        let mon = monster(&mut w, name, 11);
        let gloves = WornMask::W_ARMG; // or it does not touch a cockatrice
        give_worn(&mut w, mon, K::LEATHER_GLOVES, Buc::Uncursed, 0, gloves);
        lay_corpse(&mut w, mon, species);
        let took = w.mpickstuff(mon, &mut Vec::new());
        assert_eq!(took, takes, "{name} {species}");
    }
}

/// The floor around the hero is a shop.
fn shop(w: &mut SimulationWorld) {
    let rect = nethacked_dungeon::Rect::new(8, 3, 5, 5);
    // C topologize: the shop's squares know their room
    w.level.sq.clear();
    w.level.set_rooms(vec![nethacked_dungeon::Room::new(
        rect,
        nethacked_dungeon::RoomType::Shop,
    )]);
}

// C: mon.c:1852-1858
#[test]
fn a_monster_leaves_the_goods_of_a_shop_mostly_alone() {
    for (tame, roll, takes) in [
        (false, Some(1), false),
        (false, Some(0), true),
        (true, None, true),
    ] {
        let mut w = hero();
        shop(&mut w);
        let orc = monster(&mut w, "hill orc", 11);
        w.arena.actors[orc].is_tame = tame;
        lay(&mut w, orc, K::DAGGER);
        tape(&mut w, &roll.map_or(vec![], |r| vec![("rn2", 25, r)]));
        assert_eq!(w.mpickstuff(orc, &mut Vec::new()), takes, "{tame} {roll:?}");
        assert_eq!(w.tape_left(), 0);
    }
    // the keeper stays at the door, in any shape (C `isshk`, mon.c:1853)
    for shape in ["shopkeeper", "dwarf"] {
        let mut w = hero();
        shop(&mut w);
        let keeper = monster(&mut w, shape, 11);
        w.arena.actors[keeper].mon.isshk = true;
        w.arena.actors[keeper].mon.eshk = Some(Box::new(nethacked_arena::Eshk {
            shoproom: 3, // C ROOMOFFSET: the first room
            shoplevel: nethacked_arena::DLevel {
                dnum: w.current_branch as i16,
                dlevel: w.depth as i16,
            },
            ..Default::default()
        }));
        lay(&mut w, keeper, K::DAGGER);
        tape(&mut w, &[]);
        assert!(!w.mpickstuff(keeper, &mut Vec::new()), "{shape}");
    }
}

// C: mon.c:1817-1823 mon_givit, eat.c:961 should_givit: a giant's strength
// (-1) is never given to a monster, but its die is rolled
#[test]
fn a_giant_corpse_rolls_for_the_strength_no_monster_gets() {
    for giant in [Pm::HILL_GIANT, Pm::FIRE_GIANT] {
        let mut w = hero();
        let ghoul = monster(&mut w, "ghoul", 11);
        let g = w.ruleset.monsters.iter().position(|d| d.id == Some(giant));
        // rn2(2) of corpse_intrinsic keeps the strength, rn2(15) is its die
        tape(&mut w, &[("rn2", 2, 1), ("rn2", 15, 0)]);
        w.mon_givit(ghoul, g.expect("the giant"), &mut Vec::new());
        assert_eq!(w.tape_left(), 0, "{giant:?}");
    }
}

// C: mon.c:1888-1895, 2026: without hands it carries one of a stack, and the
// line names what is left of it
#[test]
fn a_unicorn_takes_one_ruby_of_five() {
    let mut w = hero();
    let unicorn = monster(&mut w, "white unicorn", 11);
    let stack = lay(&mut w, unicorn, K::RUBY);
    w.arena.items[stack].quantity = 5;
    let mut took = false;
    let lines = said(&mut w, |w, ev| took = w.mpickstuff(unicorn, ev));
    assert!(took);
    assert_eq!(w.arena.items[w.minvent(unicorn)[0]].quantity, 1);
    assert_eq!(w.arena.items[stack].quantity, 4);
    assert_eq!(lines, ["The white unicorn picks up 4 rubies."]);
}

// ---- meatmetal (mon.c:1458-1529) ----

#[test]
fn a_rock_mole_eats_the_dagger_and_leaves_the_apple() {
    let mut w = hero();
    let mole = monster(&mut w, "rock mole", 11);
    lay(&mut w, mole, K::ARROW);
    lay(&mut w, mole, K::DAGGER);
    lay(&mut w, mole, K::APPLE);
    tape(&mut w, &[FRAIL, FRAIL, ("rnd", 25, 3)]);
    let mut ate = Nothing;
    let lines = said(&mut w, |w, ev| ate = w.meatmetal(mole, ev));
    assert_eq!(ate, Ate);
    assert_eq!(lines, ["The rock mole eats a dagger!"]);
    assert_eq!(floor(&w, mole), [Some(K::APPLE), Some(K::ARROW)]);
    // owt / 2 + 1
    assert_eq!(w.arena.actors[mole].mon.meating, 6);
    assert_eq!(w.tape_left(), 0);
}

// C: mon.c:1520-1522
#[test]
fn a_rock_mole_may_leave_a_rock() {
    let mut w = hero();
    let mole = monster(&mut w, "rock mole", 11);
    lay(&mut w, mole, K::DAGGER);
    let lines = said(&mut w, |w, ev| {
        // the rock's own draws follow, so the roll is sought, not taped
        while !w
            .arena
            .items_at_floor(w.arena.actors[mole].coord)
            .is_empty()
        {
            let pile = w.arena.items_at_floor(w.arena.actors[mole].coord);
            if w.otyp(pile[0]) == Some(K::ROCK) {
                break;
            }
            let _ = w.meatmetal(mole, ev);
            if floor(w, mole).is_empty() {
                lay(w, mole, K::DAGGER);
            }
        }
    });
    assert!(lines.iter().all(|l| l == "The rock mole eats a dagger!"));
    assert_eq!(floor(&w, mole), [Some(K::ROCK)]);
}

// C: mon.c:1469-1471, 1476-1485, 1528
#[test]
fn what_a_metal_eater_leaves() {
    // the monster, what lies there, poisoned, the roll of obj_resists: nothing
    // is eaten
    let cases = [
        ("rust monster", K::SILVER_DAGGER, false, None),
        ("rock mole", K::AMULET_OF_STRANGULATION, false, None),
        ("rock mole", K::RIN_SLOW_DIGESTION, false, None),
        ("rock mole", K::DAGGER, true, None),
        ("rock mole", K::DAGGER, false, Some(4)),
        ("rock mole", K::APPLE, false, None),
        ("rock mole", K::CLUB, false, None),
    ];
    for (name, kind, poisoned, roll) in cases {
        let mut w = hero();
        let mon = monster(&mut w, name, 11);
        let id = lay(&mut w, mon, kind);
        w.arena.items[id].poisoned = poisoned;
        let draws: Vec<_> = roll.iter().map(|r| ("rn2", 100, *r)).collect();
        tape(&mut w, &draws);
        let ate = w.meatmetal(mon, &mut Vec::new());
        assert_eq!(ate, Nothing, "{name} {kind:?}");
        assert_eq!(w.tape_left(), 0, "{name} {kind:?}");
        assert_eq!(floor(&w, mon), [Some(kind)]);
    }
    // a pet eats by dog_eat
    let mut w = hero();
    let mole = monster(&mut w, "rock mole", 11);
    w.arena.actors[mole].is_tame = true;
    lay(&mut w, mole, K::DAGGER);
    assert_eq!(w.meatmetal(mole, &mut Vec::new()), Nothing);
    assert_eq!(w.meatobj(mole, &mut Vec::new()), Nothing);
    lay_corpse(&mut w, mole, "NEWT");
    assert_eq!(w.meatcorpse(mole, &mut Vec::new()), Nothing);
}

// C: mon.c:1488-1503: it goes on to the next object
#[test]
fn a_rust_monster_spits_out_what_does_not_rust() {
    for seen in [true, false] {
        let mut w = hero();
        if !seen {
            blind_hero(&mut w);
        }
        let mon = monster(&mut w, "rust monster", 11);
        lay(&mut w, mon, K::ARROW);
        let dagger = lay(&mut w, mon, K::DAGGER);
        w.arena.items[dagger].proofed = true;
        w.arena.items[dagger].obj.rknown = false;
        // the dagger, the arrow, delobj of the arrow, the rock
        tape(&mut w, &[FRAIL, FRAIL, FRAIL, ("rnd", 25, 3)]);
        let lines = said(&mut w, |w, ev| {
            assert_eq!(w.meatmetal(mon, ev), Ate);
        });
        let want: &[&str] = if seen {
            &[
                "The rust monster eats a dagger!",
                "The rust monster spits a dagger out in disgust!",
                "The rust monster eats an arrow!",
            ]
        } else {
            &["You hear a crunching sound."]
        };
        assert_eq!(lines, want);
        assert!(!w.arena.items[dagger].proofed);
        assert!(w.arena.actors[mon].mon.mstun);
        assert_eq!(floor(&w, mon), [Some(K::DAGGER)]);
    }
}

// C: mon.c:1511-1513, pline.c:441
#[test]
fn a_deaf_hero_hears_no_meal() {
    let mut w = hero();
    blind_hero(&mut w);
    w.set_itimeout(Prop::Deaf, 10);
    let mole = monster(&mut w, "rock mole", 11);
    lay(&mut w, mole, K::DAGGER);
    tape(&mut w, &[FRAIL, FRAIL, ("rnd", 25, 3)]);
    let lines = said(&mut w, |w, ev| {
        assert_eq!(w.meatmetal(mole, ev), Ate);
    });
    assert!(lines.is_empty(), "{lines:?}");
}

// C: mon.c:1428-1441, 1518-1519: a tin of cockatrice meat
#[test]
fn a_rock_mole_dies_of_a_tin_of_cockatrice_meat() {
    let mut w = hero();
    let mole = monster(&mut w, "rock mole", 11);
    let tin = lay(&mut w, mole, K::TIN);
    of_species(&mut w, tin, "COCKATRICE");
    // no draw for the rock; mon.c monstone's statue then draws next_ident's
    // rnd(2) and mksobj's rndmonnum (a statue made without init), the world's
    let frail = nethacked_sim::oracle::Draw {
        func: FRAIL.0.into(),
        args: vec![FRAIL.1],
        result: FRAIL.2,
        site: String::new(),
    };
    w.attach_open_tape(vec![frail.clone(), frail]);
    let mut ate = Nothing;
    let lines = said(&mut w, |w, ev| ate = w.meatmetal(mole, ev));
    assert_eq!(ate, Died);
    assert_eq!(lines.last().unwrap(), "The rock mole turns to stone!");
    assert!(w.arena.actors[mole].is_dead);
    assert_eq!(w.tape_left(), 0);
    // a xorn resists it
    let xorn = monster(&mut w, "xorn", 12);
    let tin = lay(&mut w, xorn, K::TIN);
    of_species(&mut w, tin, "COCKATRICE");
    tape(&mut w, &[FRAIL, FRAIL, ("rnd", 25, 3)]);
    assert_eq!(w.meatmetal(xorn, &mut Vec::new()), Ate);
    assert!(!w.arena.actors[xorn].is_dead);
}

// ---- meatobj, meatbox (mon.c:1354-1383, 1531-1648) ----

// C: mon.c:1583, 1599-1646
#[test]
fn a_cube_engulfs_several_objects_in_one_line() {
    let mut w = hero();
    let cube = monster(&mut w, "gelatinous cube", 11);
    let kinds = [
        K::DAGGER,
        K::BOULDER,
        K::SCR_SCARE_MONSTER,
        K::RUBY,
        K::ARROW,
    ];
    for kind in kinds {
        lay(&mut w, cube, kind);
    }
    tape(&mut w, &[]);
    let mut ate = Nothing;
    let lines = said(&mut w, |w, ev| ate = w.meatobj(cube, ev));
    assert_eq!(ate, Ate);
    assert_eq!(lines, ["The gelatinous cube engulfs several objects."]);
    // boulders stay on top of a pile
    let left = [K::BOULDER, K::SCR_SCARE_MONSTER].map(Some);
    assert_eq!(floor(&w, cube), left);
    assert_eq!(pack(&w, cube), [K::DAGGER, K::RUBY, K::ARROW].map(Some));
}

// C: mon.c:1588-1597
#[test]
fn what_a_cube_engulfs_though_it_is_organic() {
    // an object that resists, and slime, from which a cube is not safe
    for (kind, roll) in [(K::APPLE, 4), (K::GLOB_OF_GREEN_SLIME, 50)] {
        let mut w = hero();
        let cube = monster(&mut w, "gelatinous cube", 11);
        lay(&mut w, cube, kind);
        tape(&mut w, &[("rn2", 100, roll)]);
        let lines = said(&mut w, |w, ev| {
            assert_eq!(w.meatobj(cube, ev), Ate);
        });
        assert_eq!(pack(&w, cube), [Some(kind)]);
        assert!(
            lines[0].starts_with("The gelatinous cube engulfs a"),
            "{lines:?}"
        );
        assert_eq!(w.tape_left(), 0);
    }
}

// C: mon.c:1625-1628, 1644-1646
#[test]
fn an_unseen_cube_is_heard() {
    // what lies there, the lines
    let cases: [(&[K], &[&str]); 3] = [
        (&[K::DAGGER], &["You hear a slurping sound."]),
        (
            &[K::DAGGER, K::RUBY],
            &["You hear several slurping sounds."],
        ),
        (&[K::DAGGER, K::APPLE], &["You hear a slurping sound."; 2]),
    ];
    for (kinds, want) in cases {
        let mut w = hero();
        blind_hero(&mut w);
        let cube = monster(&mut w, "gelatinous cube", 11);
        for kind in kinds {
            lay(&mut w, cube, *kind);
        }
        let eats = kinds.contains(&K::APPLE);
        tape(&mut w, if eats { &[FRAIL, FRAIL] } else { &[] });
        let lines = said(&mut w, |w, ev| {
            assert_eq!(w.meatobj(cube, ev), Ate);
        });
        assert_eq!(lines, want, "{kinds:?}");
    }
}

// C: mon.c:1619-1623
#[test]
fn a_scroll_labeled_yum_yum_tastes_good() {
    for (buc, yum) in [(Buc::Blessed, "Yum!"), (Buc::Uncursed, "Yum.")] {
        let mut w = hero();
        let cube = monster(&mut w, "gelatinous cube", 11);
        // C's extra labels are shuffled into use (objects.h:1229): shuffle
        // again until a scroll has this one
        let yum_yum = loop {
            let mut all = w.objects.indices().filter_map(|idx| idx.kind());
            if let Some(k) = all.find(|k| w.oc_descr(*k) == Some("YUM YUM")) {
                break k;
            }
            w.init_objects();
        };
        let at = w.arena.actors[cube].coord;
        new_object(&mut w, yum_yum, ItemLocation::Floor(at), buc, 0);
        if yum_yum == K::SCR_SCARE_MONSTER {
            continue; // it leaves that one
        }
        tape(&mut w, &[FRAIL, FRAIL]);
        let lines = said(&mut w, |w, ev| {
            assert_eq!(w.meatobj(cube, ev), Ate);
        });
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[1], yum);
    }
}

/// A sack with a dagger and an arrow under the monster.
fn lay_sack(w: &mut SimulationWorld, mon: ActorId) -> ItemId {
    let sack = lay(w, mon, K::SACK);
    for kind in [K::DAGGER, K::ARROW] {
        new_object(w, kind, ItemLocation::InContainer(sack), Buc::Uncursed, 0);
    }
    sack
}

// C: mon.c:1354-1383, 1402-1403
#[test]
fn a_cube_keeps_what_was_in_the_sack() {
    let mut w = hero();
    let cube = monster(&mut w, "gelatinous cube", 11);
    let sack = lay_sack(&mut w, cube);
    tape(&mut w, &[FRAIL, FRAIL]);
    let lines = said(&mut w, |w, ev| {
        assert_eq!(w.meatobj(cube, ev), Ate);
    });
    assert_eq!(
        lines,
        ["The gelatinous cube eats a sack containing 2 items!"]
    );
    assert_eq!(pack(&w, cube), [K::DAGGER, K::ARROW].map(Some));
    assert!(!w.arena.items.contains_key(sack));
}

// C: mon.c:1363-1380
#[test]
fn from_another_eater_the_contents_spill_out() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    let sack = lay_sack(&mut w, orc);
    let lines = said(&mut w, |w, ev| w.m_consume_obj(orc, sack, true, ev));
    assert_eq!(lines, ["The sack's contents spill out onto the floor."]);
    assert_eq!(floor(&w, orc), [K::DAGGER, K::ARROW].map(Some));
}

// ---- meatcorpse (mon.c:1653-1721) ----

// C: mon.c:1671-1721
#[test]
fn a_ghoul_eats_one_corpse_and_no_harmful_one() {
    let mut w = hero();
    let ghoul = monster(&mut w, "ghoul", 11);
    let newts = lay_corpse(&mut w, ghoul, "NEWT");
    w.arena.items[newts].quantity = 2;
    lay(&mut w, ghoul, K::GLOB_OF_GREEN_SLIME);
    for species in ["LICHEN", "COCKATRICE", "DEATH"] {
        lay_corpse(&mut w, ghoul, species);
    }
    let mut ate = Nothing;
    let lines = said(&mut w, |w, ev| ate = w.meatcorpse(ghoul, ev));
    assert_eq!(ate, Ate);
    assert_eq!(lines, ["The ghoul eats a newt corpse!"]);
    assert_eq!(w.arena.items[newts].quantity, 1);
    assert_eq!(w.arena.actors[ghoul].mon.meating, 0, "it eats at once");
    assert_eq!(w.meatcorpse(ghoul, &mut Vec::new()), Ate);
    assert_eq!(w.meatcorpse(ghoul, &mut Vec::new()), Nothing);
    assert_eq!(floor(&w, ghoul).len(), 4);
}

// C: mon.c:1704-1707
#[test]
fn an_unseen_ghoul_is_heard() {
    let mut w = hero();
    blind_hero(&mut w);
    let ghoul = monster(&mut w, "ghoul", 11);
    lay_corpse(&mut w, ghoul, "NEWT");
    let lines = said(&mut w, |w, ev| {
        assert_eq!(w.meatcorpse(ghoul, ev), Ate);
    });
    assert_eq!(lines, ["You hear a masticating sound."]);
}

// ---- m_consume_obj (mon.c:1390-1452) ----

/// `name` eats an object of the species.
fn consume(w: &mut SimulationWorld, name: &str, kind: K, species: Option<&str>) -> Meal {
    let mon = monster(w, name, 11);
    let id = lay(w, mon, kind);
    if let Some(species) = species {
        of_species(w, id, species);
    }
    let m = &mut w.arena.actors[mon];
    (m.hp, m.max_hp) = (3, 40);
    (m.mon.mcansee, m.mon.mblinded) = (false, 9);
    let lines = said(w, |w, ev| w.m_consume_obj(mon, id, true, ev));
    assert!(!w.arena.items.contains_key(id));
    Meal { mon, lines }
}

struct Meal {
    mon: ActorId,
    lines: Vec<String>,
}

// C: mon.c:1395-1399, 1443-1445; muse.c mcureblindness
#[test]
fn a_meal_heals_the_eater_and_its_eyes() {
    for (kind, species, hp, sees) in [
        // by the weight of the kind
        (K::DAGGER, None, 13, false),
        (K::CARROT, None, 5, true),
        (K::CORPSE, Some("NURSE"), 40, true),
    ] {
        let mut w = hero();
        let meal = consume(&mut w, "hill orc", kind, species);
        let m = &w.arena.actors[meal.mon];
        assert_eq!((m.hp, m.mon.mcansee), (hp, sees), "{kind:?}");
        let want: &[&str] = if sees {
            &["The hill orc can see again."]
        } else {
            &[]
        };
        assert_eq!(meal.lines, want, "{kind:?}");
    }
    // a pet is healed by dog_eat, a monster without eyes says nothing
    let mut w = hero();
    let cube = consume(&mut w, "gelatinous cube", K::CARROT, None);
    assert!(w.arena.actors[cube.mon].mon.mcansee);
    assert!(cube.lines.is_empty());
}

// C: mon.c:1423-1427
#[test]
fn a_wraith_corpse_raises_the_eater_a_level() {
    let mut w = hero();
    let ghoul = monster(&mut w, "ghoul", 11);
    let level = w.arena.actors[ghoul].level;
    lay_corpse(&mut w, ghoul, "WRAITH");
    assert_eq!(w.meatcorpse(ghoul, &mut Vec::new()), Ate);
    assert_eq!(w.arena.actors[ghoul].level, level + 1);
}

// C: mon.c:1406, 1418-1422
#[test]
fn slime_turns_the_eater_into_slime() {
    let mut w = hero();
    let meal = consume(&mut w, "hill orc", K::GLOB_OF_GREEN_SLIME, None);
    let m = &w.arena.actors[meal.mon];
    let now = w.ruleset.monster_for_actor(m).and_then(|d| d.id);
    assert_eq!(now, Some(Pm::GREEN_SLIME));
}

// ---- mon_givit, mon_give_prop (mon.c:1723-1823) ----

// C: mon.c:1734-1773
#[test]
fn a_resistance_shows_once() {
    for (prop, line) in [
        (Prop::FireRes, "The hill orc shivers slightly."),
        (Prop::ColdRes, "The hill orc looks quite warm."),
        (Prop::SleepRes, "The hill orc looks wide awake."),
        (Prop::DisintRes, "The hill orc looks very firm."),
        (
            Prop::ShockRes,
            "The hill orc crackles with static electricity.",
        ),
    ] {
        let mut w = hero();
        let orc = monster(&mut w, "hill orc", 11);
        assert!(!w.mon_resists_elem(orc, prop));
        let lines = said(&mut w, |w, ev| w.mon_give_prop(orc, prop, ev));
        assert_eq!(lines, [line]);
        assert!(w.mon_resists_elem(orc, prop));
        let again = said(&mut w, |w, ev| w.mon_give_prop(orc, prop, ev));
        assert!(again.is_empty());
    }
    let mut w = hero();
    let newt = monster(&mut w, "newt", 11);
    let lines = said(&mut w, |w, ev| w.mon_give_prop(newt, Prop::PoisonRes, ev));
    assert_eq!(lines, ["The newt looks healthy."]);
    // an orc resists poison by birth: it gets the intrinsic without a word
    let orc = monster(&mut w, "hill orc", 12);
    let lines = said(&mut w, |w, ev| w.mon_give_prop(orc, Prop::PoisonRes, ev));
    assert!(lines.is_empty());
    assert_ne!(w.arena.actors[orc].mon.mintrinsics.0, 0);
    // and a monster cannot have telepathy
    let before = w.arena.actors[newt].mon.mintrinsics;
    w.mon_give_prop(newt, Prop::Telepat, &mut Vec::new());
    assert_eq!(w.arena.actors[newt].mon.mintrinsics, before);
}

// C: mon.c:1817-1823, eat.c should_givit
#[test]
fn a_corpse_gives_its_resistance_by_the_level_of_the_dead() {
    // a fire ant is of level 3
    for (roll, gets) in [(2, true), (3, false)] {
        let mut w = hero();
        let ghoul = monster(&mut w, "ghoul", 11);
        let ant = w
            .ruleset
            .monsters
            .iter()
            .position(|d| d.id == Some(Pm::FIRE_ANT));
        tape(&mut w, &[("rn2", 1, 0), ("rn2", 15, roll)]);
        w.mon_givit(ghoul, ant.unwrap(), &mut Vec::new());
        assert_eq!(w.tape_left(), 0);
        assert_eq!(w.mon_resists_elem(ghoul, Prop::FireRes), gets);
        // the dead get nothing, but C draws for the property first
        w.arena.actors[ghoul].is_dead = true;
        tape(&mut w, &[("rn2", 1, 0)]);
        w.mon_givit(ghoul, ant.unwrap(), &mut Vec::new());
        assert_eq!(w.tape_left(), 0);
    }
}

fn eats_stalker(w: &mut SimulationWorld, mon: ActorId) -> Vec<String> {
    let mut all = w.ruleset.monsters.iter();
    let stalker = all.position(|d| d.id == Some(Pm::STALKER)).unwrap();
    said(w, |w, ev| w.mon_givit(mon, stalker, ev))
}

// C: mon.c:1786-1815
#[test]
fn the_flesh_of_a_stalker_makes_the_eater_invisible() {
    // she sees invisible: it does not vanish
    let mut w = hero();
    w.set_intrinsic(Prop::SeeInvis, FROMOUTSIDE);
    let ghoul = monster(&mut w, "ghoul", 11);
    assert_eq!(
        eats_stalker(&mut w, ghoul),
        ["The ghoul becomes invisible."]
    );
    let m = &w.arena.actors[ghoul].mon;
    assert!(m.perminvis && m.minvis && m.mstun);
    // it is invisible for good
    w.arena.actors[ghoul].mon.mstun = false;
    assert!(eats_stalker(&mut w, ghoul).is_empty());
    assert!(w.arena.actors[ghoul].mon.mstun);
    // in a mummy wrapping it stays in sight
    let orc = monster(&mut w, "hill orc", 12);
    give_worn(
        &mut w,
        orc,
        K::MUMMY_WRAPPING,
        Buc::Uncursed,
        0,
        WornMask::W_ARMC,
    );
    w.arena.actors[orc].mon.invis_blkd = true;
    let want = ["The hill orc seems to flicker."];
    assert_eq!(eats_stalker(&mut w, orc), want);
    let m = &w.arena.actors[orc].mon;
    assert!(m.perminvis && !m.minvis);
}

// C: mon.c:1809
#[test]
fn the_eater_of_a_stalker_vanishes() {
    let mut w = hero();
    let ghoul = monster(&mut w, "ghoul", 11);
    assert_eq!(eats_stalker(&mut w, ghoul), ["The ghoul vanishes."]);
}

// ---- quickmimic (dogmove.c:1472-1541) ----

/// A pet that is at its meal.
fn at_table(w: &mut SimulationWorld, name: &str) -> ActorId {
    let pet = monster(w, name, 11);
    let m = &mut w.arena.actors[pet];
    (m.is_tame, m.is_peaceful, m.tameness) = (true, true, 10);
    m.mon.meating = 5;
    pet
}

// C: dogmove.c:1490-1500, 1531-1535
#[test]
fn a_pet_that_ate_a_mimic_takes_a_shape() {
    // the pet, the rows of C's qm[] it draws, what it becomes
    let cases: [(&str, &[i64], &str); 5] = [
        ("housecat", &[0, 4], "a dog"),
        ("housecat", &[6], "a giant rat"),
        ("jackal", &[0, 7], "a sink"),
        ("jackal", &[8], "a tripe ration"),
        // five rows that do not fit: the last one
        ("housecat", &[0, 1, 2, 3, 7], "a tripe ration"),
    ];
    for (name, rolls, want) in cases {
        let mut w = hero();
        let pet = at_table(&mut w, name);
        let draws: Vec<_> = rolls.iter().map(|r| ("rn2", 9, *r)).collect();
        tape(&mut w, &draws);
        let lines = said(&mut w, |w, ev| w.quickmimic(pet, ev));
        assert_eq!(w.tape_left(), 0, "{name}");
        let want = format!("You see {want} appear where your {name} was!");
        assert_eq!(lines, [want]);
        assert_ne!(w.arena.actors[pet].mon.m_ap_type, MApType::Nothing);
    }
}

// C: dogmove.c:1478-1479
#[test]
fn a_pet_keeps_its_shape_after_the_meal_or_under_protection() {
    for protected in [false, true] {
        let mut w = hero();
        let pet = at_table(&mut w, "housecat");
        if protected {
            w.set_intrinsic(Prop::ProtFromShapeChangers, FROMOUTSIDE);
        } else {
            w.arena.actors[pet].mon.meating = 0;
        }
        tape(&mut w, &[]);
        assert!(said(&mut w, |w, ev| w.quickmimic(pet, ev)).is_empty());
        assert_eq!(w.arena.actors[pet].mon.m_ap_type, MApType::Nothing);
    }
}

// C: dogmove.c:1509, 1536-1537
#[test]
fn a_shape_out_of_sight_is_only_sensed() {
    let mut w = hero();
    blind_hero(&mut w);
    w.set_intrinsic(Prop::Telepat, FROMOUTSIDE);
    let pet = at_table(&mut w, "housecat");
    tape(&mut w, &[("rn2", 9, 4)]);
    let lines = said(&mut w, |w, ev| w.quickmimic(pet, ev));
    assert_eq!(
        lines,
        ["You sense that your housecat feels rather dog-ish."]
    );
}

// C: mon.c:1448-1449
#[test]
fn a_pet_eats_a_mimic() {
    let mut w = hero();
    let pet = at_table(&mut w, "housecat");
    let id = lay_corpse(&mut w, pet, "SMALL_MIMIC");
    tape(&mut w, &[FRAIL, ("rn2", 9, 8)]);
    let lines = said(&mut w, |w, ev| w.m_consume_obj(pet, id, true, ev));
    assert_eq!(
        lines,
        ["You see a tripe ration appear where your housecat was!"]
    );
    assert_eq!(w.tape_left(), 0);
}

// C: dogmove.c:1496-1498: `mappearance` is the object's number in C's table,
// the one that sight and the loader read
#[test]
fn a_pet_that_looks_like_an_object_carries_the_number_of_c() {
    let mut w = hero();
    let pet = at_table(&mut w, "housecat");
    tape(&mut w, &[("rn2", 9, 8)]);
    w.quickmimic(pet, &mut Vec::new());
    let m = &w.arena.actors[pet].mon;
    assert_eq!(m.m_ap_type, MApType::Object);
    assert_eq!(
        m.mappearance,
        u32::from(K::TRIPE_RATION.obj_index().c_otyp())
    );
}

// Every line of this file in Ukrainian
#[test]
fn the_lines_are_ukrainian_too() {
    let mut w = hero();
    w.set_locale(nethacked_types::Locale::Uk);
    let orc = monster(&mut w, "hill orc", 11);
    let mut lines = said(&mut w, |w, ev| {
        lay(w, orc, K::GOLD_PIECE);
        w.mpickgold(orc, ev);
        lay(w, orc, K::DAGGER);
        w.mpickstuff(orc, ev);
        let sack = lay_sack(w, orc);
        w.m_consume_obj(orc, sack, true, ev);
        for prop in [
            Prop::FireRes,
            Prop::ColdRes,
            Prop::SleepRes,
            Prop::DisintRes,
            Prop::ShockRes,
        ] {
            w.mon_give_prop(orc, prop, ev);
        }
        (
            w.arena.actors[orc].mon.mcansee,
            w.arena.actors[orc].mon.mblinded,
        ) = (false, 9);
        let carrot = lay(w, orc, K::CARROT);
        w.m_consume_obj(orc, carrot, true, ev);
    });
    lines.extend(eats_stalker(&mut w, orc));
    assert_eq!(lines.len(), 10, "{lines:?}");
    let mut w = hero();
    w.set_locale(nethacked_types::Locale::Uk);
    let cube = monster(&mut w, "gelatinous cube", 11);
    let pet = monster(&mut w, "housecat", 12);
    w.arena.actors[pet].mon.meating = 5;
    lines.extend(said(&mut w, |w, ev| {
        for pile in [&[K::DAGGER][..], &[K::DAGGER, K::RUBY]] {
            for kind in pile {
                lay(w, cube, *kind);
            }
            assert_eq!(w.meatobj(cube, ev), Ate);
        }
        w.quickmimic(pet, ev);
        blind_hero(w);
        for pile in [&[K::DAGGER][..], &[K::DAGGER, K::RUBY]] {
            for kind in pile {
                lay(w, cube, *kind);
            }
            assert_eq!(w.meatobj(cube, ev), Ate);
        }
    }));
    assert_eq!(lines.len(), 15, "{lines:?}");
    for line in &lines {
        let latin = line.chars().filter(char::is_ascii_alphabetic).count();
        assert_eq!(latin, 0, "{line}");
    }
}

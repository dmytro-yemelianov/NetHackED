//! D2: a change of shape (C mon.c `newcham`, `select_newcham_form`,
//! `decide_to_shapeshift`, `vamprises`; worn.c `mon_break_armor`). The calls
//! of the traces come first; below them the lines of C that no trace reaches.

#[path = "support/death.rs"]
mod death;
#[path = "support/gear.rs"]
mod gear;
#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/replay_traces.rs"]
mod replay;

use gear::{give_worn, monster, said};
use nethacked_arena::{ActorId, ActorSpecies};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm, WornMask};
use nethacked_sim::mdeath::{NC_SHOW_MSG, XKILL_GIVEMSG};
use nethacked_sim::oracle::{CallDiff, Diff, DiffKind, Trace};
use nethacked_sim::{Buc, SimulationWorld};
use pack_hero::hero;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// Why a recorded `newcham` may differ, but for the stubs of other lanes.
fn newcham_excuse(_: &str, t: &Trace, d: &CallDiff) -> Option<&'static str> {
    let all = |f: &dyn Fn(&Diff) -> bool| d.diffs.iter().all(f);
    let smell = |x: &Diff| {
        x.kind == DiffKind::Message
            && x.text.ends_with("Rust []")
            && (x.text.contains("smell") || x.text.contains("stench"))
    };
    if all(&smell) {
        return Some("usmellmon (not ported)");
    }
    // expels ends with spoteffects(TRUE) (mhitu.c:305), whose look_here
    // tells what lies where she lands
    let floor = |x: &Diff| x.kind == DiffKind::Message && x.text.contains("lying here on the");
    if all(&floor) {
        return Some("spoteffects of the hero an engulfer lets out (M6)");
    }
    if all(&|x| x.text.contains(" meverseen: C 0, Rust 1")) && replay::gas(t, d.event) {
        return Some("a gas cloud hides it (M6)");
    }
    None
}

// C: mon.c:5278-5535 newcham, mon.c:5157 select_newcham_form, worn.c:1177
// mon_break_armor
#[test]
fn every_recorded_newcham_agrees() {
    let r = replay::replay_all("newcham", newcham_excuse);
    println!("{r:?}");
    assert!(r.calls >= 130, "{} calls", r.calls);
    assert!(r.entered.is_empty(), "stubs: {:?}", r.entered);
}

/// The C index of a monster's species.
fn species(w: &SimulationWorld, mon: ActorId) -> Pm {
    let def = w.ruleset.monster_for_actor(&w.arena.actors[mon]);
    def.and_then(|d| d.id).expect("a species of C")
}

/// A monster that is a shapeshifter of `cham` in the shape `name`.
fn shifter(w: &mut SimulationWorld, name: &str, cham: Pm) -> ActorId {
    let mon = monster(w, name, 11);
    w.arena.actors[mon].mon.cham = Some(ActorSpecies::Vanilla(cham.c_name().into()));
    mon
}

/// The index of a species in the ruleset.
fn mndx(w: &SimulationWorld, pm: Pm) -> usize {
    let is = |d: &nethacked_data::MonsterDef| d.id == Some(pm);
    w.ruleset.monsters.iter().position(is).expect("the species")
}

// C: mon.c:5368-5378 (the new points keep the share of the old)
#[test]
fn a_chameleon_changes_and_keeps_its_share_of_points() {
    let mut w = hero();
    let cham = shifter(&mut w, "chameleon", Pm::CHAMELEON);
    let m = &mut w.arena.actors[cham];
    (m.hp, m.max_hp) = (6, 12);
    let to = mndx(&w, Pm::JACKAL);
    let lines = said(&mut w, |w, ev| {
        assert!(w.newcham(cham, Some(to), NC_SHOW_MSG, false, ev))
    });
    assert_eq!(lines, ["The chameleon turns into a jackal!"]);
    assert_eq!(species(&w, cham), Pm::JACKAL);
    let m = &w.arena.actors[cham];
    assert_eq!(m.hp, m.max_hp / 2, "half of {}", m.max_hp);
    assert!(m.mon.cham.is_some(), "it is still a chameleon");
    assert!(!said(&mut w, |w, ev| assert!(!w.newcham(
        cham,
        Some(to),
        0,
        false,
        ev
    )))
    .iter()
    .any(|_| true));
}

// C: mon.c:5520-5532 (in the monsters' turn, `svc.context.mon_moving`, the
// new form looks for the hero again and may fear her square: monflee for
// rn1(9, 2) turns, "%s turns to flee."); in the hero's move it does not
#[test]
fn a_new_form_fears_elbereth_in_its_own_move() {
    for mon_moving in [false, true] {
        let mut w = hero();
        let here = w.hero_coord();
        let elbereth =
            nethacked_core::Engraving::new("Elbereth", nethacked_core::EngravingMedium::Dust(8));
        w.level.set_engraving(here, elbereth);
        // a human is not scared of Elbereth; a jackal is (monmove.c onscary)
        let man = monster(&mut w, "Woodland-elf", 11);
        let m = &mut w.arena.actors[man].mon;
        (m.mux, m.muy) = (here.x as i16, here.y as i16);
        let to = mndx(&w, Pm::JACKAL);
        let lines = said(&mut w, |w, ev| {
            assert!(w.newcham(man, Some(to), 0, mon_moving, ev))
        });
        let m = &w.arena.actors[man];
        if mon_moving {
            assert!(m.is_fleeing, "{lines:?}");
            assert!((2..=10).contains(&m.mon.mfleetim), "{}", m.mon.mfleetim);
            assert_eq!(lines, ["The jackal turns to flee."]);
        } else {
            assert!(!m.is_fleeing && lines.is_empty(), "{lines:?}");
        }
    }
}

// C: mon.c:2899-2941 vamprises
#[test]
fn a_vampire_rises_from_its_bat() {
    let mut w = hero();
    let bat = shifter(&mut w, "vampire bat", Pm::VAMPIRE);
    let lines = said(&mut w, |w, ev| w.xkilled(bat, XKILL_GIVEMSG, ev));
    assert_eq!(lines[0], "You kill the vampire bat!");
    assert_eq!(
        lines[1],
        "The seemingly dead vampire bat suddenly transforms and rises as a vampire!"
    );
    assert_eq!(species(&w, bat), Pm::VAMPIRE);
    let m = &w.arena.actors[bat];
    assert!(m.hp >= 10 && m.hp == m.max_hp && !m.is_dead);
    assert_eq!(m.mon.cham, None, "in its own shape");
    assert_eq!(w.ending.died.get(&Pm::VAMPIRE_BAT), None, "nothing died");
}

/// A fog cloud that is a vampire, on a closed door of `trapped`.
fn fog_on_a_door(w: &mut SimulationWorld, trapped: bool) -> ActorId {
    use nethacked_types::{DoorState, Tile};
    let fog = shifter(w, "fog cloud", Pm::VAMPIRE);
    let state = DoorState::Closed;
    w.level
        .set_tile(w.arena.actors[fog].coord, Tile::Door { state, trapped });
    fog
}

// C: mon.c:2968-2974 (vamprises turns flags.verbose off around mb_trapped:
// only the door's own line, mon.c:2957-2964)
#[test]
fn a_vampire_rising_on_a_trapped_door_says_only_the_door_line() {
    let mut w = hero();
    let fog = fog_on_a_door(&mut w, true);
    let lines = said(&mut w, |w, ev| w.xkilled(fog, XKILL_GIVEMSG, ev));
    assert_eq!(lines[2], "The door is smashed and it explodes!");
    assert!(!lines.iter().any(|l| l.contains("KABOOM")), "{lines:?}");
    let mut w = hero();
    let fog = fog_on_a_door(&mut w, true);
    gear::blind_hero(&mut w);
    let lines = said(&mut w, |w, ev| w.xkilled(fog, XKILL_GIVEMSG, ev));
    assert_eq!(lines[1], "You hear an explosion.");
    assert!(!lines.iter().any(|l| l.contains("nearby")), "{lines:?}");
}

// C: pline.c:442 You_hear (nothing for a deaf hero who is awake); worn.c:1199
// mon_break_armor, mon.c:2957 vamprises
#[test]
fn a_deaf_hero_hears_neither_armor_nor_a_door() {
    let mut w = hero();
    gear::blind_hero(&mut w);
    w.set_intrinsic(nethacked_data::Prop::Deaf, 0x0400_0000);
    let orc = monster(&mut w, "hill orc", 12);
    give_worn(&mut w, orc, K::RING_MAIL, Buc::Uncursed, 0, WornMask::W_ARM);
    let to = mndx(&w, Pm::HILL_GIANT);
    let lines = said(&mut w, |w, ev| {
        assert!(w.newcham(orc, Some(to), 0, false, ev))
    });
    assert_eq!(lines, Vec::<String>::new());
    let fog = fog_on_a_door(&mut w, false);
    let lines = said(&mut w, |w, ev| w.xkilled(fog, XKILL_GIVEMSG, ev));
    assert!(!lines.iter().any(|l| l.contains("hear")), "{lines:?}");
}

// C: mon.c:2933 vamprises -> newcham with svc.context.mon_moving, mon.c:5522-5533
// (a pet's kill is in the monsters' turn: the risen vampire fears Elbereth)
#[test]
fn a_vampire_a_pet_killed_rises_in_the_monsters_turn() {
    let mut w = hero();
    let here = w.hero_coord();
    let elbereth =
        nethacked_core::Engraving::new("Elbereth", nethacked_core::EngravingMedium::Dust(8));
    w.level.set_engraving(here, elbereth);
    let bat = shifter(&mut w, "vampire bat", Pm::VAMPIRE);
    let m = &mut w.arena.actors[bat].mon;
    (m.mux, m.muy) = (here.x as i16, here.y as i16);
    let dog = monster(&mut w, "little dog", 12);
    let m = &mut w.arena.actors[dog];
    (m.is_tame, m.tameness, m.is_peaceful) = (true, 10, true);
    w.arena.actors[bat].hp = 0;
    w.attack.mon_moving = true; // the pet's move (allmain.c:210)
    let lines = said(&mut w, |w, ev| w.on_actor_killed(dog, bat, ev));
    assert_eq!(species(&w, bat), Pm::VAMPIRE, "{lines:?}");
    let m = &w.arena.actors[bat];
    assert!(
        m.is_fleeing && (2..=10).contains(&m.mon.mfleetim),
        "{lines:?}"
    );
    // newcham's monflee speaks before vamprises' own line
    let rises = "The seemingly dead vampire bat suddenly transforms and rises as a vampire!";
    assert_eq!(lines[1..], ["The vampire turns to flee.", rises]);
}

// C: mon.c mondead -> vamprises -> newcham, which reads the global
// svc.context.mon_moving (mon.c:5522-5533): a bat that dies in the monsters'
// turn rises as a vampire that fears Elbereth; in the hero's it does not
#[test]
fn a_vampire_that_dies_in_the_monsters_turn_fears_elbereth() {
    for mon_moving in [false, true] {
        let mut w = hero();
        let here = w.hero_coord();
        let elbereth =
            nethacked_core::Engraving::new("Elbereth", nethacked_core::EngravingMedium::Dust(8));
        w.level.set_engraving(here, elbereth);
        let bat = shifter(&mut w, "vampire bat", Pm::VAMPIRE);
        let m = &mut w.arena.actors[bat].mon;
        (m.mux, m.muy) = (here.x as i16, here.y as i16);
        w.attack.mon_moving = mon_moving;
        let lines = said(&mut w, |w, ev| w.mondead(bat, ev));
        assert_eq!(species(&w, bat), Pm::VAMPIRE, "{lines:?}");
        assert_eq!(w.arena.actors[bat].is_fleeing, mon_moving, "{lines:?}");
    }
}

// C: worn.c:1185-1227 (a big form bursts its armor), worn.c:1228-1266 (a
// small one slips out of it)
#[test]
fn armor_bursts_on_a_giant_and_falls_off_a_mouse() {
    let mut w = hero();
    let orc = monster(&mut w, "hill orc", 11);
    w.arena.actors[orc].sex = Some(nethacked_arena::ActorSex::Male);
    let mail = give_worn(&mut w, orc, K::RING_MAIL, Buc::Uncursed, 0, WornMask::W_ARM);
    let to = mndx(&w, Pm::HILL_GIANT);
    let lines = said(&mut w, |w, ev| {
        assert!(w.newcham(orc, Some(to), 0, false, ev))
    });
    assert_eq!(lines, ["The hill giant breaks out of his armor!"]);
    assert!(w.arena.items.get(mail).is_none(), "the armor is gone");

    let orc = monster(&mut w, "hill orc", 12);
    let mail = give_worn(&mut w, orc, K::RING_MAIL, Buc::Uncursed, 0, WornMask::W_ARM);
    let to = mndx(&w, Pm::SEWER_RAT);
    let lines = said(&mut w, |w, ev| {
        assert!(w.newcham(orc, Some(to), 0, false, ev))
    });
    assert_eq!(lines, ["The sewer rat's armor falls around it!"]);
    let at = w.arena.actors[orc].coord;
    assert_eq!(
        w.arena.items[mail].location,
        nethacked_arena::ItemLocation::Floor(at)
    );
    assert_eq!(w.arena.items[mail].obj.owornmask, 0);
}

// C: worn.c:1201-1203 (a mummy wrapping adapts to small and very big sizes)
#[test]
fn a_mummy_wrapping_stays_on_a_giant() {
    let mut w = hero();
    let mummy = monster(&mut w, "human mummy", 11);
    let wrap = give_worn(
        &mut w,
        mummy,
        K::MUMMY_WRAPPING,
        Buc::Uncursed,
        0,
        WornMask::W_ARMC,
    );
    let to = mndx(&w, Pm::HILL_GIANT);
    said(&mut w, |w, ev| {
        assert!(w.newcham(mummy, Some(to), 0, false, ev))
    });
    assert_eq!(w.arena.items[wrap].obj.owornmask, WornMask::W_ARMC.bits());
}

// C: mon.c:4621 rescham, mon.c:4431 normal_shape (protection from shape
// changers shows the true form)
#[test]
fn protection_from_shape_changers_shows_the_true_form() {
    let mut w = hero();
    let cham = shifter(&mut w, "jackal", Pm::CHAMELEON);
    let lines = said(&mut w, |w, ev| w.rescham(ev));
    assert_eq!(lines, ["The jackal turns into a chameleon!"]);
    assert_eq!(species(&w, cham), Pm::CHAMELEON);
    assert_eq!(w.arena.actors[cham].mon.cham, None, "it changes no more");
    w.restartcham();
    assert!(
        w.arena.actors[cham].mon.cham.is_some(),
        "until the ring comes off"
    );
}

// C: mon.c:4886-4890 (a shapeshifter rn2(6), then 3 to 12 turns of rest)
#[test]
fn a_shapeshifter_rests_after_it_changes() {
    let mut changed = 0;
    for seed in 0..40u64 {
        let mut w = hero();
        w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(seed);
        let cham = shifter(&mut w, "chameleon", Pm::CHAMELEON);
        said(&mut w, |w, ev| w.decide_to_shapeshift(cham, ev));
        let rest = w.arena.actors[cham].mspec_used;
        if rest > 0 {
            changed += 1;
            assert!((3..=12).contains(&rest), "seed {seed}: {rest}");
            let before = w.arena.actors[cham].species.clone();
            said(&mut w, |w, ev| w.decide_to_shapeshift(cham, ev));
            assert_eq!(w.arena.actors[cham].species, before, "it rests");
        }
    }
    assert!(changed > 0);
}

// C: wizard.c:538-581 pick_nasty: an arch-lich out of Gehennom, or too hard
// for a doppelganger, gives way to the master lich; a red dragon too hard
// for a doppelganger stays, for its baby is a juvenile
#[test]
fn a_shapeshifter_takes_a_nasty_form_or_the_one_below_it() {
    for (cham, first, nth, form) in [
        (Pm::SANDESTIN, 1, 22, Pm::MASTER_LICH),
        (Pm::SANDESTIN, 1, 21, Pm::RED_DRAGON),
        (Pm::DOPPELGANGER, 0, 22, Pm::MASTER_LICH),
        (Pm::DOPPELGANGER, 0, 21, Pm::RED_DRAGON),
    ] {
        let mut w = hero();
        let mon = shifter(&mut w, cham.c_name(), cham);
        let rn2 = |arg, result| nethacked_sim::oracle::Draw {
            func: "rn2".into(),
            args: vec![arg],
            result,
            site: String::new(),
        };
        w.attach_open_tape(vec![rn2(7, first), rn2(44, nth)]);
        said(&mut w, |w, ev| {
            w.newcham(mon, None, 0, false, ev);
        });
        assert_eq!(species(&w, mon), form, "{cham:?} rolled {nth}");
    }
}

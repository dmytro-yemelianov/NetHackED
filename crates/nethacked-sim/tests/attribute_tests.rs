//! Hero attributes (C attrib.c acurr, acurrstr, adjattrib, gainstr, losestr,
//! exerchk; pickup.c encumber_msg; botl.c get_strength_str).

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_core::ac::ArmorSlot;
use nethacked_sim::oracle;
use nethacked_sim::{
    attr_text, ActionAst, Attr, Buc, GameEvent, ItemClass, Killer, SimulationWorld,
};
use nethacked_types::Locale;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    let mut w = one_hero::new(1);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    w.progress.attr_base = [16, 10, 10, 14, 16, 8];
    w.progress.attr_max = w.progress.attr_base;
    w
}

fn item(name: &str, class: ItemClass, weight: u32, location: ItemLocation) -> ItemRecord {
    ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: name.into(),
        class,
        weight,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location,
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 0,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    }
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn tape(text: &str) -> Vec<oracle::Draw> {
    oracle::draws(&oracle::parse(text).expect("tape"))
}

#[test]
fn acurr_clamps_and_branches() {
    let mut w = world();
    w.progress.attr_base[Attr::Str.index()] = 130;
    w.progress.attr_base[Attr::Int.index()] = 1;
    w.progress.attr_base[Attr::Wis.index()] = 30;
    assert_eq!(w.acurr(Attr::Str), 125);
    assert_eq!(w.acurrstr(), 25);
    assert_eq!((w.acurr(Attr::Int), w.acurr(Attr::Wis)), (3, 25));
    w.progress.attr_base[Attr::Str.index()] = 1;
    assert_eq!(w.acurr(Attr::Str), 3, "Str is at least 3");
    for (st, folded) in [
        (18, 18),
        (19, 19),
        (68, 20),
        (118, 21),
        (121, 21),
        (122, 22),
    ] {
        w.progress.attr_base[Attr::Str.index()] = st;
        assert_eq!(w.acurrstr(), folded, "Str {st}");
    }
    w.progress.abon[Attr::Dex.index()] = 2;
    w.progress.atemp[Attr::Dex.index()] = -1;
    assert_eq!(w.acurr(Attr::Dex), 15, "base 14 + abon 2 + atemp -1");

    let pid = w.player_id;
    let worn = |w: &mut SimulationWorld, name, slot| {
        let gear = item(name, ItemClass::Armor, 10, ItemLocation::CarriedBy(pid));
        let id = w.arena.spawn_item(gear);
        w.setworn(Some(id), nethacked_sim::worn::armor_mask(slot));
    };
    worn(&mut w, "gauntlets of power", ArmorSlot::Gloves);
    assert_eq!(w.acurr(Attr::Str), 125, "gauntlets of power");
    worn(&mut w, "dunce cap", ArmorSlot::Helmet);
    assert_eq!(
        (w.acurr(Attr::Int), w.acurr(Attr::Wis)),
        (6, 6),
        "dunce cap"
    );
    let (changed, events) = w.adjattrib(Attr::Int, 1, 0);
    assert!(!changed);
    assert_eq!(
        lines(&events),
        ["Your cap constricts briefly, then relaxes again."]
    );

    let mut hammer = item(
        "war hammer",
        ItemClass::Weapon,
        50,
        ItemLocation::CarriedBy(pid),
    );
    hammer.artifact_id = Some("ART_OGRESMASHER".into());
    let worn_id = w.arena.spawn_item(hammer);
    w.set_uwep(Some(worn_id));
    assert_eq!(w.acurr(Attr::Con), 25, "Ogresmasher");
}

#[test]
fn adjattrib_messages_both_ways() {
    let mut w = world();
    let (changed, events) = w.adjattrib(Attr::Str, 1, 0);
    assert!(changed);
    assert_eq!(lines(&events), ["You feel strong!"]);
    assert_eq!(
        w.progress.attr_max[Attr::Str.index()],
        17,
        "a gain raises the maximum"
    );
    let (_, events) = w.adjattrib(Attr::Str, -2, 0);
    assert_eq!(lines(&events), ["You feel very weak!"]);
    assert_eq!(w.acurr(Attr::Str), 15);
    let (_, events) = w.adjattrib(Attr::Dex, -1, 1);
    assert!(lines(&events).is_empty(), "msgflg > 0 is silent");

    w.progress.attr_base[Attr::Str.index()] = 118;
    w.progress.attr_max[Attr::Str.index()] = 118;
    let (changed, events) = w.adjattrib(Attr::Str, 1, 0);
    assert!(!changed);
    assert_eq!(lines(&events), ["You're already as strong as you can get."]);
    let (_, events) = w.adjattrib(Attr::Str, 1, -1);
    assert!(lines(&events).is_empty(), "msgflg < 0 tells only a change");
    w.set_locale(Locale::Uk);
    let (_, events) = w.adjattrib(Attr::Str, -1, 0);
    assert_eq!(lines(&events), ["Ви почуваєтеся слабше!"]);
    w.set_locale(Locale::En);

    // Below the race minimum the maximum drops by rn2(min - base + 1).
    w.progress.attr_base[Attr::Wis.index()] = 3;
    w.attach_tape(tape("rng rn2(2)=1 @adjattrib attrib.c:166"));
    let (changed, events) = w.adjattrib(Attr::Wis, -1, 0);
    assert_eq!(w.tape_left(), 0);
    assert!(!changed);
    assert_eq!(lines(&events), ["Your innate wisdom has declined."]);
    let i = Attr::Wis.index();
    assert_eq!((w.progress.attr_base[i], w.progress.attr_max[i]), (3, 9));
}

#[test]
fn gainstr_and_losestr_follow_c() {
    let mut w = world();
    w.attach_tape(tape(
        "rng rn2(4)=0 @gainstr attrib.c:209\nrng rnd(6)=4 @gainstr attrib.c:209",
    ));
    let events = w.gainstr(false, 0, true);
    assert_eq!(lines(&events), ["You feel very strong!"]);
    assert_eq!(w.acurr(Attr::Str), 20, "16 + 4 = 18/02");
    assert!(
        lines(&w.gainstr(true, 1, false)).is_empty(),
        "cursed, silent"
    );
    assert_eq!(w.acurr(Attr::Str), 19);

    // Str 4 loses 3: two points below the minimum cost 3..6 HP each.
    w.progress.attr_base[Attr::Str.index()] = 4;
    let pid = w.player_id;
    w.arena.actors.get_mut(pid).unwrap().hp = 30;
    w.arena.actors.get_mut(pid).unwrap().max_hp = 30;
    w.hero.base_hp = 30;
    w.hero.base_max_hp = 30;
    w.attach_tape(tape(
        "rng rn2(4)=1 @losestr attrib.c:235\nrng rn2(4)=3 @losestr attrib.c:235",
    ));
    w.losestr(3, Killer::an(""));
    let hero = &w.arena.actors[pid];
    assert_eq!((hero.hp, hero.max_hp), (20, 20), "4 + 6 HP and max HP");
    assert_eq!(w.acurr(Attr::Str), 3);

    w.arena.actors.get_mut(pid).unwrap().hp = 5;
    w.hero.base_hp = 5;
    w.attach_tape(tape("rng rn2(4)=3 @losestr attrib.c:235"));
    let events = w.losestr(1, Killer::an(""));
    assert!(lines(&events).iter().any(|l| l == "You die..."));
    let end = w.game_end().expect("losestr killed her");
    assert_eq!(
        w.killer_text().as_deref(),
        Some("killed by terminal frailty"),
        "{end:?}"
    );
}

#[test]
fn exerchk_raises_on_tape() {
    let mut w = world();
    w.scheduler.turn = 600;
    w.player_nutrition = 900;
    w.progress.attr_exercise[Attr::Str.index()] = 30;
    w.progress.attr_exercise[Attr::Dex.index()] = -20;
    w.attach_tape(tape(
        "rng rn2(19)=2 @exercise attrib.c:509\n\
         rng rn2(50)=20 @exerchk attrib.c:655\n\
         rng rn2(50)=40 @exerchk attrib.c:655\n\
         rng rn2(200)=5 @exerchk attrib.c:673",
    ));
    let events = w.exerchk();
    assert_eq!(w.tape_left(), 0);
    assert_eq!(
        lines(&events),
        [
            "You feel strong!",
            "You must have been exercising diligently."
        ]
    );
    assert_eq!(w.acurr(Attr::Str), 17);
    let aexe = |w: &SimulationWorld, a: Attr| w.progress.attr_exercise[a.index()];
    assert_eq!((aexe(&w, Attr::Str), aexe(&w, Attr::Dex)), (0, -10));
    assert_eq!(aexe(&w, Attr::Con), 0, "rn2(19)=2 is not above Con 16");
    assert_eq!(w.progress.next_attrib_check, 1405);

    // Before the next check only the periodic exercise runs.
    w.scheduler.turn = 610;
    w.attach_tape(tape("rng rn2(19)=18 @exercise attrib.c:509"));
    assert!(w.exerchk().is_empty());
    assert_eq!((w.tape_left(), aexe(&w, Attr::Con)), (0, 1));
}

#[test]
fn encumbrance_messages_on_pickup_and_drop() {
    let mut w = world();
    let pid = w.player_id;
    let here = w.arena.actors[pid].coord;
    let (cap, carried) = (w.hero_weight_capacity(), w.hero_carried_weight());
    assert!(carried < cap);
    let load = cap + cap / 4 - carried;
    let rock = item("boulder", ItemClass::Rock, load, ItemLocation::Floor(here));
    let rock = w.arena.spawn_item(rock);
    let events = w.step_player_action(ActionAst::PickUp);
    let burdened = "Your movements are slowed slightly because of your load.";
    assert!(lines(&events).iter().any(|l| l == burdened), "{events:?}");
    let idx = w
        .arena
        .items_carried_by(pid)
        .iter()
        .position(|&id| id == rock);
    let events = w.step_player_action(ActionAst::Drop(idx.unwrap()));
    let text = lines(&events);
    let at = text
        .iter()
        .position(|l| l == "Your movements are now unencumbered.");
    assert_eq!(at, Some(1), "after the drop line: {text:?}");
}

#[test]
fn attr_text_formats_strength() {
    let cases = [
        (3, "3"),
        (18, "18"),
        (19, "18/01"),
        (68, "18/50"),
        (117, "18/99"),
        (118, "18/**"),
        (119, "19"),
        (125, "25"),
    ];
    for (value, text) in cases {
        assert_eq!(attr_text(Attr::Str, value), text);
    }
    assert_eq!(attr_text(Attr::Dex, 25), "25");
}

#[test]
fn old_saves_load_without_attribute_timers() {
    let mut w = world();
    w.progress.abon = [1; 6];
    w.progress.atemp = [-1; 6];
    w.progress.atime = [5; 6];
    w.progress.next_attrib_check = 1234;
    let mut v = serde_json::to_value(&w).unwrap();
    let progress = v["progress"].as_object_mut().unwrap();
    for key in ["abon", "atemp", "atime", "next_attrib_check"] {
        assert!(progress.remove(key).is_some(), "{key} is saved");
    }
    let back: SimulationWorld = serde_json::from_value(v).unwrap();
    assert_eq!(back.progress.abon, [0; 6]);
    assert_eq!(back.progress.atemp, [0; 6]);
    assert_eq!(back.progress.atime, [0; 6]);
    assert_eq!(back.progress.next_attrib_check, 600);
}

//! M4 D1: the discoveries lists (C `o_init.c` `dodiscovered`,
//! `doclassdisco`), against every list of the traces `discover-by-use` and
//! `discover-orders`.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, ObjIdx, RoleId};
use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::{ActionAst, Buc, DiscoClass, DiscoLine, SimulationWorld};
use nethacked_types::{ItemClass, Locale, RingHand};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The trace's hero before its first `i`: what every human Valkyrie knows,
/// and the shield of her kit, which she knows although the setup took it.
fn valkyrie() -> SimulationWorld {
    let mut w = hero();
    w.knows_role(RoleId::Valkyrie);
    w.knows_race();
    w.makeknown(K::SMALL_SHIELD);
    w
}

/// Gives the type of `kind` the look `look`, which another type had.
fn show(w: &mut SimulationWorld, kind: K, look: &str) {
    let had = ObjIdx::all().find(|i| w.oc_descr_at(*i) == Some(look));
    let had = had.unwrap_or_else(|| panic!("no type looks {look}"));
    let (a, b) = (w.oc_descr_idx(kind), w.oc_descr_idx_at(had));
    w.set_oc_descr_idx(kind, b);
    w.set_oc_descr_idx_at(had, a);
}

/// The text windows of the trace, in the order C showed them.
fn windows(t: &Trace) -> Vec<Vec<String>> {
    let mut windows = vec![Vec::new()];
    for e in &t.events {
        match e {
            TraceEvent::Win(l) => windows.last_mut().unwrap().push(l.clone()),
            _ if windows.last().is_some_and(|w| !w.is_empty()) => windows.push(Vec::new()),
            _ => {}
        }
    }
    windows.retain(|w| !w.is_empty());
    windows
}

fn texts(lines: &[DiscoLine]) -> Vec<String> {
    lines.iter().map(|l| l.text().to_string()).collect()
}

#[test]
fn the_lists_of_discover_by_use_are_the_traces() {
    let t = oracle::load("discover-by-use");
    let lists = windows(&t);
    assert_eq!(lists.len(), 3);
    let mut w = valkyrie();
    oracle::hero_from_header(&mut w, &t);
    for (kind, look) in [
        (K::HELMET, "etched helmet"),
        (K::LEATHER_GLOVES, "old gloves"),
        (K::AMULET_OF_CHANGE, "octagonal"),
        (K::POT_GAIN_ABILITY, "white"),
        (K::POT_RESTORE_ABILITY, "brilliant blue"),
        (K::POT_GAIN_LEVEL, "puce"),
        (K::RIN_PROTECTION, "iron"),
    ] {
        show(&mut w, kind, look);
    }
    let pack = [
        (K::RIN_PROTECTION, Buc::Uncursed, 2),
        (K::RIN_PROTECTION, Buc::Uncursed, 1),
        (K::AMULET_OF_CHANGE, Buc::Uncursed, 0),
        (K::POT_GAIN_ABILITY, Buc::Blessed, 0),
        (K::POT_RESTORE_ABILITY, Buc::Uncursed, 0),
        (K::POT_GAIN_LEVEL, Buc::Uncursed, 0),
    ];
    let pack = pack.map(|(kind, buc, spe)| carry_spe(&mut w, kind, buc, spe));
    for id in pack {
        w.observe_object(id); // `i` shows the pack to her
    }
    let [two, one, amulet, ability, restore, level] = pack;
    assert_eq!(texts(&w.dodiscovered()), lists[0]);

    w.attach_tape(oracle::draws(&t));
    put_on(&mut w, two, RingHand::Right);
    assert_eq!(texts(&w.dodiscovered()), lists[1]);

    put_on(&mut w, one, RingHand::Left);
    put_on(&mut w, amulet, RingHand::Left);
    for potion in [ability, restore, level] {
        let item = index(&w, potion);
        act(&mut w, ActionAst::Quaff(Some(item)));
        if w.pending.is_some() {
            let name = Reply::Text("fizz".into());
            act(&mut w, ActionAst::Answer(name));
        }
    }
    assert_eq!(texts(&w.dodiscovered()), lists[2]);
    assert_eq!(w.tape_left(), 0, "the lists draw nothing");
}

fn put_on(w: &mut SimulationWorld, id: ItemId, hand: RingHand) {
    let item = index(w, id);
    let hand = Some(hand);
    act(w, ActionAst::PutOn { item, hand });
}

/// The hero of `discover-orders` once `i` showed her the pack and she named
/// two types.
fn orders_hero() -> SimulationWorld {
    let mut w = valkyrie();
    // in the order the trace's first list has: C observes the pack while it
    // sorts it, so the order is its qsort's
    for (kind, look) in [
        (K::HELMET, "etched helmet"),
        (K::LEATHER_GLOVES, "riding gloves"),
        (K::GAUNTLETS_OF_POWER, "fencing gloves"),
        (K::ELVEN_CLOAK, "faded pall"),
        (K::SCR_LIGHT, "ZELGO MER"),
        (K::SPE_BOOK_OF_THE_DEAD, "papyrus"),
        (K::SPE_SLEEP, "wrinkled"),
        (K::POT_BOOZE, "ruby"),
        (K::RIN_HUNGER, "engagement"),
        (K::WAN_SLEEP, "steel"),
        (K::BELL_OF_OPENING, "silver bell"),
        (K::MAGIC_HARP, "harp"),
        (K::SACK, "bag"),
        (K::BAG_OF_TRICKS, "bag"),
        (K::FROST_HORN, "horn"),
        (K::TOUCHSTONE, "gray"),
        (K::SAPPHIRE, "blue"),
        (K::WORTHLESS_BLUE_GLASS, "blue"),
    ] {
        if w.oc_descr(kind) != Some(look) {
            show(&mut w, kind, look);
        }
        if !matches!(kind, K::HELMET | K::LEATHER_GLOVES) {
            w.discover_object(kind, false, true, false);
        }
    }
    w.set_oc_uname(K::MAGIC_HARP, Some("zither".into()));
    w.set_oc_uname(K::RIN_HUNGER, Some("Alpha".into()));
    w
}

#[test]
fn each_order_sorts_as_c() {
    let lists = windows(&oracle::load("discover-orders"));
    let mut w = orders_hero();
    // the sortloot order is listed twice: the first time marks every type as
    // encountered, so the second has no "* "
    for (nth, order) in ['o', 's', 's', 'c', 'a'].into_iter().enumerate() {
        w.set_discosort(order);
        assert_eq!(texts(&w.dodiscovered()), lists[nth], "{order}");
    }
    let marked = |list: &Vec<String>| list.iter().filter(|l| l.starts_with("* ")).count();
    assert!(marked(&lists[1]) > 40 && marked(&lists[2]) == 0);
}

#[test]
fn one_class_is_listed_as_c_does() {
    let t = oracle::load("discover-orders");
    let lists = windows(&t);
    let mut w = orders_hero();
    // the class menu is after the five `\` lists
    let classes = w.discovered_classes();
    let names = classes
        .iter()
        .map(|c| Messages::disco_class(*c, Locale::En));
    let menu = t
        .events
        .iter()
        .skip_while(|e| !matches!(e, TraceEvent::Menu(l) if l == "unique items or relics"));
    let menu = menu.map_while(|e| match e {
        TraceEvent::Menu(l) => Some(l.clone()),
        _ => None,
    });
    assert_eq!(names.collect::<Vec<_>>(), menu.collect::<Vec<_>>());

    for (nth, order, class) in [
        (5, 'a', DiscoClass::Relics),
        (6, 'a', DiscoClass::Class(ItemClass::Weapon)),
        (7, 's', DiscoClass::Class(ItemClass::Armor)),
    ] {
        let mut w = w.clone();
        w.set_discosort('s');
        w.dodiscovered(); // the trace listed them so before
        w.set_discosort(order);
        assert_eq!(texts(&w.doclassdisco(class)), lists[nth], "{class:?}");
    }
    w.set_discosort('o');
    let title = w.doclassdisco(DiscoClass::Class(ItemClass::Tool))[0].clone();
    let expected = "Discovered Tools in order of discovery";
    assert_eq!(title, DiscoLine::Title(expected.into()));
}

#[test]
fn a_row_carries_its_type() {
    let mut w = orders_hero();
    w.set_discosort('c');
    let lines = w.dodiscovered();
    let row = |text: &str| {
        lines.iter().find_map(|l| match l {
            DiscoLine::Row { text: t, idx, .. } if t == text => Some(*idx),
            _ => None,
        })
    };
    let harp = row("  harp called zither").unwrap();
    assert_eq!(harp, K::MAGIC_HARP.obj_index());
    let bell = row("  silver bell").unwrap();
    assert_eq!(bell, K::BELL_OF_OPENING.obj_index());
}

#[test]
fn a_class_with_nothing_says_so() {
    let mut w = valkyrie();
    assert!(!w.discovered_classes().contains(&DiscoClass::Relics));
    for (class, line) in [
        (
            DiscoClass::Relics,
            "You haven't discovered any unique items or relics yet.",
        ),
        (
            DiscoClass::Class(ItemClass::Ring),
            "You haven't discovered any rings yet.",
        ),
        (
            DiscoClass::Class(ItemClass::Gem),
            "You haven't discovered any gems/stones yet.",
        ),
    ] {
        assert_eq!(w.doclassdisco(class), []);
        assert_eq!(Messages::havent_discovered_any(class, Locale::En), line);
    }
}

#[test]
fn an_empty_list_says_so() {
    let mut w = hero();
    for order in ['o', 's', 'c', 'a'] {
        w.set_discosort(order);
        assert_eq!(w.dodiscovered(), []);
    }
    assert_eq!(w.discovered_classes(), []);
    assert_eq!(
        Messages::havent_discovered_anything(Locale::En),
        "You haven't discovered anything yet..."
    );
    assert_eq!(
        Messages::havent_discovered_any_items(Locale::En),
        "You haven't discovered any items yet."
    );
}

#[test]
fn calling_a_type_puts_it_on_the_list_and_clearing_takes_it_off() {
    let mut w = hero();
    let ring = K::RIN_HUNGER.obj_index();
    let look = w.oc_descr(K::RIN_HUNGER).unwrap();
    // a type she has a name for but never met
    w.set_oc_uname(K::RIN_HUNGER, Some("thin".into()));
    w.set_disco(ItemClass::Ring, vec![ring]);
    let list = texts(&w.dodiscovered());
    let row = format!("* ring called thin ({look})");
    assert_eq!(list[2..], ["Rings".to_string(), row]);
    w.set_oc_uname(K::RIN_HUNGER, None);
    w.undiscover_object(ring);
    assert_eq!(w.dodiscovered(), []);
    assert_eq!(w.disco(ItemClass::Ring), []);

    // a type she met stays when its name goes: C's docall marks every type
    // it names as encountered (do_name.c:672)
    w.set_oc_uname(K::RIN_HUNGER, Some("thin".into()));
    w.discover_object(K::RIN_HUNGER, false, true, true);
    w.set_oc_uname(K::RIN_HUNGER, None);
    w.undiscover_object(ring);
    let list = texts(&w.dodiscovered());
    assert_eq!(list[2..], ["Rings".to_string(), format!("  ring ({look})")]);
}

#[test]
fn relics_are_named_by_what_she_knows() {
    let relics = |w: &mut SimulationWorld| texts(&w.doclassdisco(DiscoClass::Relics));
    let mut w = hero();
    // a plastic imitation looks like it, so meeting it is not enough
    w.discover_object(K::AMULET_OF_YENDOR, false, true, false);
    assert!(relics(&mut w).is_empty());
    w.discover_object(K::CANDELABRUM_OF_INVOCATION, false, true, false);
    assert_eq!(relics(&mut w)[1..], ["  candelabrum"]);
    for kind in [
        K::AMULET_OF_YENDOR,
        K::SPE_BOOK_OF_THE_DEAD,
        K::CANDELABRUM_OF_INVOCATION,
    ] {
        w.makeknown(kind);
    }
    let names = [
        "  Amulet of Yendor",
        "  Book of the Dead",
        "  Candelabrum of Invocation",
    ];
    assert_eq!(relics(&mut w)[1..], names);
    // and each is in its class again
    let list = texts(&w.dodiscovered());
    assert!(
        list.contains(&"  Book of the Dead (papyrus)".to_string()),
        "{list:?}"
    );
}

#[test]
fn a_blind_heros_sortloot_list_marks_nothing() {
    let mut w = valkyrie();
    w.hero.afflictions.transient.blinded = 10;
    w.set_discosort('s');
    let first = w.dodiscovered();
    assert!(first.iter().any(|l| l.text().starts_with("* ")));
    assert_eq!(w.dodiscovered(), first);
}

#[test]
fn a_samurai_sees_both_names() {
    let mut w = hero();
    w.role_name = "Samurai".into();
    w.role_id = Some(nethacked_data::RoleId::Samurai);
    for kind in [K::SHORT_SWORD, K::HELMET, K::MAGIC_HARP, K::WOODEN_HARP] {
        w.discover_object(kind, false, true, false);
    }
    w.set_oc_uname(K::MAGIC_HARP, Some("loud".into()));
    w.makeknown(K::HELMET);
    w.makeknown(K::WOODEN_HARP);
    let helmet = w.oc_descr(K::HELMET).unwrap();
    let helmet = format!("  kabuto [helmet] ({helmet})");
    let list = texts(&w.dodiscovered());
    let expected = [
        "Weapons",
        "  wakizashi [short sword]",
        "Armor",
        helmet.as_str(),
        "Tools",
        "  koto [harp] called loud",
        "  koto [wooden harp] (koto)",
    ];
    assert_eq!(list[2..], expected, "{list:#?}");
}

#[test]
fn an_unknown_order_falls_back_to_discovery() {
    let mut w = valkyrie();
    w.set_discosort('x');
    assert_eq!(w.discosort, 'o');
    w.discosort = 'x'; // a save from elsewhere
    let title = w.dodiscovered()[0].text().to_string();
    assert_eq!(
        title,
        "Discoveries, by order of discovery within each class"
    );
    assert_eq!(w.discosort, 'o');
}

#[test]
fn the_list_is_ukrainian_for_a_ukrainian_hero() {
    let mut w = orders_hero();
    w.set_locale(Locale::Uk);
    w.set_discosort('a');
    let list = texts(&w.dodiscovered());
    assert_eq!(list[0], "Відкриття, за абеткою в усіх класах разом");
    let relics = [
        "Унікальні речі або реліквії",
        "  срібний дзвіночок",
        "  книга заклять (папірусна)",
        "Відкриті речі",
    ];
    assert_eq!(list[2..6], relics);
    assert!(
        list.contains(&"  каблучка під назвою Alpha (заручальна)".to_string()),
        "{list:#?}"
    );
    // and no row shows C's word for a look; a name the hero gave is hers
    let hers = |l: &String| l.contains(" під назвою ");
    let latin = |l: &&String| !hers(l) && l.chars().any(|c| c.is_ascii_lowercase());
    let left: Vec<_> = list.iter().filter(latin).collect();
    assert_eq!(left, Vec::<&String>::new());
}

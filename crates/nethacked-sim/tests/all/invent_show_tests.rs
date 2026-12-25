//! The inventory list (card V1): the `i` lists of `names-pack`,
//! `names-events` and `stack-merge`, one candidate, and the letters in use.

#[path = "support/pack.rs"]
mod support;

use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{item_color, monster_color, ItemKindId as K, MonsterSpeciesId as M, NO_COLOR};
use nethacked_i18n::Messages;
use nethacked_sim::{oracle, InvRow, InvView, SimulationWorld};
use nethacked_types::{ItemClass, Locale};
use support::{carry, floor, hero, letters, set_look, steps, texts, HERE};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// The rows of the whole pack.
fn menu(w: &SimulationWorld) -> Vec<InvRow> {
    match w.display_pickinv(None, None) {
        InvView::Menu(rows) => rows,
        other => panic!("no menu: {other:?}"),
    }
}

/// The `i` lists of a trace.
fn i_lists(name: &str) -> Vec<Vec<String>> {
    let steps = steps(&oracle::load(name)).into_iter();
    steps.filter(|s| s.key == "i").map(|s| s.menu).collect()
}

/// A new `quan` of `kind` in the pack as C's `addinv` takes it in, with the
/// look the trace's game gave the type (`""`: its name is known).
fn give(w: &mut SimulationWorld, (kind, quan, look): (K, u32, &str)) -> ItemId {
    if !look.is_empty() {
        set_look(w, kind, look);
    }
    let id = floor(w, kind, quan, HERE);
    let species = |pm: &str| Some(CorpseSpecies::Vanilla(pm.into()));
    let item = &mut w.arena.items[id];
    match kind {
        K::DWARVISH_IRON_HELM => item.erosion = 1,
        K::OIL_LAMP => item.obj.lamplit = true,
        K::WAX_CANDLE => item.obj.age = 400, // not used yet
        // "dagger" and "2 uncursed daggers" of the wishes do not merge
        K::DAGGER if quan == 1 => item.enchantment = 1,
        K::CORPSE => item.corpse_species = species("KOBOLD"),
        K::FIGURINE => item.obj.corpsenm = species("JACKAL"),
        K::STATUE => item.obj.corpsenm = species("GNOME"),
        _ => {}
    }
    w.addinv(id, &mut Vec::new())
}

/// What `names-pack.lua` gives, in its order, so `a` is the dagger.
const NAMES_PACK: [(K, u32, &str); 37] = [
    (K::DAGGER, 1, ""),
    (K::DAGGER, 2, ""),
    (K::DART, 3, ""),
    (K::DWARVISH_IRON_HELM, 1, ""),
    (K::LONG_SWORD, 1, ""),
    (K::KICKING_BOOTS, 1, "jungle boots"),
    (K::CLOAK_OF_PROTECTION, 1, "tattered cape"),
    (K::RIN_PROTECTION, 1, "brass"),
    (K::RIN_FREE_ACTION, 1, "ruby"),
    (K::AMULET_OF_LIFE_SAVING, 1, "triangular"),
    (K::POT_HEALING, 1, "ruby"),
    (K::POT_WATER, 3, "clear"),
    (K::POT_SLEEPING, 1, "bubbly"),
    (K::SCR_IDENTIFY, 2, "STRC PRST SKRZ KRK"),
    (K::SCR_TELEPORTATION, 1, "KIRJE"),
    (K::SPE_FORCE_BOLT, 1, "light green"),
    (K::WAN_STRIKING, 1, "zinc"),
    (K::WAN_DIGGING, 1, "maple"),
    (K::FOOD_RATION, 3, ""),
    (K::TIN, 1, ""),
    (K::EGG, 1, ""),
    (K::CORPSE, 1, ""),
    (K::OIL_LAMP, 1, "lamp"),
    (K::WAX_CANDLE, 2, "candle"),
    (K::MAGIC_MARKER, 1, ""),
    (K::BAG_OF_HOLDING, 1, "bag"),
    (K::SACK, 1, "bag"),
    (K::FIGURINE, 1, ""),
    (K::STATUE, 1, ""),
    (K::RUBY, 1, "red"),
    (K::WORTHLESS_BLUE_GLASS, 1, "blue"),
    (K::TOUCHSTONE, 1, "gray"),
    (K::LEASH, 1, ""),
    (K::TOWEL, 1, ""),
    (K::FORTUNE_COOKIE, 1, ""),
    (K::CREAM_PIE, 1, ""),
    (K::BOULDER, 1, ""),
];

// C: invent.c display_pickinv, let_to_name
#[test]
fn names_pack_lists_the_pack_as_c() {
    let mut w = hero();
    for wish in NAMES_PACK {
        give(&mut w, wish);
    }
    let rows = menu(&w);
    assert_eq!(texts(&rows), i_lists("names-pack")[0]);
    // the classes in C's order, the letters in theirs inside each
    assert_eq!(letters(&rows), "jabcedfgstuvIJnopklmhiqrwxyzABGHDEFCK");
}

// C: invent.c display_pickinv
#[test]
fn names_events_lists_the_pack_as_c() {
    let mut w = hero();
    for found in [
        (K::DAGGER, 3, ""),
        (K::FUMBLE_BOOTS, 1, "riding boots"),
        (K::SCR_TELEPORTATION, 1, "ETAOIN SHRDLU"),
        (K::POT_SLEEPING, 1, "effervescent"),
        (K::RIN_PROTECTION, 1, "black onyx"),
    ] {
        give(&mut w, found);
    }
    let rows = menu(&w);
    assert_eq!(texts(&rows), i_lists("names-events")[0]);
    assert_eq!(letters(&rows), "abcde");
}

// C: invent.c display_pickinv. `adjust_tests` runs the `#adjust`s between
#[test]
fn stack_merge_lists_two_stacks_of_one_type() {
    let lists = i_lists("stack-merge");
    assert_eq!(lists.len(), 2);
    let mut w = hero();
    carry(&mut w, K::DAGGER, 2);
    let one = carry(&mut w, K::DAGGER, 1);
    for (list, letter) in lists.iter().zip(['b', 'c']) {
        w.arena.items[one].obj.invlet = letter;
        assert_eq!(texts(&menu(&w)), *list);
        assert_eq!(letters(&menu(&w)), format!("a{letter}"));
    }
}

// C: invent.c display_pickinv (n == 1), xprname
#[test]
fn one_candidate_is_a_line() {
    let mut w = hero();
    let line = |s: &str| InvView::Line(s.into());
    // the extra choice is a candidate too
    assert_eq!(
        w.display_pickinv(None, Some("your bare hands")),
        line("- - your bare hands.")
    );
    let dagger = carry(&mut w, K::DAGGER, 3);
    assert_eq!(w.display_pickinv(Some("a"), None), line("a - 3 daggers."));
    // the whole pack is a menu, even of one object, and "" is the whole pack
    for lets in [None, Some("")] {
        let InvView::Menu(rows) = w.display_pickinv(lets, None) else {
            panic!("the whole pack is a menu");
        };
        assert_eq!(texts(&rows), ["Weapons", "3 daggers"]);
        let InvRow::Item { id, .. } = &rows[1] else {
            panic!("{rows:?}");
        };
        assert_eq!(*id, Some(dagger));
    }
    // so is one object beside the extra choice, which comes first
    let InvView::Menu(rows) = w.display_pickinv(Some("a"), Some("your bare hands")) else {
        panic!("two choices are a menu");
    };
    let want = ["Miscellaneous", "your bare hands", "Weapons", "3 daggers"];
    assert_eq!(texts(&rows), want);
    assert_eq!(letters(&rows), "-a");
    // a letter nobody has shows nothing
    let nothing = InvView::Menu(vec![]);
    assert_eq!(w.display_pickinv(Some("q"), None), nothing);
}

// C: invent.c display_pickinv (lets)
#[test]
fn a_list_of_letters_leaves_out_the_rest() {
    let mut w = hero();
    for kind in [K::MACE, K::FOOD_RATION, K::DAGGER, K::FLAIL] {
        carry(&mut w, kind, 1);
    }
    let InvView::Menu(rows) = w.display_pickinv(Some("dab"), None) else {
        panic!("three letters are a menu");
    };
    let want = ["Weapons", "a mace", "a flail", "Comestibles"];
    assert_eq!(texts(&rows)[..4], want);
    assert_eq!(letters(&rows), "adb");
}

// C: invent.c display_pickinv (n == 0), not_carrying_anything
#[test]
fn an_empty_pack_says_not_carrying_anything() {
    let mut w = hero();
    let empty = InvView::Empty("Not carrying anything.".into());
    assert_eq!(w.display_pickinv(None, None), empty);
    assert_eq!(w.display_inventory(Some("")), empty);
    assert_eq!(w.display_used_invlets(None), []);
}

// C: invent.c display_pickinv, invletter_value; display_used_invlets
#[test]
fn overflow_objects_show_a_hash() {
    let mut w = hero();
    for _ in 0..53 {
        carry(&mut w, K::ARROW, 1);
    }
    let gold = floor(&mut w, K::GOLD_PIECE, 7, HERE);
    w.addinv(gold, &mut Vec::new());
    let venom = carry(&mut w, K::ACID_VENOM, 1);
    let rows = menu(&w);
    // gold first; `#` after the letters; venom after all C has in its order
    let all = letters(&rows);
    assert!(all.starts_with("$abc"), "{all}");
    assert!(all.ends_with("XYZ##"), "{all}");
    let shown = texts(&rows);
    assert_eq!(shown[..3], ["Coins", "7 gold pieces", "Weapons"]);
    assert_eq!(shown[shown.len() - 2], "Venoms");
    let ids = |row: &InvRow| match row {
        InvRow::Item { id, .. } => Some(*id),
        InvRow::Heading(_) => None,
    };
    let ids: Vec<Option<ItemId>> = rows.iter().filter_map(ids).collect();
    // the purse is a number, not an object
    assert_eq!((ids[0], ids[54]), (None, Some(venom)));
    // the used letters go by the pack's own order, where `#` is first, and
    // have no venom
    let used = letters(&w.display_used_invlets(None));
    assert!(used.starts_with("$#abc") && used.ends_with("XYZ"), "{used}");
}

// C: invent.c display_pickinv (n == 0, n == 1), display_used_invlets
#[test]
fn the_purse_has_the_row_of_the_gold() {
    let mut w = hero();
    w.player_gold = 50;
    let line = |s: &str| InvView::Line(s.into());
    assert_eq!(w.display_inventory(Some("$")), line("$ - 50 gold pieces."));
    // gold alone is a pack with one object in it
    let rows = menu(&w);
    assert_eq!(texts(&rows), ["Coins", "50 gold pieces"]);
    assert_eq!(letters(&rows), "$");
    assert_eq!(w.display_used_invlets(None), rows);
    assert_eq!(w.display_used_invlets(Some('$')), []);
    carry(&mut w, K::DAGGER, 1);
    let all = ["Coins", "50 gold pieces", "Weapons", "a dagger"];
    assert_eq!(texts(&menu(&w)), all);
    let InvView::Menu(rows) = w.display_inventory(Some("aa")) else {
        panic!("two letters are a menu");
    };
    assert_eq!(letters(&rows), "a", "only what was asked for");
    w.player_gold = 1;
    assert_eq!(w.display_inventory(Some("$")), line("$ - a gold piece."));
    w.player_gold = 0;
    assert_eq!(w.display_inventory(Some("$")), InvView::Menu(vec![]));
    assert_eq!(letters(&menu(&w)), "a");
}

// C: invent.c display_used_invlets
#[test]
fn the_used_letters_leave_out_the_split_stack() {
    let mut w = hero();
    carry(&mut w, K::DAGGER, 2);
    carry(&mut w, K::APPLE, 1);
    let all = w.display_used_invlets(None);
    assert_eq!(
        texts(&all),
        ["Weapons", "2 daggers", "Comestibles", "an apple"]
    );
    assert_eq!(letters(&w.display_used_invlets(Some('a'))), "b");
    let title = Messages::inventory_letters_used(Locale::En);
    assert_eq!(title, "Inventory letters used:");
}

// C: objnam.c doname (observe_object), through display_pickinv
#[test]
fn the_list_observes_what_it_shows() {
    let mut w = hero();
    let unseen = |w: &mut SimulationWorld, kind| {
        w.set_oc_name_known(kind, false);
        w.set_oc_encountered(kind, false);
        let id = floor(w, kind, 1, HERE);
        w.addinv(id, &mut Vec::new())
    };
    let ring = unseen(&mut w, K::RIN_PROTECTION);
    let potion = unseen(&mut w, K::POT_SLEEPING);
    let seen = |w: &SimulationWorld| [ring, potion].map(|id| w.arena.items[id].obj.dknown);
    // the list itself stores nothing; a blind hero sees nothing
    let look = texts(&menu(&w));
    assert_eq!(seen(&w), [false, false]);
    w.hero.afflictions.transient.blinded = 10;
    w.display_inventory(None);
    assert_eq!(seen(&w), [false, false]);
    w.hero.afflictions.transient.blinded = 0;
    // a line observes its object, a menu the whole pack: C sorts it
    w.display_inventory(Some("a"));
    assert_eq!(seen(&w), [true, false]);
    let rows = w.display_inventory(Some("aa"));
    assert_eq!(seen(&w), [true, true]);
    let InvView::Menu(rows) = rows else {
        panic!("{rows:?}");
    };
    assert_eq!(letters(&rows), "a");
    assert!(w.oc_encountered(K::POT_SLEEPING) && !w.oc_name_known(K::POT_SLEEPING));
    assert_eq!(texts(&menu(&w)), look, "the names were what she sees");
}

// C: o_init.c shuffle (the color goes with the look), display_pickinv
#[test]
fn a_row_has_the_color_of_the_look() {
    let mut w = hero();
    w.set_oc_color(K::RIN_PROTECTION, 5);
    carry(&mut w, K::RIN_PROTECTION, 1);
    let InvView::Menu(rows) = w.display_pickinv(Some("a"), Some("your finger")) else {
        panic!("two choices are a menu");
    };
    let color = |row: &InvRow| match row {
        InvRow::Item { color, .. } => Some(*color),
        InvRow::Heading(_) => None,
    };
    let colors: Vec<u8> = rows.iter().filter_map(color).collect();
    assert_eq!(colors, [NO_COLOR, 5]);
}

/// The C colour of each object of a list, in its order.
fn colors(rows: &[InvRow]) -> Vec<u8> {
    let color = |row: &InvRow| match row {
        InvRow::Item { color, .. } => Some(*color),
        InvRow::Heading(_) => None,
    };
    rows.iter().filter_map(color).collect()
}

/// C `CLR_GRAY` (color.h:21), the color of the generic objects (objects.h:73).
const GRAY: u8 = 7;

/// An object she never saw, whose type has the color 5 in this game.
fn give_unseen(w: &mut SimulationWorld, kind: K) -> ItemId {
    w.set_oc_color(kind, 5);
    let id = floor(w, kind, 1, HERE);
    w.addinv_nomerge(id, &mut Vec::new())
}

// C: display.h obj_is_generic, obj_to_glyph; invent.c display_pickinv
#[test]
fn an_unseen_object_has_the_generic_color() {
    // the ends of C's ranges of gems and of spellbooks, and some between
    let generic = [
        (K::POT_SLEEPING, GRAY),
        (K::POT_WATER, GRAY),
        (K::SPE_DIG, GRAY),
        (K::SPE_BLANK_PAPER, GRAY),
        (K::DILITHIUM_CRYSTAL, GRAY),
        (K::RUBY, GRAY),
        (K::JADE, GRAY),
        (K::WORTHLESS_WHITE_GLASS, GRAY),
        (K::WORTHLESS_VIOLET_GLASS, GRAY),
    ];
    // a feel tells these from others of their class, or their class is no secret
    let own = [
        (K::SPE_NOVEL, 5),
        (K::LUCKSTONE, 5),
        (K::ROCK, 5),
        (K::RIN_PROTECTION, 5),
        (K::SCR_FIRE, 5),
    ];
    for (kind, color) in generic.into_iter().chain(own) {
        let mut w = hero();
        w.hero.afflictions.transient.blinded = 10;
        let id = give_unseen(&mut w, kind);
        carry(&mut w, K::DAGGER, 1);
        let letter = w.inv_letter(id);
        let only = format!("{letter}{letter}");
        let of = |view: InvView| match view {
            InvView::Menu(rows) => colors(&rows),
            other => panic!("no menu: {other:?}"),
        };
        assert_eq!(
            of(w.display_pickinv(Some(&only), None)),
            [color],
            "{kind:?}"
        );
        assert_eq!(of(w.display_inventory(Some(&only))), [color], "{kind:?}");
        let used = w.display_used_invlets(Some('b'));
        assert_eq!(colors(&used), [color], "{kind:?}");
        // once she sees, sorting the pack observes it before its glyph is taken
        w.hero.afflictions.transient.blinded = 0;
        assert_eq!(colors(&w.display_used_invlets(Some('b'))), [color]);
        assert_eq!(of(w.display_inventory(Some(&only))), [5], "{kind:?}");
        assert_eq!(colors(&w.display_used_invlets(Some('b'))), [5]);
    }
}

// C: invent.c display_pickinv (obj_to_glyph, then doname), sortloot (n > 1)
#[test]
fn a_pack_of_one_is_seen_by_its_first_list() {
    let mut w = hero();
    give_unseen(&mut w, K::POT_SLEEPING);
    let list = |w: &mut SimulationWorld| match w.display_inventory(None) {
        InvView::Menu(rows) => colors(&rows),
        other => panic!("no menu: {other:?}"),
    };
    assert_eq!(
        list(&mut w),
        [GRAY],
        "nothing is sorted: doname observes it"
    );
    assert_eq!(list(&mut w), [5]);
}

// C: display.h corpse_to_glyph, statue_to_glyph, obj_to_glyph; display.c
// reset_glyphmap (GLYPH_BODY_OFF: mon_color; a statue: obj_color(STATUE))
#[test]
fn a_corpse_has_the_color_of_its_species() {
    let color_of = |kind: K, species: M| {
        let mut w = hero();
        let id = carry(&mut w, kind, 1);
        let is = CorpseSpecies::Vanilla(species.c_name().into());
        let item = &mut w.arena.items[id];
        match kind {
            K::CORPSE => item.corpse_species = Some(is),
            _ => item.obj.corpsenm = Some(is),
        }
        let row = colors(&menu(&w));
        assert_eq!(colors(&w.display_used_invlets(None)), row);
        // it looks the same on the floor
        w.arena.set_location(id, ItemLocation::Floor(HERE));
        assert_eq!(row, [w.floor_object_glyphs()[&HERE].1]);
        row[0]
    };
    // monsters.h: CLR_YELLOW, CLR_BROWN, CLR_BRIGHT_GREEN, CLR_YELLOW
    for (species, color) in [
        (M::NEWT, 11),
        (M::JACKAL, 3),
        (M::LICHEN, 10),
        (M::COCKATRICE, 11),
    ] {
        assert_eq!(color_of(K::CORPSE, species), color, "{species:?}");
        assert_eq!(monster_color(species), color);
        // a statue, an egg, a tin and a figurine have their type's
        for kind in [K::STATUE, K::EGG, K::TIN, K::FIGURINE] {
            assert_eq!(color_of(kind, species), item_color(kind), "{kind:?}");
        }
    }
}

// C: invent.c let_to_name
#[test]
fn a_class_heading_tells_unpaid_and_bagged() {
    let name = |class, unpaid| Messages::let_to_name(class, unpaid, Locale::En);
    assert_eq!(name(Some(ItemClass::Gem), false), "Gems/Stones");
    assert_eq!(name(Some(ItemClass::Gem), true), "Unpaid Gems/Stones");
    assert_eq!(name(None, false), "Bagged/Boxed items");
    assert_eq!(name(None, true), "Unpaid Bagged/Boxed items");
    let uk = Messages::let_to_name(Some(ItemClass::Weapon), true, Locale::Uk);
    assert_eq!(uk, "Неоплачене: Зброя");
}

//! The names of objects (C `objnam.c`): one row for each class case and
//! state of knowledge. The English is C's, branch by branch; the rows that
//! `tests/oracle/traces/names-pack.trace` shows are the trace's.
use nethacked_i18n::objnam::{
    fruitname, obj_typename, simple_typename, the_unique_obj, xname, MonView, ObjKind, ObjView,
    TypeView,
};
use nethacked_types::{Buc, ItemClass as C, Locale};

/// A type with C's name and look.
fn typ(class: C, kind: ObjKind, actual: &str, descr: &str) -> TypeView {
    TypeView {
        class,
        kind,
        actual: Some(actual.into()),
        descr: (!descr.is_empty()).then(|| descr.into()),
        ..TypeView::default()
    }
}

/// How much the hero knows.
#[derive(Clone, Copy)]
enum K {
    /// Not seen.
    Unseen,
    /// Seen, the type unknown.
    Look,
    /// The type called by the hero.
    Called,
    /// The type known.
    Known,
}

fn view(t: &TypeView, k: K) -> ObjView {
    let mut typ = t.clone();
    typ.name_known = matches!(k, K::Known);
    typ.uname = matches!(k, K::Called).then(|| "foo".into());
    let dknown = !matches!(k, K::Unseen);
    ObjView {
        typ,
        dknown,
        ..ObjView::default()
    }
}

fn en(o: &ObjView) -> String {
    xname(o, Locale::En)
}

fn mon(name: &str) -> Option<MonView> {
    Some(MonView {
        name: name.into(),
        pname: false,
        unique: false,
        vegetarian: false,
        nonrotting: false,
    })
}

#[test]
fn each_class_names_what_the_hero_knows() {
    use ObjKind as O;
    let magic = |t: TypeView| TypeView { magic: true, ..t };
    let mineral = |t: TypeView| TypeView { mineral: true, ..t };
    // (type, unseen, seen, called, known), as the cases of xname_flags
    let rows = [
        (
            typ(C::Amulet, O::Plain, "amulet of life saving", "triangular"),
            [
                "amulet",
                "triangular amulet",
                "amulet called foo",
                "amulet of life saving",
            ],
        ),
        (
            typ(C::Weapon, O::Plain, "elven dagger", "runed dagger"),
            [
                "runed dagger",
                "runed dagger",
                "runed dagger called foo",
                "elven dagger",
            ],
        ),
        (
            typ(C::Tool, O::Lenses, "lenses", ""),
            [
                "pair of lenses",
                "pair of lenses",
                "pair of lenses called foo",
                "pair of lenses",
            ],
        ),
        (
            typ(C::Armor, O::Boots, "kicking boots", "jungle boots"),
            [
                "pair of jungle boots",
                "pair of jungle boots",
                "pair of boots called foo",
                "pair of kicking boots",
            ],
        ),
        (
            typ(
                C::Armor,
                O::RacialShield,
                "elven shield",
                "blue and green shield",
            ),
            [
                "shield",
                "blue and green shield",
                "shield called foo",
                "elven shield",
            ],
        ),
        (
            typ(
                C::Armor,
                O::ShieldOfReflection,
                "shield of reflection",
                "polished silver shield",
            ),
            [
                "smooth shield",
                "polished silver shield",
                "shield called foo",
                "shield of reflection",
            ],
        ),
        (
            typ(C::Armor, O::DragonScales, "gray dragon scales", ""),
            ["set of gray dragon scales"; 4],
        ),
        (
            typ(C::Potion, O::Plain, "healing", "ruby"),
            [
                "potion",
                "ruby potion",
                "potion called foo",
                "potion of healing",
            ],
        ),
        (
            magic(typ(C::Scroll, O::Plain, "identify", "KIRJE")),
            [
                "scroll",
                "scroll labeled KIRJE",
                "scroll called foo",
                "scroll of identify",
            ],
        ),
        (
            typ(C::Scroll, O::Plain, "blank paper", "unlabeled"),
            [
                "scroll",
                "unlabeled scroll",
                "scroll called foo",
                "scroll of blank paper",
            ],
        ),
        (
            typ(C::Wand, O::Plain, "striking", "zinc"),
            ["wand", "zinc wand", "wand called foo", "wand of striking"],
        ),
        (
            typ(C::Ring, O::Plain, "protection", "brass"),
            [
                "ring",
                "brass ring",
                "ring called foo",
                "ring of protection",
            ],
        ),
        (
            typ(C::Spellbook, O::Plain, "force bolt", "light green"),
            [
                "spellbook",
                "light green spellbook",
                "spellbook called foo",
                "spellbook of force bolt",
            ],
        ),
        (
            typ(C::Spellbook, O::Novel, "novel", "paperback"),
            ["book", "paperback book", "novel called foo", "novel"],
        ),
        (
            typ(C::Gem, O::Plain, "ruby", "red"),
            ["gem", "red gem", "gem called foo", "ruby"],
        ),
        (
            mineral(typ(C::Gem, O::GemStone, "flint", "gray")),
            ["stone", "gray stone", "stone called foo", "flint stone"],
        ),
        (typ(C::Coin, O::Plain, "gold piece", ""), ["gold piece"; 4]),
        (
            typ(C::Food, O::Plain, "food ration", ""),
            ["food ration"; 4],
        ),
        (typ(C::Chain, O::Plain, "iron chain", ""), ["iron chain"; 4]),
        (typ(C::Rock, O::Plain, "boulder", ""), ["boulder"; 4]),
    ];
    for (t, want) in rows {
        let states = [K::Unseen, K::Look, K::Called, K::Known];
        for (k, want) in states.into_iter().zip(want) {
            let mut o = view(&t, k);
            o.armor_simple = match t.kind {
                ObjKind::Boots => "boots",
                _ => "shield",
            };
            assert_eq!(en(&o), want);
        }
    }
}

#[test]
fn state_words_stand_where_c_puts_them() {
    let water = typ(C::Potion, ObjKind::Water, "water", "clear");
    let holy = |buc, bknown| {
        en(&ObjView {
            buc,
            bknown,
            ..view(&water, K::Known)
        })
    };
    assert_eq!(holy(Buc::Blessed, true), "potion of holy water");
    assert_eq!(holy(Buc::Cursed, true), "potion of unholy water");
    assert_eq!(holy(Buc::Uncursed, true), "potion of water");
    assert_eq!(holy(Buc::Blessed, false), "potion of water");
    let diluted = |k| {
        en(&ObjView {
            diluted: true,
            ..view(&water, k)
        })
    };
    assert_eq!(diluted(K::Look), "diluted clear potion");
    assert_eq!(diluted(K::Unseen), "potion");

    let arrow = typ(C::Weapon, ObjKind::Plain, "arrow", "");
    let mut o = view(&arrow, K::Known);
    (o.poisoned, o.quan) = (true, 3);
    assert_eq!(en(&o), "poisoned arrows");
    assert_eq!(en(&o.singular()), "poisoned arrow");

    let mut towel = view(&typ(C::Tool, ObjKind::Towel, "towel", ""), K::Known);
    for (spe, want) in [(0, "towel"), (2, "moist towel"), (3, "wet towel")] {
        towel.spe = spe;
        assert_eq!(en(&towel), want);
    }
    let mut ball = view(
        &typ(C::Ball, ObjKind::Plain, "heavy iron ball", ""),
        K::Known,
    );
    (ball.owt, ball.oc_weight) = (480, 480);
    assert_eq!(en(&ball), "heavy iron ball");
    ball.owt = 640;
    assert_eq!(en(&ball), "very heavy iron ball");
    let mut glob = view(
        &typ(C::Food, ObjKind::Glob, "glob of gray ooze", ""),
        K::Known,
    );
    for (owt, want) in [
        (100, "small"),
        (300, "medium"),
        (500, "large"),
        (501, "very large"),
    ] {
        glob.owt = owt;
        assert_eq!(en(&glob), format!("{want} glob of gray ooze"));
    }
}

#[test]
fn statues_figurines_and_tins_name_their_monster() {
    let statue = typ(C::Rock, ObjKind::Statue, "statue", "");
    let mut o = view(&statue, K::Known);
    assert_eq!(en(&o), "statue");
    o.monster = mon("gnome");
    assert_eq!(en(&o), "statue of a gnome");
    o.historic = true;
    assert_eq!(en(&o), "historic statue of a gnome");
    o.historic = false;
    o.monster.as_mut().unwrap().unique = true;
    assert_eq!(en(&o), "statue of the gnome");
    o.monster.as_mut().unwrap().pname = true;
    assert_eq!(en(&o), "statue of gnome");

    let mut f = view(&typ(C::Tool, ObjKind::Figurine, "figurine", ""), K::Look);
    f.monster = mon("jackal");
    assert_eq!(en(&f), "figurine of a jackal");

    let tin = |spe, known, monster| {
        let mut o = view(&typ(C::Food, ObjKind::Tin, "tin", ""), K::Known);
        (o.spe, o.known, o.monster) = (spe, known, monster);
        en(&o)
    };
    assert_eq!(tin(1, false, None), "tin");
    assert_eq!(tin(1, true, None), "tin of spinach");
    assert_eq!(tin(0, true, None), "empty tin");
    assert_eq!(tin(0, true, mon("newt")), "tin of newt meat");
    assert_eq!(tin(-2, true, mon("newt")), "homemade tin of newt meat");
    assert_eq!(
        tin(-3, true, mon("newt")),
        "tin of soup made from newt meat"
    );
    let lichen = MonView {
        vegetarian: true,
        nonrotting: true,
        ..mon("lichen").unwrap()
    };
    assert_eq!(tin(-1, true, Some(lichen)), "homemade tin of lichen");
}

#[test]
fn own_names_and_artifacts() {
    let sword = typ(C::Weapon, ObjKind::Plain, "long sword", "");
    let mut o = view(&sword, K::Known);
    o.oname = Some("Bob".into());
    assert_eq!(en(&o), "long sword named Bob");
    o.quan = 2;
    assert_eq!(en(&o), "long swords named Bob");
    // an artifact is called by its name once it is identified
    (o.quan, o.artifact, o.identified) = (1, true, false);
    o.oname = Some("The Tsurugi of Muramasa".into());
    assert_eq!(en(&o), "long sword named the Tsurugi of Muramasa");
    o.identified = true;
    assert_eq!(en(&o), "Tsurugi of Muramasa");
    (o.identified, o.override_id) = (false, true);
    assert_eq!(en(&o), "Tsurugi of Muramasa");
    (o.override_id, o.dknown) = (false, false);
    assert_eq!(en(&o), "long sword");
}

#[test]
fn unique_objects_hide_what_they_are() {
    let mut fake = typ(
        C::Amulet,
        ObjKind::FakeAmuletOfYendor,
        "cheap plastic imitation of the Amulet of Yendor",
        "Amulet of Yendor",
    );
    fake.unique = false;
    let mut o = view(&fake, K::Known);
    assert_eq!(en(&o), "cheap plastic imitation of the Amulet of Yendor");
    assert!(!the_unique_obj(&o));
    // each is identified by itself: the type's name does not help
    o.known = false;
    assert_eq!(en(&o), "Amulet of Yendor");
    assert!(the_unique_obj(&o), "a lie");
    o.dknown = false;
    assert_eq!(en(&o), "amulet");
    assert!(!the_unique_obj(&o));
    // a unique object of a forgotten type loses `known` (objnam.c:625)
    let mut bell = typ(C::Tool, ObjKind::Plain, "Bell of Opening", "silver bell");
    (bell.unique, bell.uses_known) = (true, true);
    assert!(the_unique_obj(&view(&bell, K::Known)));
    let look = view(&bell, K::Look);
    assert_eq!(en(&look), "silver bell");
    assert!(!the_unique_obj(&look));
}

#[test]
fn samurai_names_and_a_clerics_bknown() {
    let mut knife = typ(C::Weapon, ObjKind::Plain, "knife", "");
    knife.japanese = Some("shito");
    let mut o = view(&knife, K::Known);
    assert_eq!(en(&o), "knife");
    o.samurai = true;
    assert_eq!(en(&o), "shito");
    // both harps look like a koto
    let mut harp = typ(C::Tool, ObjKind::MagicHarp, "magic harp", "harp");
    harp.japanese = Some("magic koto");
    let mut o = view(&harp, K::Look);
    assert_eq!(en(&o), "harp");
    o.samurai = true;
    assert_eq!(en(&o), "koto");
    assert_eq!(obj_typename(&harp, true, Locale::En), "magic koto (koto)");

    let water = typ(C::Potion, ObjKind::Water, "water", "clear");
    let mut o = view(&water, K::Known);
    (o.buc, o.bknown) = (Buc::Blessed, false);
    assert_eq!(en(&o), "potion of water");
    o.cleric = true;
    assert_eq!(en(&o), "potion of holy water");
}

#[test]
fn override_id_shows_everything() {
    let ring = typ(C::Ring, ObjKind::Plain, "free action", "ruby");
    let mut o = view(&ring, K::Unseen);
    o.override_id = true;
    assert_eq!(en(&o), "ring of free action");
}

#[test]
fn names_are_plural_before_the_look_and_the_own_name() {
    let scroll = TypeView {
        magic: true,
        ..typ(C::Scroll, ObjKind::Plain, "identify", "STRC PRST SKRZ KRK")
    };
    let mut o = view(&scroll, K::Look);
    o.quan = 2;
    assert_eq!(en(&o), "scrolls labeled STRC PRST SKRZ KRK");
    let mut o = view(&typ(C::Ring, ObjKind::Plain, "conflict", "ruby"), K::Called);
    o.quan = 2;
    assert_eq!(en(&o), "rings called foo");
    let boots = typ(C::Armor, ObjKind::Boots, "kicking boots", "jungle boots");
    let mut o = view(&boots, K::Known);
    o.quan = 2;
    // C: objnam.c:2874, "3 pair of boots"
    assert_eq!(en(&o), "pair of kicking boots");
}

#[test]
#[ignore = "grammar"]
fn irregular_plurals() {
    let mut o = view(&typ(C::Weapon, ObjKind::Plain, "knife", ""), K::Known);
    o.quan = 2;
    assert_eq!(en(&o), "knives");
    let mut o = view(&typ(C::Weapon, ObjKind::Plain, "worm tooth", ""), K::Known);
    o.quan = 2;
    assert_eq!(en(&o), "worm teeth");
}

#[test]
fn type_names_show_the_look_and_the_heros_name() {
    let en = |t: &TypeView, k| obj_typename(&view(t, k).typ, false, Locale::En);
    let ring = typ(C::Ring, ObjKind::Plain, "protection", "ruby");
    assert_eq!(en(&ring, K::Look), "ring (ruby)");
    assert_eq!(en(&ring, K::Called), "ring called foo (ruby)");
    assert_eq!(en(&ring, K::Known), "ring of protection (ruby)");
    let boots = typ(C::Armor, ObjKind::Boots, "kicking boots", "jungle boots");
    assert_eq!(en(&boots, K::Look), "pair of jungle boots");
    assert_eq!(en(&boots, K::Called), "pair of jungle boots called foo");
    assert_eq!(en(&boots, K::Known), "pair of kicking boots (jungle boots)");
    let amulet = typ(C::Amulet, ObjKind::Plain, "amulet of flying", "oval");
    assert_eq!(en(&amulet, K::Look), "amulet (oval)");
    assert_eq!(en(&amulet, K::Known), "amulet of flying (oval)");
    let ruby = typ(C::Gem, ObjKind::Plain, "ruby", "red");
    assert_eq!(en(&ruby, K::Look), "red gem");
    assert_eq!(en(&ruby, K::Known), "ruby (red)");
    let novel = typ(C::Spellbook, ObjKind::Novel, "novel", "paperback");
    assert_eq!(en(&novel, K::Look), "book (paperback)");
    assert_eq!(en(&novel, K::Known), "novel (paperback)");
    let gold = typ(C::Coin, ObjKind::Plain, "gold piece", "");
    assert_eq!(en(&gold, K::Known), "gold piece");
    let mut book = typ(
        C::Spellbook,
        ObjKind::BookOfTheDead,
        "Book of the Dead",
        "papyrus",
    );
    book.unique = true;
    assert_eq!(en(&book, K::Known), "Book of the Dead (papyrus)");

    let simple = |t: &TypeView, k| simple_typename(&view(t, k).typ, false, Locale::En);
    assert_eq!(simple(&ring, K::Called), "ring");
    assert_eq!(simple(&ring, K::Known), "ring of protection");
    assert_eq!(simple(&boots, K::Called), "pair of jungle boots");
}

#[test]
fn the_only_fruit_is_cs_default() {
    assert_eq!(fruitname(false), "slime mold");
    assert_eq!(fruitname(true), "slime mold juice");
}

#[test]
fn ukrainian_reads_the_same_view() {
    let uk = |t: &TypeView, k| xname(&view(t, k), Locale::Uk);
    let potion = typ(C::Potion, ObjKind::Plain, "healing", "bubbly");
    assert_eq!(uk(&potion, K::Unseen), "зілля");
    assert_eq!(uk(&potion, K::Look), "зілля (bubbly)"); // no word before Y1
    assert_eq!(uk(&potion, K::Called), "зілля під назвою foo");
    assert_eq!(uk(&potion, K::Known), "зілля зцілення");
    let water = typ(C::Potion, ObjKind::Water, "water", "clear");
    let holy = ObjView {
        buc: Buc::Blessed,
        ..view(&water, K::Known)
    };
    assert_eq!(xname(&holy, Locale::Uk), "зілля святої води");
    let scroll = TypeView {
        magic: true,
        ..typ(C::Scroll, ObjKind::Plain, "identify", "KIRJE")
    };
    assert_eq!(uk(&scroll, K::Look), "сувій з написом KIRJE");
    let mut statue = view(&typ(C::Rock, ObjKind::Statue, "statue", ""), K::Known);
    statue.monster = mon("gnome");
    assert_eq!(xname(&statue, Locale::Uk), "статуя (гном)");
    let mut sword = ObjView::plain("long sword", 1);
    sword.oname = Some("Bob".into());
    assert_eq!(xname(&sword, Locale::Uk), "довгий меч на ім'я Bob");
}

#[test]
fn a_plain_view_is_its_name() {
    let o = ObjView::plain("silver spear", 1);
    assert_eq!(en(&o), "silver spear");
    assert_eq!(en(&ObjView::plain("dagger", 3)), "daggers");
}

//! The names of objects (C `objnam.c`): one row for each class case and
//! state of knowledge. The English is C's, branch by branch; the rows that
//! `tests/oracle/traces/names-pack.trace` shows are the trace's.
use nethacked_i18n::objnam::{
    apron_text, doname, doname2, doname_vague_quan, erosion_matters, fruitname, obj_typename,
    simple_typename, the_unique_obj, tshirt_text, xname, Damageable, MonView, ObjKind, ObjView,
    TypeView, WornPhrase,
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
        knows_egg: false,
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
    assert_eq!(uk(&potion, K::Look), "булькаюче зілля");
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

/// `doname` of a known object of C's name `actual`, changed by `f`.
fn full(class: C, kind: ObjKind, actual: &str, f: impl FnOnce(&mut ObjView)) -> String {
    let mut o = view(&typ(class, kind, actual, ""), K::Known);
    f(&mut o);
    doname(&o, Locale::En)
}

const IRON: Damageable = Damageable {
    rustprone: true,
    corrodeable: true,
    flammable: false,
    rottable: false,
    crackable: false,
};

#[test]
fn doname_prefixes_stand_in_cs_order() {
    use ObjKind as O;
    let sword = |f: fn(&mut ObjView)| full(C::Weapon, O::Plain, "long sword", f);
    assert_eq!(
        sword(|o| {
            (o.typ.charged, o.buc, o.greased) = (true, Buc::Blessed, true);
            (o.damageable, o.oeroded, o.oeroded2) = (IRON, 1, 3);
            (o.erodeproof, o.spe) = (true, -2);
        }),
        "a blessed greased rusty thoroughly corroded rustproof -2 long sword"
    );
    let arrow = |f: fn(&mut ObjView)| full(C::Weapon, O::Plain, "arrow", f);
    // xname's "poisoned arrow" is doname's "poisoned +0 arrow"
    assert_eq!(
        arrow(|o| (o.poisoned, o.typ.charged) = (true, true)),
        "a poisoned +0 arrow"
    );
    assert_eq!(
        arrow(|o| {
            (o.poisoned, o.quan, o.buc) = (true, 7, Buc::Cursed);
        }),
        "7 cursed poisoned +0 arrows"
    );
    let chest = |f: fn(&mut ObjView)| full(C::Tool, O::Box, "chest", f);
    assert_eq!(chest(|_| {}), "an empty uncursed unlocked chest");
    assert_eq!(
        chest(|o| {
            (o.locked, o.trapped, o.tknown, o.contents) = (true, true, true, 1);
            o.greased = true;
        }),
        "an uncursed trapped locked greased chest containing 1 item"
    );
    assert_eq!(
        chest(|o| {
            (o.locked, o.broken, o.trapped) = (true, true, true);
            (o.bknown, o.contents) = (false, 12);
        }),
        "a broken chest containing 12 items"
    );
    assert_eq!(
        chest(|o| (o.bknown, o.lknown, o.cknown) = (false, false, false)),
        "a chest"
    );
    // a statue holds things; a figurine does not
    let statue = |o: &mut ObjView| o.monster = mon("gnome");
    let name = full(C::Rock, O::Statue, "statue", statue);
    assert_eq!(name, "an empty uncursed statue of a gnome");
}

#[test]
fn empty_tricks_and_horns_are_not_containers() {
    for (kind, actual) in [
        (ObjKind::BagOfTricks, "bag of tricks"),
        (ObjKind::HornOfPlenty, "horn of plenty"),
    ] {
        let name = |known, spe| {
            full(C::Tool, kind, actual, |o| {
                (o.typ.charged, o.bknown) = (true, false);
                (o.known, o.spe) = (known, spe);
            })
        };
        // the number of charges says it better than "empty"
        assert_eq!(name(true, 0), format!("a {actual} (0:0)"));
        assert_eq!(name(false, 0), format!("an empty {actual}"));
        assert_eq!(name(false, 4), format!("a {actual}"));
    }
}

#[test]
fn articles_and_counts() {
    use ObjKind as O;
    let axe = |f: fn(&mut ObjView)| {
        full(C::Weapon, O::Plain, "axe", |o| {
            (o.known, o.bknown) = (false, false);
            f(o);
        })
    };
    assert_eq!(axe(|_| {}), "an axe");
    assert_eq!(axe(|o| o.quan = 3), "3 axes");
    assert_eq!(axe(|o| o.spe = 4), "an axe");
    let amulet = |f: fn(&mut ObjView)| {
        let name = "Amulet of Yendor";
        full(C::Amulet, O::AmuletOfYendor, name, |o| {
            (o.typ.descr, o.typ.unique) = (Some(name.into()), true);
            f(o);
        })
    };
    assert_eq!(amulet(|_| {}), "the Amulet of Yendor");
    assert_eq!(
        amulet(|o| o.buc = Buc::Cursed),
        "the cursed Amulet of Yendor"
    );
    let excalibur = full(C::Weapon, O::Plain, "long sword", |o| {
        (o.oname, o.artifact) = (Some("Excalibur".into()), true);
        (o.typ.charged, o.spe) = (true, 3);
    });
    assert_eq!(excalibur, "the +3 Excalibur");

    let mut far = view(&typ(C::Weapon, O::Plain, "dagger", ""), K::Unseen);
    (far.known, far.bknown, far.quan) = (false, false, 5);
    assert_eq!(doname_vague_quan(&far, Locale::En), "some daggers");
    assert_eq!(doname(&far, Locale::En), "5 daggers");
    far.dknown = true;
    assert_eq!(doname_vague_quan(&far, Locale::En), "5 daggers");
    assert_eq!(doname2(&far.singular(), Locale::En), "A dagger");
}

#[test]
fn uncursed_only_where_c_shows_it() {
    // C: the implicit_uncursed test, objnam.c:1328
    use ObjKind as O;
    let name = |class, kind, known, charged| {
        full(class, kind, "thing", |o| {
            (o.known, o.typ.charged) = (known, charged);
        })
    };
    let says = |s: String| s.starts_with("an uncursed ");
    // the charges or the enchantment of a known object say it
    assert!(!says(name(C::Weapon, O::Plain, true, true)));
    assert!(!says(name(C::Wand, O::Plain, true, true)));
    assert!(!says(name(C::Tool, O::Plain, true, true)));
    // unknown, or nothing to show
    assert!(says(name(C::Weapon, O::Plain, false, true)));
    assert!(says(name(C::Wand, O::Plain, false, true)));
    assert!(says(name(C::Food, O::Plain, true, false)));
    // armor and rings always
    assert!(says(name(C::Armor, O::Plain, true, true)));
    assert!(says(name(C::Ring, O::Plain, true, true)));
    // never: mail, both amulets and coins
    assert!(!says(name(C::Scroll, O::Mail, false, false)));
    assert!(!says(name(C::Amulet, O::AmuletOfYendor, false, false)));
    assert!(!says(name(C::Amulet, O::FakeAmuletOfYendor, false, false)));
    assert!(!says(name(C::Coin, O::Plain, false, false)));
    // a Cleric knows that what is not marked is uncursed
    let ration = |f: fn(&mut ObjView)| full(C::Food, O::Plain, "food ration", f);
    assert_eq!(ration(|o| o.cleric = true), "a food ration");
    assert_eq!(
        ration(|o| (o.cleric, o.buc) = (true, Buc::Cursed)),
        "a cursed food ration"
    );
    assert_eq!(ration(|o| o.bknown = false), "a food ration");
    // holy water says its blessing; clear potions do not
    let water = |k, buc| {
        let mut o = view(&typ(C::Potion, O::Water, "water", "clear"), k);
        o.buc = buc;
        doname(&o, Locale::En)
    };
    assert_eq!(water(K::Known, Buc::Blessed), "a potion of holy water");
    assert_eq!(
        water(K::Known, Buc::Uncursed),
        "an uncursed potion of water"
    );
    assert_eq!(water(K::Look, Buc::Blessed), "a blessed clear potion");
}

#[test]
fn enchantment_hidden_until_known() {
    use ObjKind as O;
    let name = |class, known, weptool| {
        full(class, O::Plain, "thing", |o| {
            (o.known, o.weptool, o.bknown) = (known, weptool, false);
            (o.typ.charged, o.spe) = (true, 2);
        })
    };
    for class in [C::Weapon, C::Armor] {
        assert_eq!(name(class, true, false), "a +2 thing");
        assert_eq!(name(class, false, false), "a thing");
    }
    assert_eq!(name(C::Ring, true, false), "a +2 ring of thing");
    assert_eq!(name(C::Ring, false, false), "a ring of thing");
    assert_eq!(name(C::Tool, true, true), "a +2 thing", "a pick-axe");
    // a ring without charges shows no number
    let ring = full(C::Ring, O::Plain, "hunger", |o| o.spe = 2);
    assert_eq!(ring, "an uncursed ring of hunger");
    let meat = full(C::Food, O::MeatRing, "meat ring", |o| {
        o.worn = WornPhrase::OnHand {
            left: true,
            hand: "hand",
        };
    });
    assert_eq!(meat, "an uncursed meat ring (on left hand)");
}

#[test]
fn wand_charges_when_known() {
    let wand = |f: fn(&mut ObjView)| {
        full(C::Wand, ObjKind::Plain, "sleep", |o| {
            (o.typ.charged, o.recharged, o.spe) = (true, 1, 5);
            f(o);
        })
    };
    assert_eq!(wand(|_| {}), "a wand of sleep (1:5)");
    assert_eq!(wand(|o| o.spe = -1), "a wand of sleep (1:-1)");
    assert_eq!(wand(|o| o.known = false), "an uncursed wand of sleep");
    let marker = full(C::Tool, ObjKind::Plain, "magic marker", |o| {
        (o.typ.charged, o.spe) = (true, 55);
    });
    assert_eq!(marker, "a magic marker (0:55)");
}

#[test]
fn rusty_and_very_corroded() {
    let eroded = |d: Damageable, kind, f: fn(&mut ObjView)| {
        full(C::Armor, kind, "thing", |o| {
            (o.damageable, o.known, o.bknown) = (d, false, false);
            f(o);
        })
    };
    let plain = ObjKind::Plain;
    let of = |f: fn(&mut Damageable)| {
        let mut d = Damageable::default();
        f(&mut d);
        d
    };
    let both = |o: &mut ObjView| (o.oeroded, o.oeroded2) = (1, 2);
    let proof = |o: &mut ObjView| o.erodeproof = true;
    let rows = [
        (IRON, "a rusty very corroded thing", "a rustproof thing"),
        (
            of(|d| d.corrodeable = true),
            "a burnt very corroded thing",
            "a corrodeproof thing",
        ),
        (
            of(|d| (d.flammable, d.rottable) = (true, true)),
            "a burnt very rotted thing",
            "a fireproof thing",
        ),
        (
            of(|d| d.crackable = true),
            "a cracked very rotted thing",
            "a tempered thing",
        ),
        (
            of(|d| d.rottable = true),
            "a burnt very rotted thing",
            "a rotproof thing",
        ),
        // nothing can damage it
        (Damageable::default(), "a thing", "a thing"),
    ];
    for (d, worn, safe) in rows {
        assert_eq!(eroded(d, plain, both), worn);
        assert_eq!(eroded(d, plain, proof), safe);
        let unseen = |o: &mut ObjView| (o.erodeproof, o.rknown) = (true, false);
        assert_eq!(eroded(d, plain, unseen), "a thing");
    }
    assert_eq!(
        eroded(IRON, plain, |o| o.oeroded = 3),
        "a thoroughly rusty thing"
    );
    // a crysknife is never worn, and can be fixed
    let none = Damageable::default();
    assert_eq!(eroded(none, ObjKind::Crysknife, both), "a thing");
    assert_eq!(eroded(none, ObjKind::Crysknife, proof), "a fixed thing");
    let ball = full(C::Ball, plain, "heavy iron ball", |o| {
        (o.damageable, o.oeroded) = (IRON, 2);
    });
    assert_eq!(ball, "an uncursed very rusty heavy iron ball");
    let class = |class, weptool| {
        let mut o = view(&typ(class, plain, "thing", ""), K::Known);
        o.weptool = weptool;
        erosion_matters(&o)
    };
    assert!(class(C::Tool, true) && class(C::Chain, false) && class(C::Armor, false));
    assert!(!class(C::Tool, false) && !class(C::Food, false) && !class(C::Wand, false));
}

#[test]
fn food_names_what_is_left_and_whose() {
    let food = |kind, name: &str, f: &dyn Fn(&mut ObjView)| {
        full(C::Food, kind, name, |o| {
            o.bknown = false;
            f(o);
        })
    };
    let corpse = |f: &dyn Fn(&mut ObjView)| food(ObjKind::Corpse, "corpse", f);
    let newt = |o: &mut ObjView| o.monster = mon("newt");
    assert_eq!(corpse(&newt), "a newt corpse");
    assert_eq!(
        corpse(&|o| {
            (o.monster, o.eaten) = (mon("acid blob"), true);
        }),
        "a partly eaten acid blob corpse"
    );
    assert_eq!(
        corpse(&|o| {
            (o.monster, o.quan, o.bknown) = (mon("newt"), 3, true);
        }),
        "3 uncursed newt corpses"
    );
    let named = |pname, unique, name: &str| {
        Some(MonView {
            pname,
            unique,
            ..mon(name).unwrap()
        })
    };
    assert_eq!(
        corpse(&|o| {
            (o.monster, o.bknown, o.buc) = (named(true, true, "Medusa"), true, Buc::Cursed);
        }),
        "Medusa's cursed corpse"
    );
    assert_eq!(
        corpse(&|o| {
            (o.monster, o.eaten) = (named(false, true, "Oracle"), true);
        }),
        "the Oracle's partly eaten corpse"
    );
    let egg = |f: &dyn Fn(&mut ObjView)| food(ObjKind::Egg, "egg", f);
    assert_eq!(egg(&newt), "a newt egg");
    assert_eq!(
        egg(&|o| (o.monster, o.spe) = (mon("cockatrice"), 1)),
        "a cockatrice egg (laid by you)"
    );
    assert_eq!(
        egg(&|o| (o.monster, o.known) = (mon("newt"), false)),
        "an egg"
    );
    let ration = food(ObjKind::Plain, "food ration", &|o| o.eaten = true);
    assert_eq!(ration, "a partly eaten food ration");
}

#[test]
fn class_tails_and_slots() {
    use ObjKind as O;
    let plain = |class, kind, name, f: fn(&mut ObjView)| {
        full(class, kind, name, |o| {
            o.bknown = false;
            f(o);
        })
    };
    let tool = |kind, name, f| plain(C::Tool, kind, name, f);
    let rows = [
        (
            tool(O::Candelabrum, "Candelabrum of Invocation", |o| o.spe = 1),
            "a Candelabrum of Invocation (1 of 7 candle attached)",
        ),
        (
            tool(O::Candelabrum, "Candelabrum of Invocation", |o| {
                (o.spe, o.lit, o.typ.unique) = (7, true, true);
            }),
            "the Candelabrum of Invocation (7 of 7 candles, lit)",
        ),
        (
            tool(O::Candle, "wax candle", |o| {
                (o.partly_used, o.lit) = (true, true);
            }),
            "a partly used wax candle (lit)",
        ),
        (
            tool(O::Lamp, "oil lamp", |o| o.lit = true),
            "an oil lamp (lit)",
        ),
        (
            tool(O::Towel, "towel", |o| o.worn = WornPhrase::BeingWorn),
            "a towel (being worn)",
        ),
        (
            plain(C::Potion, O::Oil, "oil", |o| o.lit = true),
            "a potion of oil (lit)",
        ),
        (
            plain(C::Amulet, O::Plain, "amulet of ESP", |o| {
                o.worn = WornPhrase::BeingWorn;
            }),
            "an amulet of ESP (being worn)",
        ),
        (
            plain(C::Armor, O::Gloves, "leather gloves", |o| {
                (o.worn, o.slippery) = (WornPhrase::BeingWorn, true);
            }),
            "a +0 pair of leather gloves (being worn; slippery)",
        ),
        (
            plain(C::Weapon, O::Aklys, "aklys", |o| {
                o.worn = WornPhrase::InHand {
                    hands: false,
                    left: false,
                    twoweap: false,
                    tethered: true,
                    hand: "hand",
                };
            }),
            "a +0 aklys (tethered to right hand)",
        ),
        (
            plain(C::Weapon, O::Plain, "dagger", |o| {
                (o.worn, o.quan) = (WornPhrase::Alternate, 2);
            }),
            "2 +0 daggers (alternate weapons; not wielded)",
        ),
        (
            plain(C::Weapon, O::Plain, "arrow", |o| {
                (o.worn, o.quan) = (WornPhrase::Quiver(1), 9);
            }),
            "9 +0 arrows (in quiver)",
        ),
    ];
    for (got, want) in rows {
        assert_eq!(got, want);
    }
}

#[test]
fn ukrainian_doname_tells_the_same_facts() {
    let mut o = ObjView::plain("long sword", 1);
    assert_eq!(doname(&o, Locale::Uk), "довгий меч +0 (непрокляте)");
    o.typ.charged = true;
    (o.damageable, o.oeroded, o.oeroded2) = (IRON, 1, 2);
    (o.buc, o.worn) = (Buc::Cursed, WornPhrase::Wielded);
    assert_eq!(
        doname(&o, Locale::Uk),
        "довгий меч +0 (прокляте, іржаве, дуже роз'їдене) (у руці)"
    );
    (o.known, o.bknown, o.oeroded, o.oeroded2) = (false, false, 0, 0);
    (o.quan, o.worn) = (3, WornPhrase::None);
    assert_eq!(doname(&o, Locale::Uk), "довгий меч (3 шт.)");
    let mut wand = view(&typ(C::Wand, ObjKind::Plain, "sleep", "oak"), K::Known);
    (wand.typ.charged, wand.spe) = (true, 5);
    assert_eq!(doname(&wand, Locale::Uk), "жезл сну (0:5)");
}

// C: objnam.c xname_flags (971-1001), read.c tshirt_text, apron_text,
// candy_wrapper_text
#[test]
fn garments_and_wrappers_are_read_once_the_game_is_over() {
    let over = |kind, class, name: &str, o_id, spe| ObjView {
        gameover: true,
        o_id,
        spe,
        ..view(&typ(class, kind, name, ""), K::Known)
    };
    // rows 0 and 1 of shirt_msgs[70], row 0 of apron_msgs[10]
    let mut shirt = over(ObjKind::TShirt, C::Armor, "T-shirt", 71, 0);
    shirt.written = tshirt_text(71).into();
    let text = "T-shirt with text \"Is that Mjollnir in your pocket or are you \
                just happy to see me?\"";
    assert_eq!(en(&shirt), text);
    (shirt.o_id, shirt.written) = (70, tshirt_text(70).into());
    let text = "T-shirt with text \"I explored the Dungeons of Doom and all I got \
                was this lousy T-shirt!\"";
    assert_eq!(en(&shirt), text);
    let mut smock = over(ObjKind::AlchemySmock, C::Armor, "alchemy smock", 10, 0);
    (smock.oname, smock.quan) = (Some("Bob".into()), 2);
    smock.written = apron_text(10).into();
    let text = "alchemy smocks with text \"Kiss the cook\" named Bob";
    assert_eq!(en(&smock), text);
    let text = "алхімічний фартух з написом «Kiss the cook» на ім'я Bob";
    assert_eq!(xname(&smock, Locale::Uk), text);
    // a wrapper by spe; the first one is blank
    let bar = |spe| over(ObjKind::CandyBar, C::Food, "candy bar", 1, spe);
    assert_eq!(en(&bar(1)), "candy bar labeled \"Apollo\"");
    assert_eq!(en(&bar(0)), "candy bar");
    // hawaiian_motifs[16] by o_id ^ ubirthday, 5 ^ 6 = 3
    let mut hawaiian = over(ObjKind::HawaiianShirt, C::Armor, "Hawaiian shirt", 5, 0);
    hawaiian.ubirthday = 6;
    let text = "Hawaiian shirt with a bird of paradise motif";
    assert_eq!(en(&hawaiian), text);
    // before the end, and for an object without a number
    shirt.gameover = false;
    assert_eq!(en(&shirt), "T-shirt");
    (shirt.gameover, shirt.o_id) = (true, 0);
    assert_eq!(en(&shirt), "T-shirt");
}

//! M4 Q1: what a wish asks for (C objnam.c `readobjnam` up to `typfnd`),
//! against the 56 wishes of the trace `wish-forms` and C's port sheets.

use nethacked_data::{objclass, ItemKindId as K, MonGender, MonsterSpeciesId as M, ObjIdx};
use nethacked_sim::obj_classes::ObjClasses;
use nethacked_sim::oracle::{self, probe_field, Draw, Trace, TraceEvent};
use nethacked_sim::wish::{Parsed, TinContents, WishData};
use nethacked_sim::SimulationWorld;
use nethacked_types::ItemClass;
use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};

/// A world whose types have C's names and the looks of objects.h, unshuffled.
fn world() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    w.objects = ObjClasses::new(&w.ruleset);
    w
}

/// Gives the type at `idx` the look `look`, and its own to the type that had it.
fn show_at(w: &mut SimulationWorld, idx: ObjIdx, look: &str) {
    let class = objclass(idx).class;
    let has = |i: &ObjIdx| objclass(*i).class == class && w.oc_descr_at(*i) == Some(look);
    let other = ObjIdx::all().find(has).expect("a look of the class");
    let (mine, theirs) = (w.oc_descr_idx_at(idx), w.oc_descr_idx_at(other));
    w.set_oc_descr_idx_at(idx, theirs);
    w.set_oc_descr_idx_at(other, mine);
}

/// A draw C makes, for a tape.
fn draw(func: &str, arg: i64, result: i64) -> Draw {
    Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: String::new(),
    }
}

fn wish(w: &mut SimulationWorld, text: &str) -> Parsed {
    w.parse_wish_text(text, false)
}

/// The type and the rest of a wish for a type.
fn typed(w: &mut SimulationWorld, text: &str) -> (K, WishData) {
    match wish(w, text) {
        Parsed::Type(d) => (d.typ.unwrap().kind().unwrap(), d),
        other => panic!("{text:?}: {other:?}"),
    }
}

fn kind(text: &str) -> K {
    typed(&mut world(), text).0
}

fn data(text: &str) -> WishData {
    typed(&mut world(), text).1
}

/// The class of a wish that names no type.
fn any_class(text: &str) -> ItemClass {
    match wish(&mut world(), text) {
        Parsed::Any(d) => d.oclass.unwrap(),
        other => panic!("{text:?}: {other:?}"),
    }
}

// Everything the replay of `wish-forms` leaves out, and the card that ends it.
// Beside these, a dragon's scale mail is still a plain one here (Q2, `check`).

/// Q2 makes the object: every draw from the first of these callers on.
const MAKES_THE_OBJECT: [&str; 2] = ["next_ident", "mkobj"];
/// Q2, `makewish`: the answers that are its own.
const MAKEWISH_ANSWERS: [&str; 1] = ["help"];
/// Q2, `is_damageable`: the wishes whose proofing C drops.
const NOT_PROOFED: [&str; 1] = ["elven mithril-coat"];
/// For good: the draws of the script that dumps the hero are no wish's.
const DUMP_SCRIPT: &str = "nhlua.c";

/// One wish of the trace: the line, C's draws after it and what came.
struct Asked {
    line: String,
    draws: Vec<Draw>,
    probe: Option<String>,
}

fn wishes(t: &Trace) -> Vec<Asked> {
    let mut asked: Vec<Asked> = Vec::new();
    let mut wishing = false;
    for event in &t.events {
        match event {
            TraceEvent::Ask(ask) => wishing = ask.starts_with("For what do you wish"),
            TraceEvent::Cmd(cmd) if wishing && cmd.starts_with("line ") => asked.push(Asked {
                line: cmd["line ".len()..].into(),
                draws: Vec::new(),
                probe: None,
            }),
            TraceEvent::Rng(d) if d.file() != DUMP_SCRIPT => {
                asked.last_mut().unwrap().draws.push(d.clone())
            }
            TraceEvent::Probe(p) => asked.last_mut().unwrap().probe = Some(p.clone()),
            _ => {}
        }
    }
    asked
}

#[test]
fn wish_forms_replays() {
    let t = oracle::load("wish-forms");
    let mut w = world();
    show_at(&mut w, K::POT_RESTORE_ABILITY.obj_index(), "pink");
    show_at(&mut w, K::RIN_SHOCK_RESISTANCE.obj_index(), "ruby");
    // both labels belonged to no type in C's game
    let is_free = |i: &ObjIdx| objclass(*i).class == ItemClass::Scroll && i.kind().is_none();
    let free: Vec<ObjIdx> = ObjIdx::all().filter(is_free).collect();
    show_at(&mut w, free[0], "ELBIB YLOH");
    show_at(&mut w, free[1], "FOOBIE BLETCH");

    let asked = wishes(&t);
    assert_eq!(asked.len(), 56);
    for a in asked {
        if MAKEWISH_ANSWERS.contains(&a.line.as_str()) {
            continue;
        }
        let made = |d: &&Draw| !MAKES_THE_OBJECT.iter().any(|f| d.site.starts_with(f));
        let parsers: Vec<Draw> = a.draws.iter().take_while(made).cloned().collect();
        w.attach_tape(parsers);
        let mut parsed = w.parse_wish_text(&a.line, true);
        if parsed == Parsed::NoMatch && a.probe.is_some() {
            parsed = w.parse_wish_text("", true); // C gave up after five tries
        }
        assert_eq!(w.tape_left(), 0, "{}: C draws Rust did not make", a.line);
        match (&parsed, a.probe.as_deref()) {
            (Parsed::Nothing, Some("wish none")) | (Parsed::NoMatch, None) => {}
            (Parsed::Type(d) | Parsed::Any(d) | Parsed::Gold(d), Some(probe)) => {
                check(&parsed, d, probe)
            }
            other => panic!("{}: {other:?}", a.line),
        }
    }
}

/// The parsed wish against the object it became.
fn check(parsed: &Parsed, d: &WishData, probe: &str) {
    let num = |key: &str| probe_field(probe, key).map_or(0, |v| v.parse::<i32>().unwrap());
    let otyp = ObjIdx::from_c_otyp(num("otyp") as u16).unwrap();
    let dragon = |m: M| (M::GRAY_DRAGON.0..=M::YELLOW_DRAGON.0).contains(&m.0);
    match parsed {
        Parsed::Gold(_) => assert_eq!(otyp, K::GOLD_PIECE.obj_index(), "{probe}"),
        Parsed::Any(_) => {
            assert_eq!(Some(objclass(otyp).class), d.oclass, "{probe}");
            return;
        }
        // Q2 turns a dragon's scale mail into dragon scale mail
        _ if d.mntmp.is_some_and(dragon) => {
            assert_eq!(d.typ, Some(K::SCALE_MAIL.obj_index()));
            let nth = d.mntmp.unwrap().0 - M::GRAY_DRAGON.0;
            let mail = K::GRAY_DRAGON_SCALE_MAIL.obj_index().0;
            assert_eq!(otyp, ObjIdx(mail + nth), "{probe}");
        }
        _ => assert_eq!(d.typ, Some(otyp), "{probe}"),
    }
    // a count that came to a stack is the part that was added
    let quan = match num("merged") {
        0 => num("quan"),
        merged => merged,
    };
    let cnt = if objclass(otyp).merge { d.cnt } else { 1 };
    assert_eq!(cnt, quan, "quan of {probe}");
    if d.spesgn != 0 {
        assert_eq!(d.spe * d.spesgn, num("spe"), "{probe}");
    }
    assert_eq!(d.rechrg, num("recharged"), "{probe}");
    if d.blessed || d.uncursed || d.iscursed {
        assert_eq!(i32::from(d.blessed), num("blessed"), "{probe}");
        assert_eq!(i32::from(d.iscursed), num("cursed"), "{probe}");
    }
    assert_eq!(d.eroded, num("oeroded"), "{probe}");
    assert_eq!(d.eroded2, num("oeroded2"), "{probe}");
    assert_eq!(i32::from(d.isgreased), num("greased"), "{probe}");
    if !NOT_PROOFED.contains(&probe_field(probe, "name").unwrap()) {
        assert_eq!(i32::from(d.erodeproof), num("oerodeproof"), "{probe}");
    }
    if let Some(m) = d.mntmp.filter(|&m| !dragon(m)) {
        assert_eq!(i32::from(m.0), num("corpsenm"), "{probe}");
    }
    let spinach = otyp == K::TIN.obj_index() && num("spe") == 1;
    assert_eq!(d.contents == TinContents::Spinach, spinach, "{probe}");
}

#[test]
fn every_prefix_is_read() {
    let d = data("a blessed greased very rusty thoroughly corroded fireproof +3 long sword");
    assert_eq!((d.cnt, d.blessed, d.isgreased), (1, true, true));
    assert_eq!((d.eroded, d.eroded2, d.erodeproof), (2, 3, true));
    assert_eq!((d.spe, d.spesgn), (3, 1));
    // the last word about one thing wins
    let d = data("holy cursed uncursed unlocked locked chest");
    assert_eq!((d.blessed, d.uncursed, d.iscursed), (false, true, false));
    assert_eq!((d.locked, d.unlocked, d.closed), (true, false, true));
    let d = data("the 2 poisoned diluted partly eaten empty historic tins");
    assert_eq!((d.cnt, d.ispoisoned, d.isdiluted), (2, true, true));
    assert_eq!((d.halfeaten, d.ishistoric), (true, true));
    assert_eq!(d.contents, TinContents::Empty);
    assert!(data("lit oil lamp").islit && !data("lit unlit oil lamp").islit);
    assert!(data("zombifying kobold corpse").zombify);
    assert!(data("broken box").broken && data("open chest").open);
    assert!(data("doorless chest").doorless && data("disturbed chest").looted);
    // C's words end in a space, so a word alone is a name
    assert_eq!(wish(&mut world(), "blessed"), Parsed::NoMatch);
}

#[test]
fn a_wet_towel_draws() {
    let mut w = world();
    w.attach_tape(vec![draw("rn2", 3, 2), draw("rn2", 51, 0)]);
    assert_eq!(typed(&mut w, "wet towel").1.wetness, 5);
    w.attach_tape(vec![draw("rnd", 2, 1), draw("rn2", 51, 0)]);
    assert_eq!(typed(&mut w, "moist towel").1.wetness, 1);
    assert_eq!(w.tape_left(), 0);
}

#[test]
fn trapped_counts_only_in_debug_mode() {
    let mut w = world();
    let mut trapped = |text: &str, wizard| match w.parse_wish_text(text, wizard) {
        Parsed::Type(d) => Ok((d.trapped, d.typ)),
        other => Err(other),
    };
    let chest = Some(K::CHEST.obj_index());
    let beartrap = Some(K::BEARTRAP.obj_index());
    assert_eq!(trapped("untrapped trapped chest", false), Ok((0, chest)));
    assert_eq!(trapped("trapped chest", true), Ok((1, chest)));
    assert_eq!(trapped("untrapped chest", false), Ok((2, chest)));
    // the object, not the armed trap (wizterrainwish, not modelled)
    assert_eq!(trapped("bear trap", false), Ok((0, beartrap)));
    assert_eq!(trapped("bear trap object", true), Ok((0, beartrap)));
    assert_eq!(trapped("trapped bear trap", true), Err(Parsed::NoMatch));
}

#[test]
fn small_and_large_are_sizes_of_a_glob_only() {
    let glob = |text: &str| {
        let (otyp, d) = typed(&mut world(), text);
        assert_eq!(otyp, K::GLOB_OF_GRAY_OOZE, "{text}");
        (d.gsize, d.cnt)
    };
    assert_eq!(glob("small glob of gray ooze"), (1, 1));
    assert_eq!(glob("medium grey ooze glob"), (2, 1));
    assert_eq!(glob("3 large globs of gray ooze"), (3, 3));
    assert_eq!(glob("very large gray ooze globs"), (4, 2));
    let (otyp, d) = typed(&mut world(), "large mimic corpse");
    assert_eq!((otyp, d.mntmp), (K::CORPSE, Some(M::LARGE_MIMIC)));
    assert_eq!((kind("large box"), d.gsize), (K::LARGE_BOX, 0));
    // no monster: one of three kinds, never a black pudding's
    let mut w = world();
    w.attach_tape(vec![draw("rn2", 3, 2), draw("rn2", 1, 0)]);
    assert_eq!(typed(&mut w, "glob").0, K::GLOB_OF_GREEN_SLIME);
    // a monster that leaves none: C looks in vain, then gives any food
    assert_eq!(any_class("kobold glob"), ItemClass::Food);
}

#[test]
fn charges_and_their_caps() {
    let charges = |text: &str| {
        let (otyp, d) = typed(&mut world(), text);
        assert_eq!(otyp, K::WAN_SLEEP, "{text}");
        (d.rechrg, d.spe, d.spesgn)
    };
    assert_eq!(charges("wand of sleep (1:3)"), (1, 3, 1));
    assert_eq!(charges("wand of sleep (5)"), (0, 5, 1));
    assert_eq!(charges("wand of sleep (9:120)"), (7, 99, 1));
    assert_eq!(charges("+200 wand of sleep"), (0, 99, 1));
    assert_eq!(charges("-2 wand of sleep"), (0, 2, -1));
    assert_eq!(charges("+-3 wand of sleep"), (0, 3, -1));
    // no ')': the bracket counts for nothing, and the rest is lost
    assert_eq!(charges("wand of sleep (1:3 named Zzz"), (0, 0, 0));
    assert_eq!(charges("wand of sleep (1:-3)"), (0, 0, 0));
    // what follows the bracket joins the name
    let d = data("wand of sleep (0:4) named Zzz");
    assert_eq!((d.spe, d.named().as_deref()), (4, Some("Zzz")));
    let lamp = data("oil lamp (lit)");
    assert_eq!((lamp.islit, lamp.spesgn), (true, 0));
}

#[test]
fn a_class_word_before_or_after() {
    for text in ["scroll of light", "light scroll", "Scrolls of LIGHT"] {
        assert_eq!(kind(text), K::SCR_LIGHT, "{text}");
    }
    assert_eq!(kind("spellbook of light"), K::SPE_LIGHT);
    assert_eq!(kind("sleep wand"), K::WAN_SLEEP);
    assert_eq!(kind("life saving amulet"), K::AMULET_OF_LIFE_SAVING);
    assert_eq!(kind("versus poison amulet"), K::AMULET_VERSUS_POISON);
    assert_eq!(kind("circular amulet"), K::AMULET_OF_ESP);
    // names that only look like a class word's
    assert_eq!(kind("ring mail"), K::RING_MAIL);
    assert_eq!(kind("food ration"), K::FOOD_RATION);
    assert_eq!(kind("tooled horn"), K::TOOLED_HORN);
    // a class and nothing more
    assert_eq!(any_class("blessed ring"), ItemClass::Ring);
    assert_eq!(any_class("comestible"), ItemClass::Food);
    assert_eq!(any_class("/"), ItemClass::Wand);
    assert_eq!(any_class("wand of xyzzy"), ItemClass::Wand);
    assert_eq!(wish(&mut world(), "."), Parsed::NoMatch, "venom");
}

/// `wishymatch` by its branches: what the player writes, the class, the type.
#[test]
fn every_branch_of_wishymatch() {
    use ItemClass as C;
    let w = &mut world();
    let mut means = |name: &str, class, otyp: Option<K>| {
        let found = w.rnd_otyp_by_namedesc(name, class, 1);
        assert_eq!(found, otyp.map(K::obj_index), "{name}");
    };
    // spaces, hyphens and letter case
    means("PICKAXE", None, Some(K::PICK_AXE));
    means("elven mithril coat", None, Some(K::ELVEN_MITHRIL_COAT));
    // one "of" turned around, on either side; not on both
    means("speed boots", None, Some(K::SPEED_BOOTS));
    means("boots of speed", None, Some(K::SPEED_BOOTS));
    means("holding bag", None, Some(K::BAG_OF_HOLDING));
    means("holding of bag", None, None);
    // the peoples' adjectives
    means("dwarven spear", None, Some(K::DWARVISH_SPEAR));
    means("elvish dagger", None, Some(K::ELVEN_DAGGER));
    means("elfin dagger", None, Some(K::ELVEN_DAGGER));
    // only the first case a name is of counts
    means("dwarvish iron helmet", None, None);
    means("helmet of brilliance", None, Some(K::HELM_OF_BRILLIANCE));
    means("gloves of dexterity", None, Some(K::GAUNTLETS_OF_DEXTERITY));
    means("power gloves", None, Some(K::GAUNTLETS_OF_POWER));
    // "detect foo" and "foo detection"
    let books = Some(C::Spellbook);
    means("food detection", books, Some(K::SPE_DETECT_FOOD));
    means("monster detection", books, Some(K::SPE_DETECT_MONSTERS));
    means("detection", books, None);
    means(
        "detect monsters",
        Some(C::Potion),
        Some(K::POT_MONSTER_DETECTION),
    );
    means("detect food", Some(C::Scroll), Some(K::SCR_FOOD_DETECTION));
    means(
        "sustain abilities",
        Some(C::Ring),
        Some(K::RIN_SUSTAIN_ABILITY),
    );
    means("abilities gain", Some(C::Potion), None);
    let aluminum = |i: &ObjIdx| objclass(*i).descr == Some("aluminum");
    let aluminum = ObjIdx::all().find(aluminum).and_then(ObjIdx::kind);
    means("aluminium", Some(C::Wand), aluminum);
    // the end of a name, but not of a glob's or the bell's
    means("royal jelly", None, Some(K::LUMP_OF_ROYAL_JELLY));
    means("opening", Some(C::Tool), None);
    means("gray ooze", None, None);
    means("", None, None);
}

#[test]
fn an_inverted_of_name() {
    assert_eq!(kind("tricks bag"), K::BAG_OF_TRICKS);
    assert_eq!(kind("strangulation amulet"), K::AMULET_OF_STRANGULATION);
    assert_eq!(kind("levitation boots"), K::LEVITATION_BOOTS);
    assert_eq!(kind("boots of levitation"), K::LEVITATION_BOOTS);
}

#[test]
fn detect_and_detection() {
    assert_eq!(kind("spellbook of food detection"), K::SPE_DETECT_FOOD);
    assert_eq!(kind("potion of detect objects"), K::POT_OBJECT_DETECTION);
    assert_eq!(kind("scroll of detect food"), K::SCR_FOOD_DETECTION);
    // without a class both types fit, by C's chances
    for text in ["detect food", "food detection"] {
        let mut w = world();
        let odds = [K::SCR_FOOD_DETECTION, K::SPE_DETECT_FOOD]
            .map(|k| i64::from(objclass(k.obj_index()).prob) + 1);
        let sum = odds[0] + odds[1];
        let tape = [0, odds[0] - 1, odds[0], sum - 1].map(|at| draw("rn2", sum, at));
        w.attach_tape(tape.to_vec());
        let found = [(); 4].map(|_| typed(&mut w, text).0);
        let (scroll, book) = (K::SCR_FOOD_DETECTION, K::SPE_DETECT_FOOD);
        assert_eq!(found, [scroll, scroll, book, book], "{text}");
    }
}

#[test]
fn helmet_and_helm() {
    assert_eq!(kind("helmet of brilliance"), K::HELM_OF_BRILLIANCE);
    assert_eq!(kind("helm of telepathy"), K::HELM_OF_TELEPATHY);
    assert_eq!(kind("gloves of power"), K::GAUNTLETS_OF_POWER);
    // C calls itself without end for a capital letter; here it is a name
    assert_eq!(kind("Helmet of Brilliance"), K::HELM_OF_BRILLIANCE);
    assert_eq!(kind("Gloves of Power"), K::GAUNTLETS_OF_POWER);
}

#[test]
fn longest_monster_name_wins() {
    let monster = |text: &str| {
        let (otyp, d) = typed(&mut world(), text);
        (otyp, d.mntmp.unwrap(), d.mgend)
    };
    let neutral = Some(MonGender::Neutral);
    let corpse = |m, gender| (K::CORPSE, m, gender);
    assert_eq!(
        monster("ettin zombie corpse"),
        corpse(M::ETTIN_ZOMBIE, neutral)
    );
    assert_eq!(monster("ettin corpse"), corpse(M::ETTIN, neutral));
    // C undoes a plural only where the text ends
    assert_eq!(monster("corpse of wolves"), corpse(M::WOLF, neutral));
    assert_eq!(wish(&mut world(), "wolves corpse"), Parsed::NoMatch);
    assert_eq!(monster("corpse of a gnome ruler").1, M::GNOME_RULER);
    let king = monster("gnome king corpse");
    assert_eq!(king, corpse(M::GNOME_RULER, Some(MonGender::Male)));
    // the gender asked for stays with a neutral name; C loops on "Female"
    let female = Some(MonGender::Female);
    for text in ["statue of a female gnome", "statue of a Female gnome"] {
        assert_eq!(monster(text), (K::STATUE, M::GNOME, female), "{text}");
    }
    assert_eq!(monster("tin of french fried kobold meat").1, M::KOBOLD);
    assert_eq!(monster("archeologist's statue").1, M::ARCHEOLOGIST);
    // a rank title stands for the role's monster
    assert_eq!(monster("figurine of a digger").1, M::ARCHEOLOGIST);
    // names that only start like a monster's
    assert_eq!(kind("samurai sword"), K::KATANA);
    // an artifact's (M7), and not a "master" with a key
    assert_eq!(wish(&mut world(), "master key"), Parsed::NoMatch);
    assert_eq!(kind("wand of death"), K::WAN_DEATH);
    assert_eq!(kind("gauntlets of ogre power"), K::GAUNTLETS_OF_POWER);
}

#[test]
fn a_look_and_a_called_name_match() {
    let mut w = world();
    let potion = |w: &SimulationWorld, look: &str| {
        let has = |i: &ObjIdx| w.oc_descr_at(*i) == Some(look);
        ObjIdx::all().find(has).and_then(ObjIdx::kind).unwrap()
    };
    let pink = potion(&w, "pink");
    assert_eq!(typed(&mut w, "pink potion").0, pink);
    // the look is this game's, not objects.h's
    show_at(&mut w, K::POT_WATER.obj_index(), "clear");
    show_at(&mut w, K::POT_SLEEPING.obj_index(), "pink");
    assert_eq!(typed(&mut w, "potion labeled pink").0, K::POT_SLEEPING);
    w.set_oc_uname(K::SHIELD_OF_REFLECTION, Some("mirror".into()));
    assert_eq!(
        typed(&mut w, "shield called mirror").0,
        K::SHIELD_OF_REFLECTION
    );
    let shiny = w.shiny_obj(ItemClass::Ring).unwrap();
    assert_eq!(w.oc_descr_at(shiny), Some("shiny"));
    assert_eq!(w.shiny_obj(ItemClass::Potion), None);
    // a name nobody gave leaves the class, and the object's own name
    let Parsed::Any(d) = wish(&mut w, "potion called mirror named Bob") else {
        panic!("a random potion");
    };
    assert_eq!(d.oclass, Some(ItemClass::Potion));
    assert_eq!(d.named().as_deref(), Some("Bob"));
}

#[test]
fn nothing_is_not_an_object() {
    let mut w = world();
    for text in ["nothing", "NIL", " none "] {
        assert_eq!(wish(&mut w, text), Parsed::Nothing, "{text:?}");
    }
    assert_eq!(wish(&mut w, "nothing much"), Parsed::NoMatch);
}

#[test]
fn groups_gems_and_glass() {
    let mut w = world();
    w.attach_tape(vec![draw("rn2", 9, 8)]);
    assert_eq!(typed(&mut w, "glass").0, K::WORTHLESS_VIOLET_GLASS);
    assert_eq!(kind("colored red glass"), K::WORTHLESS_RED_GLASS);
    assert_eq!(wish(&mut w, "broken glass"), Parsed::NoMatch);
    assert_eq!(kind("looking glass"), K::MIRROR);
    assert_eq!(kind("ruby"), K::RUBY);
    // a group, then the same word as two types' look
    for text in ["lamp", "lamp called x"] {
        let lamp = kind(text);
        assert!([K::OIL_LAMP, K::MAGIC_LAMP].contains(&lamp), "{text}");
    }
    let weapon = |text: &str| objclass(kind(text).obj_index()).class;
    assert_eq!(weapon("polearm"), ItemClass::Weapon);
    assert_eq!(weapon("hammers"), ItemClass::Weapon);
}

#[test]
fn other_names_of_a_type() {
    assert_eq!(kind("plate armor"), K::PLATE_MAIL);
    assert_eq!(kind("leather armour"), K::LEATHER_ARMOR);
    assert_eq!(kind("wakizashi"), K::SHORT_SWORD);
    assert_eq!(kind("orange"), K::ORANGE);
    assert_eq!(kind("paperback"), K::SPE_NOVEL);
    assert_eq!(kind("unlabeled scroll"), K::SCR_BLANK_PAPER);
    assert_eq!(kind("blank spellbook"), K::SPE_BLANK_PAPER);
    assert_eq!(kind("yellow dragon scales"), K::YELLOW_DRAGON_SCALES);
    assert_eq!(kind("bag of tricks"), K::BAG_OF_TRICKS);
    assert_eq!(kind("spinach"), K::TIN);
    assert_eq!(kind("slime mold"), K::SLIME_MOLD);
    let (otyp, d) = typed(&mut world(), "potion of unholy water");
    assert_eq!((otyp, d.iscursed, d.blessed), (K::POT_WATER, true, false));
    let (otyp, d) = typed(&mut world(), "2 pairs of gloves");
    assert_eq!(
        (objclass(otyp.obj_index()).class, d.cnt),
        (ItemClass::Armor, 4)
    );
}

#[test]
fn the_amulet_is_fake_unless_named_in_full() {
    let amulet = |text: &str| {
        let (otyp, d) = typed(&mut world(), text);
        (otyp, d.real, d.fake)
    };
    let real = (K::AMULET_OF_YENDOR, true, false);
    let fake = (K::FAKE_AMULET_OF_YENDOR, false, true);
    assert_eq!(amulet("Amulet of Yendor"), real);
    assert_eq!(
        amulet("cheap plastic imitation of the Amulet of Yendor"),
        fake
    );
}

#[test]
fn gold_is_capped() {
    let gold = |text: &str, wizard| match world().parse_wish_text(text, wizard) {
        Parsed::Gold(d) => d.cnt,
        other => panic!("{text}: {other:?}"),
    };
    assert_eq!(gold("9000 gold pieces", false), 5000);
    assert_eq!(gold("9000 zorkmids", true), 9000);
    assert_eq!((gold("gold", false), gold("$", false)), (1, 1));
}

#[test]
fn any_text_is_safe() {
    // words that reach every branch, and letters of any script between them
    let words = "a |the |-|+3|7|99999999999|(0:3)|(| (lit)|blessed |very |small |partly eaten \
                 |corpse of |Female |statue of a |glob|globs of |pair of |tin of |french fried |holy water\
                 | named | called | labeled | of |potion|amulet|Helmet|Gloves|glass|worthless |mail\
                 |gray dragon |scales|armour|grey spell|paperback|orange|zombie|ies|ves|vortices|s'|$";
    let words: Vec<&'static str> = words.split('|').collect();
    let text = prop_oneof![
        ".{0,300}",
        prop::collection::vec(
            prop_oneof![
                prop::sample::select(words).prop_map(String::from),
                "\\PC{0,3}"
            ],
            0..40
        )
        .prop_map(|parts| parts.concat()),
    ];
    let mut runner = TestRunner::new(Config::with_cases(600));
    let w = std::cell::RefCell::new(world());
    let case = |text: String| {
        for wizard in [false, true] {
            let parsed = w.borrow_mut().parse_wish_text(&text, wizard);
            if let Parsed::Type(d) = parsed {
                prop_assert!(d.typ.is_some() && d.cnt != 0);
                let _ = d.named();
            }
        }
        Ok(())
    };
    runner.run(&text, case).unwrap();
}

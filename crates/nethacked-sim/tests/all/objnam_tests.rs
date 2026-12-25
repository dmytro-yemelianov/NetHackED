//! The names of the objects of a world (C `objnam.c`): the view the
//! simulation collects and what naming changes.
use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation};
use nethacked_data::{create_item_record, objclass, ItemKindId as K, ObjIdx, WornMask};
use nethacked_i18n::objnam;
use nethacked_sim::oracle::{self, TraceEvent};
use nethacked_sim::{ActionAst, Buc, EndHow, GameEvent, Killer, SimulationWorld};
use nethacked_types::{Direction, ItemClass, Locale};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn world() -> SimulationWorld {
    one_hero::new(9)
}

/// An object the hero has not looked at, of a type nobody knows.
fn unknown(sim: &mut SimulationWorld, kind: K) -> ItemId {
    let id = unknown_object(sim, kind);
    sim.set_oc_name_known(kind, false);
    id
}

/// An object the hero has not looked at.
fn unknown_object(sim: &mut SimulationWorld, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(sim.player_id);
    let id = sim
        .arena
        .spawn_item(create_item_record(kind, at, Buc::Uncursed));
    let o = &mut sim.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
    (o.rknown, o.cknown, o.lknown) = (false, false, false);
    id
}

/// A staged object: everything of it is known, and so is its type (a new
/// game knows only the types that have no look).
fn known(sim: &mut SimulationWorld, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(sim.player_id);
    let rec = create_item_record(kind, at, Buc::Uncursed);
    sim.set_oc_name_known(kind, true);
    if let Some(art) = rec.artifact_id.as_deref() {
        sim.arena.artiexist.discover(art);
    }
    sim.arena.spawn_item(rec)
}

#[test]
fn unknown_ring_shows_its_look() {
    // Review Focus 1: the look is the one of this game's shuffle.
    let mut sim = world();
    let (a, b) = (K::RIN_PROTECTION, K::RIN_FREE_ACTION);
    let (da, db) = (sim.oc_descr_idx(a), sim.oc_descr_idx(b));
    let (look_a, look_b) = (sim.oc_descr(a).unwrap(), sim.oc_descr(b).unwrap());
    sim.set_oc_descr_idx(a, db);
    sim.set_oc_descr_idx(b, da);
    let ring = unknown(&mut sim, a);
    assert_eq!(sim.xname_observe(ring), format!("{look_b} ring"));
    let other = unknown(&mut sim, b);
    assert_eq!(sim.xname_observe(other), format!("{look_a} ring"));
    sim.set_oc_name_known(a, true);
    assert_eq!(sim.xname_observe(ring), "ring of protection");
}

#[test]
fn a_blind_hero_names_what_is_not_seen() {
    // C: objnam.c:627, observe_object only unless Blind.
    let mut sim = world();
    let ring = unknown(&mut sim, K::RIN_PROTECTION);
    assert!(sim.obj_view(ring).dknown, "the hero would see it");
    assert!(!sim.obj_view_unobserved(ring).dknown);
    sim.hero.afflictions.transient.blinded = 10;
    assert!(!sim.obj_view(ring).dknown);
    assert_eq!(sim.xname_observe(ring), "ring");
}

#[test]
fn pair_of_boots() {
    // Finding F58: C's "pair of" for boots, gloves and lenses.
    let mut sim = world();
    for (kind, want) in [
        (K::KICKING_BOOTS, "pair of kicking boots"),
        (K::LEATHER_GLOVES, "pair of leather gloves"),
        (K::LENSES, "pair of lenses"),
        (K::GRAY_DRAGON_SCALES, "set of gray dragon scales"),
        (K::HELMET, "helmet"),
    ] {
        let id = known(&mut sim, kind);
        assert_eq!(sim.xname_observe(id), want);
    }
    let boots = unknown(&mut sim, K::KICKING_BOOTS);
    let look = sim.oc_descr(K::KICKING_BOOTS).unwrap();
    assert_eq!(sim.xname_observe(boots), format!("pair of {look}"));
}

#[test]
fn called_type_shows_the_users_name() {
    let mut sim = world();
    let wand = unknown(&mut sim, K::WAN_STRIKING);
    sim.set_oc_uname(K::WAN_STRIKING, Some("bonk".into()));
    assert_eq!(sim.xname_observe(wand), "wand called bonk");
    // armor has the simple name of its category
    let gloves = unknown(&mut sim, K::GAUNTLETS_OF_POWER);
    sim.set_oc_uname(K::GAUNTLETS_OF_POWER, Some("strong".into()));
    let name = sim.xname_observe(gloves);
    assert!(name.ends_with(" called strong"), "{name}");
    assert!(name.starts_with("pair of g"), "{name}");
    // the type list adds the look
    let idx = K::WAN_STRIKING.obj_index();
    let look = sim.oc_descr(K::WAN_STRIKING).unwrap();
    assert_eq!(sim.obj_typename(idx), format!("wand called bonk ({look})"));
    assert_eq!(sim.simple_typename(idx), "wand");
    assert_eq!(sim.safe_typename(idx), "wand of striking");
    assert_eq!(sim.safe_typename(ObjIdx(9999)), "glorkum[9999]");
}

#[test]
fn every_type_has_cs_name_when_known() {
    // The engine's item names are C's `obj_typename` of a known type, so the
    // two ways to build them agree for every kind.
    let mut sim = world();
    for kind in K::all().filter(|k| !k.c_name().starts_with("ART_")) {
        let def = sim.ruleset.item_by_id(kind).unwrap().name.clone();
        sim.set_oc_name_known(kind, true);
        let full = sim.simple_typename(kind.obj_index());
        let bare = full
            .trim_start_matches("pair of ")
            .trim_start_matches("set of ");
        let stone = format!("{def} stone");
        assert!(bare == def || bare == stone, "{kind:?}: {full} / {def}");
        let id = known(&mut sim, kind);
        assert!(!sim.xname_observe(id).is_empty());
    }
}

#[test]
fn naming_takes_a_unique_objects_known_away() {
    // C: objnam.c:625, after an amnesia forgot the type.
    let mut sim = world();
    let bell = known(&mut sim, K::BELL_OF_OPENING);
    assert_eq!(sim.xname_observe(bell), "Bell of Opening");
    sim.set_oc_name_known(K::BELL_OF_OPENING, false);
    let look = sim.oc_descr(K::BELL_OF_OPENING).unwrap().to_string();
    assert_eq!(sim.xname_observe(bell), look);
    assert!(!sim.arena.items[bell].obj.known);
}

#[test]
fn artifacts_and_monsters_of_objects() {
    let mut sim = world();
    let sword = known(&mut sim, K::ART_EXCALIBUR);
    assert_eq!(sim.xname_observe(sword), "Excalibur");
    sim.arena.items[sword].obj.bknown = false;
    assert_eq!(sim.xname_observe(sword), "long sword named Excalibur");
    let orb = known(&mut sim, K::ART_ORB_OF_FATE);
    assert_eq!(sim.xname_observe(orb), "Orb of Fate");

    let statue = known(&mut sim, K::STATUE);
    for (pm, want) in [
        ("GNOME", "statue of a gnome"),
        ("MEDUSA", "statue of Medusa"),
        ("ORACLE", "statue of the Oracle"),
    ] {
        sim.arena.items[statue].obj.corpsenm = Some(CorpseSpecies::Vanilla(pm.into()));
        assert_eq!(sim.xname_observe(statue), want);
    }
    // xname leaves a corpse's monster out
    let corpse = known(&mut sim, K::CORPSE);
    sim.arena.items[corpse].corpse_species = Some(CorpseSpecies::Vanilla("NEWT".into()));
    assert_eq!(sim.xname_observe(corpse), "corpse");
}

// C: do_name.c obj_pmname
#[test]
fn a_monster_is_named_by_the_gender_in_spe() {
    let mut sim = world();
    let name = |sim: &mut SimulationWorld, kind, pm: &str, spe| {
        let id = known(sim, kind);
        let item = &mut sim.arena.items[id];
        item.enchantment = spe;
        let species = CorpseSpecies::Vanilla(pm.into());
        // a corpse keeps its species in the record (`corpse_species`, which
        // `corpsenm` reads first); the others in `obj.corpsenm`
        if item.is_corpse() {
            item.corpse_species = Some(species);
        } else {
            item.obj.corpsenm = Some(species);
        }
        item.obj.bknown = false;
        sim.doname_observe(id)
    };
    let sim = &mut sim;
    // CORPSTAT_RANDOM, _FEMALE, _MALE, _NEUTER
    for (pm, want) in [
        (
            "GNOME_LEADER",
            ["gnome leader", "gnome lady", "gnome lord", "gnome leader"],
        ),
        ("CLERIC", ["cleric", "priestess", "priest", "cleric"]),
        (
            "ALIGNED_CLERIC",
            ["cleric", "priestess", "priest", "aligned cleric"],
        ),
        // no name for a gender: the neutral one
        ("NEWT", ["newt"; 4]),
    ] {
        for (spe, want) in want.into_iter().enumerate() {
            let an = nethacked_i18n::an(want);
            let spe = spe as i8;
            let corpse = name(sim, K::CORPSE, pm, spe);
            assert_eq!(corpse, format!("{an} corpse"));
            let figurine = name(sim, K::FIGURINE, pm, spe);
            assert_eq!(figurine, format!("a figurine of {an}"));
            // an empty statue; CORPSTAT_HISTORIC is another bit
            let statue = name(sim, K::STATUE, pm, spe | 4);
            assert_eq!(statue, format!("an empty statue of {an}"));
        }
    }
    let elf = name(sim, K::CORPSE, "ELVEN_MONARCH", 1);
    assert_eq!(elf, "an Elvenqueen corpse");
    // a tin and an egg are always neutral
    let tin = name(sim, K::TIN, "GNOME_LEADER", 0);
    assert_eq!(tin, "a tin of gnome leader meat");
    let egg = name(sim, K::EGG, "COCKATRICE", 1);
    assert_eq!(egg, "a cockatrice egg (laid by you)");
    let tin = name(sim, K::TIN, "ALIGNED_CLERIC", 0);
    assert_eq!(tin, "a tin of aligned cleric meat");
}

// C: objnam.c xname_flags (program_state.gameover), obj_is_pname, distant_name
#[test]
fn the_end_of_the_game_shows_more() {
    let mut sim = world();
    let smock = known(&mut sim, K::ALCHEMY_SMOCK);
    sim.arena.items[smock].obj.o_id = 10;
    let sword = known(&mut sim, K::ART_EXCALIBUR);
    sim.arena.items[sword].obj.bknown = false;
    assert_eq!(sim.xname_observe(smock), "alchemy smock");
    assert_eq!(sim.xname_observe(sword), "long sword named Excalibur");
    sim.end_game(EndHow::Quit, Killer::default());
    let name = sim.xname_observe(smock);
    assert_eq!(name, "alchemy smock with text \"Kiss the cook\"");
    // "because of your alchemy smock", and an object on the map
    assert_eq!(sim.minimal_xname(smock), "alchemy smock");
    let far = sim.distant_name(smock, objnam::xname);
    assert_eq!(far, "alchemy smock");
    // an artifact is called by its name, whatever is known of it
    assert_eq!(sim.xname_observe(sword), "Excalibur");
}

/// Gives `kind` the `look` that a trace's game shows, and its old look to
/// the type that had it.
fn set_look(sim: &mut SimulationWorld, kind: K, look: &str) {
    let idx = kind.obj_index();
    // the spare labels of the scrolls are rows without a kind
    let mut rows = (0..ObjIdx::COUNT as u16).map(ObjIdx);
    let same = |i: &ObjIdx| objclass(*i).class == objclass(idx).class;
    let other = rows.find(|i| same(i) && sim.oc_descr_at(*i) == Some(look));
    let other = other.expect(look);
    let (a, b) = (sim.oc_descr_idx_at(idx), sim.oc_descr_idx_at(other));
    sim.set_oc_descr_idx_at(idx, b);
    sim.set_oc_descr_idx_at(other, a);
}

/// The pack of `names-pack.lua`, in the menus' order: kind, quantity, spe,
/// blessing, and the look of a type the hero does not know.
const PACK: &[(K, u32, i8, Buc, Option<&str>)] = &[
    (
        K::AMULET_OF_LIFE_SAVING,
        1,
        0,
        Buc::Blessed,
        Some("triangular"),
    ),
    (K::DAGGER, 1, 1, Buc::Uncursed, None),
    (K::DAGGER, 2, -1, Buc::Uncursed, None),
    (K::DART, 3, 2, Buc::Blessed, None),
    (K::LONG_SWORD, 1, 1, Buc::Blessed, None),
    (K::DWARVISH_IRON_HELM, 1, -1, Buc::Cursed, None),
    (K::KICKING_BOOTS, 1, 0, Buc::Uncursed, Some("jungle boots")),
    (
        K::CLOAK_OF_PROTECTION,
        1,
        0,
        Buc::Uncursed,
        Some("tattered cape"),
    ),
    (K::FOOD_RATION, 3, 0, Buc::Uncursed, None),
    (K::TIN, 1, 1, Buc::Uncursed, None),
    (K::EGG, 1, 0, Buc::Uncursed, None),
    (K::CORPSE, 1, 0, Buc::Uncursed, None),
    (K::FORTUNE_COOKIE, 1, 0, Buc::Uncursed, None),
    (K::CREAM_PIE, 1, 0, Buc::Uncursed, None),
    (
        K::SCR_IDENTIFY,
        2,
        0,
        Buc::Blessed,
        Some("STRC PRST SKRZ KRK"),
    ),
    (K::SCR_TELEPORTATION, 1, 0, Buc::Cursed, Some("KIRJE")),
    (K::SPE_FORCE_BOLT, 1, 0, Buc::Uncursed, Some("light green")),
    (K::POT_HEALING, 1, 0, Buc::Blessed, Some("ruby")),
    (K::POT_WATER, 3, 0, Buc::Uncursed, Some("clear")),
    (K::POT_SLEEPING, 1, 0, Buc::Uncursed, Some("bubbly")),
    (K::RIN_PROTECTION, 1, 1, Buc::Uncursed, Some("brass")),
    (K::RIN_FREE_ACTION, 1, 0, Buc::Uncursed, Some("ruby")),
    (K::WAN_STRIKING, 1, 7, Buc::Uncursed, Some("zinc")),
    (K::WAN_DIGGING, 1, 6, Buc::Blessed, Some("maple")),
    (K::OIL_LAMP, 1, 1, Buc::Uncursed, Some("lamp")),
    (K::WAX_CANDLE, 2, 0, Buc::Uncursed, Some("candle")),
    (K::MAGIC_MARKER, 1, 55, Buc::Uncursed, None),
    (K::BAG_OF_HOLDING, 1, 0, Buc::Uncursed, Some("bag")),
    (K::SACK, 1, 0, Buc::Uncursed, Some("bag")),
    (K::FIGURINE, 1, 0, Buc::Uncursed, None),
    (K::LEASH, 1, 0, Buc::Uncursed, None),
    (K::TOWEL, 1, 0, Buc::Uncursed, None),
    (K::RUBY, 1, 0, Buc::Uncursed, Some("red")),
    (K::WORTHLESS_BLUE_GLASS, 1, 0, Buc::Uncursed, Some("blue")),
    (K::TOUCHSTONE, 1, 0, Buc::Uncursed, Some("gray")),
    (K::STATUE, 1, 0, Buc::Uncursed, None),
    (K::BOULDER, 1, 0, Buc::Uncursed, None),
];

/// C's menu of a pack: a heading per class (`let_to_name`), then its
/// objects, the classes in the order of C's `inv_order`.
fn menu_of(rows: &[(ItemClass, String)]) -> Vec<String> {
    let order = [
        ItemClass::Amulet,
        ItemClass::Weapon,
        ItemClass::Armor,
        ItemClass::Food,
        ItemClass::Scroll,
        ItemClass::Spellbook,
        ItemClass::Potion,
        ItemClass::Ring,
        ItemClass::Wand,
        ItemClass::Tool,
        ItemClass::Gem,
        ItemClass::Rock,
    ];
    let mut menu = Vec::new();
    for class in order {
        let of_class: Vec<&String> = rows.iter().filter(|r| r.0 == class).map(|r| &r.1).collect();
        if !of_class.is_empty() {
            menu.push(nethacked_i18n::Messages::class_name(class, Locale::En).to_string());
            menu.extend(of_class.into_iter().cloned());
        }
    }
    menu
}

#[test]
fn names_pack_replays_the_trace() {
    let t = oracle::load("names-pack");
    let menus: Vec<String> = t
        .events
        .iter()
        .filter_map(|e| match e {
            TraceEvent::Menu(m) => Some(m.trim().to_string()),
            _ => None,
        })
        .collect();
    // the `i` menu, then C's `^I` menu: two lines of its own title, then the
    // pack again with every object known
    let at = menus
        .iter()
        .position(|m| m.starts_with("Debug Identify"))
        .unwrap();
    let seen = &menus[..at];
    let title = &menus[at..at + 2];
    let identified = &menus[at + 2..];
    assert!(
        title[1].starts_with("select any or all of them"),
        "{title:?}"
    );

    let mut sim = world();
    for (kind, _, _, _, look) in PACK {
        if let Some(look) = look {
            sim.set_oc_name_known(*kind, false);
            // a bag's look is every bag's
            if sim.oc_descr(*kind) != Some(look) {
                set_look(&mut sim, *kind, look);
            }
        }
    }
    let name_of = |pm: &str| Some(CorpseSpecies::Vanilla(pm.into()));
    let (mut now, mut all) = (Vec::new(), Vec::new());
    for (kind, quan, spe, buc, _) in PACK {
        let id = unknown_object(&mut sim, *kind);
        let item = &mut sim.arena.items[id];
        (item.quantity, item.enchantment, item.buc) = (*quan, *spe, *buc);
        item.erosion = u8::from(*kind == K::DWARVISH_IRON_HELM);
        // the lamp is lit through its state, as the hero's own is
        item.obj.lamplit = *kind == K::OIL_LAMP;
        match *kind {
            K::WAX_CANDLE => item.obj.age = 400, // not used yet
            K::CORPSE => item.corpse_species = name_of("KOBOLD"),
            K::FIGURINE => item.obj.corpsenm = name_of("JACKAL"),
            K::STATUE => item.obj.corpsenm = name_of("GNOME"),
            _ => {}
        }
        let class = item.class;
        let mut view = sim.obj_view(id);
        now.push((class, objnam::doname(&view, Locale::En)));
        view.override_id = true;
        all.push((class, objnam::doname(&view, Locale::En)));
    }
    assert_eq!(menu_of(&now), seen);
    assert_eq!(menu_of(&all), identified);
}

#[test]
fn doname_observes_as_c() {
    let mut sim = world();
    let wand = unknown(&mut sim, K::WAN_STRIKING);
    let look = sim.oc_descr(K::WAN_STRIKING).unwrap();
    let an = nethacked_i18n::an(look);
    assert_eq!(sim.doname_observe(wand), format!("{an} wand"));
    let o = &sim.arena.items[wand].obj;
    assert!(!o.known && !o.bknown, "a look tells no more");
}

#[test]
fn garment_names_read_the_look() {
    // C: gloves_simple_name, boots_simple_name, shield_simple_name and
    // cloak_simple_name, seen through "called" (objnam.c:733).
    let mut sim = world();
    set_look(&mut sim, K::GAUNTLETS_OF_POWER, "riding gloves");
    let mut called = |kind: K| {
        let id = unknown(&mut sim, kind);
        sim.set_oc_uname(kind, Some("foo".into()));
        sim.xname_observe(id)
    };
    assert_eq!(called(K::GAUNTLETS_OF_POWER), "pair of gloves called foo");
    assert_eq!(called(K::LOW_BOOTS), "pair of shoes called foo");
    assert_eq!(called(K::KICKING_BOOTS), "pair of boots called foo");
    assert_eq!(called(K::ALCHEMY_SMOCK), "apron called foo");
    assert_eq!(called(K::SHIELD_OF_REFLECTION), "silver shield called foo");
    assert_eq!(called(K::HELM_OF_BRILLIANCE), "helm called foo");
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

#[test]
fn wield_and_throw_lines_show_the_look() {
    // Review Focus 1: no line tells the true name of what is not known.
    let mut sim = world();
    sim.set_locale(Locale::En);
    let pid = sim.player_id;
    sim.arena.actors.retain(|id, _| id == pid);
    sim.setworn(None, nethacked_sim::ALL_WORN);
    let ring = unknown(&mut sim, K::RIN_FREE_ACTION);
    let wand = unknown(&mut sim, K::WAN_DIGGING);
    set_look(&mut sim, K::RIN_FREE_ACTION, "ruby");
    set_look(&mut sim, K::WAN_DIGGING, "maple");
    let index = |sim: &SimulationWorld, id| {
        let carried = sim.arena.items_carried_by(pid);
        carried.iter().position(|c| *c == id).unwrap()
    };
    let i = index(&sim, ring);
    let said = lines(&sim.step_player_action(ActionAst::Wield(i)));
    let line = said.iter().find(|l| l.contains("ruby")).unwrap();
    assert!(line.ends_with(" - a ruby ring (wielded)."), "{line}");
    let up = |item| ActionAst::Throw {
        item,
        count: None,
        shotlimit: None,
        dir: Some(Direction::Up),
    };
    // rn2(5) = 1: it hits the ceiling
    sim.attach_raw(vec![81; 4096]);
    let i = index(&sim, wand);
    let said = lines(&sim.step_player_action(up(i)));
    sim.attach_raw(Vec::new());
    assert_eq!(
        said[0],
        "A maple wand hits the ceiling, then falls back on top of your head."
    );
    assert!(said.iter().all(|l| !l.contains("digging")), "{said:?}");
    assert!(!sim.owornmask(wand).intersects(WornMask::W_WEP));
}

// not modelled: the Priest role (M7): the Cleric's bknown of objnam.c:629 has
// only its i18n test.

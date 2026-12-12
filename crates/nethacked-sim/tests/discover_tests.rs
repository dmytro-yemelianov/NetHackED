//! M4 I2: discoveries (C o_init.c), the starting knowledge (u_init.c,
//! spell.c) against the startup traces, identification (invent.c) and the
//! disclosure of the pack (end.c).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{CharacterConfig, ItemKindId as K, ObjIdx, RaceId, RoleId};
use nethacked_sim::obj_classes::ObjClasses;
use nethacked_sim::oracle::{self, probe_field, Draw, Trace, TraceEvent};
use nethacked_sim::{Attr, Buc, EndHow, GameEvent, SimulationWorld, ALL_WORN};
use nethacked_types::{ItemClass, Locale};

/// `MAXOCLASSES`: C's generic objects have no [`ObjIdx`].
const GENERIC: u16 = 18;

fn hero(role: RoleId, race: RaceId, seed: u64) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        race,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(seed, config);
    w.set_locale(Locale::En);
    w
}

/// A hero who carries nothing, in a world where nothing is discovered yet.
fn newborn(role: RoleId, race: RaceId) -> SimulationWorld {
    let mut w = hero(role, race, 5);
    w.setworn(None, ALL_WORN);
    // not destroyed: a freed slot would reorder the pack
    for id in w.arena.items_carried_by(w.player_id) {
        w.arena.items[id].location = ItemLocation::Limbo;
    }
    w.objects = ObjClasses::new(&w.ruleset);
    w.init_objects();
    w
}

fn carry(w: &mut SimulationWorld, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let item = w.ruleset.create_item_record_by_id(kind, at, Buc::Uncursed);
    w.arena.spawn_item(item.unwrap())
}

/// An object of which the hero knows nothing (C `unknow_object`).
fn carry_unknown(w: &mut SimulationWorld, kind: K) -> ItemId {
    let id = carry(w, kind);
    let o = &mut w.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
    (o.rknown, o.cknown, o.lknown) = (false, false, false);
    id
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// The wisdom draw of a credited discovery.
fn wisdom_draw(result: i64) -> Draw {
    Draw {
        func: "rn2".into(),
        args: vec![19],
        result,
        site: "exercise attrib.c:506".into(),
    }
}

/// The trace's hero after `u_init_skills_discoveries`: its shuffle, then its
/// kit from the `probe pack` lines, known as C's knowledge calls know it.
fn trace_start(t: &Trace, role: RoleId) -> SimulationWorld {
    let mut w = newborn(role, RaceId::Human);
    w.objects = ObjClasses::new(&w.ruleset);
    let shuffle = oracle::draws(t).into_iter();
    let shuffle = shuffle.take_while(|d| d.site.contains(" o_init.c:"));
    w.attach_tape(shuffle.collect());
    w.init_objects();
    for p in oracle::probes(t).iter().filter(|p| p.starts_with("pack ")) {
        let otyp: u16 = probe_field(p, "otyp").unwrap().parse().unwrap();
        let id = carry(&mut w, ObjIdx(otyp - GENERIC).kind().unwrap());
        assert_eq!(probe_field(p, "known"), Some("1"));
        assert!(w.arena.items[id].obj.known);
    }
    // C: u_init_role, u_init_race, ini_inv_use_obj of the pack, skill_init
    w.knows_role(role);
    w.knows_race();
    for id in w.arena.items_carried_by(w.player_id) {
        w.discover_kit_object(id);
    }
    w.skill_based_spellbook_id();
    assert_eq!(w.tape_left(), 0);
    w
}

/// The `name` of every type in the trace's probe lines, by object index.
fn assert_types_are_the_traces(w: &SimulationWorld, t: &Trace) -> Vec<String> {
    let mut names = Vec::new();
    for p in oracle::probes(t) {
        let Some(rest) = p.strip_prefix("type ") else {
            continue;
        };
        let otyp: u16 = rest.split(' ').next().unwrap().parse().unwrap();
        let Some(idx) = otyp.checked_sub(GENERIC).map(ObjIdx) else {
            continue;
        };
        let flag = |on: bool| if on { "1" } else { "0" };
        let field = |k: &str| probe_field(&p, k).unwrap();
        assert_eq!(flag(w.oc_name_known_at(idx)), field("name_known"), "{p}");
        assert_eq!(flag(w.oc_encountered_at(idx)), field("encountered"), "{p}");
        names.push(field("name").to_string());
    }
    assert_eq!(names.len(), ObjIdx::COUNT);
    names
}

/// The `\` menu of the trace, without its title: a class heading, or a type as
/// (not encountered, line).
fn assert_disco_is_the_traces(w: &SimulationWorld, t: &Trace, names: &[String]) {
    let class = |heading: &str| match heading {
        "Weapons" => ItemClass::Weapon,
        "Armor" => ItemClass::Armor,
        "Scrolls" => ItemClass::Scroll,
        "Spellbooks" => ItemClass::Spellbook,
        "Potions" => ItemClass::Potion,
        "Rings" => ItemClass::Ring,
        "Wands" => ItemClass::Wand,
        h => panic!("heading {h}"),
    };
    let win = t.events.iter().filter_map(|e| match e {
        TraceEvent::Win(l) => Some(l.as_str()),
        _ => None,
    });
    let mut listed: Vec<(ItemClass, Vec<&str>)> = Vec::new();
    for l in win.skip(2) {
        match listed.last_mut() {
            Some((_, types)) if l.starts_with("* ") || l.starts_with("  ") => types.push(l),
            _ => listed.push((class(l), Vec::new())),
        }
    }
    assert!(!listed.is_empty());
    for (class, types) in listed {
        let mine: Vec<ObjIdx> = w.disco(class).to_vec();
        let mine: Vec<_> = mine
            .into_iter()
            .filter(|i| w.interesting_to_discover(*i))
            .collect();
        assert_eq!(mine.len(), types.len(), "{class:?}");
        for (idx, line) in mine.into_iter().zip(types) {
            assert_eq!(w.oc_encountered_at(idx), line.starts_with("  "), "{line}");
            let look = format!("({})", w.oc_descr_at(idx).unwrap());
            assert!(line.ends_with(&look), "{line} is not {look}");
            let name = &names[idx.index()];
            assert!(line.contains(name.as_str()), "{line} is not {name}");
        }
    }
}

#[test]
fn valkyrie_start_knowledge() {
    let t = oracle::load("startup-valkyrie-01");
    let w = trace_start(&t, RoleId::Valkyrie);
    let names = assert_types_are_the_traces(&w, &t);
    assert_disco_is_the_traces(&w, &t, &names);
}

#[test]
fn wizard_start_knowledge() {
    let t = oracle::load("startup-wizard-01");
    let w = trace_start(&t, RoleId::Wizard);
    let names = assert_types_are_the_traces(&w, &t);
    assert_disco_is_the_traces(&w, &t, &names);
}

#[test]
fn a_new_game_starts_with_this_knowledge() {
    // The engine's own start, whatever the seed: a Valkyrie without the oil
    // lamp knows what the trace's knows.
    let t = oracle::load("startup-valkyrie-01");
    let w = (1..)
        .map(|seed| hero(RoleId::Valkyrie, RaceId::Human, seed))
        .find(|w| !w.oc_encountered(K::OIL_LAMP) && !w.oc_name_known(K::POT_OIL))
        .unwrap();
    assert_types_are_the_traces(&w, &t);
    // with the lamp, the potion of oil is known too (u_init.c:1260)
    let lamp = (1..)
        .map(|seed| hero(RoleId::Valkyrie, RaceId::Human, seed))
        .find(|w| w.oc_encountered(K::OIL_LAMP))
        .unwrap();
    assert!(lamp.oc_name_known(K::POT_OIL) && lamp.oc_encountered(K::POT_OIL));
}

#[test]
fn roles_and_races_know_their_own() {
    let knows = |role, race, kind| {
        let w = hero(role, race, 5);
        (w.oc_name_known(kind), w.oc_encountered(kind))
    };
    let (human, known) = (RaceId::Human, (true, false));
    // u_init.c knows_class: polearms are the Knight's, daggers the Rogue's
    assert_eq!(knows(RoleId::Knight, human, K::GUISARME), known);
    assert!(!knows(RoleId::Barbarian, human, K::GUISARME).0);
    assert_eq!(knows(RoleId::Barbarian, human, K::SHURIKEN), known);
    assert_eq!(knows(RoleId::Rogue, human, K::ELVEN_DAGGER), known);
    assert!(!knows(RoleId::Rogue, human, K::ELVEN_SPEAR).0);
    // the exclusions and the magic types
    assert!(!knows(RoleId::Barbarian, human, K::SMALL_SHIELD).0);
    assert!(!knows(RoleId::Barbarian, human, K::CORNUTHAUM).0);
    assert!(!knows(RoleId::Barbarian, human, K::SPEED_BOOTS).0);
    assert_eq!(knows(RoleId::Monk, human, K::SHURIKEN), known);
    assert!(!knows(RoleId::Monk, human, K::ELVEN_SPEAR).0);
    // the kit has a sack and a touchstone, so they are encountered too
    assert_eq!(knows(RoleId::Archaeologist, human, K::SACK), (true, true));
    assert_eq!(knows(RoleId::Healer, human, K::POT_FULL_HEALING), known);
    assert!(!knows(RoleId::Tourist, human, K::ELVEN_SPEAR).0);
    let wizard = RoleId::Wizard;
    assert_eq!(knows(wizard, RaceId::Elf, K::ELVEN_CLOAK), known);
    assert!(!knows(wizard, RaceId::Orc, K::ELVEN_CLOAK).0);
    assert_eq!(knows(wizard, RaceId::Orc, K::URUK_HAI_SHIELD), known);
    assert_eq!(
        knows(RoleId::Archaeologist, RaceId::Dwarf, K::DWARVISH_CLOAK),
        known
    );
}

#[test]
fn makeknown_exercises_wisdom_once() {
    let mut w = newborn(RoleId::Valkyrie, RaceId::Human);
    let wis = Attr::Wis.index();
    w.progress.attr_exercise[wis] = 0;
    // attrib.c:506: rn2(19) > ACURR(A_WIS)
    w.attach_tape(vec![wisdom_draw(18)]);
    w.makeknown(K::RIN_WARNING);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.progress.attr_exercise[wis], 1);
    assert!(w.oc_name_known(K::RIN_WARNING) && w.oc_encountered(K::RIN_WARNING));
    // C has no draw left: another one panics
    w.makeknown(K::RIN_WARNING);
    let ring = K::RIN_WARNING.obj_index();
    assert_eq!(w.disco(ItemClass::Ring), [ring]);
    // no credit, no draw (o_init.c:483)
    w.discover_object(K::RIN_LEVITATION, true, true, false);
    let second = K::RIN_LEVITATION.obj_index();
    assert_eq!(w.disco(ItemClass::Ring), [ring, second]);
}

#[test]
fn observe_marks_encountered_not_known() {
    let mut w = newborn(RoleId::Valkyrie, RaceId::Human);
    let id = carry_unknown(&mut w, K::POT_SLEEPING);
    w.attach_tape(Vec::new());
    w.hero.afflictions.transient.hallucinating = 50;
    w.observe_object(id);
    assert!(!w.arena.items[id].obj.dknown, "o_init.c:447 Hallucination");
    assert!(!w.oc_encountered(K::POT_SLEEPING));
    w.hero.afflictions.transient.hallucinating = 0;
    w.observe_object(id);
    assert!(w.arena.items[id].obj.dknown);
    assert!(w.oc_encountered(K::POT_SLEEPING) && !w.oc_name_known(K::POT_SLEEPING));
    let idx = K::POT_SLEEPING.obj_index();
    assert_eq!(w.disco(ItemClass::Potion), [idx]);
    assert!(w.interesting_to_discover(idx));
    // seen later as known: still listed once
    w.discover_object(K::POT_SLEEPING, true, true, false);
    assert_eq!(w.disco(ItemClass::Potion), [idx]);
}

#[test]
fn undiscover_forgets_only_a_called_type() {
    let mut w = newborn(RoleId::Valkyrie, RaceId::Human);
    let (a, b) = (K::POT_SLEEPING.obj_index(), K::POT_BLINDNESS.obj_index());
    w.set_oc_uname_at(a, Some("fizz".into()));
    w.set_disco(ItemClass::Potion, vec![a, b]);
    assert!(w.interesting_to_discover(a) && !w.interesting_to_discover(b));
    w.set_oc_uname_at(a, None);
    w.undiscover_object(a);
    assert_eq!(w.disco(ItemClass::Potion), [b]);
    w.discover_object(K::POT_BLINDNESS, false, true, false);
    w.undiscover_object(b);
    assert_eq!(w.disco(ItemClass::Potion), [b], "encountered: it stays");
    // a type without another look is never interesting (o_init.c:539)
    w.discover_object(K::DAGGER, true, true, false);
    assert!(!w.interesting_to_discover(K::DAGGER.obj_index()));
}

#[test]
fn the_fourth_bit_matters_only_where_things_erode() {
    // C not_fully_identified: rknown for damageable weapons and armor.
    let mut w = newborn(RoleId::Valkyrie, RaceId::Human);
    w.discover_all();
    let kinds = [
        (K::DAGGER, true),
        (K::ELVEN_MITHRIL_COAT, false),
        (K::CRYSTAL_PLATE_MAIL, true),
        (K::POT_WATER, false),
        (K::GOLD_PIECE, false),
    ];
    for (kind, matters) in kinds {
        let id = carry(&mut w, kind);
        assert!(!w.not_fully_identified(id), "{kind:?}");
        w.arena.items[id].obj.rknown = false;
        assert_eq!(w.not_fully_identified(id), matters, "{kind:?}");
    }
    // a box: its contents and its lock; a bag has no lock
    for (kind, c, l) in [(K::CHEST, true, true), (K::SACK, true, false)] {
        let id = carry(&mut w, kind);
        w.arena.items[id].obj.cknown = false;
        assert_eq!(w.not_fully_identified(id), c);
        w.arena.items[id].obj.cknown = true;
        w.arena.items[id].obj.lknown = false;
        assert_eq!(w.not_fully_identified(id), l);
    }
}

#[test]
fn identify_pack_all() {
    let mut w = newborn(RoleId::Valkyrie, RaceId::Human);
    let seen = carry(&mut w, K::DAGGER);
    let sack = carry_unknown(&mut w, K::SACK);
    let ring = carry_unknown(&mut w, K::RIN_WARNING);
    assert_eq!(w.count_unidentified(), 2);
    let mut ev = Vec::new();
    // fewer than there are: she is asked which, and nothing is identified yet
    w.identify_pack(1, false, &mut ev);
    assert!(ev.is_empty() && w.count_unidentified() == 2);
    assert_eq!(w.pending_question().unwrap().rows.len(), 2);
    w.pending = None;
    w.identify_pack(0, false, &mut ev);
    let got = lines(&ev);
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got[0].starts_with("b - "), "{got:?}");
    assert!(got[1].starts_with("c - "), "{got:?}");
    assert_eq!(w.count_unidentified(), 0);
    for id in [seen, sack, ring] {
        let o = &w.arena.items[id].obj;
        assert!(o.known && o.dknown && o.bknown && o.rknown);
    }
    assert!(w.oc_name_known(K::SACK) && w.oc_name_known(K::RIN_WARNING));
    let o = &w.arena.items[sack].obj;
    assert!(o.cknown && o.lknown);
    // invent.c:2719
    for (learning, rest) in [(false, "all"), (true, "the rest")] {
        let mut ev = Vec::new();
        w.identify_pack(3, learning, &mut ev);
        let want = format!("You have already identified {rest} of your possessions.");
        assert_eq!(lines(&ev), [want]);
    }
}

#[test]
fn end_of_game_identifies_the_pack() {
    let mut w = newborn(RoleId::Valkyrie, RaceId::Human);
    let potion = carry_unknown(&mut w, K::POT_SLEEPING);
    let sack = carry_unknown(&mut w, K::SACK);
    let inside = [K::BELL_OF_OPENING, K::RIN_WARNING].map(|kind| {
        let id = carry_unknown(&mut w, kind);
        w.arena.items[id].location = ItemLocation::InContainer(sack);
        id
    });
    w.attach_tape(Vec::new()); // the dead learn nothing: no draw
    let mut alive = w.clone();
    alive.identify_at_end(EndHow::Panicked);
    assert!(!alive.oc_name_known(K::POT_SLEEPING));
    w.identify_at_end(EndHow::Died);
    for id in [potion, sack] {
        let o = &w.arena.items[id].obj;
        assert!(o.known && o.dknown && o.bknown && o.rknown);
    }
    let o = &w.arena.items[sack].obj;
    assert!(o.cknown && o.lknown);
    assert!(!w.arena.items[potion].obj.cknown);
    let idx = K::POT_SLEEPING.obj_index();
    assert_eq!(w.disco(ItemClass::Potion), [idx]);
    assert!(w.oc_name_known(K::SACK) && !w.oc_name_known(K::BELL_OF_OPENING));
    // artifact_score looks into containers, but only for the unique items
    w.identify_at_end(EndHow::Ascended);
    assert!(w.arena.items[inside[0]].obj.known && w.oc_name_known(K::BELL_OF_OPENING));
    assert!(!w.arena.items[inside[1]].obj.known && !w.oc_name_known(K::RIN_WARNING));
}

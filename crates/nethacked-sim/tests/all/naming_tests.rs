//! M4 D2: calling types and naming objects (C `do_name.c`, `o_init.c`
//! `rename_disco`, `do.c` `trycall`), against the trace `naming`.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, ObjIdx, RoleId};
use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::question::{CallQuestion, PendingQuestion};
use nethacked_sim::{ActionAst, Buc, Coord, DiscoLine, InvRow, InvView, SimulationWorld, Tile};
use nethacked_types::{Locale, RingHand};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index, new_object};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// Gives the type of `kind` the look `look`, which another type had.
fn show(w: &mut SimulationWorld, kind: K, look: &str) {
    let had = ObjIdx::all().find(|i| w.oc_descr_at(*i) == Some(look));
    let had = had.unwrap_or_else(|| panic!("no type looks {look}"));
    let (a, b) = (w.oc_descr_idx(kind), w.oc_descr_idx_at(had));
    w.set_oc_descr_idx(kind, b);
    w.set_oc_descr_idx_at(had, a);
}

fn carry(w: &mut SimulationWorld, kind: K) -> ItemId {
    carry_spe(w, kind, Buc::Uncursed, 0)
}

fn call(w: &mut SimulationWorld, id: ItemId, name: &str) -> Vec<String> {
    let item = index(w, id);
    let name = name.into();
    act(w, ActionAst::CallType { item, name })
}

fn name(w: &mut SimulationWorld, id: ItemId, name: &str) -> Vec<String> {
    let item = index(w, id);
    let name = name.into();
    act(w, ActionAst::NameItem { item, name })
}

fn call_floor(w: &mut SimulationWorld, at: Option<Coord>, name: &str) -> Vec<String> {
    let name = name.into();
    act(w, ActionAst::CallFloor { name, at })
}

fn rename(w: &mut SimulationWorld, kind: K, name: &str) -> Vec<String> {
    let number = u16::try_from(w.disco_number(kind.obj_index())).unwrap();
    act(
        w,
        ActionAst::RenameDiscovery {
            number,
            name: name.into(),
        },
    )
}

fn answer(w: &mut SimulationWorld, reply: Reply) -> Vec<String> {
    act(w, ActionAst::Answer(reply))
}

fn quaff(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Quaff(Some(item)))
}

fn read(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Read(item))
}

fn texts(lines: &[DiscoLine]) -> Vec<String> {
    lines.iter().map(|l| l.text().to_string()).collect()
}

/// The turn, the hero's energy and the state of the game's draws.
fn clock(w: &SimulationWorld) -> (u64, u32, String) {
    let rng = serde_json::to_string(&w.rng).unwrap();
    (w.scheduler.turn, w.scheduler.hero_energy, rng)
}

/// The questions of getpos, which the client asks.
const GETPOS: &str = "A1: the prompt of C's getpos";
/// The tip of C's `getpos` (`handle_tip`) and what its `auto_describe` says of
/// a square that shows no object. No card has them; the latter is call cluster
/// U-67.
const NO_CARD: &str = "no card yet: getpos's tip and its auto_describe";

/// The lines of `naming` this replay does not compare: the line, how often C
/// has it, and the card that takes it off the list. The replay compares every
/// other line, in C's order, and refuses an entry that the engine says.
const NOT_COMPARED: [(&str, usize, &str); 19] = [
    // the letters of C's filters and the menu of `C` are the agent's (A1): its
    // test `naming_commands` replays them from the same trace
    ("ask What do you want to name?", 14, "A1: docallcmd"),
    ("menu a monster", 14, "M7: do_mgivenname"),
    ("menu a particular object in inventory", 14, "A1: docallcmd"),
    (
        "menu the type of an object in inventory",
        14,
        "A1: docallcmd",
    ),
    (
        "menu the type of an object upon the floor",
        14,
        "A1: docallcmd",
    ),
    (
        "menu the type of an object on discoveries list",
        14,
        "A1: docallcmd",
    ),
    (
        "menu record an annotation for the current level",
        14,
        "A1: docallcmd",
    ),
    (
        "ask What do you want to call? [acef or ?*]",
        5,
        "A1: call_ok",
    ),
    (
        "ask What do you want to name? [abdef or ?*]",
        4,
        "A1: name_ok",
    ),
    // getpos itself: its tip, its prompt and a square without an object
    (
        "menu Tip: Farlooking or selecting a map location",
        1,
        NO_CARD,
    ),
    ("menu ", 2, NO_CARD),
    (
        "menu You are now in a \"farlook\" mode - the movement keys move the cursor,",
        1,
        NO_CARD,
    ),
    (
        "menu not your character.  Game time does not advance.  This mode is used",
        1,
        NO_CARD,
    ),
    (
        "menu to look around the map, or to select a location on it.",
        1,
        NO_CARD,
    ),
    (
        "menu When in this mode, you can press ESC to return to normal game mode,",
        1,
        NO_CARD,
    ),
    ("menu and pressing ? will show the key help.", 1, NO_CARD),
    ("msg (For instructions type a '?')", 4, GETPOS),
    (
        "msg Move cursor to object on map (or '.' for one under you):",
        1,
        GETPOS,
    ),
    ("msg floor of a room", 4, NO_CARD),
];

/// Every line of the trace with its kind, but for those [`NOT_COMPARED`].
fn compared(t: &Trace) -> Vec<String> {
    let line = |e: &TraceEvent| match e {
        TraceEvent::Msg(l) => Some(format!("msg {l}")),
        TraceEvent::Ask(l) => Some(format!("ask {l}")),
        TraceEvent::Menu(l) => Some(format!("menu {l}")),
        TraceEvent::Win(l) => Some(format!("win {l}")),
        TraceEvent::Cmd(_) => None,
        other => panic!("the trace has no draws and no steps: {other:?}"),
    };
    let mut lines: Vec<String> = t.events.iter().filter_map(line).collect();
    for (line, times, card) in NOT_COMPARED {
        let before = lines.len();
        lines.retain(|l| l != line);
        assert_eq!(before - lines.len(), times, "{line} ({card})");
    }
    lines
}

/// The hero of the trace `naming`: what a human Valkyrie knows, and the pack
/// and the floor of its setup.
struct Stage {
    w: SimulationWorld,
    /// Letters a to f.
    pack: [ItemId; 6],
    here: Coord,
}

fn stage() -> Stage {
    let mut w = hero();
    w.knows_role(RoleId::Valkyrie);
    w.knows_race();
    w.makeknown(K::SMALL_SHIELD);
    for (kind, look) in [
        (K::POT_BOOZE, "brown"),
        (K::POT_HEALING, "orange"),
        (K::RIN_PROTECTION, "silver"),
        (K::WAN_SLEEP, "ebony"),
        (K::LEATHER_GLOVES, "riding gloves"),
        (K::HELMET, "visored helmet"),
        (K::LOW_BOOTS, "walking shoes"),
    ] {
        if w.oc_descr(kind) != Some(look) {
            show(&mut w, kind, look);
        }
    }
    let pack = [
        K::POT_BOOZE,
        K::DAGGER,
        K::SPE_NOVEL,
        K::FAKE_AMULET_OF_YENDOR,
        K::RIN_PROTECTION,
        K::POT_HEALING,
    ]
    .map(|kind| carry(&mut w, kind));
    w.arena.items[pack[0]].quantity = 3;
    w.arena.items[pack[2]].obj.oname = Some("Thud!".into());
    w.player_gold = 7;
    for id in pack {
        w.observe_object(id); // `i` shows the pack to her
    }
    let here = w.hero_coord();
    for x in 1..=5 {
        w.level.set_tile(east(here, x), Tile::Room);
    }
    let darts = lay(&mut w, K::DART, here);
    w.arena.items[darts].quantity = 2;
    lay(&mut w, K::WAN_SLEEP, east(here, 1));
    lay(&mut w, K::RIN_ADORNMENT, east(here, 5));
    Stage { w, pack, here }
}

fn east(c: Coord, steps: usize) -> Coord {
    Coord::new_unchecked(c.x + steps, c.y)
}

/// An object on the floor, seen from where the hero stands.
fn lay(w: &mut SimulationWorld, kind: K, at: Coord) -> ItemId {
    let id = new_object(w, kind, ItemLocation::Floor(at), Buc::Uncursed, 0);
    w.arena.items[id].obj.dknown = false;
    w.update_memory();
    id
}

/// C's lines of the trace as the engine says them.
#[derive(Default)]
struct Said(Vec<String>);

impl Said {
    fn add(&mut self, kind: &str, lines: impl IntoIterator<Item = String>) {
        let lines = lines.into_iter().map(|l| format!("{kind} {l}"));
        self.0.extend(lines);
    }

    /// `i`.
    fn pack(&mut self, w: &SimulationWorld) {
        let InvView::Menu(rows) = w.display_pickinv(None, None) else {
            panic!("six objects are a menu");
        };
        let text = |row: InvRow| match row {
            InvRow::Heading(text) | InvRow::Item { text, .. } => text,
        };
        self.add("menu", rows.into_iter().map(text));
    }

    /// `C o`: the question, if C asks it, and what the answer gets.
    fn call(&mut self, w: &mut SimulationWorld, id: ItemId, line: &str) {
        self.add("ask", w.docall_prompt(id));
        self.add("msg", call(w, id, line));
    }

    /// `C i`.
    fn name(&mut self, w: &mut SimulationWorld, id: ItemId, line: &str) {
        self.add("ask", w.do_oname_prompt(id).ok());
        self.add("msg", name(w, id, line));
    }

    /// `C f`, the cursor on each of `looks` and the choice of `at`.
    fn floor(&mut self, w: &mut SimulationWorld, looks: &[Coord], at: Option<Coord>, line: &str) {
        for c in looks {
            self.add("msg", w.look_at_object(*c));
        }
        self.add("ask", w.namefloorobj_prompt(at));
        self.add("msg", call_floor(w, at, line));
    }
}

/// The whole trace: the pack, every question, refusal and look of `C`, the
/// menu of the discoveries and the list after it.
#[test]
fn the_trace_naming_is_replayed() {
    let expected = compared(&oracle::load("naming"));
    let Stage { mut w, pack, here } = stage();
    let [potion, dagger, novel, amulet, _, healing] = pack;
    let before = clock(&w);
    let mut said = Said::default();
    let long = "abcdefghijklmnopqrstuvwxyz0123456789".repeat(2);

    said.pack(&w);
    said.call(&mut w, potion, "  the \"red\"   juice  ");
    said.call(&mut w, potion, &long);
    said.call(&mut w, dagger, "");
    said.call(&mut w, novel, "tale");
    said.call(&mut w, amulet, "");
    said.name(&mut w, potion, "three   friends");
    said.name(&mut w, dagger, "Bob's \"knife\"");
    said.name(&mut w, novel, "");
    said.name(&mut w, healing, "Wine");
    said.pack(&w);

    said.floor(&mut w, &[], None, "x");
    let [wand, floor, ring] = [1, 2, 5].map(|steps| east(here, steps));
    said.floor(&mut w, &[wand], Some(wand), "napper");
    said.floor(&mut w, &[ring], Some(ring), "x");
    said.floor(&mut w, &[wand, floor], Some(floor), "x");

    said.add("menu", texts(&w.callable_discoveries()));
    let title = Messages::pick_a_type_to_name(Locale::En);
    said.add("ask", [title.to_string()]);
    let helm = K::ELVEN_LEATHER_HELM;
    said.add("ask", w.rename_disco_prompt(helm.obj_index()));
    said.add("msg", rename(&mut w, helm, "fizz"));
    said.add("win", texts(&w.dodiscovered()));

    let Said(said) = said;
    for (line, _, card) in NOT_COMPARED {
        assert!(!said.iter().any(|l| l == line), "compare {line:?}: {card}");
    }
    assert_eq!(said, expected);
    assert_eq!(clock(&w), before, "no time and no draw");
}

#[test]
fn a_called_type_shows_its_name_everywhere() {
    let mut w = hero();
    show(&mut w, K::POT_BOOZE, "ruby");
    let potion = carry(&mut w, K::POT_BOOZE);
    call(&mut w, potion, "juice");
    assert_eq!(w.doname_observe(potion), "a potion called juice");
    let here = w.hero_coord();
    let floor = new_object(
        &mut w,
        K::POT_BOOZE,
        ItemLocation::Floor(here),
        Buc::Uncursed,
        0,
    );
    assert_eq!(w.doname_observe(floor), "a potion called juice");
    let list = texts(&w.dodiscovered());
    assert!(
        list.contains(&"  potion called juice (ruby)".to_string()),
        "{list:?}"
    );
    w.set_locale(Locale::Uk);
    assert!(w.doname_observe(potion).contains("juice"));
}

#[test]
fn an_empty_name_clears_it() {
    let mut w = hero();
    let ring = carry(&mut w, K::RIN_HUNGER);
    call(&mut w, ring, "Alpha");
    assert_eq!(w.oc_uname(K::RIN_HUNGER), Some("Alpha"));
    for blank in ["", "  \t "] {
        call(&mut w, ring, "Alpha");
        assert!(call(&mut w, ring, blank).is_empty());
        assert_eq!(w.oc_uname(K::RIN_HUNGER), None);
    }
    // she has seen one: the type stays on the list
    assert!(w.oc_encountered(K::RIN_HUNGER));

    name(&mut w, ring, "mine");
    assert_eq!(w.arena.items[ring].obj.oname.as_deref(), Some("mine"));
    assert!(name(&mut w, ring, " ").is_empty());
    assert_eq!(w.arena.items[ring].obj.oname, None);
}

#[test]
fn a_known_type_cannot_be_called() {
    // C: a type without a look is always known and takes no name
    let mut w = hero();
    let dagger = carry(&mut w, K::DAGGER);
    assert_eq!(w.docall_prompt(dagger), None);
    assert_eq!(
        call(&mut w, dagger, "x"),
        ["That is a silly thing to call."]
    );
    assert_eq!(w.oc_uname(K::DAGGER), None);
    // and so is one with a look of its own that is a weapon
    let elven = carry(&mut w, K::ELVEN_DAGGER);
    assert_eq!(call(&mut w, elven, "x"), ["That is a silly thing to call."]);
    // but one with a look that she has identified can be called (do_name.c
    // objtyp_is_callable reads no oc_name_known)
    let ring = carry(&mut w, K::RIN_HUNGER);
    w.makeknown(K::RIN_HUNGER);
    let asks = w.docall_prompt(ring);
    assert_eq!(asks.as_deref(), Some("Call a ring of hunger:"));
    // gold
    let gold = carry(&mut w, K::GOLD_PIECE);
    assert_eq!(call(&mut w, gold, "x"), ["You cannot call gold."]);
    assert_eq!(name(&mut w, gold, "x"), ["You cannot name gold."]);
}

#[test]
fn yendor_cannot_be_called() {
    let mut w = hero();
    let line = ["The Amulet doesn't like being called names."];
    let real = carry(&mut w, K::AMULET_OF_YENDOR);
    let fake = carry(&mut w, K::FAKE_AMULET_OF_YENDOR);
    for amulet in [real, fake] {
        assert_eq!(w.docall_prompt(amulet), None);
        assert_eq!(call(&mut w, amulet, "x"), line);
    }
    // a known imitation is just a silly thing
    w.arena.items[fake].obj.known = true;
    assert_eq!(call(&mut w, fake, "x"), ["That is a silly thing to call."]);
    for kind in [K::AMULET_OF_YENDOR, K::FAKE_AMULET_OF_YENDOR] {
        assert!(!w.objtyp_is_callable(kind.obj_index()));
        assert_eq!(w.rename_disco_prompt(kind.obj_index()), None);
        assert_eq!(w.oc_uname(kind), None);
    }
}

#[test]
fn a_type_she_has_not_seen_is_not_called() {
    let mut w = hero();
    let ring = carry(&mut w, K::RIN_HUNGER);
    w.arena.items[ring].obj.dknown = false;
    w.hero.afflictions.transient.blinded = 10;
    assert_eq!(w.docall_prompt(ring), None);
    let line = "You would never recognize another one.";
    assert_eq!(call(&mut w, ring, "x"), [line]);
    assert_eq!(w.oc_uname(K::RIN_HUNGER), None);
    // once she sees again the command looks at it
    w.hero.afflictions.transient.blinded = 0;
    assert!(call(&mut w, ring, "x").is_empty());
    assert_eq!(w.oc_uname(K::RIN_HUNGER), Some("x"));
}

#[test]
fn a_named_stack_keeps_its_name_after_a_split() {
    let mut w = hero();
    let daggers = carry(&mut w, K::DAGGER);
    w.arena.items[daggers].quantity = 3;
    let asks = w.do_oname_prompt(daggers).unwrap();
    assert_eq!(asks, "What do you want to name these daggers?");
    name(&mut w, daggers, "Trio");
    let item = index(&w, daggers);
    act(&mut w, ActionAst::DropCount { item, count: 1 });
    let here = w.hero_coord();
    let floor = w.arena.items_at_floor(here);
    for id in [daggers, floor[0]] {
        assert_eq!(w.arena.items[id].obj.oname.as_deref(), Some("Trio"));
    }
    assert!(w.doname_observe(floor[0]).ends_with("dagger named Trio"));
}

#[test]
fn a_remembered_object_can_be_called_from_afar() {
    let mut w = hero();
    let here = w.hero_coord();
    let far = east(here, 2);
    let ring = lay(&mut w, K::RIN_HUNGER, far);
    w.observe_object(ring);
    // she goes blind: the map keeps the ring
    w.hero.afflictions.transient.blinded = 10;
    assert!(w
        .namefloorobj_prompt(Some(far))
        .unwrap()
        .starts_with("Call a"));
    assert!(call_floor(&mut w, Some(far), "Alpha").is_empty());
    assert_eq!(w.oc_uname(K::RIN_HUNGER), Some("Alpha"));
    // the map still shows the floor where another object fell unseen
    let dark = east(here, 1);
    let at = ItemLocation::Floor(dark);
    new_object(&mut w, K::WAN_SLEEP, at, Buc::Uncursed, 0);
    let none = ["There doesn't seem to be any object there."];
    assert_eq!(call_floor(&mut w, Some(dark), "x"), none);
}

/// getpos names what its cursor lands on: an object a knight's jump away is
/// then seen well enough, one three squares away is not.
#[test]
fn a_pointed_object_is_seen_from_two_squares() {
    let mut w = hero();
    let here = w.hero_coord();
    let (near, far) = (east(here, 2), east(here, 3));
    let wand = lay(&mut w, K::WAN_SLEEP, near);
    let ring = lay(&mut w, K::RIN_HUNGER, far);
    assert!(call_floor(&mut w, Some(near), "Zed").is_empty());
    assert!(w.arena.items[wand].obj.dknown);
    assert_eq!(w.oc_uname(K::WAN_SLEEP), Some("Zed"));
    let unseen = ["You don't know that ring well enough to name it."];
    assert_eq!(call_floor(&mut w, Some(far), "Al"), unseen);
    assert!(!w.arena.items[ring].obj.dknown);
}

#[test]
fn a_monster_hides_the_object_under_it() {
    let mut w = hero();
    let at = east(w.hero_coord(), 1);
    lay(&mut w, K::WAN_SLEEP, at);
    w.spawn_monster_by_name("newt", at).unwrap();
    let none = ["There doesn't seem to be any object there."];
    assert_eq!(call_floor(&mut w, Some(at), "x"), none);
}

#[test]
fn an_empty_square_says_so() {
    let mut w = hero();
    let under = ["There doesn't seem to be any object under you."];
    assert_eq!(w.namefloorobj_prompt(None), None);
    assert_eq!(call_floor(&mut w, None, "x"), under);
    let here = w.hero_coord();
    assert_eq!(call_floor(&mut w, Some(here), "x"), under);
    let there = ["There doesn't seem to be any object there."];
    let far = Some(Coord::new_unchecked(70, 15));
    assert_eq!(call_floor(&mut w, far, "x"), there);
}

#[test]
fn a_hallucinating_hero_is_called_names() {
    let mut w = hero();
    let here = w.hero_coord();
    let ring = lay(&mut w, K::RIN_HUNGER, here);
    w.arena.items[ring].quantity = 2;
    w.hero.afflictions.transient.hallucinating = 50;
    assert!(w.hallucination());
    assert_eq!(w.namefloorobj_prompt(None), None);
    let names = [
        "Valkyrie",
        "Stripling",
        "Skirmisher",
        "Fighter",
        "Man-at-arms",
        "Woman-at-arms",
        "Warrior",
        "Swashbuckler",
        "Hero",
        "Heroine",
        "Champion",
        "Lord",
        "Lady",
        "Michael Toy",
        "Kenneth Arnold",
        "Glenn Wichman",
        "Wibbly Wobbly",
    ];
    for _ in 0..20 {
        let said = call_floor(&mut w, None, "x");
        let name = said[0].strip_prefix("The rings decide to call you \"");
        let name = name.and_then(|n| n.strip_suffix(".\"")).unwrap();
        assert!(names.contains(&name), "{name}");
        w.rn2(7); // another moment
    }
    assert_eq!(w.oc_uname(K::RIN_HUNGER), None);
}

#[test]
fn a_name_with_quotes_and_cyrillic_is_kept() {
    let mut w = hero();
    let wand = carry(&mut w, K::WAN_SLEEP);
    let given = "«сон» \"Ґ\" 'x'";
    call(&mut w, wand, given);
    name(&mut w, wand, given);
    assert_eq!(w.oc_uname(K::WAN_SLEEP), Some(given));
    let shown = w.doname_observe(wand);
    assert_eq!(shown, format!("a wand called {given} named {given}"));
    let json = serde_json::to_string(&w).unwrap();
    let back: SimulationWorld = serde_json::from_str(&json).unwrap();
    assert_eq!(back.oc_uname(K::WAN_SLEEP), Some(given));
}

#[test]
fn a_long_name_is_cut_at_c_s_length() {
    let mut w = hero();
    let wand = carry(&mut w, K::WAN_SLEEP);
    let long = "ї".repeat(100);
    call(&mut w, wand, &long);
    name(&mut w, wand, &long);
    let cut = "ї".repeat(62); // PL_PSIZ - 1
    assert_eq!(w.oc_uname(K::WAN_SLEEP), Some(cut.as_str()));
    assert_eq!(w.arena.items[wand].obj.oname.as_ref(), Some(&cut));
}

#[test]
fn an_artifacts_name_is_not_given() {
    let mut w = hero();
    let sword = carry(&mut w, K::LONG_SWORD);
    for given in ["Excalibur", "the excalibur", "EXCALI-BUR"] {
        let said = name(&mut w, sword, given);
        assert_eq!(said[0], "While engraving, your hand slips.", "{given}");
        let slip = w.arena.items[sword].obj.oname.clone().unwrap();
        assert_eq!(said[1], format!("You engrave: \"{slip}\"."));
        assert_ne!(slip, given);
        assert_eq!(w.arena.items[sword].artifact_id, None);
    }
    // another object may have the name (C restrict_name)
    let dagger = carry(&mut w, K::DAGGER);
    assert!(name(&mut w, dagger, "Excalibur").is_empty());
    assert_eq!(w.xname(dagger), "dagger named Excalibur");
    // an artifact keeps its name
    w.arena.items[sword].artifact_id = Some("ART_EXCALIBUR".into());
    w.arena.items[sword].obj.oname = Some("Excalibur".into());
    let said = name(&mut w, sword, "Rex");
    assert_eq!(said, ["Excalibur resists the attempt."]);
}

#[test]
fn the_discoveries_without_a_name_say_so() {
    let mut w = hero();
    let nothing = "You haven't discovered anything yet...";
    assert_eq!(rename(&mut w, K::RIN_HUNGER, "x"), [nothing]);
    // a known weapon is a discovery, and takes no name
    w.makeknown(K::ELVEN_DAGGER);
    let none = "None of your discoveries can be assigned names...";
    assert_eq!(rename(&mut w, K::ELVEN_DAGGER, "x"), [none]);
    assert!(w.callable_discoveries().is_empty());
}

#[test]
fn a_renamed_boot_is_asked_about_by_its_name() {
    let mut w = hero();
    let boots = K::ELVEN_BOOTS.obj_index();
    w.discover_object(K::ELVEN_BOOTS, false, true, false);
    rename(&mut w, K::ELVEN_BOOTS, "quiet");
    let shoes = w.oc_descr(K::ELVEN_BOOTS).unwrap().contains("shoes");
    let kind = if shoes { "shoes" } else { "boots" };
    let asks = format!("Call a pair of {kind} called quiet:");
    assert_eq!(w.rename_disco_prompt(boots), Some(asks));
}

/// A hero with a newt near her: it moves when time passes.
fn watched() -> SimulationWorld {
    let mut w = hero();
    w.progress.urexp = 5000; // no beginner: C's own lines
    let far = east(w.hero_coord(), 2);
    w.spawn_monster_by_name("newt", far).unwrap();
    w
}

#[test]
fn trycall_asks_before_the_monsters_move() {
    let mut w = watched();
    let potion = carry(&mut w, K::POT_RESTORE_ABILITY);
    let (turn, energy) = (w.scheduler.turn, w.scheduler.hero_energy);
    quaff(&mut w, potion);
    let look = w.oc_descr(K::POT_RESTORE_ABILITY).unwrap().to_string();
    let asks = w.pending_question().unwrap().text;
    assert!(asks.starts_with("Call a") && asks.ends_with(&format!("{look} potion:")));
    assert_eq!((w.scheduler.turn, w.scheduler.hero_energy), (turn, energy));
    // a save in the middle keeps the question and its time
    let json = serde_json::to_string(&w).unwrap();
    let mut back: SimulationWorld = serde_json::from_str(&json).unwrap();
    for w in [&mut w, &mut back] {
        assert!(answer(w, Reply::Text("fizz".into())).is_empty());
        assert_eq!(w.oc_uname(K::POT_RESTORE_ABILITY), Some("fizz"));
        assert!(w.pending.is_none());
        assert_eq!(w.scheduler.turn, turn + 1);
    }
    // the type has a name now: the next one asks nothing
    let potion = carry(&mut w, K::POT_RESTORE_ABILITY);
    quaff(&mut w, potion);
    assert!(w.pending.is_none());
    assert_eq!(w.scheduler.turn, turn + 2);
}

#[test]
fn an_escaped_question_leaves_the_type_and_takes_the_time() {
    for reply in [Reply::Quit, Reply::Text(String::new())] {
        let mut w = watched();
        let potion = carry(&mut w, K::POT_RESTORE_ABILITY);
        let turn = w.scheduler.turn;
        quaff(&mut w, potion);
        answer(&mut w, reply);
        assert_eq!(w.oc_uname(K::POT_RESTORE_ABILITY), None);
        assert_eq!((w.pending.is_none(), w.scheduler.turn), (true, turn + 1));
    }
}

#[test]
fn every_marked_place_asks() {
    // read.c doread: the scroll shows nothing
    let mut w = watched();
    let scroll = carry(&mut w, K::SCR_REMOVE_CURSE);
    read(&mut w, scroll);
    let asks = |w: &SimulationWorld, kind: K| match &w.pending {
        Some(PendingQuestion::Call(CallQuestion { otyp, spent, .. })) => {
            assert!(*spent > 0);
            *otyp == kind.obj_index()
        }
        _ => false,
    };
    assert!(asks(&w, K::SCR_REMOVE_CURSE), "{:?}", w.pending);
    let label = w.oc_descr(K::SCR_REMOVE_CURSE).unwrap();
    let text = w.pending_question().unwrap().text;
    assert_eq!(text, format!("Call a scroll labeled {label}:"));

    // potion.c strange_feeling: once, not again from doread
    let mut w = watched();
    let scroll = carry(&mut w, K::SCR_ENCHANT_WEAPON);
    read(&mut w, scroll);
    assert!(asks(&w, K::SCR_ENCHANT_WEAPON));
    let mut w = watched();
    let potion = carry(&mut w, K::POT_OBJECT_DETECTION);
    quaff(&mut w, potion);
    assert!(asks(&w, K::POT_OBJECT_DETECTION));

    // do_wear.c Amulet_on: a hero who cannot change is not told
    let mut w = watched();
    let amulet = carry(&mut w, K::AMULET_OF_UNCHANGING);
    w.setworn(Some(amulet), nethacked_data::WornMask::W_AMUL);
    let unchanging = w.hero_props.get(nethacked_data::Prop::Unchanging).extrinsic;
    assert_ne!(unchanging, 0);
    w.setworn(None, nethacked_data::WornMask::W_AMUL);
    w.hero_props
        .get_mut(nethacked_data::Prop::Unchanging)
        .extrinsic = unchanging;
    let change = carry(&mut w, K::AMULET_OF_CHANGE);
    let item = index(&w, change);
    let hand = Some(RingHand::Left);
    let said = act(&mut w, ActionAst::PutOn { item, hand });
    assert!(
        said.contains(&"You don't feel like yourself.".to_string()),
        "{said:?}"
    );
    assert!(asks(&w, K::AMULET_OF_CHANGE));
    answer(&mut w, Reply::Text("dud".into()));
    assert_eq!(w.oc_uname(K::AMULET_OF_CHANGE), Some("dud"));
}

#[test]
fn a_hero_who_sees_nothing_is_not_asked() {
    let mut w = watched();
    let potion = carry(&mut w, K::POT_RESTORE_ABILITY);
    w.arena.items[potion].obj.dknown = false;
    w.hero.afflictions.transient.blinded = 10;
    let turn = w.scheduler.turn;
    quaff(&mut w, potion);
    assert!(w.pending.is_none());
    assert_eq!(w.scheduler.turn, turn + 1);
}

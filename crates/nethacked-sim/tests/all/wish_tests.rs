//! M4 Q2: the wish (zap.c `makewish`, objnam.c `readobjnam` from `typfnd` on)
//! and the djinni (potion.c `djinni_from_bottle`), against the 56 wishes of
//! the trace `wish-forms` and, for the caps that debug mode hides, C's port
//! sheets.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use nethacked_arena::{CorpseSpecies, ItemId, ItemLocation, ItemRecord};
use nethacked_core::Reply;
use nethacked_data::{objclass, ItemKindId as K, ObjIdx};
use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, probe_field, Draw, Trace, TraceEvent};
use nethacked_sim::question::WishGiver;
use nethacked_sim::wish::Wished;
use nethacked_sim::{ActionAst, GameEvent, InvRow, InvView, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, ItemClass, Locale, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[path = "support/objects.rs"]
mod objects;
use objects::{num, show_at};

// ---- all that the replay of `wish-forms` leaves out ----

/// For good: the kit's Lua dumps the hero after each wish. Its draws are no
/// wish's, and neither is the question for its name.
const DUMP_SCRIPT: &str = "nhlua.c";
const DUMP_QUESTION: &str = "Load which lua file?";
/// Until M8 has the option `verbose`: C's `wiz_wish` turns it off for the
/// wish, so C does not say this line and leaves a stack's total out of the
/// next one (`unless_verbose`). The engine is always verbose.
const MAY_WISH: &str = "You may wish for an object.";

/// See [`MAY_WISH`].
fn unless_verbose(line: String) -> String {
    let total = line.rfind(" (").filter(|_| line.ends_with(" in total)."));
    total.map_or(line.clone(), |at| line[..at].into())
}

// ---- nothing else ----

/// What C's game called the types its lines name; the two labels the wishes
/// ask for sat on rows without a type.
const LOOKS: [(K, &str); 14] = [
    (K::POT_HEALING, "brown"),
    (K::POT_RESTORE_ABILITY, "pink"),
    (K::SCR_IDENTIFY, "THARR"),
    (K::SCR_MAGIC_MAPPING, "ASHPD SODALG"),
    (K::SCR_FOOD_DETECTION, "VENZAR BORGAVVE"),
    (K::SCR_ENCHANT_WEAPON, "DAIYEN FOOELS"),
    (K::RIN_SHOCK_RESISTANCE, "ruby"),
    (K::RIN_INCREASE_DAMAGE, "brass"),
    (K::AMULET_OF_STRANGULATION, "pyramidal"),
    (K::WAN_SLEEP, "ebony"),
    (K::WAN_DIGGING, "hexagonal"),
    (K::KICKING_BOOTS, "riding boots"),
    (K::FUMBLE_BOOTS, "combat boots"),
    (K::ELVEN_BOOTS, "mud boots"),
];
const LABELS: [&str; 2] = ["ELBIB YLOH", "FOOBIE BLETCH"];

/// The hero of `wish-forms`: a Valkyrie with her pack, alone on a lit floor.
fn hero(t: &Trace) -> SimulationWorld {
    let mut w = objects::world(t);
    w.set_locale(Locale::En);
    for (kind, look) in LOOKS {
        show_at(&mut w, kind.obj_index(), look);
    }
    let is_free = |i: &ObjIdx| objclass(*i).class == ItemClass::Scroll && i.kind().is_none();
    let free: Vec<ObjIdx> = ObjIdx::all().filter(is_free).collect();
    for (idx, label) in free.into_iter().zip(LABELS) {
        show_at(&mut w, idx, label);
    }
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    // the new floor holds nothing (her kit has no container)
    let hers = ItemLocation::CarriedBy(pid);
    let in_pack = |w: &SimulationWorld, id| w.arena.items[id].location == hers;
    let others: Vec<_> = w
        .arena
        .items
        .keys()
        .filter(|id| !in_pack(&w, *id))
        .collect();
    for id in others {
        w.arena.destroy_item(id);
    }
    w.arena.actors[pid].coord = Coord::new_unchecked(10, 5);
    // C's numbers: the next object's, and the dagger's a wish adds to
    w.ident = 48;
    for id in w.invent() {
        let item = &mut w.arena.items[id];
        item.buc = Buc::Uncursed;
        if item.name == "food ration" {
            (item.quantity, item.weight) = (1, 20);
        }
        if item.name == "dagger" {
            item.obj.o_id = 45;
        }
    }
    w
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// One answer to the question: the question, the line the player typed, what
/// C drew and said after it, and the object that came.
#[derive(Default)]
struct Asked {
    question: String,
    line: String,
    draws: Vec<Draw>,
    said: Vec<String>,
    probe: Option<String>,
}

/// The wishes of a trace, and the pack that `i` lists after them.
fn wishes(t: &Trace) -> (Vec<Asked>, Vec<String>) {
    let (mut asked, mut pack): (Vec<Asked>, _) = (Vec::new(), Vec::new());
    let mut question = None;
    for event in &t.events {
        match event {
            TraceEvent::Ask(ask) if ask == DUMP_QUESTION => question = None,
            TraceEvent::Ask(ask) => question = Some(ask.clone()),
            TraceEvent::Cmd(cmd) => {
                // any other command is the key that brings a question up
                let line = cmd.strip_prefix("line ").map(String::from);
                if let (Some(line), Some(question)) = (line, question.take()) {
                    asked.push(Asked {
                        question,
                        line,
                        ..Asked::default()
                    });
                }
            }
            TraceEvent::Rng(d) if d.file() == DUMP_SCRIPT => {}
            TraceEvent::Rng(d) => asked.last_mut().unwrap().draws.push(d.clone()),
            TraceEvent::Msg(m) | TraceEvent::Win(m) => {
                asked.last_mut().unwrap().said.push(m.clone())
            }
            TraceEvent::Probe(p) => asked.last_mut().unwrap().probe = Some(p.clone()),
            TraceEvent::Menu(row) => pack.push(row.clone()),
            TraceEvent::Step { .. } | TraceEvent::Draws(_) | TraceEvent::State { .. } => {
                panic!("{event:?}")
            }
        }
    }
    (asked, pack)
}

fn question(w: &SimulationWorld) -> Option<String> {
    w.pending_question().map(|view| view.text)
}

/// The object a `probe wish` line describes, by its id.
fn probed(w: &SimulationWorld, probe: &str) -> ItemId {
    let o_id = num(probe, "o_id") as u32;
    let mut items = w.arena.items.iter();
    let found = items.find(|(_, i)| i.obj.o_id == o_id);
    found.unwrap_or_else(|| panic!("no such id: {probe}")).0
}

/// How many objects are coins.
fn coins(w: &SimulationWorld) -> usize {
    let coin = |i: &&ItemRecord| i.class == ItemClass::Coin;
    w.arena.items.values().filter(coin).count()
}

// C: zap.c makewish, wishcmdassist
// C: objnam.c readobjnam
// C: invent.c hold_another_object
#[test]
fn wish_forms_replays() {
    let t = oracle::load("wish-forms");
    let mut w = hero(&t);
    let (asked, pack) = wishes(&t);
    let mut objects = 0;
    for a in asked {
        if w.pending.is_none() {
            let mut events = Vec::new();
            w.makewish(WishGiver::Other, &mut events);
            assert_eq!(lines(&events), [MAY_WISH]);
        }
        assert_eq!(question(&w).as_ref(), Some(&a.question), "{}", a.line);
        let (notice, prayer) = (a.draws.last().cloned(), w.gods.ublesscnt);
        w.attach_tape(a.draws);
        let said = lines(&w.wish_for(&a.line, true)).into_iter();
        assert_eq!(w.tape_left(), 0, "{}: C draws Rust did not make", a.line);
        assert_eq!(
            said.map(unless_verbose).collect::<Vec<_>>(),
            a.said,
            "{}",
            a.line
        );
        let Some(probe) = a.probe else {
            continue; // it asks again
        };
        assert_eq!(w.pending, None, "{}", a.line);
        if probe_field(&probe, "invlet") == Some("$") {
            // C's `$` stack is the purse: a number, and no object
            assert_eq!(i64::from(w.player_gold), num(&probe, "quan"));
            assert_eq!(coins(&w), 0, "{probe}");
            objects += 1;
        } else if probe != "wish none" {
            let id = probed(&w, &probe);
            objects::check(&w, id, &probe);
            let letter = w.inv_letter(id).to_string();
            assert_eq!(Some(letter.as_str()), probe_field(&probe, "invlet"));
            objects += 1;
        }
        if probe != "wish none" {
            let notice = notice.expect("rn2(100) @makewish").result as u32;
            assert_eq!(w.gods.ublesscnt, prayer + 50 + notice as i32);
        }
    }
    assert_eq!(objects, 48);
    let InvView::Menu(rows) = w.display_pickinv(None, None) else {
        panic!("no list of the pack");
    };
    assert_eq!(texts(&rows), pack);
}

/// The headings and texts of a menu's rows, as a trace's `menu` lines.
fn texts(rows: &[InvRow]) -> Vec<String> {
    let text = |row: &InvRow| match row {
        InvRow::Heading(text) | InvRow::Item { text, .. } => text.clone(),
    };
    rows.iter().map(text).collect()
}

// ---- what debug mode hides: the sheet's caps and replacements ----

static HERO: LazyLock<SimulationWorld> = LazyLock::new(|| hero(&oracle::load("wish-forms")));

/// What `text` gives a player with Luck `luck`, many times over, deep enough
/// for a statue to hold a spellbook.
fn each(text: &str, luck: i32) -> (SimulationWorld, Vec<ItemId>) {
    let mut w = HERO.clone();
    (w.player_luck, w.depth) = (luck, 20);
    let wish = |_| match w.readobjnam(Some(text), false) {
        Wished::Object(id) => id,
        other => panic!("{text}: {other:?}"),
    };
    let wished = (0..60).map(wish).collect();
    (w, wished)
}

/// Each value that `of` has among the objects `text` gives.
fn all<T: Ord>(text: &str, luck: i32, of: impl Fn(&ItemRecord) -> T) -> BTreeSet<T> {
    let (w, wished) = each(text, luck);
    wished.iter().map(|id| of(&w.arena.items[*id])).collect()
}

/// Whether nothing is in any of the containers `text` gives.
fn all_empty(text: &str) -> bool {
    let (w, wished) = each(text, 0);
    wished
        .iter()
        .all(|id| objects::contents(&w, *id).is_empty())
}

fn name(item: &ItemRecord) -> String {
    item.name.clone()
}

fn species(item: &ItemRecord) -> Option<String> {
    match item.corpse_species.as_ref().or(item.obj.corpsenm.as_ref()) {
        Some(CorpseSpecies::Vanilla(key)) => Some(key.clone()),
        _ => None,
    }
}

// C: objnam.c readobjnam, the switch over d.typ; rnd_class
#[test]
fn what_only_debug_mode_gives_is_replaced() {
    for (text, gives) in [
        (
            "Amulet of Yendor",
            &["cheap plastic imitation of the Amulet of Yendor"][..],
        ),
        (
            "Candelabrum of Invocation",
            &["tallow candle", "wax candle"],
        ),
        ("Bell of Opening", &["bell"]),
        ("Book of the Dead", &["spellbook of blank paper"]),
        ("blessed magic lamp", &["oil lamp"]),
    ] {
        let given = all(text, 0, name);
        let given: Vec<&str> = given.iter().map(String::as_str).collect();
        assert_eq!(given, gives, "{text}");
    }
    let mut w = HERO.clone();
    for venom in ["acid venom", "splash of blinding venom"] {
        assert_eq!(w.readobjnam(Some(venom), false), Wished::NoMatch, "{venom}");
    }
}

// C: objnam.c readobjnam, "maybe honor it"
#[test]
fn a_count_is_given_by_a_draw_or_by_its_type() {
    let quan = |text: &str| all(text, 0, |i| i.quantity);
    assert_eq!(quan("2 potions of healing"), [1, 2].into());
    assert_eq!(quan("5 potions of healing"), [1, 5].into());
    assert_eq!(quan("6 potions of healing"), [1].into());
    assert_eq!(quan("2 long swords"), [1].into(), "they do not merge");
    for (always, never) in [
        ("7 wax candles", "8 wax candles"),
        ("20 rocks", "21 rocks"),
        ("20 flint stones", "21 flint stones"),
        ("20 darts", "21 darts"),
        ("20 arrows", "21 arrows"),
    ] {
        let count: u32 = always.split(' ').next().unwrap().parse().unwrap();
        assert_eq!(quan(always), [count].into(), "{always}");
        assert!(!quan(never).contains(&(count + 1)), "{never}");
    }
    // a dagger is thrown, but no missile by its skill
    assert!(!quan("20 daggers").contains(&20));
    // the hero's fruit without a count comes as it is made
    assert_eq!(quan("slime mold"), [1, 2].into());
}

// C: objnam.c readobjnam, the globs
#[test]
fn a_count_of_globs_is_a_weight() {
    let owt = |text: &str| all(text, 0, |i| (i.quantity, i.weight));
    assert_eq!(owt("glob of gray ooze"), [(1, 20)].into());
    assert_eq!(owt("medium glob of brown pudding"), [(1, 120)].into());
    assert_eq!(owt("very large glob of black pudding"), [(1, 520)].into());
    let pairs = (2..=6).map(|n| (1, n * 20)).collect();
    assert_eq!(owt("9 globs of green slime"), pairs);
    // no more than 6 less the size: 3 large ones
    let large = [(1, 640), (1, 960)].into();
    assert_eq!(owt("9 large globs of gray ooze"), large);
    assert_eq!(
        all("gray ooze corpse", 0, name),
        ["glob of gray ooze".into()].into()
    );
}

// C: objnam.c readobjnam, the limits of d.spe
#[test]
fn an_enchantment_is_capped_by_a_draw_and_by_luck() {
    let spe = |text: &str, luck| all(text, luck, |i| i.enchantment);
    for text in [
        "+3 long sword",
        "+3 small shield",
        "+3 pick-axe",
        "+3 ring of protection",
    ] {
        assert_eq!(spe(text, 0), [0, 3].into(), "{text}");
        assert_eq!(spe(text, -1), [-3, 0].into(), "{text} without Luck");
    }
    assert_eq!(spe("+2 long sword", -1), [0, 2].into(), "2 is not above 2");
    assert_eq!(spe("+9 long sword", 0), [0].into());
    assert_eq!(spe("-3 long sword", 0), [-3, 0].into());
    // the others get no more than they have
    assert_eq!(spe("+3 ring of conflict", 0), [0].into());
    let made = spe("wand of sleep", 0);
    assert_eq!(spe("wand of sleep (0:99)", 0), made);
    assert_eq!(spe("wand of sleep (0:1)", 0), [1].into());
    assert_eq!(spe("-3 wand of sleep", 0), [-1].into());
    assert_eq!(spe("-3 crystal ball", 0), [-1].into());
    assert_eq!(spe("-3 expensive camera", 0), [0].into());
}

// C: objnam.c readobjnam (objnam.c:5072-5073, 5097-5098): debug mode
// honours any count of what merges and any enchantment within SPE_LIM
#[test]
fn debug_mode_hides_the_count_and_enchantment_caps() {
    let mut w = HERO.clone();
    w.player_luck = -1;
    let mut wish = |text: &str| match w.readobjnam(Some(text), true) {
        Wished::Object(id) => (w.arena.items[id].quantity, w.arena.items[id].enchantment),
        other => panic!("{text}: {other:?}"),
    };
    for _ in 0..30 {
        assert_eq!(wish("6 potions of healing").0, 6);
        assert_eq!(wish("21 arrows").0, 21);
        assert_eq!(wish("20 daggers").0, 20);
        assert_eq!(wish("+9 long sword").1, 9);
        assert_eq!(wish("+3 small shield").1, 3, "a bad Luck turns nothing");
        assert_eq!(wish("+3 ring of conflict").1, 3);
        assert_eq!(wish("-3 wand of sleep").1, -3);
        assert_eq!(wish("+150 long sword").1, 99, "SPE_LIM");
    }
    assert_eq!(wish("2 long swords").0, 1, "they do not merge");
}

// C: objnam.c readobjnam, "prevent wishing abuse"
#[test]
fn a_wished_wand_of_wishing_is_empty() {
    let (w, wands) = each("blessed wand of wishing (0:3)", 0);
    let spe = wands.iter().map(|id| w.arena.items[*id].enchantment);
    let (cancelled, empty): (Vec<i8>, Vec<i8>) = spe.partition(|spe| *spe == -1);
    assert!(empty.iter().all(|spe| *spe == 0));
    // rn2(10): nine times in ten
    assert!(cancelled.len() > 45 && !empty.is_empty());
    let recharged = all("wand of wishing", 0, |i| i.recharged);
    assert_eq!(recharged, [1].into());
    assert_eq!(all("wand of sleep (2:3)", 0, |i| i.recharged), [2].into());
}

// C: objnam.c readobjnam, blessed, cursed, erodeproof, opoisoned
#[test]
fn bad_luck_spoils_what_is_asked_for() {
    let buc = |text: &str, luck| all(text, luck, |i| format!("{:?}", i.buc));
    for (text, then) in [
        ("blessed dagger", "Blessed"),
        ("uncursed dagger", "Uncursed"),
        ("cursed dagger", "Cursed"),
        ("-1 dagger", "Cursed"),
    ] {
        assert_eq!(buc(text, 0), [then.into()].into(), "{text}");
        let unlucky = buc(text, -1);
        assert_eq!(unlucky, ["Cursed".into()].into(), "{text} without Luck");
    }
    assert_eq!(buc("blessed -1 dagger", 0), ["Blessed".into()].into());
    for luck in [0, -1] {
        let proofed = all("rustproof long sword", luck, |i| i.proofed);
        assert_eq!(proofed, [luck == 0].into());
        let poisoned = all("poisoned dart", luck, |i| i.poisoned);
        assert_eq!(poisoned, [luck == 0].into());
    }
}

// C: objnam.c readobjnam, from "set eroded and erodeproof" on
#[test]
fn the_state_asked_for_is_given_where_it_can_be() {
    type State = fn(&ItemRecord) -> i64;
    let cases: [(&str, State, i64); 24] = [
        ("very rusty long sword", |i| i.erosion.into(), 2),
        ("corroded long sword", |i| i.obj.oeroded2.into(), 1),
        ("rusty wooden flute", |i| i.erosion.into(), 0),
        ("burnt long sword", |i| i.erosion.into(), 1),
        ("cracked crystal plate mail", |i| i.erosion.into(), 1),
        ("rustproof leather armor", |i| i.proofed.into(), 1),
        ("poisoned long sword", |i| i.poisoned.into(), 0),
        ("poisoned apple", |i| i.obj.age, 1),
        ("locked chest", |i| i.locked.into(), 1),
        ("unlocked large box", |i| i.locked.into(), 0),
        ("broken chest", |i| i.obj.obroken.into(), 1),
        ("broken chest", |i| i.trapped.into(), 0),
        ("trapped tin", |i| i.trapped.into(), 0), // debug mode only
        ("untrapped chest", |i| i.trapped.into(), 0),
        ("empty horn of plenty", |i| i.enchantment.into(), 0),
        ("diluted potion of healing", |i| i.obj.odiluted.into(), 1),
        ("diluted potion of water", |i| i.obj.odiluted.into(), 0),
        ("partly eaten food ration", |i| i.obj.oeaten.into(), 400),
        ("very heavy iron ball", |i| i.weight.into(), 640),
        (
            "greased cloak of magic resistance",
            |i| i.obj.greased.into(),
            1,
        ),
        // obj.h CORPSTAT_: 1 female, 2 male, 3 neuter, and 4 a historic statue
        ("female gnome corpse", |i| i.enchantment.into(), 1),
        ("statue of a male gnome", |i| i.enchantment.into(), 2),
        ("male water nymph corpse", |i| i.enchantment.into(), 1),
        (
            "historic statue of a fog cloud",
            |i| i.enchantment.into(),
            7,
        ),
    ];
    for (text, state, then) in cases {
        assert_eq!(all(text, 0, state), [then].into(), "{text}");
    }
    assert!(all_empty("empty chest") && !all_empty("chest"));
}

// C: objnam.c readobjnam, "set otmp->corpsenm or dragon scale [mail]"
#[test]
fn a_species_is_given_where_it_can_be() {
    for (text, then) in [
        ("werejackal corpse", "HUMAN_WEREJACKAL"),
        ("student corpse", "ARCHEOLOGIST"),
        ("figurine of a werejackal", "WEREJACKAL"),
        ("statue of Medusa", "MEDUSA"),
        ("tin of newt meat", "NEWT"),
        ("cockatrice egg", "COCKATRICE"),
        ("long worm tail corpse", "LONG_WORM"),
    ] {
        assert_eq!(all(text, 0, species), [Some(then.into())].into(), "{text}");
    }
    // the unique ones only as statues, and no human figurine
    for (text, never) in [
        ("Medusa corpse", "MEDUSA"),
        ("tin of Medusa meat", "MEDUSA"),
        ("figurine of a shopkeeper", "SHOPKEEPER"),
    ] {
        let given = all(text, 0, species);
        assert!(!given.contains(&Some(never.into())), "{text}");
    }
    // a newt's statue is too small for a spellbook
    assert!(all_empty("statue of a newt") && !all_empty("statue of a gnome"));
    let mail = all("white dragon scale mail", 0, name);
    assert_eq!(mail, ["white dragon scale mail".into()].into());
}

// C: objnam.c readobjnam, `svm.mvitals[].mvflags & G_NOCORPSE`, which a
// genocide sets (read.c do_genocide)
#[test]
fn a_genocided_species_leaves_no_wished_corpse() {
    let mut w = HERO.clone();
    w.genocide(nethacked_data::MonsterSpeciesId::NEWT);
    for _ in 0..30 {
        let Wished::Object(id) = w.readobjnam(Some("newt corpse"), false) else {
            panic!("a corpse")
        };
        assert_ne!(species(&w.arena.items[id]), Some("NEWT".into()));
    }
}

// C: objnam.c readobjnam: the timer is drawn only for a species with a zombie
// form (upstream d0e22290b8)
#[test]
fn only_a_corpse_that_can_rise_is_zombifying() {
    for (species, draws) in [("newt", 0), ("human", 1)] {
        // rnd draws the same with and without the word, but for its timer
        let after = |text: String| {
            let mut w = HERO.clone();
            let made = w.readobjnam(Some(&text), false);
            assert!(matches!(made, Wished::Object(_)), "{text}");
            w
        };
        let mut plain = after(format!("{species} corpse"));
        let mut rising = after(format!("zombifying {species} corpse"));
        for _ in 0..draws {
            plain.rn2(5);
        }
        let next = |w: &mut SimulationWorld| [(); 8].map(|()| w.rn2(1 << 20));
        assert_eq!(next(&mut plain), next(&mut rising), "{species}");
    }
}

// C: objnam.c readobjnam, oname; do_name.c lookup_novel
#[test]
fn a_wished_name_goes_onto_the_object() {
    let oname = |text: &str| {
        let names = all(text, 0, |i| i.obj.oname.clone());
        assert_eq!(names.len(), 1, "{text}: {names:?}");
        names.into_iter().next().flatten().unwrap_or_default()
    };
    assert_eq!(oname("dagger named Sting Too"), "Sting Too");
    assert_eq!(oname("polearm named Bob"), "", "lost with no artifact");
    assert_eq!(oname("novel named color of magic"), "The Colour of Magic");
    let long = format!("dagger named {}", "x".repeat(80));
    assert_eq!(oname(&long).len(), 62, "PL_PSIZ with its NUL");
}

// ---- the question, and who asks it ----

const WHAT: &str = "For what do you wish?";
const WHAT_HELP: &str = "For what do you wish (enter 'help' for assistance)?";
const NOTHING_FITS: &str = "Nothing fitting that description exists in the game.";

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    lines(&w.step_player_action(action))
}

fn answer(w: &mut SimulationWorld, text: &str) -> Vec<String> {
    act(w, ActionAst::Answer(Reply::Text(text.into())))
}

/// The hero with one more object in her pack, seen and nothing more.
fn with(kind: K, buc: Buc, spe: i8) -> (SimulationWorld, ItemId) {
    let mut w = HERO.clone();
    let at = ItemLocation::CarriedBy(w.player_id);
    let rec = w.ruleset.create_item_record_by_id(kind, at, buc);
    let id = w.arena.spawn_item(rec.unwrap());
    let item = &mut w.arena.items[id];
    item.enchantment = spe;
    (item.obj.known, item.obj.bknown) = (false, false);
    let id = w.addinv_nomerge(id, &mut Vec::new());
    (w, id)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    w.invent().iter().position(|i| *i == id).unwrap()
}

fn zap(w: &mut SimulationWorld, wand: ItemId) -> Vec<String> {
    let action = ActionAst::ZapSelectedWand {
        item_index: index(w, wand) as u32,
        expected_item: Some(wand),
        dir: Direction::None,
        energy: 0,
    };
    act(w, action)
}

/// The hero who zapped a wand of wishing, and the wand.
fn asked() -> (SimulationWorld, ItemId) {
    let (mut w, wand) = with(K::WAN_WISHING, Buc::Uncursed, 1);
    assert_eq!(zap(&mut w, wand), [MAY_WISH]);
    assert_eq!(question(&w).as_deref(), Some(WHAT));
    (w, wand)
}

// C: zap.c makewish, the retries
#[test]
fn five_failures_give_a_random_object() {
    let (mut w, _) = asked();
    let (turn, things) = (w.scheduler.turn, w.arena.items.len());
    for _ in 0..4 {
        assert_eq!(answer(&mut w, "frobozz"), [NOTHING_FITS]);
        assert_eq!(question(&w).as_deref(), Some(WHAT_HELP));
    }
    assert_eq!((w.scheduler.turn, w.arena.items.len()), (turn, things));
    assert!(w.conducts.wishless());
    let said = answer(&mut w, "frobozz");
    assert_eq!(said[..2], [NOTHING_FITS, "That's enough tries!"]);
    assert_eq!((w.arena.items.len(), &w.pending), (things + 1, &None));
    assert!(!w.conducts.wishless() && w.scheduler.turn > turn);
}

#[test]
fn a_failed_wish_asks_again_after_a_reload() {
    let (mut w, _) = asked();
    answer(&mut w, "frobozz");
    let save = serde_json::to_string(&w).unwrap();
    let mut back: SimulationWorld = serde_json::from_str(&save).unwrap();
    assert_eq!(question(&back).as_deref(), Some(WHAT_HELP));
    for text in ["frobozz", "help", "2 blessed scrolls of enchant armor"] {
        assert_eq!(answer(&mut back, text), answer(&mut w, text), "{text}");
        assert_eq!(back.pending, w.pending, "{text}");
    }
    assert_eq!(back.pending, None);
    let json = |w: &SimulationWorld| serde_json::to_value(w).unwrap();
    assert_eq!(json(&back), json(&w));
}

// C: zap.c wishcmdassist, wishinfo[] and the two lines around retry_info
#[test]
fn the_help_has_its_empty_lines_in_every_language() {
    for locale in [Locale::En, Locale::Uk] {
        let empty = |wishless| {
            let help = Messages::wish_help(5, wishless, locale).into_iter();
            let empty = help.enumerate().filter(|(_, line)| line.is_empty());
            empty.map(|(at, _)| at).collect::<Vec<_>>()
        };
        assert_eq!(empty(false), [1, 5, 9, 13, 15, 18], "{locale:?}");
        assert_eq!(empty(true), [1, 5, 9, 13, 16, 19], "{locale:?}");
    }
}

// C: zap.c makewish, wishcmdassist
#[test]
fn help_is_not_a_try() {
    let (mut w, _) = asked();
    let help = answer(&mut w, "  HeLp ");
    let has = |help: &[String], part| help.iter().any(|line| line.contains(part));
    assert!(has(&help, "unrecognized object name five times,"));
    assert!(has(&help, "preserve 'wishless' conduct"));
    assert_eq!(question(&w).as_deref(), Some(WHAT), "still the first try");
    for _ in 0..4 {
        answer(&mut w, "frobozz");
    }
    let help = answer(&mut w, "help");
    assert!(has(&help, "unrecognized object name one more time,"));
    // an answer of another kind is none
    let again = act(&mut w, ActionAst::Answer(Reply::Yes));
    assert_eq!(again, [WHAT_HELP]);
    assert!(w.pending.is_some());
}

// C: zap.c makewish, the conduct and u.ublesscnt
#[test]
fn a_wish_counts_unless_it_is_for_nothing() {
    for (reply, counts) in [
        (Reply::Text("nothing".into()), false),
        (Reply::Text("katana".into()), true),
        (Reply::Quit, true), // C's empty line: an object of any class
    ] {
        let (mut w, wand) = asked();
        let (things, prayer) = (w.arena.items.len(), w.gods.ublesscnt);
        act(&mut w, ActionAst::Answer(reply));
        assert_eq!(w.pending, None);
        assert_eq!(w.conducts.wishless(), !counts);
        assert_eq!(w.arena.items.len(), things + usize::from(counts));
        // rn1(100, 50), and one less for the turn
        let more = w.gods.ublesscnt - prayer;
        assert_eq!((49..150).contains(&more), counts, "{more}");
        assert!(w.oc_name_known(K::WAN_WISHING));
        assert!(w.arena.items.contains_key(wand));
    }
}

// C: invent.c addinv_core0, prinv
#[test]
fn three_daggers_merge_into_the_pack() {
    let merged = (0..20).any(|seed| {
        let (mut w, _) = asked();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let said = answer(&mut w, "3 uncursed +0 daggers");
        let line = "b - 3 +0 daggers (alternate weapons; not wielded) (4 in total).";
        let pack = w.invent().into_iter().map(|id| &w.arena.items[id]);
        let daggers: Vec<u32> = (pack.filter(|i| i.name == "dagger"))
            .map(|i| i.quantity)
            .collect();
        assert_eq!(said.contains(&line.into()), daggers == [4], "{said:?}");
        daggers == [4]
    });
    assert!(merged, "rnd(6) is over 3 half of the time");
}

// C: zap.c makewish; invent.c hold_another_object, addinv_core0, prinv
#[test]
fn wished_gold_goes_into_the_purse() {
    let (mut w, _) = asked();
    w.player_gold = 50;
    let pack = w.invent();
    let load = w.hero_carried_weight();
    let said = answer(&mut w, "1000 gold pieces");
    let line = "$ - 1000 gold pieces (1050 in total).";
    assert!(said.contains(&line.into()), "{said:?}");
    assert_eq!((w.player_gold, w.invent()), (1050, pack));
    // C weight(): (quan + 50) / 100
    assert_eq!(w.hero_carried_weight(), load - 1 + 11);
}

// C: zap.c makewish, oops_msg; invent.c hold_another_object
#[test]
fn a_full_pack_drops_the_wish() {
    let (mut w, _) = asked();
    while w.invent().len() < 52 {
        let at = ItemLocation::CarriedBy(w.player_id);
        let def = w
            .ruleset
            .create_item_record_by_id(K::LOCK_PICK, at, Buc::Uncursed);
        let id = w.arena.spawn_item(def.unwrap());
        w.addinv_nomerge(id, &mut Vec::new());
    }
    let here = w.hero_coord();
    let ice = Tile::Ice { was_moat: false };
    for (tile, text, line) in [
        (
            Tile::Room,
            "blessed sack",
            "Oops!  The bag drops to the floor!",
        ),
        (ice, "lamp", "Oops!  The lamp drops away from you!"),
    ] {
        w.level.set_tile(here, tile);
        w.makewish(WishGiver::Other, &mut Vec::new());
        let said = lines(&w.wish_for(text, false));
        assert_eq!(said, [line]);
    }
    assert_eq!(w.arena.items_at_floor(here).len(), 2);
    assert_eq!(w.invent().len(), 52);
}

// C: zap.c makewish, oops_msg: the verb of `aobjnam(otmp, verb)`, as the
// Ukrainian line says it (a verb the line lost once).
#[test]
fn a_wish_that_falls_keeps_its_verb_in_ukrainian() {
    let (mut w, _) = asked();
    w.set_locale(Locale::Uk);
    while w.invent().len() < 52 {
        let at = ItemLocation::CarriedBy(w.player_id);
        let def = w
            .ruleset
            .create_item_record_by_id(K::LOCK_PICK, at, Buc::Uncursed);
        let id = w.arena.spawn_item(def.unwrap());
        w.addinv_nomerge(id, &mut Vec::new());
    }
    let here = w.hero_coord();
    for (tile, text, line) in [
        (Tile::Room, "blessed sack", "Ой!  Торба падає на підлогу!"),
        (
            Tile::Room,
            "cockatrice corpse",
            "Обережно! Труп (кокатрис) з'являється на підлозі!",
        ),
        (
            Tile::Ice { was_moat: false },
            "lamp",
            "Ой!  Лампа відлітає від вас!",
        ),
    ] {
        w.level.set_tile(here, tile);
        w.makewish(WishGiver::Other, &mut Vec::new());
        assert_eq!(lines(&w.wish_for(text, false)), [line]);
    }
}

// C: zap.c makewish, otmp->wishedfor; invent.c hold_another_object
#[test]
fn a_corpse_that_kills_at_a_touch_is_laid_down() {
    let (mut w, _) = asked();
    let held = w.invent().len();
    let said = answer(&mut w, "cockatrice corpse");
    let line = "Careful! The cockatrice corpse materializes on the floor!";
    assert_eq!(said, [line]);
    let corpse = w.arena.items_at_floor(w.hero_coord())[0];
    assert!(!w.arena.items[corpse].obj.wishedfor);
    assert_eq!(w.invent().len(), held);
    assert!(w.arena.actors[w.player_id].hp > 0);
}

// C: zap.c zapnodir, dozap
#[test]
fn a_wand_of_wishing_wants_luck_and_ends_in_dust() {
    let (mut w, wand) = with(K::WAN_WISHING, Buc::Uncursed, 3);
    w.player_luck = -5;
    let turn = w.scheduler.turn;
    assert_eq!(zap(&mut w, wand), ["Unfortunately, nothing happens."]);
    assert_eq!(w.arena.items[wand].enchantment, 2);
    assert!(w.pending.is_none() && !w.oc_name_known(K::WAN_WISHING));
    assert!(w.scheduler.turn > turn);

    // the last charge is wrested, and the wand is there until the wish is made
    let (mut w, wand) = with(K::WAN_WISHING, Buc::Uncursed, 0);
    while w.pending.is_none() {
        zap(&mut w, wand);
    }
    assert!(w.arena.items.contains_key(wand));
    let said = answer(&mut w, "nothing");
    assert_eq!(said, ["The wand of wishing turns to dust."]);
    assert!(!w.arena.items.contains_key(wand));
}

#[test]
fn the_wish_action_zaps_the_wand_and_answers() {
    let mut w = HERO.clone();
    let none = act(&mut w, ActionAst::Wish("blessed dagger".into()));
    assert_eq!(none, ["You have no means of wishing."]);
    let (mut w, _) = with(K::WAN_WISHING, Buc::Uncursed, 2);
    let said = act(&mut w, ActionAst::Wish("cursed long sword".into()));
    assert_eq!(said, [MAY_WISH, "f - a long sword."]);
    let said = act(&mut w, ActionAst::Wish("frobozz".into()));
    assert_eq!(said, [MAY_WISH, NOTHING_FITS]);
    assert_eq!(question(&w).as_deref(), Some(WHAT_HELP));
    assert_eq!(answer(&mut w, "katana"), ["g - a katana."]);
}

/// The hero who rubbed a magic lamp until the djinni came.
fn rubbed(buc: Buc, seed: u64) -> (SimulationWorld, ItemId, Vec<String>) {
    let (mut w, lamp) = with(K::MAGIC_LAMP, buc, 1);
    w.set_uwep(Some(lamp)); // `dorub` wields it first
    w.moveloop.debug_mongen = false; // the trace's hero lets no djinni come
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    loop {
        let rub = ActionAst::Rub(index(&w, lamp));
        let said = act(&mut w, rub);
        if w.arena.items[lamp].name != "magic lamp" {
            return (w, lamp, said);
        }
        let smoke = ["You see a puff of smoke.", "Nothing happens."];
        assert!(smoke.contains(&said[0].as_str()), "{said:?}");
    }
}

// C: potion.c djinni_from_bottle, and the magic lamp of `dorub`
#[test]
fn the_djinni_does_as_the_curse_has_it() {
    let says = [
        "\"I am in your debt.  I will grant one wish!\"",
        "\"Thank you for freeing me!\"",
        "\"You freed me!\"",
        "\"It is about time!\"",
        "\"You disturbed me, fool!\"",
    ];
    for (buc, most) in [
        (Buc::Blessed, Some(0)),
        (Buc::Uncursed, None),
        (Buc::Cursed, Some(4)),
    ] {
        let mut count = [0; 5];
        for seed in 0..60 {
            let (w, lamp, said) = rubbed(buc, seed);
            assert_eq!(
                said[..2],
                [
                    "In a cloud of smoke, a djinni emerges!",
                    "The djinni speaks."
                ]
            );
            let chance = says.iter().position(|line| *line == said[2]).unwrap();
            count[chance] += 1;
            // D1: one that went stays dead in fmon until dmonsfree
            let djinni = (w.arena.actors.values()).find(|a| a.name == "djinni" && a.hp > 0);
            let peaceful = djinni.map(|a| a.is_peaceful);
            let then = [None, Some(true), Some(true), None, Some(false)];
            assert_eq!(peaceful, then[chance], "{said:?}");
            assert_eq!(w.pending.is_some(), chance == 0);
            assert_eq!(w.oc_name_known(K::MAGIC_LAMP), chance != 0);
            let oil = &w.arena.items[lamp];
            assert_eq!((oil.name.as_str(), oil.enchantment), ("oil lamp", 0));
            assert!((1000..1500).contains(&oil.obj.age));
        }
        // 80 in 100 for the first or the last, 5 for the others; 20 for each
        match most {
            Some(most) => assert!((41..60).contains(&count[most]), "{count:?}"),
            None => assert!(count.iter().all(|n| (5..20).contains(n)), "{count:?}"),
        }
    }
}

// C: zap.c makewish is one function for all who grant a wish
#[test]
fn the_djinni_and_the_wand_ask_the_same_question() {
    let (mut zapped, _) = asked();
    let freed = (0..).map(|seed| rubbed(Buc::Blessed, seed));
    let (mut freed, _, said) = freed
        .into_iter()
        .find(|(w, ..)| w.pending.is_some())
        .unwrap();
    assert_eq!(said.last().unwrap(), MAY_WISH);
    assert_eq!(question(&freed), question(&zapped));
    for text in ["frobozz", "2 blessed scrolls of charging"] {
        freed.rng = ChaCha8Rng::seed_from_u64(7);
        zapped.rng = freed.rng.clone();
        assert_eq!(answer(&mut freed, text), answer(&mut zapped, text));
        assert_eq!(question(&freed), question(&zapped));
    }
    assert!(freed.pending.is_none() && freed.oc_name_known(K::MAGIC_LAMP));
    assert!(!freed.oc_name_known(K::WAN_WISHING));
}

// C: objnam.c xname: a wish for a type the hero does not know teaches nothing
#[test]
fn a_wish_never_tells_the_true_name_of_an_unknown_type() {
    let mut wished = 0;
    let rules = HERO.ruleset.clone();
    for (kind, def) in rules.items.iter().filter_map(|d| Some((d.id?, d))) {
        // the Amulet looks like its name, and so does the imitation; an
        // artifact is asked for by its own name
        let artifact = rules.artifact_id_for_item(&def.name).is_some();
        if artifact || HERO.oc_name_known(kind) || def.name.ends_with("Amulet of Yendor") {
            continue;
        }
        // in her hands, and on the floor under a hero who carries too much
        for load in [0, 5000] {
            let mut w = HERO.clone();
            let ration = w.invent().pop().unwrap();
            w.arena.items[ration].weight += load;
            w.makewish(WishGiver::Other, &mut Vec::new());
            let said = lines(&w.wish_for(&def.name, false));
            assert!(said.iter().all(|l| !l.contains(&def.name)), "{said:?}");
            assert!(!w.oc_name_known(kind), "{}", def.name);
            wished += usize::from(w.pending.is_none());
        }
    }
    assert!(wished > 300, "{wished}");
}

#[test]
fn a_wish_speaks_ukrainian() {
    let (mut w, wand) = with(K::WAN_WISHING, Buc::Uncursed, 1);
    w.set_locale(Locale::Uk);
    // the help has empty lines, as C's
    let is_uk = |l: &String| l.is_empty() || l.chars().any(|c| ('а'..='я').contains(&c));
    let mut said = zap(&mut w, wand);
    w.arena.items[wand].weight = 900; // too much to take a statue with it
    for text in ["help", "frobozz", "statue of a gnome"] {
        said.extend(answer(&mut w, text));
        said.extend(question(&w));
    }
    assert!(said.iter().any(|l| l.starts_with("Ой!")), "{said:#?}");
    assert!(said.len() > 15 && said.iter().all(is_uk), "{said:#?}");
    for seed in 0..10 {
        let (mut w, lamp) = with(K::MAGIC_LAMP, Buc::Uncursed, 1);
        w.set_locale(Locale::Uk);
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        while w.arena.items[lamp].name == "magic lamp" {
            let rub = ActionAst::Rub(index(&w, lamp));
            let said = act(&mut w, rub);
            assert!(said.iter().all(is_uk), "{said:?}");
        }
    }
}

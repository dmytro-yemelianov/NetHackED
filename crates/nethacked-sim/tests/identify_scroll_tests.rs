//! M4 D3: the scroll of identify and its menu (C `read.c` `seffect_identify`,
//! `invent.c` `menu_identify`), the altar (`do.c` `doaltarobj`) and the gift to
//! a unicorn (`dothrow.c` `gem_accept`), against the traces `identify-scroll`,
//! `altar-drop`, `unicorn-gems` and `unicorn-leaves`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::object_tables::DEF_INV_ORDER;
use nethacked_data::{ItemKindId as K, ObjIdx, Prop, RoleId, WornMask};
use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, Draw, Trace, TraceEvent};
use nethacked_sim::question::{PendingQuestion, QuestionKind};
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld, Tile};
use nethacked_types::{Alignment, Locale};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index};

/// Gives the type of `kind` the look `look`, which another type had.
fn show(w: &mut SimulationWorld, kind: K, look: &str) {
    if w.oc_descr(kind) == Some(look) {
        return;
    }
    let had = ObjIdx::all().find(|i| w.oc_descr_at(*i) == Some(look));
    let had = had.unwrap_or_else(|| panic!("no type looks {look}"));
    let (a, b) = (w.oc_descr_idx(kind), w.oc_descr_idx_at(had));
    w.set_oc_descr_idx(kind, b);
    w.set_oc_descr_idx_at(had, a);
}

fn read(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Read(item))
}

fn answer(w: &mut SimulationWorld, reply: Reply) -> Vec<String> {
    act(w, ActionAst::Answer(reply))
}

/// Picks the rows with these letters, in this order.
fn pick(w: &mut SimulationWorld, letters: &str) -> Vec<String> {
    let rows = w.pending_question().unwrap().rows;
    let row = |l: char| rows.iter().position(|r| r.letter == l).unwrap();
    let picks = letters.chars().map(|l| (row(l), 0)).collect();
    answer(w, Reply::Picks(picks))
}

/// The names of `objects` as C's menus list them: under the headings of
/// their classes.
fn by_class(w: &SimulationWorld, objects: &[(ItemId, String)]) -> Vec<String> {
    let mut lines = Vec::new();
    for class in DEF_INV_ORDER.iter().copied() {
        let of_class = |(id, _): &&(ItemId, String)| w.arena.items[*id].class == class;
        let mut rows = objects.iter().filter(of_class).peekable();
        if rows.peek().is_some() {
            lines.push(Messages::class_name(class, Locale::En).to_string());
            lines.extend(rows.map(|(_, text)| text.clone()));
        }
    }
    lines
}

/// The rows of the question that waits, with the headings of their classes.
fn menu_shown(w: &SimulationWorld) -> Vec<String> {
    let rows = w.pending_question().unwrap().rows;
    let rows: Vec<_> = rows.into_iter().map(|r| (r.item, r.text)).collect();
    by_class(w, &rows)
}

/// The menus of the trace, one list for each.
fn menus(t: &Trace) -> Vec<Vec<String>> {
    let mut menus = vec![Vec::new()];
    for e in &t.events {
        match e {
            TraceEvent::Menu(l) => menus.last_mut().unwrap().push(l.clone()),
            _ if !menus.last().unwrap().is_empty() => menus.push(Vec::new()),
            _ => {}
        }
    }
    menus.retain(|m| !m.is_empty());
    menus
}

// ---- the scroll ----

#[test]
fn the_scroll_and_its_menus_are_the_traces() {
    let t = oracle::load("identify-scroll");
    let mut w = hero();
    oracle::hero_from_header(&mut w, &t);
    for (kind, look) in [
        (K::RIN_FREE_ACTION, "ivory"),
        (K::WAN_STRIKING, "steel"),
        (K::AMULET_OF_ESP, "square"),
        (K::POT_HEALING, "pink"),
        (K::SCR_TELEPORTATION, "TEMOV"),
        (K::SPE_FORCE_BOLT, "light blue"),
    ] {
        show(&mut w, kind, look);
    }
    let pack = [
        (K::RIN_FREE_ACTION, Buc::Uncursed, 0),
        (K::WAN_STRIKING, Buc::Uncursed, 4),
        (K::AMULET_OF_ESP, Buc::Uncursed, 0),
        (K::POT_HEALING, Buc::Uncursed, 0),
        (K::SCR_TELEPORTATION, Buc::Uncursed, 0),
        (K::DAGGER, Buc::Uncursed, 2),
        (K::SPE_FORCE_BOLT, Buc::Uncursed, 0),
        (K::SCR_IDENTIFY, Buc::Blessed, 0),
        (K::SCR_IDENTIFY, Buc::Uncursed, 0),
        (K::SCR_IDENTIFY, Buc::Cursed, 0),
    ];
    let pack = pack.map(|(kind, buc, spe)| carry_spe(&mut w, kind, buc, spe));
    for (id, letter) in pack.into_iter().zip('a'..) {
        w.arena.items[id].obj.invlet = letter;
    }
    w.makeknown(K::DAGGER); // what a Valkyrie knows
    w.arena.items[pack[5]].quantity = 3;
    for id in pack {
        w.observe_object(id); // `i` shows the pack to her
    }
    let [.., blessed, uncursed, cursed] = pack;
    let menus = menus(&t);
    let first = "What would you like to identify first?";
    w.progress.attr_exercise = [0; 6];
    w.attach_tape(oracle::draws(&t));

    let mut said = read(&mut w, cursed);
    assert!(w.pending.is_none() && w.oc_name_known(K::SCR_IDENTIFY));
    said.extend(read(&mut w, blessed));
    assert_eq!(w.pending_question().unwrap().text, first);
    assert_eq!(menu_shown(&w), menus[0]);
    // 7 picked, 3 allowed: C takes them as the window gives them
    said.extend(pick(&mut w, "abcdefg"));
    assert!(w.pending.is_none());
    said.extend(read(&mut w, uncursed));
    assert_eq!(w.pending_question().unwrap().text, first);
    assert_eq!(menu_shown(&w), menus[1]);
    said.extend(pick(&mut w, "defg"));

    assert_eq!(said, oracle::messages(&t));
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    let left: Vec<_> = pack[..7].iter().map(|id| (*id, w.doname(*id))).collect();
    assert_eq!(by_class(&w, &left), menus[2]);
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
}

/// A hero who knows the scroll, a newt near her and `n` unknown rings.
fn scholar(n: usize, buc: Buc) -> (SimulationWorld, Vec<ItemId>, ItemId) {
    let mut w = hero();
    w.makeknown(K::SCR_IDENTIFY);
    let far = Coord::new_unchecked(12, 7);
    w.spawn_monster_by_name("newt", far).unwrap();
    let kinds = [
        K::RIN_ADORNMENT,
        K::RIN_HUNGER,
        K::RIN_WARNING,
        K::RIN_STEALTH,
        K::RIN_CONFLICT,
        K::RIN_SEARCHING,
    ];
    let carry = |kind: &K| carry_spe(&mut w, *kind, Buc::Uncursed, 1);
    let rings: Vec<ItemId> = kinds[..n].iter().map(carry).collect();
    for (id, letter) in rings.iter().zip('a'..) {
        w.arena.items[*id].obj.invlet = letter;
    }
    let scroll = carry_spe(&mut w, K::SCR_IDENTIFY, buc, 0);
    w.arena.items[scroll].obj.invlet = 'z';
    (w, rings, scroll)
}

/// The next draws: `rn2(19)` of the reading, then these.
fn rolls(w: &mut SimulationWorld, next: &[u64]) {
    let mut raw = vec![0];
    raw.extend(next);
    w.attach_raw(raw);
}

#[test]
fn reload_in_the_middle_keeps_the_count_left() {
    let (mut w, rings, scroll) = scholar(5, Buc::Blessed);
    let turn = w.scheduler.turn;
    rolls(&mut w, &[3]);
    read(&mut w, scroll);
    pick(&mut w, "b");
    let text = serde_json::to_string(&w).unwrap();
    let mut back: SimulationWorld = serde_json::from_str(&text).unwrap();
    let question = back.pending_question().unwrap();
    assert_eq!(question.text, "What would you like to identify next?");
    assert_eq!(question.kind, QuestionKind::Menu);
    let letters: String = question.rows.iter().map(|r| r.letter).collect();
    assert_eq!(letters, "acde");
    assert_eq!(back.scheduler.turn, turn, "she is still reading");
    // two of the three are left
    let said = pick(&mut back, "edc");
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[0].starts_with("e - ") && said[1].starts_with("d - "),
        "{said:?}"
    );
    assert!(back.pending.is_none());
    assert_eq!(back.scheduler.turn, turn + 1);
    let known = |id: &&ItemId| !back.not_fully_identified(**id);
    assert_eq!(rings.iter().filter(known).count(), 3);
}

#[test]
fn confused_reading_identifies_only_the_scroll() {
    for (known, buc) in [(false, Buc::Blessed), (true, Buc::Uncursed)] {
        let (mut w, rings, scroll) = scholar(3, buc);
        w.set_oc_name_known(K::SCR_IDENTIFY, known);
        w.hero.afflictions.transient.confused = 10;
        let said = read(&mut w, scroll);
        assert_eq!(
            said,
            [
                "As you read the scroll, it disappears.",
                "Being confused, you mispronounce the magic words...",
                "You identify this as an identify scroll.",
            ]
        );
        assert!(w.pending.is_none() && w.oc_name_known(K::SCR_IDENTIFY));
        assert!(rings.iter().all(|id| w.not_fully_identified(*id)));
        assert!(!w.arena.items.contains_key(scroll));
    }
}

#[test]
fn a_cursed_scroll_she_knows_identifies_one_object() {
    let (mut w, rings, scroll) = scholar(1, Buc::Cursed);
    let said = read(&mut w, scroll);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(!w.not_fully_identified(rings[0]));
}

#[test]
fn the_roll_and_her_luck_set_the_count() {
    // (blessing, Luck, draws after the first, objects to identify of six)
    let cases: [(Buc, i32, &[u64], Option<u32>); 8] = [
        (Buc::Blessed, 0, &[1], Some(1)),
        (Buc::Blessed, 1, &[1], Some(2)),
        (Buc::Blessed, 1, &[4], Some(4)),
        (Buc::Blessed, -1, &[1], Some(1)),
        (Buc::Blessed, 0, &[0], None), // all of them
        (Buc::Uncursed, 1, &[0, 1], Some(1)),
        (Buc::Uncursed, 0, &[0, 3], Some(3)),
        (Buc::Uncursed, 0, &[2], Some(1)),
    ];
    for (buc, luck, draws, count) in cases {
        let (mut w, rings, scroll) = scholar(6, buc);
        w.player_luck = luck;
        rolls(&mut w, draws);
        read(&mut w, scroll);
        let asked = match &w.pending {
            Some(PendingQuestion::Identify { remaining, .. }) => Some(*remaining),
            _ => None,
        };
        assert_eq!(asked, count, "{buc:?} {luck} {draws:?}");
        let unknown = rings.iter().filter(|id| w.not_fully_identified(**id));
        assert_eq!(unknown.count(), if count.is_some() { 6 } else { 0 });
    }
}

#[test]
fn an_empty_choice_asks_again_up_to_five_times() {
    let (mut w, _, scroll) = scholar(3, Buc::Cursed);
    let turn = w.scheduler.turn;
    read(&mut w, scroll);
    for _ in 0..4 {
        let said = answer(&mut w, Reply::Picks(Vec::new()));
        assert_eq!(said, ["Choose an item; use ESC to decline."]);
        let question = w.pending_question().unwrap();
        assert_eq!(question.text, "What would you like to identify first?");
    }
    assert_eq!(w.scheduler.turn, turn);
    let said = answer(&mut w, Reply::Picks(vec![(99, 0)])); // no such row
    assert_eq!(said[0], "That's enough tries!");
    assert!(w.pending.is_none());
    assert_eq!((w.scheduler.turn, w.count_unidentified()), (turn + 1, 3));
}

#[test]
fn escape_ends_the_menu_and_the_turn() {
    let (mut w, _, scroll) = scholar(3, Buc::Cursed);
    let turn = w.scheduler.turn;
    read(&mut w, scroll);
    assert!(act(&mut w, ActionAst::Wait)[0].starts_with("What would you"));
    assert!(answer(&mut w, Reply::Quit).is_empty());
    assert!(w.pending.is_none());
    assert_eq!((w.scheduler.turn, w.count_unidentified()), (turn + 1, 3));
}

#[test]
fn the_menu_ends_when_nothing_is_left() {
    // one pick teaches the type of two daggers she holds apart
    let (mut w, rings, scroll) = scholar(3, Buc::Blessed);
    rolls(&mut w, &[2]);
    read(&mut w, scroll);
    for id in &rings[1..] {
        w.fully_identify_obj(*id); // as if by another way
    }
    let said = pick(&mut w, "a");
    assert_eq!(said[1], "That was all.", "{said:?}");
    assert!(w.pending.is_none());
}

#[test]
fn a_scroll_that_was_all_she_had() {
    let (mut w, _, scroll) = scholar(0, Buc::Blessed);
    let said = read(&mut w, scroll);
    let nothing = "You're not carrying anything else to be identified.";
    assert_eq!(said[1..], [nothing]);
    // gold is in C's pack
    let (mut w, _, scroll) = scholar(0, Buc::Blessed);
    w.set_oc_name_known(K::SCR_IDENTIFY, false);
    w.player_gold = 7;
    let said = read(&mut w, scroll);
    let rest = "You have already identified the rest of your possessions.";
    assert_eq!(said[1..], ["This is an identify scroll.", rest]);
}

// ---- the altar ----

fn altar(w: &mut SimulationWorld) {
    let align = Alignment::Neutral;
    w.level.set_tile(w.hero_coord(), Tile::Altar { align });
}

fn drop(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Drop(item))
}

#[test]
fn an_altar_shows_the_curse_state_and_names_follow() {
    let t = oracle::load("altar-drop");
    let mut w = hero();
    oracle::hero_from_header(&mut w, &t);
    w.knows_role(RoleId::Valkyrie);
    altar(&mut w);
    let pack = [
        (K::DAGGER, Buc::Blessed, 0, 1),
        (K::ARROW, Buc::Cursed, 0, 3),
        (K::SPEAR, Buc::Uncursed, 0, 1),
        (K::CROSSBOW_BOLT, Buc::Blessed, 1, 2),
        (K::DENTED_POT, Buc::Cursed, 0, 1),
        (K::BLINDFOLD, Buc::Uncursed, 0, 1),
        (K::GOLD_PIECE, Buc::Cursed, 0, 7),
    ];
    let pack = pack.map(|(kind, buc, spe, quantity)| {
        let id = carry_spe(&mut w, kind, buc, spe);
        w.arena.items[id].quantity = quantity;
        id
    });
    for id in pack {
        w.observe_object(id); // `i` shows the pack to her
    }
    let [dagger, arrows, spear, bolts, pot, blindfold, gold] = pack;
    assert!(w.conducts.atheist);
    let mut said = Vec::new();
    said.extend(drop(&mut w, dagger));
    assert!(!w.conducts.atheist, "C's gnostic conduct");
    said.extend(drop(&mut w, arrows));
    said.extend(drop(&mut w, spear));
    said.extend(drop(&mut w, bolts));
    let item = index(&w, blindfold);
    said.extend(act(&mut w, ActionAst::PutOn { item, hand: None }));
    said.extend(drop(&mut w, pot));
    let item = index(&w, blindfold);
    said.extend(act(&mut w, ActionAst::TakeOff(item)));
    said.extend(drop(&mut w, gold));
    said.extend(drop(&mut w, blindfold));
    assert_eq!(said, oracle::messages(&t));
    assert_eq!(w.arena.items[gold].buc, Buc::Uncursed);

    let list = t.events.iter().filter_map(|e| match e {
        TraceEvent::Win(l) => Some(l.clone()),
        _ => None,
    });
    let names = list.skip_while(|l| l != "Things that are here:").skip(1);
    // not modelled: C's order of a pile, the last one dropped on top; the
    // engine's is the arena's
    let pile = [blindfold, gold, pot, bolts, spear, arrows, dagger];
    assert_eq!(w.arena.items_at_floor(w.hero_coord()).len(), pile.len());
    let shown: Vec<_> = pile.iter().map(|id| w.doname(*id)).collect();
    assert_eq!(shown, names.collect::<Vec<_>>());
}

#[test]
fn a_blind_hero_learns_nothing_at_an_altar() {
    let mut w = hero();
    altar(&mut w);
    let ring = carry_spe(&mut w, K::RIN_HUNGER, Buc::Cursed, 0);
    let gold = carry_spe(&mut w, K::GOLD_PIECE, Buc::Cursed, 0);
    w.hero.afflictions.transient.blinded = 10;
    assert!(drop(&mut w, ring).is_empty());
    assert!(!w.arena.items[ring].obj.bknown);
    assert!(w.conducts.atheist);
    drop(&mut w, gold);
    assert_eq!(w.arena.items[gold].buc, Buc::Cursed);
}

#[test]
fn a_hallucinating_hero_does_not_trust_the_flash() {
    let mut w = hero();
    altar(&mut w);
    let cursed = carry_spe(&mut w, K::DAGGER, Buc::Cursed, 0);
    let plain = carry_spe(&mut w, K::DAGGER, Buc::Uncursed, 0);
    w.hero.afflictions.transient.hallucinating = 10;
    assert!(w.hallucination());
    drop(&mut w, cursed);
    drop(&mut w, plain);
    let bknown = |id: ItemId| w.arena.items[id].obj.bknown;
    assert_eq!((bknown(cursed), bknown(plain)), (false, true));
}

// ---- the unicorn ----

const GRAY: &str = "gray unicorn";
const WHITE: &str = "white unicorn";
const BLACK: &str = "black unicorn";

/// A hero of `align` with a hostile unicorn next to her, east.
fn unicorn(name: &str, align: Alignment) -> (SimulationWorld, ActorId) {
    let mut w = hero();
    let pid = w.player_id;
    w.arena.actors[pid].alignment = align;
    let at = Coord::new_unchecked(11, 5);
    let mon = w.spawn_monster_by_name(name, at).unwrap();
    w.arena.actors[mon].is_peaceful = false;
    (w, mon)
}

fn throw(w: &mut SimulationWorld, id: ItemId, dir: Direction) -> Vec<String> {
    let throw = ActionAst::Throw {
        item: index(w, id),
        count: None,
        shotlimit: None,
        dir: Some(dir),
    };
    act(w, throw)
}

/// What C drew between the direction of each throw and the monsters' moves,
/// and the lines it said there.
fn throws(t: &Trace) -> Vec<(Vec<Draw>, Vec<String>)> {
    let mut throws: Vec<(Vec<Draw>, Vec<String>)> = Vec::new();
    let mut hers = false;
    for e in &t.events {
        match e {
            TraceEvent::Ask(l) if l == "In what direction?" => {
                throws.push(Default::default());
                hers = true;
            }
            TraceEvent::Rng(d) if hers => {
                let ends = ["distfleeck", "mcalcmove", "maybe_generate_rnd_mon"];
                hers = !ends.iter().any(|s| d.site.starts_with(s));
                if hers {
                    throws.last_mut().unwrap().0.push(d.clone());
                }
            }
            TraceEvent::Msg(l) if hers => throws.last_mut().unwrap().1.push(l.clone()),
            _ => {}
        }
    }
    throws
}

/// C's draws as the raw ones behind them.
fn raw(draws: &[Draw]) -> Vec<u64> {
    let raw = |d: &Draw| match d.func.as_str() {
        "rnd" => d.result as u64 - 1,
        "rn2" => d.result as u64,
        other => panic!("{other}"),
    };
    draws.iter().map(raw).collect()
}

#[test]
fn every_gift_to_a_unicorn_is_the_traces() {
    let t = oracle::load("unicorn-gems");
    let mut w = hero();
    oracle::hero_from_header(&mut w, &t);
    w.level.no_teleport = true;
    let gems = [
        K::RUBY,
        K::WORTHLESS_RED_GLASS,
        K::EMERALD,
        K::WORTHLESS_GREEN_GLASS,
        K::AMETHYST,
        K::WORTHLESS_VIOLET_GLASS,
    ]
    .map(|kind| {
        let id = carry_spe(&mut w, kind, Buc::Uncursed, 0);
        w.arena.items[id].quantity = 2;
        id
    });
    w.makeknown(K::RUBY);
    w.makeknown(K::WORTHLESS_RED_GLASS);
    for (gem, name) in [(2, "Alpha"), (3, "Beta")] {
        let (item, name) = (index(&w, gems[gem]), name.into());
        act(&mut w, ActionAst::CallType { item, name });
    }
    let places =
        [(GRAY, 9, Direction::West), (WHITE, 11, Direction::East)].map(|(name, x, dir)| {
            let at = Coord::new_unchecked(x, 5);
            let mon = w.spawn_monster_by_name(name, at).unwrap();
            w.arena.actors[mon].is_peaceful = true;
            (mon, at, dir)
        });
    let expected = throws(&t);
    assert_eq!(expected.len(), 12);
    let mut expected = expected.into_iter();
    for gem in gems {
        for (mon, _, dir) in places {
            for (mon, at, _) in places {
                w.arena.actors[mon].coord = at; // C's could not move
            }
            let (draws, want) = expected.next().unwrap();
            w.attach_raw(raw(&draws));
            let said = throw(&mut w, gem, dir);
            assert_eq!(said[..want.len()], want, "{said:?}");
            assert!(w.arena.actors[mon].is_peaceful);
        }
    }
    assert_eq!(w.player_luck.to_string(), t.end["luck"]);
}

/// Luck after the gift of `kind`, with the raw draws `next`, and the line.
fn gift(
    (name, align): (&str, Alignment),
    kind: K,
    knows: fn(&mut SimulationWorld, K, ItemId),
    next: u64,
) -> (i32, String, bool) {
    let (mut w, mon) = unicorn(name, align);
    let gem = carry_spe(&mut w, kind, Buc::Uncursed, 0);
    knows(&mut w, kind, gem);
    w.level.no_teleport = true;
    w.attach_raw(vec![next; 1]);
    let said = throw(&mut w, gem, Direction::East);
    assert!(said[0].starts_with(&format!("The {name} catches the ")));
    assert!(w.arena.actors[mon].is_peaceful);
    let taken = w.arena.items[gem].location == ItemLocation::CarriedBy(mon);
    (w.player_luck, said[1].clone(), taken)
}

/// Both a unicorn of her alignment and others, for each alignment.
const BUDDIES: [(&str, Alignment); 3] = [
    (WHITE, Alignment::Lawful),
    (GRAY, Alignment::Neutral),
    (BLACK, Alignment::Chaotic),
];
const STRANGERS: [(&str, Alignment); 3] = [
    (WHITE, Alignment::Chaotic),
    (GRAY, Alignment::Lawful),
    (BLACK, Alignment::Neutral),
];

fn each_gift(
    knows: fn(&mut SimulationWorld, K, ItemId),
    buddy: i32,
    sides: i32,
    glass: (&str, bool),
) {
    for who in BUDDIES {
        let (luck, line, taken) = gift(who, K::EMERALD, knows, 0);
        let want = format!("The {} gratefully accepts your gift.", who.0);
        assert_eq!((luck, line, taken), (buddy, want, true));
    }
    for who in STRANGERS {
        for roll in 0..sides {
            let (luck, line, taken) = gift(who, K::EMERALD, knows, roll as u64);
            let want = format!("The {} hesitatingly accepts your gift.", who.0);
            assert_eq!((luck, line, taken), (roll - sides / 2, want, true));
        }
    }
    for who in BUDDIES.into_iter().chain(STRANGERS) {
        let (luck, line, taken) = gift(who, K::WORTHLESS_GREEN_GLASS, knows, 0);
        let want = format!("The {} {}.", who.0, glass.0);
        assert_eq!((luck, line, taken), (0, want, glass.1));
    }
}

#[test]
fn an_identified_gem_is_worth_the_most_luck() {
    let knows = |w: &mut SimulationWorld, kind, _| w.makeknown(kind);
    let junk = ("is not interested in your junk", false);
    each_gift(knows, 5, 7, junk);
}

#[test]
fn a_gem_she_has_a_name_for_is_a_guess() {
    let junk = ("is not interested in your junk", false);
    let called = |w: &mut SimulationWorld, kind: K, gem| {
        let (item, name) = (index(w, gem), "Alpha".into());
        act(w, ActionAst::CallType { item, name });
        assert!(w.oc_uname(kind).is_some());
    };
    each_gift(called, 2, 3, junk);
    let named = |w: &mut SimulationWorld, _, gem: ItemId| {
        w.arena.items[gem].obj.oname = Some("Alpha".into());
    };
    each_gift(named, 2, 3, junk);
    // a known type of a gem she never saw is no identified gem
    let unseen = |w: &mut SimulationWorld, kind, gem: ItemId| {
        w.makeknown(kind);
        w.arena.items[gem].obj.dknown = false;
        w.hero.afflictions.transient.blinded = 10;
    };
    let (mut w, mon) = unicorn(GRAY, Alignment::Neutral);
    let gem = carry_spe(&mut w, K::EMERALD, Buc::Uncursed, 0);
    unseen(&mut w, K::EMERALD, gem);
    throw(&mut w, gem, Direction::East);
    assert_eq!(w.player_luck, 1);
    assert!(w.arena.actors[mon].is_peaceful);
}

#[test]
fn an_unknown_gem_or_glass_is_taken() {
    let knows = |_: &mut SimulationWorld, _, _| {};
    let glass = ("graciously accepts your gift", true);
    each_gift(knows, 1, 3, glass);
}

#[test]
fn a_stone_and_a_shot_are_attacks_and_a_tame_unicorn_drops_the_gem() {
    let caught = |said: Vec<String>| said.iter().any(|l| l.contains(" catches "));
    for kind in [K::ROCK, K::FLINT, K::LUCKSTONE] {
        let (mut w, _) = unicorn(GRAY, Alignment::Neutral);
        let stone = carry_spe(&mut w, kind, Buc::Uncursed, 0);
        assert!(!caught(throw(&mut w, stone, Direction::East)), "{kind:?}");
    }
    let (mut w, _) = unicorn(GRAY, Alignment::Neutral);
    let sling = carry_spe(&mut w, K::SLING, Buc::Uncursed, 0);
    w.setworn(Some(sling), WornMask::W_WEP);
    let ruby = carry_spe(&mut w, K::RUBY, Buc::Uncursed, 0);
    assert!(!caught(throw(&mut w, ruby, Direction::East)));
    // a horse is no unicorn
    let (mut w, _) = unicorn("horse", Alignment::Neutral);
    let ruby = carry_spe(&mut w, K::RUBY, Buc::Uncursed, 0);
    assert!(!caught(throw(&mut w, ruby, Direction::East)));

    let (mut w, mon) = unicorn(GRAY, Alignment::Neutral);
    w.arena.actors[mon].is_tame = true;
    let ruby = carry_spe(&mut w, K::RUBY, Buc::Uncursed, 0);
    let said = throw(&mut w, ruby, Direction::East);
    let look = w.oc_descr(K::RUBY).unwrap();
    let want = format!("The gray unicorn catches and drops the {look} gem.");
    assert_eq!(said[0], want);
    assert_eq!(w.player_luck, 0);
    let floor = matches!(w.arena.items[ruby].location, ItemLocation::Floor(_));
    assert!(floor);
}

#[test]
fn the_unicorn_leaves_as_in_the_trace() {
    let t = oracle::load("unicorn-leaves");
    let expected = throws(&t);
    let [(draws, want)] = &expected[..] else {
        panic!("{expected:?}");
    };
    let mut w = hero();
    for (x, y) in (1..79).flat_map(|x| (0..21).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Stone);
    }
    for x in 10..=45 {
        w.level.set_tile(Coord::new_unchecked(x, 5), Tile::Room);
    }
    oracle::hero_from_header(&mut w, &t);
    let at = Coord::new_unchecked(11, 5);
    let mon = w.spawn_monster_by_name(GRAY, at).unwrap();
    w.arena.actors[mon].is_peaceful = true;
    let ruby = carry_spe(&mut w, K::RUBY, Buc::Uncursed, 0);
    show(&mut w, K::RUBY, "red");
    // the monster's own move would hide where it went
    w.arena.actors[mon].speed = 0;
    w.attach_raw(raw(draws));
    let said = throw(&mut w, ruby, Direction::East);
    assert_eq!(said[..2], want[..2]);
    assert_eq!(w.player_luck.to_string(), t.end["luck"]);
    let last = draws.iter().rev().find(|d| d.func == "rnd").unwrap();
    assert_eq!(w.arena.actors[mon].coord.x as i64, last.result);
    // the engine's hero sees 8 squares far (world.rs compute_perception),
    // C's the whole lit corridor: "vanishes and reappears farther away."
    assert_eq!(
        want[2],
        "The gray unicorn vanishes and reappears farther away."
    );
    assert_eq!(said[2], "The gray unicorn vanishes!");
}

#[test]
fn she_sees_where_the_unicorn_comes_back() {
    let arrive = |x: usize, y: usize, blind: bool| {
        let (mut w, mon) = unicorn(GRAY, Alignment::Neutral);
        for (x, y) in (2..=30).flat_map(|x| (1..=12).map(move |y| (x, y))) {
            w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
        w.arena.actors[mon].speed = 0;
        let ruby = carry_spe(&mut w, K::RUBY, Buc::Uncursed, 0);
        if blind {
            w.hero.afflictions.transient.blinded = 10;
        }
        // the gift, then rnd(79) and rn2(21) of rloc
        w.attach_raw(vec![x as u64 - 1, y as u64]);
        let said = throw(&mut w, ruby, Direction::East);
        assert_eq!(w.arena.actors[mon].coord, Coord::new_unchecked(x, y));
        said.last().unwrap().clone()
    };
    let back = |place: &str| format!("The gray unicorn vanishes and reappears{place}.");
    assert_eq!(arrive(9, 4, false), back(" next to you"));
    assert_eq!(arrive(14, 8, false), back(" close by"));
    assert_eq!(arrive(17, 11, false), back(" farther away"));
    assert_eq!(arrive(29, 5, false), "The gray unicorn vanishes!");
    // a blind hero sees neither the gift taken nor the unicorn leave
    assert!(arrive(9, 4, true).contains(" catches "));
}

#[test]
fn a_telepath_is_not_told_twice() {
    // worn.c: an amulet of ESP senses it wherever it goes while she is blind
    let (mut w, mon) = unicorn(GRAY, Alignment::Neutral);
    w.set_intrinsic(Prop::Telepat, nethacked_data::props::intrinsic::FROMOUTSIDE);
    w.hero.afflictions.transient.blinded = 10;
    w.arena.actors[mon].speed = 0;
    let ruby = carry_spe(&mut w, K::RUBY, Buc::Uncursed, 0);
    w.attach_raw(vec![8, 4]);
    let said = throw(&mut w, ruby, Direction::East);
    let back = "The gray unicorn vanishes and reappears next to you.";
    assert_eq!(said.last().unwrap(), back, "{said:?}");
}

#[test]
fn the_question_is_asked_in_ukrainian() {
    let (mut w, _, scroll) = scholar(3, Buc::Blessed);
    w.set_locale(Locale::Uk);
    rolls(&mut w, &[2]);
    read(&mut w, scroll);
    let question = w.pending_question().unwrap();
    assert!(question.text.starts_with("Що ви хочете"), "{question:?}");
}

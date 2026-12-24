//! Card R1 of M6c: the ritual at the vibrating square, against C's own games.

#[allow(dead_code)]
#[path = "support/bill.rs"]
mod bill;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/turn.rs"]
mod turn;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ItemId;
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_dungeon::room::rtype::CANDLESHOP;
use nethacked_sim::oracle::{self, replay_turns_from, Trace, TurnReport};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Coord, Direction, DoorState, Tile, TrapType};
use serde_json::Value;

use walk::{at, drop_at, give, room, set_trap, spawn, HERO};

const HERE: Coord = Coord::new_unchecked(HERO.0, HERO.1);

/// C's level above the sanctum with its square, which the loader does not
/// hold.
fn on_the_level(w: &mut SimulationWorld) {
    (w.moveloop.debug_hunger, w.moveloop.debug_mongen) = (true, true);
    w.current_branch = BranchId::Gehennom;
    w.dungeon.dungeons[BranchId::Gehennom as usize].num_dunlevs = 20;
    w.depth = 19;
    w.vibrating_square = Some(Coord::new_unchecked(55, 10));
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let at = line.find(key).unwrap() + key.len();
    line[at..].split(' ').next().unwrap()
}

/// `hero moves=` of the turn after `last`, of a hero who stood still in it.
fn one_turn_later(last: &str) -> String {
    let mut track: Value = serde_json::from_str(field(last, " track=")).unwrap();
    let sq = track["sq"].as_array_mut().unwrap();
    let here = sq
        .last()
        .cloned()
        .unwrap_or_else(|| serde_json::json!([55, 10]));
    sq.push(here);
    let n = sq.len();
    (track["cnt"], track["pnt"]) = (n.into(), n.into());
    let moves: i64 = field(last, "moves=").parse().unwrap();
    format!("hero moves={} track={track}", moves + 1)
}

/// C reads the Book in two turns: the first is `study_book`'s, the second its
/// occupation `learn` (spell.c). The engine has no study time (M7), so the
/// first turn goes before the command, as one of waiting; every draw of C stays.
fn study_apart(text: &str) -> String {
    let (mut out, mut last): (Vec<String>, String) = (Vec::new(), String::new());
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        if line.starts_with("hero ") && line.contains(" track=") {
            last = line.to_string();
        }
        if line != "msg You begin to recite the runes." {
            out.push(line.to_string());
            continue;
        }
        let read = out.iter().rposition(|l| l == "cmd key r").unwrap();
        let mut asked = out.split_off(read);
        out.push("cmd key s".into());
        for draw in lines.by_ref() {
            out.push(draw.to_string());
            if draw.starts_with("rng rn2(79)") {
                break; // C: u_wipe_engr's, the last draw of a turn
            }
        }
        out.push(one_turn_later(&last));
        out.append(&mut asked);
        out.push(line.to_string());
    }
    out.join("\n")
}

/// C's `begin_burn` takes the fuel of a lit Candelabrum from its `age` and
/// puts it in a timer (timeout.c, M7): here both are its `age`, as when she
/// lit it.
fn fuel_unburnt(text: &str) -> String {
    let burning = r#","timed":1,"timers":[[4,"#;
    let mut fuel = None;
    let line = |line: &str| {
        let Some((before, rest)) = line.split_once(burning) else {
            return line.to_string();
        };
        let (when, after) = rest.split_once("]]").unwrap();
        let lit: i64 = field(line, "moves=").parse::<i64>().unwrap() - 1;
        let fuel = *fuel.get_or_insert(75 + when.parse::<i64>().unwrap() - lit);
        let age = format!(r#""dknown":1,"age":{fuel},"#);
        before.replace(r#""dknown":1,"age":75,"#, &age) + after
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// The kit writes the level's flags and its stairs once, at the beginning. So
/// `mkundead`'s `level.flags.graveyard` is there from the start, and the stairs
/// come with their square, STAIRS (26) and LA_DOWN (2).
fn level_kept(text: &str) -> String {
    let square = "sq 55 10 typ=26 flags=2 lit=1 trap={}";
    let stair = format!("{square}\nlevel stair 55,10 up=0 ladder=0 to=1,20 traversed=0");
    text.replacen(r#""graveyard":0"#, r#""graveyard":1"#, 1)
        .replace(square, &stair)
}

/// The trace without its commands before the Book is read: what they made is
/// the world the replay begins in.
fn from_the_read(text: &str) -> String {
    let read = text.find("cmd key r").unwrap();
    let (before, after) = text.split_at(text[..read].rfind("cmd key s").unwrap());
    let said = |l: &&str| {
        !["cmd ", "ask ", "msg ", "rng "]
            .iter()
            .any(|t| l.starts_with(t))
    };
    before.lines().filter(said).collect::<Vec<_>>().join("\n") + "\n" + after
}

fn trace(name: &str) -> String {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let text = std::fs::read_to_string(format!("{dir}/rit-{name}.trace")).unwrap();
    level_kept(&fuel_unburnt(&study_apart(&text)))
}

fn replay(text: &str) -> TurnReport {
    let t: Trace = oracle::parse(text).unwrap();
    replay_turns_from(&t, on_the_level)
}

fn agrees(r: &TurnReport) -> bool {
    r.difference.is_none() && r.stopped.is_none() && r.played > 0 && r.agreed == r.played
}

// C: spell.c deadbook, apply.c use_bell, use_candelabrum, use_candle, mklev.c mkinvokearea
#[test]
fn the_ritual_replays_as_c_played_it() {
    let whole = [
        ("bell-first", 6),
        ("book-first", 6),
        ("candelabrum-off", 3),
        ("cursed-bell", 6),
        ("cursed-candelabrum", 6),
        ("four-candles", 6),
        ("invoke", 8),
        ("no-bell", 11),
        ("no-candles", 5),
        ("stale-bell", 12),
        ("unlit", 5),
    ];
    for (name, commands) in whole {
        let r = replay(&trace(name));
        assert!(
            agrees(&r) && r.played == commands,
            "{name}: {}",
            r.summary()
        );
    }
    let r = replay(&from_the_read(&trace("book-off")));
    assert!(agrees(&r) && r.played == 3, "book-off: {}", r.summary());
}

/// An uncursed Bell off the square is C's `findit` (detect.c, M7): it finds a
/// trap and teaches the Bell, and the replay stops at that draw.
#[test]
fn an_uncursed_bell_off_the_square_waits_for_findit() {
    for (name, before) in [("bell-off", 0), ("book-off", 2)] {
        let r = replay(&trace(name));
        let d = r.difference.expect(name);
        assert_eq!((d.command, r.agreed), (before, before), "{name}");
        assert!(d.text.ends_with("at exercise attrib.c:509"), "{}", d.text);
    }
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let text = |e: GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    let events = w.step_player_action(action);
    events.into_iter().filter_map(text).collect()
}

fn apply(w: &mut SimulationWorld, obj: ItemId) -> Vec<String> {
    let index = w.invent().iter().position(|i| *i == obj).unwrap();
    act(w, ActionAst::Apply(index))
}

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8) -> ItemId {
    let obj = give(w, w.player_id, kind);
    let item = &mut w.arena.items[obj];
    (item.buc, item.enchantment, item.obj.age) = (buc, spe, 400);
    obj
}

/// A quiet room on the level above the sanctum; the hero is on the square or
/// off it, with a Candelabrum of `spe` candles.
fn hero(on_square: bool, spe: i8) -> (SimulationWorld, ItemId) {
    let mut w = room();
    turn::quiet(&mut w);
    support_made::stand_at_invocation(&mut w);
    w.vibrating_square = Some(if on_square { HERE } else { at(6, 6) });
    let holder = carry(&mut w, K::CANDELABRUM_OF_INVOCATION, Buc::Uncursed, spe);
    (w, holder)
}

fn candles(w: &mut SimulationWorld, quan: u32) -> ItemId {
    let obj = carry(w, K::WAX_CANDLE, Buc::Uncursed, 0);
    w.arena.items[obj].quantity = quan;
    obj
}

// C: apply.c use_candelabrum
#[test]
fn a_candelabrum_does_not_burn_everywhere() {
    let lit = |on, change: fn(&mut SimulationWorld, ItemId)| {
        let (mut w, holder) = hero(on, 7);
        change(&mut w, holder);
        let said = apply(&mut w, holder);
        let o = &w.arena.items[holder].obj;
        (said.concat(), o.lamplit, o.age, o.known)
    };
    let (said, burns, age, known) = lit(true, |_, _| {});
    assert!(said.contains("glows with a strange light!"), "{said}");
    assert!(burns && known && age == 400);
    let (said, burns, age, known) = lit(false, |w, h| w.arena.items[h].obj.age = 401);
    assert!(
        said.ends_with("The candles are being rapidly consumed!"),
        "{said}"
    );
    assert!(burns && !known && age == 201);
    let flicker = "The candles flicker for a moment, then die.";
    let (said, burns, ..) = lit(true, |w, h| w.arena.items[h].buc = Buc::Cursed);
    assert_eq!((said.as_str(), burns), (flicker, false));
}

// C: apply.c use_candle
#[test]
fn a_stack_is_split_at_the_room_there_is() {
    let (mut w, holder) = hero(true, 4);
    let stack = candles(&mut w, 5);
    w.arena.items[stack].obj.age = 100;
    let turn = w.scheduler.turn;
    assert_eq!(apply(&mut w, stack), [""; 0]);
    let Some(PendingQuestion::Candle(q)) = &w.pending else {
        panic!("no question")
    };
    assert_eq!(q.prompt, "Attach your candles to your candelabrum?");
    assert_eq!(w.scheduler.turn, turn);
    assert_eq!(
        act(&mut w, ActionAst::Answer(Reply::Yes)),
        [
            "You attach 3 more candles to the candelabrum.",
            "The candelabrum now has seven candles attached.",
        ]
    );
    assert_eq!(w.arena.items[stack].quantity, 2);
    let it = &w.arena.items[holder];
    assert_eq!((it.enchantment, it.obj.age), (7, 100)); // the shorter burns
    assert!(w.scheduler.turn > turn);
}

// C: apply.c use_candle, use_lamp
#[test]
fn a_refused_candle_burns_by_itself_and_goes_out_when_it_is_attached() {
    let (mut w, holder) = hero(true, 0);
    let candle = candles(&mut w, 1);
    apply(&mut w, candle);
    act(&mut w, ActionAst::Answer(Reply::No));
    assert!(w.arena.items[candle].obj.lamplit && w.pending.is_none());
    apply(&mut w, candle);
    let said = act(&mut w, ActionAst::Answer(Reply::Yes));
    let attached = "You attach 1 candle to the candelabrum.";
    assert_eq!(said, [attached, "It goes out."]);
    apply(&mut w, holder);
    let more = candles(&mut w, 2);
    w.arena.items[more].obj.unpaid = true;
    apply(&mut w, more);
    let said = act(&mut w, ActionAst::Answer(Reply::Yes));
    assert_eq!(said[1], "The new candles magically ignite!");
    assert!(
        said[2].contains("You burn them, you bought them!"),
        "{said:?}"
    );
    assert_eq!(w.arena.items[holder].enchantment, 3);
    w.plight.uswallow = true;
    let more = candles(&mut w, 1);
    assert_eq!(
        apply(&mut w, more)[0],
        "You don't have enough elbow-room to maneuver."
    );
}

// C: detect.c openit, openone; apply.c use_bell
#[test]
fn a_blessed_bell_opens_what_is_near() {
    let mut w = hero(false, 0).0;
    let bell = carry(&mut w, K::BELL_OF_OPENING, Buc::Blessed, 3);
    assert_eq!(apply(&mut w, bell)[1..], ["Nothing happens."]);
    let near = |dx: usize| at(HERO.0 + dx, HERO.1);
    let chest = drop_at(&mut w, near(1), K::CHEST);
    w.arena.items[chest].locked = true;
    assert_eq!(apply(&mut w, bell)[1..], ["Something opens..."]);
    assert!(!w.arena.items[chest].locked);
    w.arena.items[chest].locked = true;
    let (state, trapped) = (DoorState::Locked, false);
    w.level.set_tile(near(2), Tile::Door { state, trapped });
    set_trap(&mut w, at(HERO.0, HERO.1 + 1), TrapType::Pit);
    w.level
        .traps
        .get_mut(&at(HERO.0, HERO.1 + 1))
        .unwrap()
        .tseen = false;
    assert_eq!(apply(&mut w, bell)[1..], ["Things open around you..."]);
    let open = DoorState::Open;
    assert!(matches!(w.level.get_tile(near(2)), Tile::Door { state, .. } if *state == open));
    assert!(w.level.traps[&at(HERO.0, HERO.1 + 1)].tseen);
}

// C: spell.c deadbook, deadbook_pacify_undead
#[test]
fn the_book_away_from_the_square_calms_or_warns() {
    let read = |buc, on| {
        let mut w = hero(on, 0).0;
        let book = carry(&mut w, K::SPE_BOOK_OF_THE_DEAD, buc, 0);
        let zombie = spawn(&mut w, M::GNOME_ZOMBIE, at(HERO.0 + 3, HERO.1));
        let index = w.invent().iter().position(|i| *i == book).unwrap();
        let said = act(&mut w, ActionAst::Read(index));
        (said.join(" "), w.arena.actors[zombie].is_peaceful)
    };
    assert!(read(Buc::Blessed, false).1);
    let (said, calm) = read(Buc::Uncursed, false);
    let lines = [
        "Your ancestors are annoyed with you!",
        "The headstones in the cemetery begin to move!",
        "Oh my!  Your name appears in the book!",
    ];
    assert!(!calm && lines.iter().any(|l| said.contains(l)), "{said}");
    let (said, _) = read(Buc::Uncursed, true);
    assert!(said.contains("A chill runs down your spine."), "{said}");
    assert!(said.contains("You hear a faint chime..."), "{said}");
}

// C: hack.c invocation_message, domove_core; teleport.c teleds
#[test]
fn the_square_vibrates_under_her_step_and_where_she_is_teleported() {
    let (mut w, holder) = hero(true, 7);
    w.arena.items[holder].obj.lamplit = true;
    let hero = w.player_id;
    w.arena.actors[hero].coord = at(HERO.0 - 1, HERO.1);
    let said = act(&mut w, ActionAst::Move(Direction::East)).concat();
    let feels = "You feel a strange vibration under your ";
    assert!(said.contains(feels), "{said}");
    assert!(w.plight.uevent.uvibrated);
    w.arena.actors[hero].coord = at(HERO.0 - 1, HERO.1);
    let mut events = Vec::new();
    w.teleds(HERE, &mut events);
    let said = format!("{events:?}");
    assert!(said.contains(feels), "{said}");
    let answer = "The candelabrum glows with a strange light!";
    assert!(said.contains(answer), "{said}");
}

// C: shk.c special_stock, `is_izchak(shkp, TRUE) && !u.uevent.invoked`
#[test]
fn izchak_says_why_he_takes_no_candelabrum_until_the_invocation() {
    let (mut w, holder) = hero(false, 4);
    let shk = bill::shopkeeper(&mut w, at(HERO.0 + 1, HERO.1));
    w.level.flags.has_town = true;
    let eshk = w.arena.actors[shk].mon.eshk.as_mut().unwrap();
    (eshk.shoptype, eshk.shknam) = (CANDLESHOP.into(), "Izchak".into());
    let mut refused = |invoked| {
        w.plight.uevent.invoked = invoked;
        let mut events = Vec::new();
        assert!(w.special_stock(holder, shk, false, &mut events));
        format!("{events:?}")
    };
    let before = refused(false);
    assert!(
        before.contains("I'd hang onto that if I were you."),
        "{before}"
    );
    assert!(
        before.contains("You'll need 3 more candles to go along with it."),
        "{before}"
    );
    let after = refused(true);
    assert!(
        after.contains("I won't stock that.  Take it out of here!"),
        "{after}"
    );
}

// C: apply.c use_candle, "Attach %s to %s?"
#[test]
fn the_ukrainian_question_of_the_candles_needs_no_other_case() {
    for (n, name) in [(1, "свічка"), (5, "свічка (5 шт.)")] {
        let (mut w, _) = hero(true, 4);
        w.locale = nethacked_i18n::Locale::Uk;
        let stack = candles(&mut w, n);
        apply(&mut w, stack);
        let Some(PendingQuestion::Candle(q)) = &w.pending else {
            panic!("no question")
        };
        assert_eq!(q.prompt, format!("Приєднати це: {name} — сюди: свічник?"));
    }
}

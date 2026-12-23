//! M4 A1: `I`, `C` and `#name`, `\` and `` ` `` at the command API, against
//! the traces `naming`, `object-menus`, `discover-by-use`, `discover-orders`
//! and C's `do_name.c`, `invent.c`, `o_init.c`.

use nethacked_agent::{
    AgentSession, Answer, Command, MenuItem, MenuMode, Prompt, PromptKind, Reply,
};
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_i18n::Messages;
use nethacked_sim::oracle::{self, TraceEvent};
use nethacked_sim::{Buc, Coord, SimulationWorld, Tile, WornMask};
use nethacked_types::Locale;

#[allow(dead_code)]
#[path = "../../nethacked-sim/tests/all/support/bill.rs"]
mod bill;

#[path = "support/object_menus.rs"]
#[allow(dead_code)]
mod object_menus;
use object_menus::{
    ask, counted, hero, new_object, of_prompt, packed, pick, said, show, shown, stage,
};
#[allow(dead_code)]
#[path = "../../nethacked-sim/tests/all/support/one_hero.rs"]
mod one_hero;

const CALL: Command = Command::Call;

fn session(w: SimulationWorld) -> AgentSession {
    AgentSession::new_with_world(w).unwrap()
}

/// A carried object with the next letter, which the hero has looked at.
fn carry(w: &mut SimulationWorld, kind: K) -> ItemId {
    let letter = (b'a' + w.invent().len() as u8) as char;
    let at = ItemLocation::CarriedBy(w.player_id);
    let id = new_object(w, kind, at, Buc::Uncursed, 0);
    w.arena.items[id].obj.invlet = letter;
    id
}

/// An object on the floor that she has not seen from close by.
fn lay(w: &mut SimulationWorld, kind: K, at: Coord) -> ItemId {
    w.level.set_tile(at, Tile::Room);
    let id = new_object(w, kind, ItemLocation::Floor(at), Buc::Uncursed, 0);
    w.arena.items[id].obj.dknown = false;
    w.update_memory();
    id
}

fn east(c: Coord, steps: usize) -> Coord {
    Coord::new_unchecked(c.x + steps, c.y)
}

fn items(p: &Prompt) -> &[MenuItem] {
    match &p.kind {
        PromptKind::Menu { items, .. } => items,
        other => panic!("expected a menu, got {other:?}"),
    }
}

fn texts(p: &Prompt) -> Vec<&str> {
    items(p).iter().map(|i| i.text.as_str()).collect()
}

fn keys(p: &Prompt) -> Vec<&str> {
    items(p).iter().map(|i| i.keys.as_str()).collect()
}

fn page(reply: Reply) -> Vec<String> {
    match ask(reply).kind {
        PromptKind::Page { lines } => lines,
        other => panic!("expected a page, got {other:?}"),
    }
}

fn text(line: &str) -> Answer {
    Answer::Text(line.into())
}

/// The turn, the hero's energy and the state of the game's draws.
fn clock(w: &SimulationWorld) -> (u64, u32, String) {
    let rng = serde_json::to_string(&w.rng).unwrap();
    (w.scheduler.turn, w.scheduler.hero_energy, rng)
}

/// The answer to `docallcmd`'s menu that picks the row with the key `key`.
fn what(s: &mut AgentSession, key: &str) -> Answer {
    pick(&ask(s.command(CALL, &[])), key)
}

/// Runs `C` with the row of `key`, then `answers`.
fn call(s: &mut AgentSession, key: &str, answers: &[Answer]) -> Reply {
    let mut all = vec![what(s, key)];
    all.extend_from_slice(answers);
    s.command(CALL, &all)
}

const ROWS: [&str; 6] = [
    "a monster",
    "a particular object in inventory",
    "the type of an object in inventory",
    "the type of an object upon the floor",
    "the type of an object on discoveries list",
    "record an annotation for the current level",
];

#[test]
fn the_call_menu_has_c_s_rows_and_keys() {
    let mut w = hero();
    carry(&mut w, K::DAGGER);
    let mut s = session(w);
    for cmd in [Command::Call, Command::Name] {
        let p = ask(s.command(cmd, &[]));
        assert_eq!(p.id, "select_menu:docallcmd");
        assert_eq!(p.text, "What do you want to name?");
        assert_eq!(texts(&p), ROWS);
        assert_eq!(keys(&p), ["mC", "iy", "on", "f,", "d\\", "al"]);
        let PromptKind::Menu { mode, .. } = p.kind else {
            unreachable!()
        };
        assert_eq!(mode, MenuMode::One);
    }
    // closed without a pick, or left: nothing
    for answer in [Answer::Menu(vec![]), Answer::Cancel] {
        assert!(said(s.command(CALL, &[answer])).is_empty());
    }
}

#[test]
fn an_empty_pack_hides_two_rows() {
    let p = ask(session(hero()).command(CALL, &[]));
    assert_eq!(texts(&p), [ROWS[0], ROWS[3], ROWS[4], ROWS[5]]);
    assert_eq!(keys(&p), ["mC", "f,", "d\\", "al"]);
}

// C: do_name.c docallcmd, dungeon.c donamelevel
#[test]
fn the_last_row_of_the_menu_names_the_level() {
    let mut s = session(hero());
    call(&mut s, "a", &[]);
    let p = ask(s.command(Command::Answer, &[]));
    assert_eq!(p.text, "What do you want to call this dungeon level?");
}

#[test]
fn a_type_called_from_the_pack_shows_its_name() {
    let mut w = hero();
    show(&mut w, K::POT_BOOZE, "ruby");
    let potion = carry(&mut w, K::POT_BOOZE);
    let mut s = session(w);
    let before = clock(s.world());
    let p = ask(call(&mut s, "o", &[]));
    assert_eq!(
        (p.id.as_str(), p.text.as_str()),
        ("getobj:call", "What do you want to call? [a or ?*]")
    );
    let p = ask(call(&mut s, "o", &[Answer::Item('a')]));
    assert_eq!(
        (p.id.as_str(), p.text.as_str()),
        ("getlin:call", "Call a ruby potion:")
    );
    assert_eq!(p.kind, PromptKind::Text);
    assert!(said(call(&mut s, "o", &[Answer::Item('a'), text("juice")])).is_empty());
    assert_eq!(s.world().doname(potion), "a potion called juice");
    assert_eq!(clock(s.world()), before, "no time and no draw");
    // an object takes its own name beside it
    let named = [Answer::Item('a'), text("Bob")];
    let p = ask(call(&mut s, "i", &named[..1]));
    assert_eq!(p.text, "What do you want to name this potion called juice?");
    said(call(&mut s, "i", &named));
    let name = s.world().doname(potion);
    assert_eq!(name, "a potion called juice named Bob");
}

#[test]
fn a_space_clears_the_name_and_escape_keeps_it() {
    let mut w = hero();
    let ring = carry(&mut w, K::RIN_HUNGER);
    let mut s = session(w);
    let answer = |line: Answer| [Answer::Item('a'), line];
    let names = |s: &AgentSession| {
        let w = s.world();
        let uname = w.oc_uname(K::RIN_HUNGER).map(String::from);
        (uname, w.arena.items[ring].obj.oname.clone())
    };
    let both = (Some("Alpha".to_string()), Some("mine".to_string()));
    said(call(&mut s, "o", &answer(text("Alpha"))));
    said(call(&mut s, "i", &answer(text("mine"))));
    assert_eq!(names(&s), both);
    for nothing in [text(""), text("\x1b"), text("\x1bx"), Answer::Cancel] {
        for key in ["o", "i"] {
            assert!(said(call(&mut s, key, &answer(nothing.clone()))).is_empty());
        }
        assert_eq!(names(&s), both);
    }
    for key in ["o", "i"] {
        assert!(said(call(&mut s, key, &answer(text("  ")))).is_empty());
    }
    assert_eq!(names(&s), (None, None));
}

#[test]
fn what_cannot_be_called_is_said() {
    let mut w = hero();
    carry(&mut w, K::DAGGER);
    let mut s = session(w.clone());
    let nothing = Messages::nothing_to("call", Locale::En);
    assert_eq!(said(call(&mut s, "o", &[])), [nothing.as_str()]);
    // gold is never named, but the question comes
    w.player_gold = 5;
    w.arena.items.retain(|_, i| i.name != "dagger");
    let mut s = session(w);
    let p = ask(call(&mut s, "i", &[]));
    assert_eq!(p.text, "What do you want to name? [*]");
    let gold = said(call(&mut s, "i", &[Answer::Item('$')]));
    assert_eq!(gold, ["You cannot name gold."]);

    let mut w = hero();
    for kind in [K::RIN_HUNGER, K::AMULET_OF_YENDOR, K::FAKE_AMULET_OF_YENDOR] {
        carry(&mut w, kind);
    }
    let (ring, fake) = (w.invent()[0], w.invent()[2]);
    let call_it = |w: &SimulationWorld, letter| {
        let mut s = session(w.clone());
        said(call(&mut s, "o", &[Answer::Item(letter)]))
    };
    let dislikes = "The Amulet doesn't like being called names.";
    assert_eq!(call_it(&w, 'b'), [dislikes]);
    assert_eq!(call_it(&w, 'c'), [dislikes]);
    w.arena.items[fake].obj.known = true;
    assert_eq!(call_it(&w, 'c'), ["That is a silly thing to call."]);
    // a ring she took up blind and cannot see: she may try
    w.arena.items[ring].obj.dknown = false;
    w.hero.afflictions.transient.blinded = 50;
    let mut s = session(w.clone());
    let p = ask(call(&mut s, "o", &[]));
    assert_eq!(p.text, "What do you want to call? [*]");
    let unseen = "You would never recognize another one.";
    assert_eq!(call_it(&w, 'a'), [unseen]);
}

#[test]
fn a_discovery_is_renamed_by_its_row() {
    let mut s = session(hero());
    let nothing = said(call(&mut s, "d", &[]));
    assert_eq!(nothing, ["You haven't discovered anything yet..."]);

    let mut w = hero();
    show(&mut w, K::POT_BOOZE, "ruby");
    w.makeknown(K::POT_BOOZE);
    w.makeknown(K::RIN_HUNGER);
    let mut s = session(w);
    let p = ask(call(&mut s, "d", &[]));
    assert_eq!(p.id, "select_menu:rename_disco");
    assert_eq!(p.text, "Pick an object type to name");
    assert_eq!(
        texts(&p)[..3],
        ["Potions", "potion of booze (ruby)", "Rings"]
    );
    assert_eq!(keys(&p), ["", "a", "", "b"]);
    // no prompt tells the number of a type
    let number = K::POT_BOOZE.obj_index().0.to_string();
    let hides_the_number = |p: &Prompt| !serde_json::to_string(p).unwrap().contains(&number);
    assert!(hides_the_number(&p), "{p:?}");
    let row = pick(&p, "a");
    let p = ask(call(&mut s, "d", &[row.clone()]));
    assert_eq!(p.text, "Call a potion of booze:");
    assert!(hides_the_number(&p), "{p:?}");
    said(call(&mut s, "d", &[row, text("grog")]));
    assert_eq!(s.world().oc_uname(K::POT_BOOZE), Some("grog"));
    assert_eq!(s.world().oc_uname(K::RIN_HUNGER), None);
}

#[test]
fn the_floor_is_called_from_afar() {
    let mut w = hero();
    show(&mut w, K::WAN_SLEEP, "ebony");
    let here = w.hero_coord();
    for x in 1..=5 {
        w.level.set_tile(east(here, x), Tile::Room);
    }
    for (kind, steps) in [(K::WAN_SLEEP, 1), (K::RIN_ADORNMENT, 5)] {
        lay(&mut w, kind, east(here, steps));
    }
    let mut s = session(w);
    let p = ask(call(&mut s, "f", &[]));
    assert_eq!(p.id, "getpos:call");
    assert_eq!(p.kind, PromptKind::Position);
    let at = |steps| Answer::Position(east(here, steps));
    let p = ask(call(&mut s, "f", &[at(1)]));
    assert_eq!(p.text, "Call an ebony wand:");
    assert!(said(call(&mut s, "f", &[at(1), text("napper")])).is_empty());
    assert_eq!(s.world().oc_uname(K::WAN_SLEEP), Some("napper"));
    let line = |s: &mut AgentSession, answer| said(call(s, "f", &[answer]));
    let far = "You don't know that ring well enough to name it.";
    assert_eq!(line(&mut s, at(5)), [far]);
    let none = "There doesn't seem to be any object there.";
    assert_eq!(line(&mut s, at(2)), [none]);
    let under = "There doesn't seem to be any object under you.";
    assert_eq!(line(&mut s, at(0)), [under]);
    assert_eq!(line(&mut s, Answer::Cancel), [""], "an escape says nothing");
}

/// The hero of the trace `naming`: what a human Valkyrie knows, and the pack
/// and the floor of its setup.
fn naming_stage() -> SimulationWorld {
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
        show(&mut w, kind, look);
    }
    let pack = [
        K::POT_BOOZE,
        K::DAGGER,
        K::SPE_NOVEL,
        K::FAKE_AMULET_OF_YENDOR,
        K::RIN_PROTECTION,
        K::POT_HEALING,
    ];
    let pack = pack.map(|kind| carry(&mut w, kind));
    w.arena.items[pack[0]].quantity = 3;
    for id in pack {
        w.observe_object(id); // `i` shows the pack to her
    }
    let here = w.hero_coord();
    for x in 1..=8 {
        w.level.set_tile(east(here, x), Tile::Room);
    }
    let darts = lay(&mut w, K::DART, here);
    w.arena.items[darts].quantity = 2;
    lay(&mut w, K::WAN_SLEEP, east(here, 1));
    lay(&mut w, K::RIN_ADORNMENT, east(here, 5));
    w
}

/// One command of a trace: each key and line the player gave answers the
/// prompt before it, and each prompt is compared with what C showed.
struct Replay<'a> {
    s: &'a mut AgentSession,
    cmd: Command,
    answers: Vec<Answer>,
    reply: Reply,
    menu: Vec<String>,
    said: Vec<String>,
    /// The map's cursor while C's `getpos` runs.
    cursor: Option<Coord>,
}

impl<'a> Replay<'a> {
    fn new(s: &'a mut AgentSession, cmd: Command) -> Self {
        let reply = s.command(cmd.clone(), &[]);
        Self {
            s,
            cmd,
            answers: Vec::new(),
            reply,
            menu: Vec::new(),
            said: Vec::new(),
            cursor: None,
        }
    }

    fn prompt(&self) -> Prompt {
        ask(self.reply.clone())
    }

    fn answer(&mut self, answer: Answer) {
        self.answers.push(answer);
        self.reply = self.s.command(self.cmd.clone(), &self.answers);
    }

    /// C's question, under the rows of its menu.
    fn asked(&mut self, text: &str) {
        let p = self.prompt();
        assert_eq!(p.text, text);
        if !self.menu.is_empty() {
            assert_eq!(texts(&p), self.menu);
            self.menu.clear();
        }
    }

    fn key(&mut self, cmd: &str) {
        let (how, arg) = cmd.split_once(' ').unwrap_or((cmd, ""));
        if let Some(at) = self.cursor {
            let x = match arg {
                "h" => at.x - 1,
                "l" => at.x + 1,
                "L" => at.x + 8,
                _ => return self.take_position(at),
            };
            self.cursor = Some(Coord::new_unchecked(x, at.y));
            return;
        }
        match how {
            "pick" => self.answer(pick(&self.prompt(), arg)),
            "yn" => self.answer(Answer::Item(arg.chars().next().unwrap())),
            "line" => self.answer(Answer::Text(arg.into())),
            other => panic!("{other}"),
        }
    }

    fn take_position(&mut self, at: Coord) {
        self.cursor = None;
        self.answer(Answer::Position(at));
    }

    fn event(&mut self, e: &TraceEvent) {
        match e {
            TraceEvent::Cmd(c) => self.key(c),
            TraceEvent::Menu(row) => self.menu.push(row.clone()),
            TraceEvent::Ask(text) => self.asked(text),
            TraceEvent::Msg(l) if l.starts_with("(For instructions") => {
                self.menu.clear(); // the tip about farlook
                assert_eq!(self.prompt().kind, PromptKind::Position);
                self.cursor = Some(self.s.world().hero_coord());
            }
            TraceEvent::Msg(l) if l.starts_with("Move cursor to") => {
                assert_eq!(self.prompt().text, *l);
            }
            // the square under the cursor
            TraceEvent::Msg(_) if self.cursor.is_some() => {}
            TraceEvent::Msg(l) => self.said.push(l.clone()),
            TraceEvent::Win(_) => {}
            other => panic!("{other:?}"),
        }
    }
}

/// Every `C` of the trace: its menus, questions and refusals.
#[test]
fn the_trace_naming_is_replayed() {
    let t = oracle::load("naming");
    let mut s = session(naming_stage());
    let before = clock(s.world());
    let is_c = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(c) if c == "key C");
    let other = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(c) if c == "key i" || c == "key \\");
    let starts = t.events.iter().enumerate().filter(|(_, e)| is_c(e));
    let mut commands = 0;
    for (start, _) in starts {
        let mut r = Replay::new(&mut s, CALL);
        let rest = &t.events[start + 1..];
        for e in rest.iter().take_while(|e| !is_c(e) && !other(e)) {
            r.event(e);
        }
        let (reply, said_in_c) = (r.reply, r.said);
        assert_eq!(said(reply), said_in_c, "command {commands}");
        commands += 1;
    }
    assert_eq!(commands, 14);
    assert_eq!(clock(s.world()), before, "no time and no draw");
    // the list after all that
    let wins = t.events.iter().filter_map(|e| match e {
        TraceEvent::Win(l) => Some(l.clone()),
        _ => None,
    });
    let list = page(s.command(Command::Discoveries, &[]));
    assert_eq!(list, wins.collect::<Vec<_>>());
}

/// The questions of `discover-by-use`, whose effects the sim's
/// `by_use_tests.rs` replays.
#[test]
fn discover_by_use_asks_what_the_trace_asks() {
    let t = oracle::load("discover-by-use");
    let mut w = hero();
    oracle::hero_from_header(&mut w, &t);
    show(&mut w, K::POT_RESTORE_ABILITY, "brilliant blue");
    for (kind, spe) in [
        (K::RIN_PROTECTION, 2),
        (K::RIN_PROTECTION, 1),
        (K::AMULET_OF_CHANGE, 0),
        (K::POT_GAIN_ABILITY, 0),
        (K::POT_RESTORE_ABILITY, 0),
        (K::POT_GAIN_LEVEL, 0),
    ] {
        let id = carry(&mut w, kind);
        w.arena.items[id].enchantment = spe;
    }
    let gain_ability = w.invent()[3];
    w.arena.items[gain_ability].buc = Buc::Blessed;
    w.attach_tape(oracle::draws(&t));
    let mut s = session(w);
    let (mut asks, mut lines) = (Vec::new(), Vec::new());
    let mut run = |cmd: Command, answers: &[Answer]| {
        for n in 0..answers.len() {
            asks.push(ask(s.command(cmd.clone(), &answers[..n])).text);
        }
        lines.extend(said(s.command(cmd, answers)));
    };
    let item = Answer::Item;
    run(Command::PutOn, &[item('a'), Answer::YesNo('r')]);
    run(Command::PutOn, &[item('b')]);
    run(Command::PutOn, &[item('c')]);
    run(Command::Quaff, &[item('d')]);
    run(Command::Quaff, &[item('e')]);
    run(Command::Answer, &[text("fizz")]);
    run(Command::Quaff, &[item('f')]);
    let in_c = t.events.iter().filter_map(|e| match e {
        TraceEvent::Ask(l) => Some(l.clone()),
        _ => None,
    });
    assert_eq!(asks, in_c.collect::<Vec<_>>());
    assert_eq!(lines, oracle::messages(&t));
}

#[test]
fn the_inventory_by_type_filters_by_what_is_known() {
    // two daggers and nine gold pieces, which she has just picked up
    let mut s = session(stage());
    let p = ask(counted(&mut s, 2, Command::Pickup, &[]));
    let daggers = pick(&p, "b");
    s.command(Command::Pickup, &[daggers]);
    counted(&mut s, 9, Command::Pickup, &[]);
    let w = s.world().clone();
    let before = clock(&w);
    for (w, nth, key) in [(w, 0, "a")]
        .into_iter()
        .chain([(1, "b"), (2, "X"), (3, "U"), (4, "P")].map(|(nth, key)| (packed(), nth, key)))
    {
        let mut s = session(w);
        let p = ask(s.command(Command::InventType, &[]));
        let want = shown("I", nth);
        assert_eq!(of_prompt(&p), want[0], "I {nth}");
        let kind = pick(&p, key);
        let list = ask(s.command(Command::InventType, &[kind.clone()]));
        assert_eq!(of_prompt(&list), want[1], "I {nth}, {key}");
        assert_eq!(want.len(), 2);
        // the rows have the letters of the pack; a pick does nothing yet
        let of_row = |i: &MenuItem| i.keys.chars().next();
        let letters: String = items(&list).iter().filter_map(of_row).collect();
        assert!(!letters.is_empty() && items(&list).iter().all(|i| !i.auto));
        let row = pick(&list, &letters[..1]);
        assert!(said(s.command(Command::InventType, &[kind, row])).is_empty());
        if nth == 0 {
            assert_eq!(clock(s.world()), before, "no time and no draw");
        }
    }
    let nothing = said(session(hero()).command(Command::InventType, &[]));
    assert_eq!(nothing, ["You aren't carrying anything."]);
}

/// The same price in the menu of `A` and in the unpaid list of `I`.
// C: objnam.c doname_base:1659, invent.c currency
#[test]
fn one_zorkmid_is_singular_in_both_lists() {
    let mut w = hero();
    let fedora = carry(&mut w, K::FEDORA);
    let dagger = carry(&mut w, K::DAGGER);
    w.setworn(Some(fedora), WornMask::W_ARMH);
    w.set_uwep(Some(dagger));
    let shk = bill::shopkeeper(&mut w, Coord::new_unchecked(2, 2));
    bill::in_shop(&mut w, shk);
    bill::on_bill(&mut w, shk, fedora, 1);
    bill::on_bill(&mut w, shk, dagger, 4);
    assert_eq!(w.unpaid_cost(fedora, nethacked_sim::COST_CONTENTS), 1);
    let mut s = session(w);
    let kinds = ask(s.command(Command::TakeOffAll, &[]));
    let p = ask(s.command(Command::TakeOffAll, &[pick(&kinds, "a")]));
    let row = |p: &Prompt, name: &str| {
        let texts = texts(p).into_iter().map(String::from);
        texts.filter(|t| t.contains(name)).collect::<Vec<_>>()
    };
    let worn = "a fedora (being worn) (unpaid, 1 zorkmid)";
    assert_eq!(row(&p, "fedora"), [worn]);
    assert!(row(&p, "dagger")[0].ends_with(" zorkmids)"));
    let kinds = ask(s.command(Command::InventType, &[]));
    let list = page(s.command(Command::InventType, &[pick(&kinds, "u")]));
    assert!(
        list.iter().any(|l| l.ends_with("     1 zorkmid")),
        "{list:?}"
    );
}

/// C `dounpaid`: one object is told, several fill a window.
#[test]
fn unpaid_objects_are_listed_with_their_prices() {
    let mut w = hero();
    let sack = carry(&mut w, K::SACK);
    let dagger = carry(&mut w, K::DAGGER);
    let shk = bill::shopkeeper(&mut w, Coord::new_unchecked(2, 2));
    bill::in_shop(&mut w, shk);
    bill::on_bill(&mut w, shk, dagger, 4);
    let price = |w: &SimulationWorld, id| {
        let cost = w.unpaid_cost(id, nethacked_sim::COST_NOCONTENTS);
        u32::try_from(cost).unwrap()
    };
    let unpaid = |w: &SimulationWorld| {
        let mut s = session(w.clone());
        let p = ask(s.command(Command::InventType, &[]));
        assert!(texts(&p).contains(&"Unpaid items"), "{p:?}");
        let u = pick(&p, "u");
        let reply = s.command(Command::InventType, &[u.clone()]);
        if matches!(reply, Reply::Ask(_)) {
            let closed = s.command(Command::InventType, &[u, Answer::Cancel]);
            assert!(said(closed).is_empty());
        }
        reply
    };
    let cost = price(&w, dagger);
    let line =
        |letter: char, name: &str, cost: u32| format!("{letter} - {name:<45} {cost:6} zorkmids");
    let one = line('b', "a dagger", cost);
    assert_eq!(said(unpaid(&w)), [one.clone()]);

    let ring = new_object(
        &mut w,
        K::RIN_HUNGER,
        ItemLocation::InContainer(sack),
        Buc::Uncursed,
        0,
    );
    show(&mut w, K::RIN_HUNGER, "ruby");
    bill::on_bill(&mut w, shk, ring, 100);
    let inside = price(&w, ring);
    let bag = w.xname_observe(sack);
    let heading = "Unpaid Weapons".to_string();
    let total = line('*', "Total:", cost + inside);
    let in_bags = "Unpaid Bagged/Boxed items".to_string();
    w.arena.items[sack].obj.cknown = false;
    let contents = line('>', &format!("{bag}'s contents"), inside);
    let want = [&heading, &one, &in_bags, &contents, "", &total].map(String::from);
    assert_eq!(page(unpaid(&w)), want);
    w.arena.items[sack].obj.cknown = true;
    let known = line('>', "a ruby ring", inside);
    let want = [&heading, &one, &in_bags, &known, "", &total].map(String::from);
    assert_eq!(page(unpaid(&w)), want);
    // one in a bag: told only when she has looked into it
    w.subfrombill(dagger, shk, &mut Vec::new());
    assert_eq!(said(unpaid(&w)), [known]);
    w.arena.items[sack].obj.cknown = false;
    let total = line('*', "Total:", inside);
    let want = [&in_bags, &contents, "", &total].map(String::from);
    assert_eq!(page(unpaid(&w)), want);
}

#[test]
fn the_discoveries_are_a_page() {
    let mut s = session(hero());
    let none = said(s.command(Command::Discoveries, &[]));
    assert_eq!(none, ["You haven't discovered anything yet..."]);
    let none = said(s.command(Command::ClassDiscoveries, &[]));
    assert_eq!(none, ["You haven't discovered any items yet."]);

    let t = oracle::load("object-menus");
    let wins = t.events.iter().filter_map(|e| match e {
        TraceEvent::Win(l) => Some(l.clone()),
        _ => None,
    });
    let wins: Vec<String> = wins.collect();
    let all = wins.iter().position(|l| l.starts_with("Discoveries,"));
    let (class, all) = wins.split_at(all.unwrap());
    let mut w = packed();
    for (kind, look) in [
        (K::HELMET, "etched helmet"),
        (K::LEATHER_GLOVES, "fencing gloves"),
    ] {
        show(&mut w, kind, look);
    }
    let mut s = session(w);
    let before = clock(s.world());
    let p = ask(s.command(Command::ClassDiscoveries, &[]));
    assert_eq!(p.id, "select_menu:knownclass");
    assert_eq!([of_prompt(&p)], shown("`", 1)[..]);
    assert_eq!(keys(&p)[..3], ["a)", "b[", "c?"]);
    let armor = pick(&p, "b");
    let list = s.command(Command::ClassDiscoveries, &[armor.clone()]);
    assert_eq!(page(list), class);
    let closed = s.command(Command::ClassDiscoveries, &[armor, Answer::Cancel]);
    assert!(said(closed).is_empty());
    assert!(said(s.command(Command::ClassDiscoveries, &[Answer::Cancel])).is_empty());
    let mut list = page(s.command(Command::Discoveries, &[]));
    // C observes the objects of a menu as its `qsort` first compares them
    // (invent.c:436), so the two potions of one menu come in either order
    let potion = |l: &String| l.starts_with("  potion (");
    let first = list.iter().position(potion).unwrap();
    list[first..first + 2].sort_by(|a, b| b.cmp(a));
    assert_eq!(list, all);
    assert!(said(s.command(Command::Discoveries, &[Answer::Cancel])).is_empty());
    assert_eq!(clock(s.world()), before, "no time and no draw");
}

/// C asks after the prefix `m`; here a count asks.
#[test]
fn a_count_asks_for_the_order_first() {
    let t = oracle::load("discover-orders");
    let menus = |of: &str| {
        let key = |e: &TraceEvent| matches!(e, TraceEvent::Cmd(c) if c == of);
        let prefixed = t
            .events
            .windows(2)
            .position(|e| matches!(&e[0], TraceEvent::Cmd(c) if c == "key m") && key(&e[1]));
        let rest = &t.events[prefixed.unwrap() + 2..];
        let menu = rest.iter().map_while(|e| match e {
            TraceEvent::Menu(l) => Some(l.clone()),
            _ => None,
        });
        menu.collect::<Vec<String>>()
    };
    let mut w = hero();
    w.makeknown(K::POT_BOOZE);
    w.makeknown(K::ELVEN_LEATHER_HELM);
    let mut s = session(w);
    let p = ask(counted(&mut s, 1, Command::Discoveries, &[]));
    assert_eq!(p.text, "Ordering of discoveries");
    assert_eq!(texts(&p), menus("key \\"));
    assert_eq!(keys(&p), ["o", "s", "c", "a"]);
    let across = pick(&p, "a");
    let list = page(s.command(Command::Discoveries, &[across.clone()]));
    assert!(
        list[0].ends_with("alphabetical across all classes"),
        "{list:?}"
    );
    assert_eq!(s.world().discosort, 'a');
    // the order stays, an escape ends the command, and no pick keeps it
    s.command(Command::Discoveries, &[across, Answer::Cancel]);
    assert_eq!(page(s.command(Command::Discoveries, &[])), list);
    assert!(said(counted(&mut s, 1, Command::Discoveries, &[Answer::Cancel])).is_empty());
    let kept = counted(&mut s, 1, Command::Discoveries, &[Answer::Menu(vec![])]);
    assert_eq!(page(kept), list);
    s.command(
        Command::Discoveries,
        &[Answer::Menu(vec![]), Answer::Cancel],
    );

    let p = ask(counted(&mut s, 1, Command::ClassDiscoveries, &[]));
    assert_eq!(texts(&p), menus("key `"));
    let by_class = [pick(&p, "c")];
    let p = ask(s.command(Command::ClassDiscoveries, &by_class));
    assert_eq!(texts(&p), ["armor", "potions"]);
    let class = [by_class[0].clone(), pick(&p, "a")];
    let list = page(s.command(Command::ClassDiscoveries, &class));
    assert!(list[0].starts_with("Discovered Armor in "), "{list:?}");
}

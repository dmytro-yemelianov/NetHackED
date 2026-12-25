//! The release's headless run of the terminal (Q11): one game with its pet, a
//! closed door and a sleeping monster, read off the screen the client draws
//! and off `;`. The page is played by `scripts/web-smoke.sh`. Shops, temples
//! and vaults (N1) are played through their keys in both languages.

use crate::flow_tests::{play, play_question, session, session_of, Played};
use crate::prompts::key_char;
use crate::render::{screen_lines, style_for};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nethacked_agent::{command_for_key, AgentSession, Answer, CellKind, Command, Reply};
use nethacked_data::commands::DIRECTION_KEYS;
use nethacked_sim::Coord;
use nethacked_types::{Direction, DoorState, Locale, Tile};

fn at(s: &AgentSession, dx: i32, dy: i32) -> Coord {
    let h = s.world().hero_coord();
    Coord::new_unchecked((h.x as i32 + dx) as usize, (h.y as i32 + dy) as usize)
}

fn glance(s: &mut AgentSession, c: Coord) -> String {
    match s.command(Command::Glance, &[Answer::Position(c)]) {
        Reply::Done { messages, .. } => messages.join("\n"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_game_with_a_pet_a_closed_door_and_a_sleeper_is_drawn_and_told() {
    // a seed whose hero starts on bare floor with nothing beside her
    let mut s = AgentSession::new(15).unwrap();
    s.set_dev(true);
    let sleeper = r#"{"monsters":[{"name":"newt","dx":3,"dy":0,"sleeping":true,"peaceful":true}]}"#;
    s.stage(sleeper).unwrap();
    let door = at(&s, 0, -1);
    s.world_mut().level.set_tile(
        door,
        Tile::Door {
            state: DoorState::Closed,
            trapped: false,
        },
    );
    let rows = s.screen().rows;
    // the pet: the one marked cell, reverse video as C's `wc2_petattr`
    let pets: Vec<_> = rows.iter().flatten().filter(|c| c.pet).collect();
    assert_eq!(pets.len(), 1, "one pet");
    assert_eq!(pets[0].kind, CellKind::Monster);
    assert!(style_for(pets[0])
        .attributes
        .has(crossterm::style::Attribute::Reverse));
    // the door and the sleeper
    assert_eq!(rows[door.y][door.x].ch, '+');
    let newt = at(&s, 3, 0);
    assert_eq!(rows[newt.y][newt.x].ch, ':');
    assert!(!rows[newt.y][newt.x].pet);
    let said = glance(&mut s, newt);
    assert!(said.contains("peaceful newt"), "{said}");
    assert!(glance(&mut s, door).contains("door"), "door");
    let lines = screen_lines(&s.screen(), 80, 24);
    assert!(lines.iter().any(|l| l.contains('+')) && lines.iter().any(|l| l.contains(':')));
}

fn staged(json: &str) -> AgentSession {
    let mut s = AgentSession::new(15).unwrap();
    s.set_dev(true);
    s.stage(json).unwrap();
    s
}

#[test]
fn a_breath_is_drawn_square_by_square_over_the_map() {
    let mut s = staged(r#"{"monsters":[{"name":"red dragon","dx":4,"dy":0}],"hp":500}"#);
    let mut fx = Vec::new();
    for _ in 0..60 {
        s.step_menu_requested(nethacked_sim::ActionAst::Wait)
            .unwrap();
        fx = s.effects();
        if !fx.is_empty() {
            break;
        }
    }
    let squares: Vec<_> = fx.iter().flat_map(|e| e.squares()).collect();
    assert!(!squares.is_empty(), "the dragon breathed");
    let mut out = Vec::new();
    crate::render::draw_effects(&mut out, &fx, (0, 0), (80, 24)).unwrap();
    let text = String::from_utf8(out).unwrap();
    // fire is bright red (C zapcolors); each square is one MoveTo and one symbol
    assert!(text.contains("\x1b[38;5;9m"), "{text:?}");
    assert!(text.contains('-'));
}

#[test]
fn a_nymph_and_an_engulfed_hero_are_drawn() {
    let s = staged(
        r#"{"monsters":[{"name":"water nymph","dx":2,"dy":0,"carries":[{"name":"mirror"}]}]}"#,
    );
    let n = at(&s, 2, 0);
    assert_eq!(s.screen().rows[n.y][n.x].ch, 'n');
    let s = staged(r#"{"monsters":[{"name":"fog cloud","dx":2,"dy":0}],"hero":{"engulfed_by":0}}"#);
    let lines = screen_lines(&s.screen(), 80, 24);
    let drawn: usize = lines
        .iter()
        .map(|l| l.chars().filter(|c| *c != ' ').count())
        .sum();
    assert_eq!(drawn, 9, "only the stomach: {lines:?}");
    assert!(s
        .screen()
        .rows
        .iter()
        .flatten()
        .any(|c| c.kind == CellKind::Swallow));
}

#[test]
fn the_new_conditions_have_ukrainian_words() {
    for c in ["FoodPois", "TermIll", "Grab"] {
        let uk = nethacked_i18n::Messages::status_condition(c, nethacked_i18n::Locale::Uk);
        assert_ne!(uk, c);
    }
}

const SHOP: &str = r#"{"room":{"shop":{"type":"delicatessen","unpaid":"dagger"}}}"#;

/// The letter of the first carried object whose name has `part`.
fn letter_of(s: &AgentSession, part: &str) -> String {
    let named = s.inventory().into_iter().find(|i| i.name.contains(part));
    named.expect(part).letter.to_string()
}

fn said(p: &Played, part: &str) {
    let all = p.messages.join("\n");
    assert!(all.contains(part), "{part:?} is not in {all:?}");
}

/// The staged shop, then what the hero carries: a ration to sell and gold.
fn shop(locale: Locale) -> AgentSession {
    // a seed whose object numbers give the prices of SHOP_WORDS
    let mut s = session_of(17, locale, SHOP);
    s.stage(r#"{"items":[{"name":"food ration"},{"name":"gold piece","qty":500}]}"#)
        .unwrap();
    s
}

struct ShopWords {
    locale: Locale,
    ration: &'static str,
    unpaid: &'static str,
    quote: &'static str,
    /// The row of `I u`.
    unpaid_row: &'static str,
    pay_menu: &'static str,
    bought: &'static str,
    offer: &'static str,
    sold: &'static str,
}

const SHOP_WORDS: [ShopWords; 2] = [
    ShopWords {
        locale: Locale::En,
        ration: "food ration",
        unpaid: "unpaid, 6 zorkmids",
        quote: "\"A food ration, price 68 zorkmids",
        unpaid_row: "a +0 dagger",
        pay_menu: "Pay for which items?",
        bought: "You bought a +0 dagger for 6 gold pieces.",
        offer: "offers 23 gold pieces for your food ration.  Sell it? [ynq]",
        sold: "You sold an uncursed food ration for 23 gold pieces.",
    },
    ShopWords {
        locale: Locale::Uk,
        ration: "пайок",
        unpaid: "не сплачено, 6 зоркмідів",
        quote: "«Пайок, ціна 68 зоркмідів",
        unpaid_row: "кинджал +0",
        pay_menu: "За що заплатити?",
        bought: "Ви купили кинджал +0 за 6 зоркмідів.",
        offer: "пропонує 23 зоркміди за пайок.  Продати це? [ynq]",
        sold: "Ви продали пайок (непрокляте) за 23 зоркміди.",
    },
];

// C: sounds.c dochat (the quote), shk.c dopay, sellobj
#[test]
fn a_shop_quotes_takes_payment_and_buys() {
    for w in SHOP_WORDS {
        let mut s = shop(w.locale);
        // chat on goods asks no direction
        let p = play(&mut s, "\u{e3}", &[]);
        assert!(p.screens.is_empty(), "{:?}", p.screens);
        said(&p, w.quote);
        // the bill through `I`, `u`
        let p = play(&mut s, "I", &["u\n"]);
        p.finished();
        said(&p, w.unpaid_row);
        play(&mut s, "p", &[]);
        let p = play_question(&mut s, &["a\n"]);
        p.finished();
        let menu = p.screen("select_menu:question");
        assert!(
            menu.contains(w.pay_menu) && menu.contains("a - 6"),
            "{menu}"
        );
        said(&p, w.bought);
        assert!(!s.inventory().iter().any(|c| c.name.contains(w.unpaid)));
        let ration = letter_of(&s, w.ration);
        play(&mut s, "d", &[&ration]).finished();
        let p = play_question(&mut s, &["y"]);
        p.finished();
        let offer = p.screen("question:answer");
        assert!(offer.contains(w.offer), "{offer}");
        said(&p, w.sold);
    }
}

// C: shk.c menu_pick_pay_items: the kinds of the bill are titles
#[test]
fn the_bill_shows_its_heads_as_titles_that_take_no_letter() {
    for locale in [Locale::En, Locale::Uk] {
        let mut s = session(
            locale,
            r#"{"room":{"shop":{"type":"delicatessen","unpaid":"potion of water"}}}"#,
        );
        s.stage(r#"{"items":[{"name":"gold piece","qty":500},{"name":"dagger"}]}"#)
            .unwrap();
        let (dagger, water) = {
            let w = s.world();
            let held = w.invent();
            let of = |c| held.iter().copied().find(|&o| w.arena.items[o].class == c);
            (
                of(nethacked_types::ItemClass::Weapon).unwrap(),
                of(nethacked_types::ItemClass::Potion).unwrap(),
            )
        };
        s.world_mut()
            .addtobill(dagger, true, false, true, &mut Vec::new());
        let letter = s.world().arena.items[water].obj.invlet.to_string();
        play(&mut s, "q", &[&letter]).finished();
        play(&mut s, "p", &[]);
        let q = s.pending_question().expect("the bill's menu");
        let p = play_question(&mut s, &["\x1b"]);
        let menu = p.screen("select_menu:question");
        let lines: Vec<&str> = menu.lines().skip(1).map(str::trim).collect();
        let mut want = Vec::new();
        for (i, row) in q.rows.iter().enumerate() {
            want.extend(q.heads.iter().filter(|h| h.0 == i).map(|h| h.1.clone()));
            want.push(format!("{} - {}", row.letter, row.text));
        }
        assert!(q.heads.len() >= 2, "{q:?}");
        assert_eq!(lines, want, "{menu}");
    }
}

/// The walk key that leads from the hero towards `to`.
fn key_to(s: &AgentSession, to: Coord) -> String {
    let h = s.world().hero_coord();
    let step = (
        (to.x as i32 - h.x as i32).signum(),
        (to.y as i32 - h.y as i32).signum(),
    );
    let (key, _) = DIRECTION_KEYS
        .iter()
        .find(|(_, d)| (d.delta().0 as i32, d.delta().1 as i32) == step)
        .unwrap();
    key.to_string()
}

fn next_to_the_priest(locale: Locale, stage: &str) -> (AgentSession, String) {
    let mut s = session(locale, stage);
    play(&mut s, "k", &[]).finished();
    let priest = s.world().findpriest(3).expect("the priest");
    let at = s.world().arena.actors[priest].coord;
    let key = key_to(&s, at);
    (s, key)
}

// C: sounds.c dochat, priest.c priest_talk
#[test]
fn a_chat_with_the_priest_is_asked_and_answered() {
    let words = [
        (
            Locale::En,
            "Talk to whom?",
            "asks you for a contribution for the temple.",
            "gives you two bits for an ale.",
        ),
        (
            Locale::Uk,
            "З ким говорити?",
            "просить у вас пожертву на храм.",
            "дає вам дві монетки на ель.",
        ),
    ];
    for (locale, whom, asks, gives) in words {
        let rich = r#"{"room":{"temple":{}},"items":[{"name":"gold piece","qty":500}]}"#;
        for (stage, line) in [(rich, asks), (r#"{"room":{"temple":{}}}"#, gives)] {
            let (mut s, key) = next_to_the_priest(locale, stage);
            let p = play(&mut s, "\u{e3}", &[&key]);
            p.finished();
            let asked = p.screen("getdir:chat");
            assert!(asked.contains(whom), "{asked}");
            said(&p, line);
        }
    }
}

// C: priest.c priest_talk, minion.c bribe: the offer is a line, Escape none
#[test]
fn the_priest_takes_the_offer_the_terminal_types() {
    let rich = r#"{"room":{"temple":{}},"items":[{"name":"gold piece","qty":5000}]}"#;
    for locale in [Locale::En, Locale::Uk] {
        for give in [true, false] {
            let (mut s, key) = next_to_the_priest(locale, rich);
            play(&mut s, "\u{e3}", &[&key]).finished();
            let asked = s.pending_question().expect("the offer").text;
            let sums = asked.split(|c: char| !c.is_ascii_digit());
            let high: u32 = sums.filter_map(|n| n.parse().ok()).max().unwrap();
            let typed = if give {
                high.to_string()
            } else {
                "\x1b".into()
            };
            let p = play_question(&mut s, &[&typed]);
            p.finished();
            assert!(p.screen("question:answer").contains(&asked));
            assert!(!p.messages.is_empty() && s.pending_question().is_none());
            let kept = if give { 5000 - high } else { 5000 };
            assert_eq!(s.world().player_gold, kept);
        }
    }
}

// C: vault.c invault, gd_move: an empty name is asked again
#[test]
fn the_vault_guard_comes_and_leads_the_hero_out() {
    let words = [
        (
            Locale::En,
            ["guards enters!", "\"I don't know you.\"", "follow me"],
            "disappears",
        ),
        (
            Locale::Uk,
            ["сторожів Сховища!", "«Я тебе не знаю.»", "йти за мною"],
            "вартовий зникає",
        ),
    ];
    for (locale, comes, gone) in words {
        let mut s = session(locale, r#"{"room":{"vault":{}}}"#);
        let came = play(&mut s, ".", &[]);
        said(&came, comes[0]);
        let p = play_question(&mut s, &["", "Fred"]);
        p.finished();
        assert_eq!(p.screens.len(), 2, "asked again: {:?}", p.screens);
        comes[1..].iter().for_each(|line| said(&p, line));
        let left = (0..12).any(|_| {
            let guard = s.world().arena.actors.values().find(|a| a.mon.isgd);
            let Some(to) = guard.map(|g| g.coord) else {
                return true;
            };
            let key = key_to(&s, to);
            let p = play(&mut s, &key, &[]);
            p.messages.iter().any(|m| m.contains(gone))
        });
        assert!(left, "the guard leads and goes: {:?}", s.messages());
    }
}

// C: vault.c invault: the one name he knows
#[test]
fn the_vault_guard_lets_croesus_be() {
    for locale in [Locale::En, Locale::Uk] {
        let mut s = session(locale, r#"{"room":{"vault":{}}}"#);
        play(&mut s, ".", &[]).finished();
        let p = play_question(&mut s, &["Croesus"]);
        p.finished();
        assert!(!p.messages.is_empty() && s.pending_question().is_none());
        assert!(!s.world().arena.actors.values().any(|a| a.mon.isgd));
    }
}

/// The keys as a terminal reports them, in either keyboard layout.
// C: cmd.c extcmdlist[], reset_commands
#[test]
fn the_keys_of_c_reach_their_commands() {
    let none = KeyModifiers::NONE;
    for (c, mods, cmd) in [
        ('p', none, Command::Pay),
        ('з', none, Command::Pay),
        ('c', KeyModifiers::ALT, Command::Chat),
        ('с', KeyModifiers::ALT, Command::Chat),
        ('G', KeyModifiers::SHIFT, Command::Run),
        ('g', none, Command::Rush),
        (
            'H',
            KeyModifiers::SHIFT,
            Command::ShiftMove(Direction::West),
        ),
        ('_', none, Command::Travel),
        ('_', KeyModifiers::CONTROL, Command::Retravel),
        ('I', KeyModifiers::SHIFT, Command::InventType),
    ] {
        let key = key_char(KeyEvent::new(KeyCode::Char(c), mods)).unwrap();
        assert_eq!(command_for_key(key), Some(cmd), "{c:?} {mods:?}");
    }
}

// C: cmd.c dotravel, getpos.c getpos
#[test]
fn travel_goes_where_the_cursor_picked() {
    let mut s = session(Locale::En, r#"{"room":{"temple":{}}}"#);
    let mut cursor = s.world().hero_coord();
    let key = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
    for c in ['h', 'h', '.'] {
        match crate::cursor::position_step(cursor, key(c)) {
            crate::cursor::PosStep::Moved(to) | crate::cursor::PosStep::Picked(to) => cursor = to,
            step => panic!("{step:?}"),
        }
    }
    let goal = format!("{},{}", cursor.x, cursor.y);
    let p = play(&mut s, "_", &[&goal]);
    p.finished();
    assert_eq!(p.ids(), ["getpos:travel"]);
    assert_eq!(s.world().hero_coord(), cursor);
}

// C: sounds.c dochat: the refusals come before `getdir`
#[test]
fn a_chat_that_is_refused_asks_no_direction() {
    let stage = r#"{"monsters":[{"name":"fog cloud","dx":2,"dy":0}],"hero":{"engulfed_by":0}}"#;
    for (locale, line) in [
        (Locale::En, "They won't hear you out there."),
        (Locale::Uk, "Звідти вас не почують."),
    ] {
        let mut s = session(locale, stage);
        let p = play(&mut s, "\u{e3}", &[]);
        assert!(p.screens.is_empty(), "{:?}", p.screens);
        assert!(!p.messages.is_empty());
        said(&p, line);
    }
}

/// M6c F1: the endgame's questions by their keys, in both languages: music.c
/// `do_play_instrument`, apply.c `use_candle`, do.c `doup`.
#[test]
fn the_endgames_questions_are_asked_and_answered_by_keys() {
    for (locale, words) in [
        (
            Locale::En,
            ["Improvise?", "What tune", "Attach", "Still climb?"],
        ),
        (
            Locale::Uk,
            [
                "Імпровізувати?",
                "Яку мелодію",
                "Приєднати",
                "Все одно піднятися?",
            ],
        ),
    ] {
        let [improvise, tune, attach, climb] = words;
        let flute = r#"{"items":[{"name":"wooden flute"}]}"#;
        let mut s = session(locale, flute);
        let letter = s.inventory().last().unwrap().letter.to_string();
        let played = play(&mut s, "a", &[&letter]);
        assert!(played.refused.is_none(), "{played:?}");
        let asked = play_question(&mut s, &["n", "AAAAA"]);
        asked.finished();
        let shown = asked.screens.join("\n");
        assert!(shown.contains(improvise) && shown.contains(tune), "{shown}");

        let candles = r#"{"items":[{"name":"Candelabrum of Invocation","spe":0},
            {"name":"wax candle","qty":3}]}"#;
        let mut s = session(locale, candles);
        let letter = s.inventory().last().unwrap().letter.to_string();
        play(&mut s, "a", &[&letter]);
        let asked = play_question(&mut s, &["y"]);
        asked.finished();
        assert!(asked.screens[0].contains(attach), "{asked:?}");

        for stage in ["{}", r#"{"items":[{"name":"Amulet of Yendor"}]}"#] {
            let mut s = session(locale, stage);
            play(&mut s, "<", &[]);
            let asked = play_question(&mut s, &["y"]);
            asked.finished();
            assert!(asked.screens[0].contains(climb), "{asked:?}");
        }
    }
}

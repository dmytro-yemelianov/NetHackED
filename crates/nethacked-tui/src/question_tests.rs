//! The engine's six kinds of question of M6a, a square for a controlled
//! teleport, and what is done to the square underfoot, by the terminal's keys.
//! `pending` answers as `app::run` does.

use crate::cursor::{position_step, PosStep};
use crate::flow_tests::{session, Played};
use crate::prompts::{answer_for_input, key_char, PromptInput, PromptStep};
use crate::render::screen_lines;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nethacked_agent::{
    command_for_key, command_for_name, AgentSession, Answer, CellKind, Command, PromptKind, Reply,
};
use nethacked_data::symbols::MAP_SYMS;
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::Coord;
use nethacked_types::{Locale, Tile, TrapType};

fn key(c: char) -> KeyEvent {
    let (code, mods) = match c {
        '\x1b' => (KeyCode::Esc, KeyModifiers::NONE),
        '\n' => (KeyCode::Enter, KeyModifiers::NONE),
        '\x14' => (KeyCode::Char('t'), KeyModifiers::CONTROL),
        c if ('\u{80}'..='\u{ff}').contains(&c) => {
            let base = char::from(c as u8 & 0x7f);
            (KeyCode::Char(base), KeyModifiers::ALT)
        }
        c => (KeyCode::Char(c), KeyModifiers::NONE),
    };
    KeyEvent::new(code, mods)
}

/// The command `c` is bound to, each of its prompts answered by one key.
fn typed(s: &mut AgentSession, c: char, keys: &str) -> Played {
    let cmd = command_for_key(key_char(key(c)).unwrap()).unwrap_or_else(|| panic!("{c:?}"));
    run(s, cmd, keys)
}

/// The pending question, answered by `keys`: one for each prompt, or a whole
/// line with its `\n` for a line prompt.
fn pending(s: &mut AgentSession, keys: &str) -> Played {
    run(s, Command::Answer, keys)
}

fn run(s: &mut AgentSession, cmd: Command, keys: &str) -> Played {
    let mut keys = keys.chars().peekable();
    let (mut played, mut answers) = (Played::default(), Vec::new());
    loop {
        match s.command(cmd.clone(), &answers) {
            Reply::Ask(p) => {
                played.screens.push(format!("{} | {}", p.id, p.text));
                let next = keys.next().unwrap_or_else(|| panic!("no key for {}", p.id));
                answers.push(if p.kind == PromptKind::Text {
                    let mut line = String::from(next);
                    line.extend(keys.by_ref().take_while(|c| *c != '\n'));
                    Answer::Text(line)
                } else if p.kind == PromptKind::Position {
                    let mut cursor = s.cursor_start(&p.id);
                    let mut next = Some(next);
                    loop {
                        match position_step(cursor, key(next.expect("no square picked"))) {
                            PosStep::Moved(to) => cursor = to,
                            PosStep::Picked(at) => break Answer::Position(at),
                            PosStep::Cancelled => break Answer::Cancel,
                        }
                        next = keys.next();
                    }
                } else {
                    let mut input = PromptInput::default();
                    match answer_for_input(&p.kind, key(next), &mut input) {
                        PromptStep::Answer(a) => a,
                        other => panic!("{next:?} did not answer {}: {other:?}", p.id),
                    }
                });
            }
            Reply::Done { messages, .. } => {
                played.messages = messages;
                played.unused = keys.map(String::from).collect();
                return played;
            }
            Reply::Refused { message } => {
                played.refused = Some(message);
                return played;
            }
            other => panic!("{other:?}"),
        }
    }
}

fn letter(s: &AgentSession, part: &str) -> char {
    let item = s.inventory().into_iter().find(|i| i.name.contains(part));
    item.unwrap_or_else(|| panic!("no {part}")).letter
}

fn beside(s: &AgentSession, dx: usize) -> Coord {
    let h = s.world().hero_coord();
    Coord::new_unchecked(h.x + dx, h.y)
}

/// A seen trap `dx` squares east of the hero.
fn lay_trap(s: &mut AgentSession, dx: usize, kind: TrapType) -> Coord {
    let at = beside(s, dx);
    let w = s.world_mut();
    w.level.set_tile(at, Tile::Room);
    w.level.traps.remove(&at);
    assert!(w.maketrap(at, kind, &mut Vec::new()), "{kind:?}");
    w.level.traps.get_mut(&at).unwrap().tseen = true;
    at
}

fn view_text(s: &AgentSession) -> String {
    s.pending_question().expect("a question").text
}

// C: read.c seffect_charging
#[test]
fn what_to_charge_is_asked_and_answered_by_one_key() {
    for locale in [Locale::En, Locale::Uk] {
        let mut s = session(
            locale,
            r#"{"items":[{"name":"wand of light","spe":0},{"name":"scroll of charging"}]}"#,
        );
        let last = s.inventory().len() - 1;
        let [wand, scroll] = [last - 1, last].map(|i| s.inventory()[i].letter);
        typed(&mut s, 'r', &scroll.to_string());
        let text = view_text(&s);
        assert!(text.contains(wand), "{text}");
        let asked = pending(&mut s, &wand.to_string());
        assert!(asked.screens[0].starts_with("question:answer |"));
        assert!(s.pending_question().is_none(), "{asked:?}");
        let w = s.world();
        assert!(w.arena.items[w.invent()[last - 1]].enchantment > 0);
    }
}

// C: cmd.c getdir
#[test]
fn a_direction_and_then_a_lock_are_asked_and_answered_by_one_key_each() {
    let mut s = session(
        Locale::En,
        r#"{"items":[{"name":"skeleton key"}],"terrain":[{"kind":"locked_door","dx":1}]}"#,
    );
    let k = letter(&s, "key");
    typed(&mut s, 'a', &k.to_string());
    assert!(matches!(
        s.world().pending,
        Some(PendingQuestion::Direction(_))
    ));
    let asked = pending(&mut s, "l");
    assert!(
        asked.screens[0].starts_with("question:answer |"),
        "{asked:?}"
    );
    assert!(matches!(s.world().pending, Some(PendingQuestion::Lock(_))));
    assert!(view_text(&s).contains("nlock"), "{}", view_text(&s));
    let asked = pending(&mut s, "q");
    assert!(asked.screens[0].contains("nlock"), "{asked:?}");
    assert!(s.pending_question().is_none());
}

#[test]
fn a_known_trap_is_asked_about_before_the_step() {
    let mut s = session(
        Locale::En,
        r#"{"terrain":[{"kind":"hole","dx":1,"seen":true}]}"#,
    );
    let here = s.world().hero_coord();
    typed(&mut s, 'l', "");
    assert!(matches!(s.world().pending, Some(PendingQuestion::Trap(_))));
    assert!(view_text(&s).contains("hole"), "{}", view_text(&s));
    pending(&mut s, "n");
    assert!(s.pending_question().is_none());
    assert_eq!(s.world().hero_coord(), here);
}

// C: teleport.c dotele
#[test]
fn ctrl_t_on_a_level_teleporter_asks_whether_to_trigger_it() {
    assert_eq!(command_for_key('t'), Some(Command::Throw));
    let mut s = session(Locale::En, "{}");
    lay_trap(&mut s, 0, TrapType::LevelTeleport);
    typed(&mut s, '\x14', "");
    assert!(matches!(
        s.world().pending,
        Some(PendingQuestion::Teleport(_))
    ));
    let depth = s.get_observation().depth;
    let asked = pending(&mut s, "n");
    assert!(asked.screens[0].contains("Trigger it?"), "{asked:?}");
    assert!(s.pending_question().is_none());
    assert_eq!(s.get_observation().depth, depth);
}

// C: teleport.c scrolltele
#[test]
fn a_controlled_teleport_takes_the_square_of_the_cursor() {
    let ring = r#"{"items":[{"name":"ring of teleport control","worn":"ring_left"}]}"#;
    let mut s = session(Locale::En, ring);
    // unseen: a trap she knows of she may step over
    let trap = lay_trap(&mut s, 1, TrapType::Teleport);
    s.world_mut().level.traps.get_mut(&trap).unwrap().tseen = false;
    typed(&mut s, 'l', "");
    assert!(view_text(&s).contains("teleported"), "{}", view_text(&s));
    // one step west with the cursor, then pick
    let from = s.world().hero_coord();
    let to = Coord::new_unchecked(from.x - 1, from.y);
    let asked = pending(&mut s, "h.");
    assert!(asked.screens[0].contains("teleported"), "{asked:?}");
    assert!(s.pending_question().is_none());
    assert_eq!(s.world().hero_coord(), to);
}

// C: teleport.c scrolltele, getpos.c getpos
#[test]
fn a_controlled_teleport_is_asked_once_and_its_first_key_moves() {
    let stage = r#"{"items":[{"name":"ring of teleport control","worn":"ring_left"},
        {"name":"scroll of teleportation","buc":"uncursed","type_known":true}]}"#;
    let mut s = session(Locale::En, stage);
    let scroll = letter(&s, "scroll");
    let read = run(&mut s, Command::Read, &scroll.to_string());
    // nothing of the question is left for `more_before_question` to page
    assert!(
        read.messages
            .iter()
            .all(|m| !m.contains("want to be teleported")),
        "{read:?}"
    );
    let from = s.world().hero_coord();
    let asked = pending(&mut s, "h.");
    assert!(
        asked.screens[0].contains("want to be teleported"),
        "{asked:?}"
    );
    let to = Coord::new_unchecked(from.x - 1, from.y);
    assert_eq!(s.world().hero_coord(), to);
}

// C: potion.c dodrink, dodip
#[test]
fn the_fountain_underfoot_is_drunk_from_and_dipped_into() {
    let stage = r#"{"items":[{"name":"dagger"}],"terrain":[{"kind":"fountain"}]}"#;
    let mut s = session(Locale::En, stage);
    let asked = typed(&mut s, 'q', "y");
    assert_eq!(asked.screens, ["question:quaff | Drink from the fountain?"]);
    assert!(!asked.messages.is_empty(), "{asked:?}");

    let mut s = session(Locale::En, stage);
    let dagger = letter(&s, "dagger");
    // M-d
    let asked = typed(&mut s, '\u{e4}', &format!("{dagger}y"));
    assert!(asked.screens[1].contains("into the fountain?"), "{asked:?}");
    assert!(asked.refused.is_none(), "{asked:?}");
}

// C: sit.c dosit; lock.c doforce
#[test]
fn sit_force_and_untrap_are_on_c_keys() {
    for (c, cmd) in [
        ('\u{f3}', Command::Sit),
        ('\u{e6}', Command::Force),
        ('\u{f5}', Command::Untrap),
    ] {
        assert_eq!(command_for_key(key_char(key(c)).unwrap()), Some(cmd));
    }
    let mut s = session(Locale::En, r#"{"terrain":[{"kind":"throne"}]}"#);
    let sat = typed(&mut s, '\u{f3}', "");
    assert!(sat.messages.join(" ").contains("throne"), "{sat:?}");
    let stage = r#"{"items":[{"name":"long sword","worn":"wield"}],"terrain":[{"kind":"box"}]}"#;
    let mut s = session(Locale::En, stage);
    typed(&mut s, '\u{e6}', "");
    assert!(matches!(s.world().pending, Some(PendingQuestion::Lock(_))));
    pending(&mut s, "q");
    assert!(s.pending_question().is_none());
}

// C: trap.c untrap, untrap_box
#[test]
fn a_box_underfoot_is_asked_about_by_untrap() {
    let mut s = session(Locale::En, r#"{"terrain":[{"kind":"box","trapped":true}]}"#);
    // M-u, then the direction: her own square
    typed(&mut s, '\u{f5}', ".");
    assert!(matches!(
        s.world().pending,
        Some(PendingQuestion::Untrap(_))
    ));
    let asked = pending(&mut s, "q");
    assert!(asked.screens[0].contains("box"), "{asked:?}");
    assert!(s.pending_question().is_none());
}

/// A square beside the hero where only the terrain shows.
fn bare_beside(s: &AgentSession) -> Coord {
    let h = s.world().hero_coord();
    let rows = s.screen().rows;
    let around = (h.x - 1..=h.x + 1).flat_map(|x| (h.y - 1..=h.y + 1).map(move |y| (x, y)));
    let mut bare = around.filter(|&(x, y)| rows[y][x].kind == CellKind::Terrain);
    let (x, y) = bare.next().expect("a bare square");
    Coord::new_unchecked(x, y)
}

/// The row of C `defsyms[]` named `name` (generated from defsym.h).
fn sym(name: &str) -> usize {
    MAP_SYMS.iter().position(|m| m.name == name).unwrap()
}

/// What the client draws at `at` is `defsyms[want]`'s symbol in its colour.
fn assert_drawn(s: &AgentSession, at: Coord, want: usize) {
    let (cell, want) = (s.screen().rows[at.y][at.x], &MAP_SYMS[want]);
    assert_eq!(
        (cell.ch, cell.color),
        (want.symbol, want.color),
        "{}",
        want.name
    );
    let line = &screen_lines(&s.screen(), 80, 24)[at.y + 1];
    assert_eq!(line.chars().nth(at.x), Some(want.symbol), "{}", want.name);
}

// C: display.c back_to_glyph
#[test]
fn each_terrain_is_drawn_with_cs_symbol_and_colour() {
    let (looted, warned, blessed) = (false, false, false);
    let (pudding, dishwasher, ring) = (false, false, false);
    let tiles = [
        (
            Tile::Fountain {
                looted,
                warned,
                blessed,
            },
            "S_fountain",
        ),
        (
            Tile::Sink {
                pudding,
                dishwasher,
                ring,
            },
            "S_sink",
        ),
        (Tile::Throne { looted }, "S_throne"),
        (
            Tile::Grave {
                disturbed: false,
                empty: false,
            },
            "S_grave",
        ),
        (
            Tile::Tree {
                looted,
                swarm: false,
            },
            "S_tree",
        ),
        (Tile::Pool, "S_pool"),
        (Tile::Moat, "S_pool"),
        (Tile::Water, "S_water"),
        (Tile::Ice { was_moat: false }, "S_ice"),
        (Tile::Lava, "S_lava"),
        (Tile::LavaWall, "S_lavawall"),
        (Tile::IronBars, "S_bars"),
        (Tile::Air, "S_air"),
        (Tile::Cloud, "S_cloud"),
    ];
    let mut s = session(Locale::En, "{}");
    let at = bare_beside(&s);
    for (tile, name) in tiles {
        s.world_mut().level.set_tile(at, tile);
        s.world_mut().vision_recalc();
        assert_drawn(&s, at, sym(name));
    }
}

// C: rm.h trap_to_defsym
#[test]
fn each_seen_trap_is_drawn_with_cs_symbol_and_colour() {
    let mut s = session(Locale::En, "{}");
    let at = bare_beside(&s);
    for kind in TrapType::ALL {
        let w = s.world_mut();
        w.level.set_tile(at, Tile::Room);
        w.level.traps.remove(&at);
        // the square alone is under test: not every kind can be made here
        w.maketrap(at, TrapType::Arrow, &mut Vec::new());
        let trap = w.level.traps.get_mut(&at).unwrap();
        (trap.trap_type, trap.tseen) = (kind, true);
        w.vision_recalc();
        assert_drawn(&s, at, sym("S_arrow_trap") + kind.ttyp() as usize - 1);
    }
}

/// `#pray` asks before it begins; `+`, `#turn` and `#jump` are bound.
// C: cmd.c extcmdlist
#[test]
fn the_keys_of_magic_reach_the_engine() {
    let mut s = session(Locale::En, "{}");
    let prayed = typed(&mut s, '\u{f0}', "n");
    assert!(prayed
        .screen("yn_function:pray")
        .contains("Are you sure you want to pray?"));
    for key in ['+', '\u{f4}', '\u{ea}'] {
        let played = typed(&mut s, key, "\x1b");
        assert!(played.refused.is_none(), "{key:?}: {:?}", played.refused);
        assert!(!played.messages.is_empty(), "{key:?}");
    }
}

/// `#terrain` and `#genocided` by their names, and `e` with food at her feet.
// C: detect.c doterrain, insight.c dogenocided, eat.c doeat
#[test]
fn terrain_genocided_and_a_meal_off_the_floor_are_played_by_keys() {
    let stage = r#"{"items":[{"name":"food ration"}]}"#;
    let mut s = session(Locale::En, stage);
    let named = |name| command_for_name(name).expect("an extended command");
    let listed = run(&mut s, named("genocided"), "");
    assert!(listed.refused.is_none() && !listed.messages.is_empty());

    run(&mut s, named("terrain"), "");
    pending(&mut s, "a");
    let looking = s.pending_question().expect("she looks about");
    assert!(looking.browse.is_some(), "{}", looking.text);
    let mut kinds = s.screen().rows.into_iter().flatten().map(|c| c.kind);
    assert!(kinds.all(|k| k == CellKind::Terrain));
    pending(&mut s, ".");
    assert!(s.pending_question().is_none());

    let ration = letter(&s, "food ration").to_string();
    typed(&mut s, 'd', &ration);
    typed(&mut s, 'e', "");
    let asked = s.pending_question().expect("the floor first").text;
    assert!(asked.contains("food ration"), "{asked}");
    pending(&mut s, "y");
    assert!(s.pending_question().is_none());
}

//! Whole commands at the client's own level: the keys of the terminal go to
//! `answer_for_input` as `ask_key` sends them, the engine's prompts come back,
//! and the lines the client would draw are read off the menu window. The states
//! are made by `stage`.

use crate::modals::menu_line;
use crate::prompts::{answer_for_input, key_char, PromptInput, PromptStep};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nethacked_agent::{
    command_for_key, command_for_name, AgentSession, Answer, CellKind, Command, MenuWindow, Prompt,
    PromptKind, Reply,
};
use nethacked_data::ruleset::{Ruleset, RulesetRef};
use nethacked_data::ItemKindId;
use nethacked_sim::Coord;
use nethacked_types::Locale;
use std::collections::VecDeque;

/// What a played command showed: every prompt as drawn, then the messages.
#[derive(Debug, Default)]
pub(crate) struct Played {
    /// `id | text` of each prompt, then its lines as the client draws them
    /// (the page the keys left it on).
    pub screens: Vec<String>,
    pub messages: Vec<String>,
    pub refused: Option<String>,
    /// Script entries no prompt took.
    pub unused: Vec<String>,
}

impl Played {
    /// The first drawing of the prompt `id`.
    pub fn screen(&self, id: &str) -> &str {
        self.screens
            .iter()
            .find(|s| s.starts_with(&format!("{id} |")))
            .unwrap_or_else(|| panic!("no prompt {id}: {:#?}", self.screens))
    }

    /// The ids of the prompts, each once in a row, in the order asked.
    pub fn ids(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self
            .screens
            .iter()
            .map(|s| s.split(" |").next().unwrap())
            .collect();
        ids.dedup();
        ids
    }

    pub fn finished(&self) {
        assert!(self.unused.is_empty(), "unused keys {:?}", self.unused);
    }
}

pub(crate) fn session(locale: Locale, stage: &str) -> AgentSession {
    session_of(47, locale, stage)
}

pub(crate) fn session_of(seed: u64, locale: Locale, stage: &str) -> AgentSession {
    // no pet: its draws at the start would change the kit of this seed
    let config = nethacked_data::CharacterConfig {
        pettype: nethacked_data::PetType::None,
        ..Default::default()
    };
    let mut s = AgentSession::new_with_character(seed, config).unwrap();
    s.set_dev(true);
    s.set_locale(locale).unwrap();
    s.stage(stage).unwrap();
    s
}

fn key(c: char) -> KeyEvent {
    match c {
        '\n' => KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        '\x1b' => KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
        c => KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE),
    }
}

/// A prompt as the client draws it: its text, then each row of the page shown.
fn drawn(prompt: &Prompt, input: &mut PromptInput) -> String {
    let mut out = format!("{} | {}", prompt.id, prompt.text);
    match &prompt.kind {
        PromptKind::Menu { .. } => {
            let w: &mut MenuWindow = input.menu(&prompt.kind).unwrap();
            for row in w.page_range() {
                let line = menu_line(&w.items()[row], w.letter(row), w.ticked(row));
                out.push_str(&format!("\n  {line}"));
            }
            if let Some((page, pages)) = w.page_label() {
                out.push_str(&format!("\n  ({page} of {pages})"));
            }
        }
        PromptKind::Page { lines } => lines.iter().for_each(|l| out.push_str(&format!("\n  {l}"))),
        PromptKind::YesNo { choices } if choices.is_empty() => {}
        PromptKind::YesNo { choices } => out.push_str(&format!(" [{choices}]")),
        _ => {}
    }
    out
}

/// One prompt answered by the next script entry: its keys, or for a text
/// prompt the line as typed (`\x1b` alone is an escape).
fn answer(prompt: &Prompt, script: &mut VecDeque<&str>, played: &mut Played) -> Answer {
    let entry = script
        .pop_front()
        .unwrap_or_else(|| panic!("no script for {}: {:#?}", prompt.id, played.screens));
    let mut input = PromptInput::default();
    input.per_page = 6;
    played.screens.push(drawn(prompt, &mut input));
    match &prompt.kind {
        PromptKind::Text => {
            return if entry == "\x1b" {
                Answer::Cancel
            } else {
                Answer::Text(entry.into())
            };
        }
        PromptKind::Page { .. } => return Answer::Cancel,
        // the square as `x,y`, as the cursor would have left it
        PromptKind::Position => {
            let (x, y) = entry.split_once(',').expect("x,y for a position");
            let at = Coord::new_unchecked(x.parse().unwrap(), y.parse().unwrap());
            return Answer::Position(at);
        }
        _ => {}
    }
    for c in entry.chars() {
        let step = answer_for_input(&prompt.kind, key(c), &mut input);
        match step {
            PromptStep::Answer(a) => return a,
            PromptStep::Search => panic!("a search needs its line: {}", prompt.id),
            _ => {}
        }
        // The page the key left it on is a screen of its own.
        if matches!(prompt.kind, PromptKind::Menu { .. }) {
            played.screens.push(drawn(prompt, &mut input));
        }
    }
    panic!("the keys {entry:?} did not answer {}", prompt.id)
}

/// The keys of the command line `top` (digits are counts), then the script,
/// one entry for each prompt. A `#` reads its name from the script.
pub(crate) fn play(s: &mut AgentSession, top: &str, script: &[&str]) -> Played {
    let mut script: VecDeque<&str> = script.iter().copied().collect();
    let mut played = Played::default();
    for c in top.chars() {
        let cmd = if c == '#' {
            let name = script.pop_front().expect("the name after #");
            command_for_name(name).unwrap_or_else(|| panic!("no command {name}"))
        } else {
            let c = key_char(key(c)).unwrap();
            command_for_key(c).unwrap_or_else(|| panic!("no command on {c:?}"))
        };
        run(s, cmd, &mut script, &mut played);
    }
    played.unused = script.iter().map(|s| s.to_string()).collect();
    played
}

fn run(s: &mut AgentSession, cmd: Command, script: &mut VecDeque<&str>, played: &mut Played) {
    let mut answers = Vec::new();
    loop {
        match s.command(cmd.clone(), &answers) {
            Reply::Ask(prompt) => answers.push(answer(&prompt, script, played)),
            Reply::Done { messages, .. } => return played.messages.extend(messages),
            Reply::Refused { message } => {
                return played.refused = Some(message).filter(|m| !m.is_empty());
            }
            other => panic!("{other:?}"),
        }
    }
}

/// A question the engine is blocked on (`Command::Answer`): the scroll of
/// identify, a wish.
pub(crate) fn play_question(s: &mut AgentSession, script: &[&str]) -> Played {
    let mut script: VecDeque<&str> = script.iter().copied().collect();
    let mut played = Played::default();
    while s.pending_question().is_some() {
        run(s, Command::Answer, &mut script, &mut played);
    }
    played.unused = script.iter().map(|s| s.to_string()).collect();
    played
}

const STAGE: &str = r#"{"items":[
    {"name":"dagger","qty":3},
    {"name":"ring of teleportation","type_known":false,"dknown":false},
    {"name":"apple"},
    {"name":"scroll of identify","known":false,"dknown":false,"bknown":false,"type_known":false},
    {"name":"wand of wishing"},
    {"name":"amulet of life saving","type_known":false,"dknown":false},
    {"name":"ring of free action","type_known":false,"dknown":false}]}"#;

const LOCALES: [Locale; 2] = [Locale::En, Locale::Uk];

fn staged(locale: Locale) -> AgentSession {
    session(locale, STAGE)
}

/// The letter of the carried object whose name has `part`.
fn letter_of(s: &AgentSession, part: &str) -> String {
    let named = s.inventory().into_iter().find(|i| i.name.contains(part));
    named
        .unwrap_or_else(|| panic!("nothing like {part}"))
        .letter
        .to_string()
}

/// The letter of the carried object of `kind`, whatever it looks like in this
/// game.
fn letter_of_kind(s: &AgentSession, kind: ItemKindId) -> String {
    let w = s.world();
    let pack = w.arena.items_carried_by(w.player_id);
    let of_kind = pack.into_iter().find(|id| w.otyp(*id) == Some(kind));
    let id = of_kind.unwrap_or_else(|| panic!("no {kind:?}"));
    w.arena.items[id].obj.invlet.to_string()
}

#[test]
fn i_draws_the_headings_and_any_key_closes_it() {
    for (locale, heading) in [(Locale::En, "Weapons"), (Locale::Uk, "Зброя")] {
        let mut s = staged(locale);
        let p = play(&mut s, "i", &["x"]);
        p.finished();
        assert_eq!(p.ids(), ["display_inventory:inventory"]);
        let screen = p.screen("display_inventory:inventory");
        let lines: Vec<&str> = screen.lines().skip(1).map(str::trim).collect();
        assert!(lines.contains(&heading), "{screen}");
        assert!(lines.iter().any(|l| l.starts_with("a - ")), "{screen}");
        assert!(screen.contains("(1 of 3)"), "six rows to a page: {screen}");
        assert!(p.messages.is_empty() && p.refused.is_none());
    }
}

#[test]
fn i_pages_with_the_keys_of_c() {
    let mut s = staged(Locale::En);
    let p = play(&mut s, "i", &[">>|<^>> "]);
    p.finished();
    let shown: Vec<usize> = p
        .screens
        .iter()
        .map(|s| s.split("(").last().unwrap()[..1].parse().unwrap())
        .collect();
    // > > | < ^ > > then space on the last page ends it
    assert_eq!(shown, [1, 2, 3, 3, 2, 1, 2, 3]);
}

#[test]
fn big_i_asks_the_class_then_the_objects() {
    for locale in LOCALES {
        let mut s = staged(locale);
        let p = play(&mut s, "I", &["a\n", "a\n"]);
        p.finished();
        assert_eq!(
            p.ids(),
            [
                "select_menu:typeinv_category",
                "select_menu:typeinv_objlist"
            ]
        );
        assert!(p.refused.is_none());
        // The class menu has more rows than a page: the next page lists the
        // rest, with its letters from `a` again.
        let mut s = staged(locale);
        let p = play(&mut s, "I", &[">\x1b"]);
        assert!(p.screens[1].contains("(2 of 2)"), "{:?}", p.screens);
    }
}

#[test]
fn backslash_lists_what_is_known_and_a_count_asks_the_order_first() {
    for locale in LOCALES {
        let mut s = staged(locale);
        let p = play(&mut s, "\\", &["x"]);
        p.finished();
        assert_eq!(p.ids(), ["display_nhwindow:known"]);
        let mut s = staged(locale);
        let p = play(&mut s, "2\\", &["c", "x"]);
        p.finished();
        assert_eq!(
            p.ids(),
            ["select_menu:choose_disco_sort", "display_nhwindow:known"]
        );
    }
}

#[test]
fn the_backtick_asks_the_class_and_lists_it() {
    for locale in LOCALES {
        let mut s = staged(locale);
        let p = play(&mut s, "`", &["a\n", "x"]);
        p.finished();
        assert_eq!(
            p.ids(),
            ["select_menu:knownclass", "display_nhwindow:knownclass"]
        );
    }
}

#[test]
fn big_c_names_a_type_and_a_line_of_spaces_takes_the_name_away() {
    for locale in LOCALES {
        let mut s = staged(locale);
        let ring = letter_of_kind(&s, ItemKindId::RIN_TELEPORTATION);
        let before = s.inventory();
        let p = play(&mut s, "C", &["o", &ring, "my ring"]);
        p.finished();
        assert_eq!(
            p.ids(),
            ["select_menu:docallcmd", "getobj:call", "getlin:call"]
        );
        let named = s.inventory();
        assert_ne!(before, named, "the ring has a name");
        assert!(named.iter().any(|i| i.name.contains("my ring")));
        // C `docall`: a line of blanks is no name; it clears the old one.
        let p = play(&mut s, "C", &["o", &ring, "   "]);
        p.finished();
        assert_eq!(s.inventory(), before, "the name is gone");
        // The line is sent as typed, so an empty line changes nothing.
        play(&mut s, "C", &["o", &ring, "again"]).finished();
        let with_name = s.inventory();
        play(&mut s, "C", &["o", &ring, ""]).finished();
        assert_eq!(s.inventory(), with_name);
    }
}

#[test]
fn hash_name_names_one_object() {
    for locale in LOCALES {
        let mut s = staged(locale);
        let apple = letter_of(
            &s,
            if locale == Locale::En {
                "apple"
            } else {
                "яблук"
            },
        );
        let p = play(&mut s, "#", &["name", "i", &apple, "snack"]);
        p.finished();
        assert_eq!(
            p.ids(),
            ["select_menu:docallcmd", "getobj:name", "getlin:name"]
        );
        assert!(s.inventory().iter().any(|i| i.name.contains("snack")));
    }
}

#[test]
fn hash_adjust_takes_any_key_and_keeps_its_case() {
    for locale in LOCALES {
        let mut s = staged(locale);
        let p = play(&mut s, "#", &["adjust", "a", "Z"]);
        p.finished();
        assert_eq!(p.ids(), ["getobj:adjust", "yn_function:adjust"]);
        assert!(!p.screen("yn_function:adjust").contains("[]"));
        let z = s.inventory().into_iter().find(|i| i.letter == 'Z');
        assert!(z.is_some(), "the spear is Z, not z: {:?}", s.inventory());
    }
}

#[test]
fn a_count_before_hash_adjust_and_d_runs_to_its_end() {
    for locale in LOCALES {
        let mut s = staged(locale);
        let daggers = letter_of(
            &s,
            if locale == Locale::En {
                "3 +0 daggers"
            } else {
                "(3 шт.)"
            },
        );
        let p = play(&mut s, "2d", &[&daggers]);
        p.finished();
        assert_eq!(p.ids(), ["getobj:drop"]);
        assert!(!p.messages.is_empty(), "{p:?}");
        // The count typed at the prompt itself drops that many.
        let mut s = staged(locale);
        let p = play(&mut s, "d", &[&format!("2{daggers}")]);
        p.finished();
        assert!(p.messages[0].contains('2'), "{:?}", p.messages);
    }
}

#[test]
fn comma_picks_from_a_pile_that_is_longer_than_a_page() {
    for locale in LOCALES {
        let mut s = staged(locale);
        // The staged objects are dropped one by one, from `e` on (the
        // pack's own are a, b, c and d).
        let letters: Vec<char> = s.inventory().iter().map(|i| i.letter).collect();
        for letter in letters.into_iter().filter(|l| *l >= 'e') {
            let dropped = play(&mut s, "d", &[&letter.to_string()]);
            assert!(!dropped.messages.is_empty(), "{letter}: {dropped:?}");
        }
        let p = play(&mut s, ",", &[">a\n"]);
        p.finished();
        assert_eq!(p.ids(), ["select_menu:pickup"]);
        let first = &p.screens[0];
        assert!(first.contains("(1 of "), "{first}");
        assert!(p.screens[1].contains("(2 of "), "{:?}", p.screens);
        assert!(!p.messages.is_empty(), "one pick up: {p:?}");
    }
}

#[test]
fn the_scroll_of_identify_asks_a_menu_and_ends() {
    for locale in LOCALES {
        // a seed whose scroll does not identify the whole pack at once (C: one time in five)
        let mut s = session_of(1, locale, STAGE);
        let scroll = letter_of(
            &s,
            if locale == Locale::En {
                "scroll"
            } else {
                "сувій"
            },
        );
        let read = play(&mut s, "r", &[&scroll]);
        read.finished();
        assert!(s.pending_question().is_some(), "{read:?}");
        let ring = letter_of_kind(&s, ItemKindId::RIN_TELEPORTATION);
        // C rolls how many it identifies: ESC declines the next, if one is asked
        play_question(&mut s, &[&format!("{ring}\n"), "\x1b"]);
        assert!(s.pending_question().is_none());
        assert!(
            s.inventory().iter().any(|i| i.letter.to_string() == ring
                && i.name.contains("teleportation")
                || i.name.contains("телепорт")),
            "{:?}",
            s.inventory()
        );
    }
}

#[test]
fn a_cursed_levitation_on_the_first_stairs_asks_yes_or_no() {
    for (locale, beware) in [(Locale::En, "Beware"), (Locale::Uk, "Обережно")] {
        for (keys, leaves) in [("qn", false), ("\x1b", false), ("y", true)] {
            let mut s = session(
                locale,
                r#"{"items":[{"name":"potion of levitation","buc":"cursed"}]}"#,
            );
            let potion = s.inventory().last().unwrap().letter.to_string();
            let drunk = play(&mut s, "q", &[&potion]);
            assert_eq!(drunk.messages.len(), 1, "{drunk:?}");
            let p = play_question(&mut s, &[keys]);
            p.finished();
            let asked = p.screen("question:answer");
            assert!(asked.contains(beware) && asked.ends_with(" [yn]"));
            assert_eq!(s.world().game_end().is_some(), leaves, "{keys:?}");
        }
    }
}

#[test]
fn the_wish_is_a_line_sent_as_typed() {
    for locale in LOCALES {
        let mut s = staged(locale);
        let wand = letter_of(
            &s,
            if locale == Locale::En {
                "wishing"
            } else {
                "бажан"
            },
        );
        play(&mut s, "z", &[&wand]).finished();
        assert!(s.pending_question().is_some());
        let before = s.inventory().len();
        let p = play_question(&mut s, &["blessed +2 axe"]);
        p.finished();
        assert!(s.pending_question().is_none());
        assert_eq!(s.inventory().len(), before + 1, "{p:?}");
    }
}

const NEWT: &str = r#"{"monsters":[{"name":"newt","dx":2,"dy":0,"tame":true}]}"#;

/// The square `dx` east of the hero, as `x,y` for a position prompt.
fn east_of_hero(s: &AgentSession, dx: usize) -> (Coord, String) {
    let at = s.world().hero_coord();
    let to = Coord::new_unchecked(at.x + dx, at.y);
    (to, format!("{},{}", to.x, to.y))
}

#[test]
fn a_tame_monster_is_drawn_marked_and_a_peaceful_one_is_not() {
    let s = session(Locale::En, NEWT);
    let (at, _) = east_of_hero(&s, 2);
    let cell = s.screen().rows[at.y][at.x];
    assert_eq!(
        (cell.ch, cell.kind, cell.pet),
        (':', CellKind::Monster, true)
    );
    let peaceful = r#"{"monsters":[{"name":"newt","dx":2,"dy":0,"peaceful":true}]}"#;
    let s = session(Locale::En, peaceful);
    assert!(!s.screen().rows[at.y][at.x].pet);
}

#[test]
fn a_disguised_monster_is_drawn_as_its_disguise() {
    let mimic = r#"{"monsters":[{"name":"small mimic","dx":2,"dy":0,"disguise":"boulder"}]}"#;
    let s = session(Locale::En, mimic);
    let (at, _) = east_of_hero(&s, 2);
    let cell = s.screen().rows[at.y][at.x];
    assert_eq!((cell.ch, cell.pet), ('`', false), "{cell:?}");
}

#[test]
fn the_pet_flag_picks_the_start_and_none_leaves_the_hero_alone() {
    let args = |v: &[&str]| {
        crate::args::parse_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
    };
    let pets = |v: &[&str]| {
        let pet = args(v).pet.unwrap_or_default();
        let picks = Default::default();
        let locale = Locale::En;
        let mut c = nethacked_agent::Chooser::new(42, "Ann-Val", pet, picks, locale);
        c.key('a');
        let s = c.into_session(Ruleset::vanilla(), RulesetRef::vanilla());
        let s = s.expect("chosen").unwrap();
        let w = s.world();
        let tame = |m: &&nethacked_arena::ActorRecord| m.is_tame || m.tameness > 0;
        w.arena.actors.values().filter(tame).count()
    };
    assert_eq!(pets(&["n", "--pet", "none"]), 0);
    assert_eq!(pets(&["n", "--pet", "cat"]), 1);
}

#[test]
fn big_c_names_a_monster_and_refuses_an_empty_square() {
    for locale in LOCALES {
        let mut s = session(locale, NEWT);
        let (_, there) = east_of_hero(&s, 2);
        let p = play(&mut s, "C", &["m", &there, "Fido"]);
        p.finished();
        assert_eq!(p.ids()[0], "select_menu:docallcmd", "{:?}", p.screens);
        assert_eq!(p.ids().len(), 3, "{:?}", p.screens);
        let (_, nothing) = east_of_hero(&s, 1);
        let p = play(&mut s, "C", &["m", &nothing]);
        p.finished();
        assert!(p.refused.is_some() || !p.messages.is_empty(), "{p:?}");
    }
}

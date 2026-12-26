//! M7c F1: the questions of the forms, the saddle and the tools, as a frontend meets them,
//! in both languages; and what the first-person view draws of a detection.

use nethacked_agent::scene::SceneTracker;
use nethacked_agent::{
    parse_new_game, ActionArgs, AgentSession, Answer, Command, MenuMode, MenuStep, MenuWindow,
    Prompt, PromptKind, Reply,
};
use nethacked_scene::Sense;
use nethacked_types::{Direction, Locale};

const LOCALES: [Locale; 2] = [Locale::En, Locale::Uk];

fn of_role(role: &'static str, locale: Locale) -> AgentSession {
    let config = parse_new_game(1, None, |k| (k == "role").then_some(role)).unwrap();
    let mut s = AgentSession::new_with_character(19, config).unwrap();
    s.set_dev(true);
    s.world_mut().locale = locale;
    s
}

/// The letter of the last thing in the pack.
fn last_letter(s: &AgentSession) -> char {
    let w = s.world();
    w.inv_letter(*w.invent().last().unwrap())
}

/// Turns her into `form` by a potion of polymorph under polymorph control.
fn polymorph(s: &mut AgentSession, form: &str) {
    s.stage(
        r#"{"items":[{"name":"potion of polymorph"}],
            "intrinsics":[{"prop":"PolymorphControl"}]}"#,
    )
    .unwrap();
    let args = ActionArgs {
        index: Some(s.world().invent().len() - 1),
        ..ActionArgs::default()
    };
    s.step_named("quaff", &args).unwrap();
    let args = ActionArgs {
        text: Some(form.into()),
        ..ActionArgs::default()
    };
    s.step_named("answer", &args).unwrap();
    assert!(s.world().hero.upolyd(), "{form}");
}

/// Runs a command, then answers whatever it leaves asked, as a frontend does: each prompt
/// comes with its answers so far.
fn play(s: &mut AgentSession, command: Command, answers: &[Answer]) -> (Vec<Prompt>, Vec<String>) {
    let mut prompts = Vec::new();
    let mut said = Vec::new();
    let mut rest = answers.iter().cloned();
    let mut command = command;
    let mut given = Vec::new();
    loop {
        match s.command(command.clone(), &given) {
            Reply::Ask(p) => {
                prompts.push(p);
                match rest.next() {
                    Some(a) => given.push(a),
                    None => break,
                }
            }
            Reply::Done { messages, .. } => {
                said.extend(messages);
                if s.pending_question().is_none() {
                    break;
                }
                command = Command::Answer;
                given.clear();
            }
            Reply::Refused { message } => {
                said.push(message);
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    (prompts, said)
}

fn asked(prompts: &[Prompt]) -> &Prompt {
    prompts.last().expect("a question")
}

fn yes_no(p: &Prompt) -> &str {
    match &p.kind {
        PromptKind::YesNo { choices } => choices,
        other => panic!("{}: {other:?}", p.text),
    }
}

fn east() -> Answer {
    Answer::Direction(Direction::East)
}

/// A knight with a tame pony east of her, the saddle on it: C's chance of it is tried again
/// while the pony resists.
fn saddled(locale: Locale) -> AgentSession {
    let mut s = of_role("knight", locale);
    s.stage(
        r#"{"items":[{"name":"saddle","buc":"uncursed"}],
            "monsters":[{"name":"pony","dx":1,"tame":true}]}"#,
    )
    .unwrap();
    let letter = last_letter(&s);
    let saddle = *s.world().invent().last().unwrap();
    for _ in 0..40 {
        if !s.world().invent().contains(&saddle) {
            return s;
        }
        play(&mut s, Command::Apply, &[Answer::Item(letter), east()]);
    }
    panic!("the pony resists every time");
}

#[test]
fn loot_asks_the_direction_and_whether_to_take_the_saddle_off() {
    for (locale, text) in LOCALES.into_iter().zip(["saddle", "сідл"]) {
        let mut s = saddled(locale);
        let (prompts, said) = play(&mut s, Command::Loot, &[east()]);
        assert!(
            prompts.iter().any(|p| p.kind == PromptKind::Direction),
            "{prompts:?} {said:?}"
        );
        let p = asked(&prompts);
        assert!(p.text.contains(text), "{}", p.text);
        assert_eq!(yes_no(p), "ynq");
    }
}

/// The status line says she rides; `^D` asks about the steed; a trap asks to go on.
#[test]
fn a_rider_is_told_so_and_asked_about_her_steed() {
    for (locale, ride, kick) in [
        (Locale::En, "Ride", "Kick your steed?"),
        (Locale::Uk, "Верхи", "Копнути свого скакуна?"),
    ] {
        let mut s = saddled(locale);
        for _ in 0..40 {
            if s.world().hero.mount.is_some() {
                break;
            }
            play(&mut s, Command::Ride, &[east()]);
        }
        assert!(s.world().hero.mount.is_some(), "no mount");
        let [_, two] = s.status_lines(80, false, false);
        assert!(two.ends_with(ride), "{two}");

        let (prompts, _) = play(&mut s, Command::Kick, &[]);
        let p = asked(&prompts);
        assert_eq!((p.text.as_str(), yes_no(p)), (kick, "yn"));

        // unskilled at riding, a trap set from the saddle may scare the steed
        s.stage(r#"{"items":[{"name":"land mine"}],"skills":{"riding":"unskilled"}}"#)
            .unwrap();
        let letter = last_letter(&s);
        let (prompts, said) = play(&mut s, Command::Apply, &[Answer::Item(letter)]);
        assert_eq!(yes_no(asked(&prompts)), "yn", "{prompts:?} {said:?}");
    }
}

#[test]
fn a_gaze_asks_before_it_confuses_a_peaceful_gnome() {
    for locale in LOCALES {
        let mut s = of_role("wizard", locale);
        polymorph(&mut s, "umber hulk");
        s.stage(r#"{"monsters":[{"name":"gnome","dy":1,"peaceful":true}]}"#)
            .unwrap();
        s.world_mut().player_pw = 100;
        let (prompts, said) = play(&mut s, Command::Monster, &[]);
        assert_eq!(yes_no(asked(&prompts)), "yn", "{prompts:?} {said:?}");
    }
}

/// C `yn_function` with `hidespinchars`: one key, not a line.
#[test]
fn hide_or_web_is_one_key() {
    for locale in LOCALES {
        let mut s = of_role("wizard", locale);
        polymorph(&mut s, "cave spider");
        let (prompts, _) = play(&mut s, Command::Monster, &[]);
        assert_eq!(yes_no(asked(&prompts)), "hsq");
        let (_, said) = play(&mut s, Command::Answer, &[Answer::YesNo('s')]);
        assert!(!said.is_empty());
        assert!(s.pending_question().is_none());
    }
}

/// The tools: the grease on her fingers, a stone, a polearm's target, a figurine's place and
/// the direction of a doffed hat.
#[test]
fn each_tool_asks_in_the_way_its_answer_is_given() {
    let kind = |item: &str, worn: &str, locale: Locale, answers: &[Answer]| {
        let mut s = of_role("wizard", locale);
        s.stage(&format!(r#"{{"items":[{{"name":"{item}"{worn}}}]}}"#))
            .unwrap();
        let command = match item {
            "fedora" => Command::Tip,
            _ => Command::Apply,
        };
        let mut all = vec![Answer::Item(last_letter(&s))];
        all.extend_from_slice(answers);
        let (prompts, said) = play(&mut s, command, &all);
        (asked(&prompts).clone(), said)
    };
    let wield = r#","worn":"wield""#;
    for locale in LOCALES {
        let (p, said) = kind("can of grease", r#","spe":5"#, locale, &[]);
        let PromptKind::Item { candidates, .. } = &p.kind else {
            panic!("{p:?} {said:?}");
        };
        assert!(p.text.contains("[- "), "{}", p.text);
        assert!(!candidates.is_empty());
        let (p, _) = kind("touchstone", "", locale, &[]);
        assert!(matches!(p.kind, PromptKind::Item { .. }), "{p:?}");
        for reach in ["halberd", "grappling hook"] {
            let (p, _) = kind(reach, wield, locale, &[]);
            assert_eq!(p.kind, PromptKind::Position, "{reach}");
        }
        let (p, _) = kind("figurine", "", locale, &[]);
        assert_eq!(p.kind, PromptKind::Direction, "{}", p.text);
        let (p, _) = kind("fedora", r#","worn":"armor""#, locale, &[]);
        assert_eq!(p.kind, PromptKind::Direction, "{}", p.text);
    }
}

/// `e` asks about the bars and the bear trap underfoot, though the pile is empty.
#[test]
fn a_metal_eater_is_asked_about_bars_and_a_bear_trap() {
    for locale in LOCALES {
        for terrain in ["iron_bars", "bear_trap"] {
            let mut s = of_role("wizard", locale);
            polymorph(&mut s, "xorn");
            // the stairs she begins on hold no trap
            let here = s.world().hero_coord();
            s.world_mut()
                .level
                .set_tile(here, nethacked_types::Tile::Room);
            s.stage(&format!(
                r#"{{"terrain":[{{"kind":"{terrain}","seen":true}}]}}"#
            ))
            .unwrap();
            let (prompts, said) = play(&mut s, Command::Eat, &[]);
            assert_eq!(yes_no(asked(&prompts)), "ynq", "{prompts:?} {said:?}");
        }
    }
}

#[test]
fn the_scene_shows_the_monsters_a_detection_found() {
    let mut s = of_role("wizard", Locale::En);
    s.stage(r#"{"items":[{"name":"potion of monster detection","buc":"uncursed"}]}"#)
        .unwrap();
    let args = ActionArgs {
        index: Some(s.world().invent().len() - 1),
        ..ActionArgs::default()
    };
    s.step_named("quaff", &args).unwrap();
    let view = s.pending_question().and_then(|q| q.browse).expect("browse");
    let hero = s.world().hero_coord();
    let scene = SceneTracker::new().translate_session(&s, &[], &[]);
    let found: Vec<_> = view.monsters.iter().filter(|(at, _)| *at != hero).collect();
    assert!(!found.is_empty());
    for &&(at, _) in &found {
        let there = |c: &&nethacked_scene::Creature| {
            (usize::from(c.at.x), usize::from(c.at.y)) == (at.x, at.y)
        };
        assert!(scene.creatures.iter().any(|c| there(&c)), "{at:?}");
    }
    assert!(scene.creatures.iter().any(|c| c.sense == Sense::Detected));
}

/// MCP, JSON-RPC and the Python environment's `act` answer by text actions.
#[test]
fn a_text_client_answers_the_spider_and_the_hat() {
    let act = |s: &mut AgentSession, name: &str, text: &str| {
        let args = ActionArgs {
            text: Some(text.into()),
            ..ActionArgs::default()
        };
        s.step_named(name, &args).unwrap();
    };
    for locale in LOCALES {
        let mut s = of_role("wizard", locale);
        polymorph(&mut s, "cave spider");
        act(&mut s, "monster", "");
        assert!(s.pending_question().is_some());
        act(&mut s, "answer", "s");
        assert!(s.pending_question().is_none());

        let mut s = of_role("wizard", locale);
        s.stage(r#"{"items":[{"name":"fedora","worn":"armor"}]}"#)
            .unwrap();
        act(&mut s, "tip", "");
        let q = s.pending_question().expect("what to tip");
        let hat = *s.world().invent().last().unwrap();
        let row = q.rows.iter().position(|r| r.item == hat).unwrap();
        act(&mut s, "answer", &row.to_string());
        act(&mut s, "answer", "l");
        assert!(s.pending_question().is_none(), "{:?}", s.pending_question());
    }
}

/// The hero as `form`, the `things` she has dropped at her feet; and what `,` then does.
fn form_over(form: &str, things: &[&str], levitating: bool) -> (AgentSession, Vec<String>, u64) {
    let mut s = of_role("wizard", Locale::En);
    polymorph(&mut s, form);
    let here = s.world().hero_coord();
    let w = s.world_mut();
    w.level.set_tile(here, nethacked_types::Tile::Room);
    for id in w.arena.items_at_floor(here) {
        w.arena.destroy_item(id);
    }
    for name in things {
        s.stage(&format!(r#"{{"items":[{{"name":"{name}"}}]}}"#))
            .unwrap();
        let args = ActionArgs {
            index: Some(s.world().invent().len() - 1),
            ..ActionArgs::default()
        };
        s.step_named("drop", &args).unwrap();
    }
    if levitating {
        s.stage(r#"{"intrinsics":[{"prop":"Levitation"}]}"#)
            .unwrap();
    }
    assert_eq!(s.world().arena.items_at_floor(here).len(), things.len());
    let turn = s.world().scheduler.turn;
    let (prompts, said) = play(&mut s, Command::Pickup, &[]);
    assert!(prompts.is_empty(), "{prompts:?}");
    let turns = s.world().scheduler.turn - turn;
    (s, said, turns)
}

/// C `pickup` of a `notake` form calls `check_here`: the window of a pile, the engine's line
/// for a big one.
// C: pickup.c pickup, check_here
#[test]
fn a_form_without_a_grasp_is_shown_the_pile_at_its_feet() {
    let has = |said: &[String], part: &str| said.iter().any(|l| l.contains(part));
    // the lichen has no eyes: she feels for the floor
    let seen = [
        ("baby long worm", "Things that are here:"),
        ("lichen", "Things that you feel here:"),
    ];
    for (form, title) in seen {
        let (_, said, turns) = form_over(form, &["dagger", "apple"], false);
        for part in [title, "dagger", "apple"] {
            assert!(has(&said, part), "{part}: {said:?}");
        }
        assert_eq!(turns, 0);
    }
    let five = ["dagger", "apple", "orange", "pear", "banana"];
    let (_, said, _) = form_over("baby long worm", &five, false);
    assert_eq!(said, ["There are several objects here."]);
    let (_, said, _) = form_over("baby long worm", &["dagger", "apple"], true);
    assert!(!has(&said, "Things that"), "{said:?}");
}

/// The cursor starts on the only monster a polearm reaches, and `.` there strikes it.
// C: apply.c use_pole, find_poleable_mon
#[test]
fn a_polearm_s_cursor_starts_on_its_target() {
    let mut s = of_role("wizard", Locale::En);
    let here = s.world().hero_coord();
    for x in 1..=2 {
        let c = nethacked_types::Coord::new_unchecked(here.x + x, here.y);
        s.world_mut().level.set_tile(c, nethacked_types::Tile::Room);
    }
    s.stage(
        r#"{"items":[{"name":"halberd","worn":"wield"}],
            "monsters":[{"name":"kobold","dx":2,"peaceful":false}]}"#,
    )
    .unwrap();
    let halberd = Answer::Item(last_letter(&s));
    let (prompts, said) = play(&mut s, Command::Apply, std::slice::from_ref(&halberd));
    let p = asked(&prompts);
    assert_eq!(p.kind, PromptKind::Position, "{said:?}");
    let target = nethacked_types::Coord::new_unchecked(here.x + 2, here.y);
    let start = s.cursor_start(&p.id);
    assert_eq!(start, target);
    let turn = s.world().scheduler.turn;
    let (_, said) = play(&mut s, Command::Answer, &[Answer::Position(start)]);
    assert!(!said.iter().any(|l| l.contains("Too close")), "{said:?}");
    assert!(said.iter().any(|l| l.contains("kobold")), "{said:?}");
    assert!(s.world().scheduler.turn > turn, "{said:?}");
}

/// C's "Aim for what?" is `PICK_ONE`: a letter answers it.
// C: apply.c use_grapple
#[test]
fn a_grapple_s_menu_picks_one() {
    let mut s = of_role("wizard", Locale::En);
    s.stage(
        r#"{"items":[{"name":"grappling hook","worn":"wield"}],
            "skills":{"flail":"Skilled"}}"#,
    )
    .unwrap();
    let hook = Answer::Item(last_letter(&s));
    let (prompts, _) = play(&mut s, Command::Apply, std::slice::from_ref(&hook));
    let at = s.cursor_start(&asked(&prompts).id);
    let east = nethacked_types::Coord::new_unchecked(at.x + 2, at.y);
    s.world_mut()
        .level
        .set_tile(east, nethacked_types::Tile::Room);
    let (prompts, said) = play(&mut s, Command::Answer, &[Answer::Position(east)]);
    let p = asked(&prompts);
    let PromptKind::Menu { items, mode } = &p.kind else {
        panic!("{p:?} {said:?}");
    };
    assert_eq!(*mode, MenuMode::One);
    let mut window = MenuWindow::new(items.clone(), mode.clone(), 0);
    let picked = window.key('b');
    assert!(!matches!(picked, MenuStep::Continue), "{picked:?}");
}

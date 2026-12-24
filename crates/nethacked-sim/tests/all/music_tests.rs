//! M6c U1: the hero's instruments and the passtune (music.c), against C's
//! traces and by the C lines that no trace reaches.

use nethacked_arena::ItemId;
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::Locale;
use nethacked_sim::oracle::{self, replay_turns_from, TurnReport};
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{GameEvent, SimulationWorld};
use nethacked_types::{Alignment, DbDir, DbUnder, DoorState, Tile, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, drop_at, give, room, spawn, HERO};

/// The traces that agree with C to the end.
const WHOLE: [&str; 32] = [
    "mu-bugle",
    "mu-confused-flute",
    "mu-confused-horn",
    "mu-deaf-drum",
    "mu-deaf-harp",
    "mu-deaf-horn",
    "mu-drum-leather",
    "mu-drum-quake",
    "mu-drum-quake-empty",
    "mu-flute-magic",
    "mu-flute-magic-empty",
    "mu-flute-wood",
    "mu-harp-magic",
    "mu-harp-magic-empty",
    "mu-harp-wood",
    "mu-horn-fire",
    "mu-horn-fire-empty",
    "mu-horn-fire-self",
    "mu-horn-frost",
    "mu-horn-frost-down",
    "mu-horn-frost-empty",
    "mu-horn-frost-self",
    "mu-horn-tooled",
    "mu-unchanging-twice",
    "tune-deaf",
    "tune-long",
    "tune-right-far",
    "tune-wrong-both",
    "tune-wrong-far",
    "tune-wrong-gears",
    "tune-wrong-none",
    "tune-wrong-tumblers",
];

/// The right tune by the bridge: compared up to the bridge's own card.
const TO_THE_BRIDGE: [(&str, &str); 4] = [
    ("tune-known", "open_drawbridge"),
    ("tune-lowercase", "open_drawbridge"),
    ("tune-right-close", "close_drawbridge"),
    ("tune-right-open", "open_drawbridge"),
];

/// The scenes ran without hunger (`lib/band.lua`'s `nh.debug_flags`); their
/// headers say `hunger=on`, for the recorder does not look into the library.
fn replay(name: &str) -> TurnReport {
    replay_turns_from(&oracle::load(name), |w| w.moveloop.debug_hunger = true)
}

// C: music.c do_play_instrument, do_improvisation, do_earthquake
#[test]
fn the_traces_of_music_replay_whole() {
    let mut bad = Vec::new();
    for name in WHOLE {
        let r = replay(name);
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        if end.is_some() || r.agreed != r.played {
            bad.push(format!("{name}: {} agreed, {end:?}", r.agreed));
        }
    }
    for (name, stub) in TO_THE_BRIDGE {
        let r = replay(name);
        let d = r.difference.as_ref();
        if d.and_then(|d| d.stub) != Some(stub) {
            bad.push(format!("{name}: {} agreed, {:?}", r.agreed, d));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

fn said(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

/// [`room`] with `kind`, of `charges`, as all that the hero of `level` has.
fn player(seed: u64, level: u32, kind: K, charges: i8) -> (SimulationWorld, ItemId) {
    let mut w = room();
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    w.moveloop.debug_mongen = true;
    w.level.flags.rndmongen = false;
    let hero = w.player_id;
    let h = &mut w.arena.actors[hero];
    (h.level, h.hp, h.max_hp) = (level, 500, 500);
    let instr = give(&mut w, hero, kind);
    w.arena.items[instr].enchantment = charges;
    w.vision_recalc();
    (w, instr)
}

/// She applies it and answers; what all of that said.
fn play(w: &mut SimulationWorld, replies: &[Reply]) -> Vec<String> {
    let mut lines = said(&w.step_player_action(ActionAst::Apply(0)));
    for reply in replies {
        assert!(
            w.pending.is_some(),
            "nothing asked before {reply:?}: {lines:?}"
        );
        lines.extend(said(
            &w.step_player_action(ActionAst::Answer(reply.clone())),
        ));
    }
    assert!(w.pending.is_none());
    lines
}

fn typed(text: &str) -> Reply {
    Reply::Text(text.into())
}

/// The castle: `tune` moves the raised bridge west of the hero.
fn at_the_bridge(tune: &str) -> SimulationWorld {
    let (mut w, _) = player(1, 1, K::WOODEN_FLUTE, 0);
    w.dungeon.topology.stronghold_level = w.u_uz();
    w.dungeon.tune = tune.into();
    let (dir, under) = (DbDir::West, DbUnder::Moat);
    let bridge = Tile::Drawbridge {
        open: false,
        dir,
        under,
    };
    w.level.set_tile(at(HERO.0 - 1, HERO.1), bridge);
    w
}

// C: music.c:836-866 do_play_instrument, a note counted once
#[test]
fn the_bridge_counts_each_note_of_the_tune_once() {
    let cases = [
        // the last A finds every A of the tune counted
        (
            "AABCD",
            "baaaa",
            "You hear 2 tumblers click and 1 gear turn.",
        ),
        ("AABCD", "EEAEE", "You hear 1 tumbler click."),
        ("ABCDE", "a", "You hear 1 gear turn."),
        ("ABCDE", "  A  G ", "You hear 1 gear turn."),
        // an H is a B; the fifth is wrong
        ("ABCDE", "ahcdf", "You hear 4 gears turn."),
    ];
    for (tune, notes, line) in cases {
        let mut w = at_the_bridge(tune);
        let lines = play(&mut w, &[Reply::No, typed(notes)]);
        assert_eq!(lines[1], line, "{notes} for {tune}");
        assert_eq!(w.plight.uevent.uheard_tune, 1);
    }
    // five right notes and more: now she knows it, and is asked
    let mut w = at_the_bridge("ABCDE");
    play(&mut w, &[Reply::No, typed("ABCDEF")]);
    assert_eq!(w.plight.uevent.uheard_tune, 2);
    w.step_player_action(ActionAst::Apply(0));
    w.step_player_action(ActionAst::Answer(Reply::No));
    assert_eq!(w.pending_question().unwrap().text, "Play the passtune?");
}

// C: music.c:768-797, :888 do_play_instrument's ECMD_OK
#[test]
fn an_answer_that_is_no_music_takes_no_time() {
    let ways = [
        vec![Reply::Quit],
        vec![Reply::No, Reply::Quit],
        vec![Reply::No, Reply::No, Reply::Quit],
    ];
    for (n, ways) in ways.into_iter().enumerate() {
        let mut w = at_the_bridge("ABCDE");
        w.plight.uevent.uheard_tune = if n == 2 { 2 } else { 0 };
        let turn = w.scheduler.turn;
        assert_eq!(play(&mut w, &ways), ["Never mind."]);
        assert_eq!(w.scheduler.turn, turn);
    }
    let (mut w, _) = player(1, 1, K::TOOLED_HORN, 0);
    let turn = w.scheduler.turn;
    w.hero_props.get_mut(Prop::Strangled).intrinsic = 5;
    assert_eq!(
        play(&mut w, &[]),
        ["You are incapable of playing the horn."]
    );
    w.plight.uinwater = true;
    assert_eq!(play(&mut w, &[]), ["You can't play music underwater!"]);
    assert_eq!(w.scheduler.turn, turn);
}

// C: music.c:596-600 do_improvisation, getdir's failure
#[test]
fn a_magic_horn_without_a_direction_spends_its_charge_and_the_turn() {
    let (mut w, horn) = player(1, 1, K::FROST_HORN, 3);
    let turn = w.scheduler.turn;
    let lines = play(&mut w, &[Reply::Yes, Reply::Quit]);
    assert_eq!(lines[1], "The horn vibrates.");
    assert_eq!(w.arena.items[horn].enchantment, 2);
    assert!(w.scheduler.turn > turn);
}

// C: zap.c:2752-2792 zapyourself's horns
#[test]
fn a_horn_at_herself_hurts_only_who_does_not_resist() {
    let cases = [
        (
            K::FIRE_HORN,
            Prop::FireRes,
            "You feel rather warm.",
            "You've set yourself afire!",
        ),
        (
            K::FROST_HORN,
            Prop::ColdRes,
            "You feel a little chill.",
            "You imitate a popsicle!",
        ),
    ];
    for (kind, prop, warm, hurt) in cases {
        for (resists, line) in [(true, warm), (false, hurt)] {
            let (mut w, _) = player(1, 1, kind, 3);
            // the Valkyrie's own cold resistance is not wanted here
            w.hero_props.get_mut(prop).intrinsic = 0;
            if resists {
                walk::grant(&mut w, prop);
            }
            let lines = play(&mut w, &[Reply::Yes, typed(".")]);
            assert!(lines.iter().any(|l| l == line), "{lines:?}");
            let hp = w.arena.actors[w.player_id].hp;
            assert_eq!(hp == 500, resists, "{hp}");
        }
    }
}

// C: music.c charm_snakes, calm_nymphs
#[test]
fn wooden_instruments_calm_snakes_and_nymphs() {
    for (kind, species, line) in [
        (
            K::WOODEN_FLUTE,
            M::COBRA,
            "The cobra freezes, then sways with the music, and now seems quieter.",
        ),
        (
            K::WOODEN_HARP,
            M::WOOD_NYMPH,
            "The wood nymph listens cheerfully to the music, then seems quieter.",
        ),
    ] {
        let (mut w, _) = player(1, 30, kind, 0);
        let mon = spawn(&mut w, species, at(HERO.0 + 3, HERO.1));
        let far = spawn(&mut w, species, at(HERO.0 + 10, HERO.1));
        let lines = play(&mut w, &[Reply::Yes]);
        assert!(lines.iter().any(|l| l == line), "{lines:?}");
        assert!(w.arena.actors[mon].is_peaceful);
        assert!(!w.arena.actors[far].is_peaceful);
    }
}

/// The drum shakes a level that `prepare` furnished, until the square beside
/// her is a pit or `seeds` are over.
fn quake(prepare: impl Fn(&mut SimulationWorld)) -> Option<(SimulationWorld, Vec<String>)> {
    (0..60).find_map(|seed| {
        let (mut w, _) = player(seed, 30, K::DRUM_OF_EARTHQUAKE, 3);
        prepare(&mut w);
        w.vision_recalc();
        let lines = play(&mut w, &[]);
        let beside = at(HERO.0 + 1, HERO.1);
        let trap = w.level.traps.get(&beside)?;
        (trap.trap_type == TrapType::Pit && trap.tseen).then_some((w, lines))
    })
}

// C: music.c:425-497 do_earthquake's switch
#[test]
fn an_earthquake_swallows_what_stands_there_but_no_high_altar() {
    let (align, shrine) = (Alignment::Lawful, false);
    let altar = |sanctum| Tile::Altar {
        align,
        shrine,
        sanctum,
    };
    let beside = at(HERO.0 + 1, HERO.1);
    let door = Tile::Door {
        state: DoorState::NoDoor,
        trapped: false,
    };
    let (looted, warned, blessed) = (false, false, false);
    let (pudding, dishwasher, ring) = (false, false, false);
    let (disturbed, empty) = (false, false);
    #[rustfmt::skip]
    let stands = [
        (Tile::Fountain { looted, warned, blessed }, "The fountain falls into a chasm."),
        (Tile::Sink { pudding, dishwasher, ring }, "The kitchen sink falls into a chasm."),
        (Tile::Grave { disturbed, empty }, "The headstone topples into a chasm."),
        (Tile::Throne { looted }, "The throne falls into a chasm."),
    ];
    for (tile, line) in stands {
        let (w, lines) = quake(|w| w.level.set_tile(beside, tile.clone())).unwrap();
        assert!(lines.iter().any(|m| m == line), "{lines:?}");
        assert_eq!(*w.level.get_tile(beside), Tile::Room);
    }
    for (tile, line) in [
        (altar(false), Some("The lawful altar falls into a chasm.")),
        (Tile::SecretCorr, Some("A secret corridor is revealed.")),
        (door, None),
    ] {
        let (w, lines) = quake(|w| w.level.set_tile(beside, tile.clone())).unwrap();
        assert_eq!(lines[0], "You start playing your drum.");
        assert_eq!(lines[1], "You produce a heavy, thunderous rolling!");
        assert_eq!(lines[2], "The entire dungeon is shaking around you!");
        assert!(
            line.is_none_or(|l| lines.iter().any(|m| m == l)),
            "{lines:?}"
        );
        assert_ne!(*w.level.get_tile(beside), altar(false));
    }
    assert!(quake(|w| w.level.set_tile(beside, altar(true))).is_none());
    // a door only collapses, and leaves its doorway
    let locked = Tile::Door {
        state: DoorState::Locked,
        trapped: true,
    };
    assert!(quake(|w| w.level.set_tile(beside, locked.clone())).is_none());
}

// C: music.c:236-296 do_pit's boulder and monster
#[test]
fn a_boulder_fills_the_chasm_and_a_monster_falls_in() {
    let beside = at(HERO.0 + 1, HERO.1);
    let filled = (0..60).any(|seed| {
        let (mut w, _) = player(seed, 30, K::DRUM_OF_EARTHQUAKE, 3);
        let boulder = drop_at(&mut w, beside, K::BOULDER);
        w.vision_recalc();
        let lines = play(&mut w, &[]);
        let fell = lines
            .iter()
            .any(|l| l == "KADOOM!  The boulder falls into a chasm!");
        assert_eq!(fell, !w.arena.items.contains_key(boulder), "{lines:?}");
        assert!(!fell || !w.level.traps.contains_key(&beside));
        fell
    });
    assert!(filled);
    let (_, lines) = quake(|w| {
        let newt = spawn(w, M::NEWT, at(HERO.0 + 1, HERO.1));
        (w.arena.actors[newt].hp, w.arena.actors[newt].max_hp) = (1, 1);
    })
    .unwrap();
    let fall = lines
        .iter()
        .position(|l| l == "The newt falls into a chasm!");
    assert_eq!(lines[fall.unwrap() + 1], "You destroy the newt!");
}

// C: music.c:297-343 do_pit's hero
#[test]
fn the_hero_falls_in_and_is_shaken_there() {
    let shaken = (0..60).any(|seed| {
        let (mut w, _) = player(seed, 30, K::DRUM_OF_EARTHQUAKE, 9);
        let mut lines = play(&mut w, &[]);
        if !lines.iter().any(|l| l == "You fall into a chasm!") {
            return false;
        }
        assert_eq!(w.plight.utraptype, UTrapType::Pit);
        assert!(w.arena.actors[w.player_id].hp < 500);
        w.plight.utrap = 50;
        lines = play(&mut w, &[]);
        assert!(!lines.iter().any(|l| l == "You fall into a chasm!"));
        lines
            .iter()
            .any(|l| l == "You are jostled around violently!")
    });
    assert!(shaken);
}

// every line of the instruments has its Ukrainian text
#[test]
fn a_ukrainian_hero_reads_no_english() {
    let kinds = [
        K::WOODEN_FLUTE,
        K::MAGIC_FLUTE,
        K::TOOLED_HORN,
        K::FROST_HORN,
        K::FIRE_HORN,
        K::WOODEN_HARP,
        K::MAGIC_HARP,
        K::BUGLE,
        K::LEATHER_DRUM,
        K::DRUM_OF_EARTHQUAKE,
    ];
    for (kind, charges) in kinds.into_iter().flat_map(|k| [(k, 0), (k, 5)]) {
        let (mut w, _) = player(1, 5, kind, charges);
        w.locale = Locale::Uk;
        let mut lines = said(&w.step_player_action(ActionAst::Apply(0)));
        if w.pending.is_some() {
            lines.extend(said(&w.step_player_action(ActionAst::Answer(Reply::Yes))));
        }
        if w.pending.is_some() {
            lines.extend(said(&w.step_player_action(ActionAst::Answer(typed(".")))));
        }
        assert!(lines.len() >= 2, "{kind:?}: {lines:?}");
        for line in lines {
            assert!(!line.chars().any(|c| c.is_ascii_alphabetic()), "{line}");
        }
    }
}

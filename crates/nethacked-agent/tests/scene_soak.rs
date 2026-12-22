//! Bots play; every scene on the way keeps the contract, alone and after the
//! one before it.

use nethacked_agent::arena::{AgentPolicy, RandomPolicy, SpeedrunPolicy, SurvivalPolicy};
use nethacked_agent::scene::SceneTracker;
use nethacked_agent::AgentSession;
use nethacked_data::{CharacterConfig, Gender, RaceId, RoleId};
use nethacked_scene::{check_pair, Scene};
use nethacked_sim::ActionAst;
use nethacked_types::Alignment;
use std::collections::BTreeSet;

fn env(name: &str, plain: u64) -> u64 {
    std::env::var(name).map_or(plain, |v| v.parse().unwrap())
}

/// The looks of a scene that NetHack does not have.
fn strangers(sc: &Scene) -> Vec<String> {
    let hands = sc.hero.hands.iter();
    let all = (sc
        .cells
        .iter()
        .filter_map(|c| c.objects.as_ref())
        .map(|o| &o.top))
    .chain(sc.creatures.iter().filter_map(|c| c.look.as_ref()))
    .chain(hands.flat_map(|h| [&h.main, &h.off, &h.gloves]).flatten())
    .chain(sc.hud.inventory.iter().map(|i| &i.look))
    .chain(sc.hero.face.iter())
    .chain(sc.hero.engulfed.iter());
    all.filter(|l| !l.known())
        .map(|l| format!("unknown look {}", l.key))
        .collect()
}

/// Plays one game of `commands` commands and returns what broke.
fn play(seed: u64, role: RoleId, commands: u64, keep: &mut dyn FnMut(&Scene)) -> BTreeSet<String> {
    let config = CharacterConfig {
        role,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        ..CharacterConfig::default()
    };
    let mut s = AgentSession::new_with_character(seed, config).unwrap();
    let mut policy: Box<dyn AgentPolicy> = match seed % 3 {
        0 => Box::new(RandomPolicy::new(seed)),
        1 => Box::new(SurvivalPolicy::new()),
        _ => Box::new(SpeedrunPolicy::new()),
    };
    let mut stray = RandomPolicy::new(seed);
    let mut tracker = SceneTracker::new();
    let mut last: Option<Scene> = None;
    let mut bad = BTreeSet::new();
    let mut free = 0;
    for _ in 0..commands {
        if s.world().game_end().is_some() {
            break;
        }
        let obs = s.get_observation();
        let turn = s.world().scheduler.turn;
        let action = match free {
            0..=2 => policy.decide_action(&obs, s.world()),
            3..=8 => stray.decide_action(&obs, s.world()),
            _ => ActionAst::Wait,
        };
        let refused = s.step(action).is_err();
        free = if refused || s.world().scheduler.turn == turn {
            free + 1
        } else {
            0
        };
        let status = s.status_lines(80, true, true).to_vec();
        let scene = tracker.translate_session(&s, &[], &status);
        bad.extend(scene.check().err().into_iter().flatten());
        if let Some(l) = &last {
            bad.extend(check_pair(l, &scene).err().into_iter().flatten());
        }
        bad.extend(strangers(&scene));
        keep(&scene);
        last = Some(scene);
    }
    bad
}

#[test]
fn every_scene_of_a_played_game_keeps_the_contract() {
    use RoleId::*;
    let roles = [
        Valkyrie,
        Wizard,
        Barbarian,
        Rogue,
        Knight,
        Monk,
        Healer,
        Tourist,
        Archaeologist,
    ];
    let (from, games) = (env("SOAK_FROM", 0), env("SOAK_GAMES", 9));
    let commands = env("SOAK_COMMANDS", 60);
    let mut bad = BTreeSet::new();
    let (mut n, mut levels, mut most) = (0u64, BTreeSet::new(), 0);
    let mut out = std::env::var("SOAK_OUT")
        .ok()
        .map(|p| std::fs::File::create(p).unwrap());
    for seed in from..from + games {
        let role = roles[seed as usize % roles.len()];
        let found = play(seed, role, commands, &mut |sc| {
            n += 1;
            levels.insert((seed, sc.level.key));
            most = most.max(sc.turn);
            if n % 7 == 0 {
                if let Some(f) = &mut out {
                    use std::io::Write;
                    writeln!(f, "{}", serde_json::to_string(sc).unwrap()).unwrap();
                }
            }
        });
        bad.extend(found.into_iter().map(|b| format!("seed {seed}: {b}")));
    }
    println!("{n} scenes, {} levels, up to turn {most}", levels.len());
    assert!(bad.is_empty(), "{} kinds: {bad:#?}", bad.len());
}

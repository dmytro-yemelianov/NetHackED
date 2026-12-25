//! Card R1 of M7b: the steps of a new game of every role, race, gender and alignment that C
//! recorded (`r-start-*`, `r-random-*`), each from C's own draws.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use nethacked_arena::ActorSex;
use nethacked_data::{get_patron_deity, CharacterConfig, Gender, RaceId, RoleId};
use nethacked_sim::mon_types::MmFlags;
use nethacked_sim::oracle::{self, Draw, Trace, TraceEvent};
use nethacked_sim::{SimulationWorld, WornMask};
use nethacked_types::{Alignment, Skill, Tile};

/// The recorded new games, by name.
fn new_games() -> Vec<String> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle/traces");
    let names = std::fs::read_dir(dir).expect("the traces");
    let names = names.map(|e| e.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<String> = names
        .filter_map(|n| n.strip_suffix(".trace").map(String::from))
        .filter(|n| n.starts_with("r-start-") || n.starts_with("r-random-"))
        .collect();
    names.sort();
    assert!(names.len() > 40, "{names:?}");
    names
}

/// The character that the header of the trace tells.
pub(crate) fn config_of(t: &Trace) -> CharacterConfig {
    let h = |key: &str| t.header[key].to_lowercase();
    let role = h("role").replace("archeologist", "archaeologist");
    let role = role.replace("priestess", "priest");
    let role = RoleId::ALL
        .into_iter()
        .find(|r| format!("{r:?}").to_lowercase() == role);
    CharacterConfig {
        role: role.expect("a role of C's"),
        race: match h("race").as_str() {
            "human" => RaceId::Human,
            "elf" => RaceId::Elf,
            "dwarf" => RaceId::Dwarf,
            "gnome" => RaceId::Gnome,
            _ => RaceId::Orc,
        },
        gender: match h("gender").as_str() {
            "male" => Gender::Male,
            _ => Gender::Female,
        },
        alignment: match h("align").as_str() {
            "lawful" => Alignment::Lawful,
            "neutral" => Alignment::Neutral,
            _ => Alignment::Chaotic,
        },
        ..CharacterConfig::default()
    }
}

/// The draws of C's step `step`.
fn step_draws(t: &Trace, step: &str) -> Vec<Draw> {
    let is_step = |e: &TraceEvent| matches!(e, TraceEvent::Step { name, .. } if name == step);
    let after = t.events.iter().skip_while(|e| !is_step(e)).skip(1);
    after
        .take_while(|e| !matches!(e, TraceEvent::Step { .. }))
        .filter_map(|e| match e {
            TraceEvent::Rng(d) => Some(d.clone()),
            _ => None,
        })
        .collect()
}

/// `run` over a new hero of each trace, with the draws of `step` that `mine` keeps: it must take
/// them all.
fn each_step(
    step: &str,
    mine: impl Fn(&Draw) -> bool,
    run: impl Fn(&str, &Trace, &mut SimulationWorld, &[Draw]),
) {
    for name in new_games() {
        let t = oracle::load(&name);
        let mut w = SimulationWorld::new_with_character(1, config_of(&t));
        let draws: Vec<Draw> = step_draws(&t, step).into_iter().filter(&mine).collect();
        w.attach_tape(draws.clone());
        run(&name, &t, &mut w, &draws);
        assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
    }
}

// C: role.c role_init
#[test]
fn role_init_draws_the_genders_of_her_quest_and_the_gods_of_a_priest() {
    // the draws of `randrole_filtered`, `randrace` and `randalign` are the choice's
    let mine = |d: &Draw| d.site.starts_with("role_init ") || d.site.starts_with("randrole ");
    each_step("role_init", mine, |name, _, w, draws| {
        w.role_init_draws();
        let gend = draws.iter().find(|d| d.site.ends_with("role.c:2060"));
        if let Some(d) = gend {
            assert_eq!(w.quest_state.nemgend, u8::from(d.result < 50), "{name}");
        }
    });
}

// C: role.c role_init; pray.c align_gname
#[test]
fn a_priest_has_the_gods_of_another_role() {
    let mut seen = std::collections::BTreeSet::new();
    for seed in 1..=20 {
        let mut w = SimulationWorld::new_with_character(
            seed,
            CharacterConfig {
                role: RoleId::Priest,
                alignment: Alignment::Neutral,
                ..CharacterConfig::default()
            },
        );
        let role = w.pantheon.expect("a Priest borrows gods");
        assert_ne!(role, RoleId::Priest);
        let hers = get_patron_deity(role, Alignment::Neutral).name;
        assert_ne!(hers, "Moloch");
        let c = w.hero_coord();
        w.level.set_tile(
            c,
            Tile::Altar {
                align: Alignment::Neutral,
                sanctum: false,
                shrine: false,
            },
        );
        let rules = std::sync::Arc::clone(&w.ruleset);
        let saved = w.to_save_json().unwrap();
        let again = SimulationWorld::from_save_json(&saved, rules, &w.ruleset_ref).unwrap();
        let altar = again.dfeature_at(c).unwrap();
        assert!(altar.contains(&hers), "{seed}: {altar}");
        seen.insert(hers);
    }
    assert!(seen.len() > 3, "{seen:?}");
    let valkyrie = SimulationWorld::new_with_character(1, CharacterConfig::default());
    assert_eq!(valkyrie.pantheon, None);
}

// C: u_init.c u_init_misc
#[test]
fn u_init_misc_draws_the_hand_that_her_pack_names() {
    let left = AtomicUsize::new(0);
    // the rest is the shuffle of nhlib.lua (nhlua.c l_nhcore_init)
    let mine = |d: &Draw| !d.site.starts_with("nhl_rn2 ");
    each_step("u_init_misc", mine, |name, _, w, draws| {
        w.u_init_misc();
        assert_eq!(w.lefty(), draws.last().unwrap().result == 0, "{name}");
        left.fetch_add(usize::from(w.lefty()), Ordering::Relaxed);
        let hand = if w.lefty() { "left" } else { "right" };
        let pack = w.invent().into_iter();
        let held = pack.filter(|id| w.owornmask(*id).contains(WornMask::W_WEP));
        for id in held.filter(|id| !w.bimanual(Some(*id))) {
            let said = w.doname(id);
            assert!(said.contains(&format!("{hand} hand")), "{name}: {said}");
        }
    });
    assert!(left.into_inner() > 0, "no left-handed hero in the traces");
}

/// The fields of C's `hero` lines when it came to the step `step`, the last value of each: C
/// writes them after the step's own line.
fn hero_at(t: &Trace, step: &str) -> HashMap<String, String> {
    let mut fields = HashMap::new();
    let mut there = false;
    for event in &t.events {
        match event {
            TraceEvent::Step { .. } if there => break,
            TraceEvent::Step { name, .. } => there = name == step,
            TraceEvent::State { tag, text } if tag == "hero" => {
                let pairs = text.split(' ').filter_map(|f| f.split_once('='));
                fields.extend(pairs.map(|(k, v)| (k.to_string(), v.to_string())));
            }
            _ => {}
        }
    }
    fields
}

fn numbers<T: serde::de::DeserializeOwned>(c: &HashMap<String, String>, key: &str) -> T {
    serde_json::from_str(&c[key]).unwrap_or_else(|e| panic!("{key}={}: {e}", c[key]))
}

// C: u_init.c u_init_inventory_attrs, u_init_skills_discoveries; attrib.c vary_init_attr
#[test]
fn her_attributes_her_skills_and_her_power_are_cs() {
    let any = |_: &Draw| true;
    each_step("u_init_inventory_attrs", any, |name, t, w, _| {
        let c = hero_at(t, "u_init_inventory_attrs");
        (w.player_pw, w.player_max_pw) = (numbers(&c, "uen"), numbers(&c, "uenmax"));
        w.progress.en_increments = numbers(&c, "ueninc");
        w.u_init_inventory_attrs();
        let c = hero_at(t, "u_init_skills_discoveries");
        let attrs = ["str", "int", "wis", "dex", "con", "cha"].map(|a| numbers::<i32>(&c, a));
        assert_eq!(w.progress.attr_base, attrs, "{name}");
        assert_eq!(
            w.progress.attr_max.to_vec(),
            numbers::<Vec<i32>>(&c, "amax")
        );
        assert_eq!(w.player_gold, numbers::<u32>(&c, "gold"), "{name}");

        let before = w.player_max_pw;
        w.u_init_skills_discoveries();
        let c = hero_at(t, "newgame_end");
        let tree = &w.hero.skills;
        let known = Skill::ALL.into_iter().filter(|s| !tree.restricted(*s));
        let skills: Vec<[i32; 4]> = known
            .map(|s| {
                let practice = i32::from(tree.advance[&s]);
                [
                    s as i32,
                    tree.level(s) as i32,
                    tree.max_level(s) as i32,
                    practice,
                ]
            })
            .collect();
        assert_eq!(skills, numbers::<Vec<[i32; 4]>>(&c, "skills"), "{name}");
        let power = (w.player_pw, w.player_max_pw);
        assert_eq!(power, (numbers(&c, "uen"), numbers(&c, "uenmax")), "{name}");
        // C writes u.ueninc below her level alone; u_init.c:1411 sets that of her level (F209)
        let mut gained: Vec<i32> = numbers(&c, "ueninc");
        gained.extend((power.1 > before).then_some(5));
        assert_eq!(w.progress.en_increments, gained, "{name}");
        let ac = w.arena.actors[w.player_id].ac;
        assert_eq!(ac, numbers::<i32>(&c, "ac"), "{name}");
    });
}

// C: makemon.c makemon
#[test]
fn her_nemesis_has_the_gender_role_init_chose() {
    let config = CharacterConfig {
        role: RoleId::Wizard,
        ..CharacterConfig::default()
    };
    for (gend, sex) in [(0, ActorSex::Male), (1, ActorSex::Female)] {
        let mut w = SimulationWorld::new_with_character(1, config.clone());
        w.quest_state.nemgend = gend;
        let mut named = w.ruleset.monsters.iter();
        let nemesis = named.position(|m| m.name == "Dark One");
        for _ in 0..8 {
            let mon = w.makemon(nemesis, None, MmFlags::ANGRY, &mut Vec::new());
            let mon = mon.expect("a place for him");
            assert_eq!(w.arena.actors[mon].sex, Some(sex));
            w.births = Default::default(); // he is unique
        }
    }
}

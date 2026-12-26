//! M7a's and M7b's traces (those with the `@magic` fields), each replayed by
//! `replay_turns_from`: how far it goes and what stops it, against
//! `tests/oracle/magic/<card>.tsv` (the choice of a hero by `replay_choice`), a file a card so that the lanes of wave 1
//! change their own. A row is the trace, then `whole`, `dies` (agrees up to
//! the death C's debug hero outlives, and the trace goes on: the rest is not
//! played), `stub <C function>` (a stub it entered, or a command the engine
//! does not have) or `differs <kind>` (before any stub: a finding), then the
//! number of commands (`whole`, `dies`) or the command, from 0.
//!
//! A port that changes a row writes the tables anew:
//! `BLESS_MAGIC_REPLAYS=1 cargo test -p nethacked-sim --test all oracle_magic`.
//! `SHOW_MAGIC_REPLAY=<trace>,<trace>` prints what stops those traces instead.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use nethacked_data::{get_pantheon_for_role, ItemKindId as K, RoleId, WornMask};
use nethacked_sim::oracle::{self, replay_turns_from, Trace, TurnReport};
use nethacked_sim::world::SimulationWorld;

use crate::m7b_choice_tests::parts;
use crate::m7b_new_game_tests::config_of;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/oracle");

/// The card of a trace, by the first word of its name.
fn card_of(name: &str) -> &'static str {
    let first = name.split('-').next().unwrap_or(name);
    let cards: [(&str, &[&str]); 24] = [
        ("B1", &["ball", "field", "moon"]),
        ("S1", &["spell", "jump"]),
        ("P1", &["pray", "angry"]),
        ("P2", &["offer", "turn"]),
        ("W1", &["wand", "mirror", "polypile", "detect"]),
        ("Q1", &["potion", "dip"]),
        ("G1", &["engrave", "marker"]),
        ("C1", &["poly", "golem", "were"]),
        // M7b's, by the card of wave 1 that owns the scenes
        ("R1", &["r"]),
        ("E1", &["ea"]),
        ("E2", &["tn"]),
        ("L1", &["lt"]),
        ("K1", &["zd"]),
        ("A1", &["af"]),
        ("A2", &["iv"]),
        ("D2", &["po"]),
        ("D1", &["dx"]),
        // M7c's, by the card of wave 1; S1 and L1 are taken above
        ("H1", &["h1"]),
        ("H2", &["h2"]),
        ("M7c-L1", &["l1"]),
        ("M7c-S1", &["s1"]),
        ("T1", &["t1"]),
        ("T2", &["t2"]),
        ("T3", &["t3"]),
    ];
    let found = cards.iter().find(|c| c.1.contains(&first));
    found
        .unwrap_or_else(|| panic!("{name}: no card for its name"))
        .0
}

fn outcome(r: &TurnReport) -> String {
    if let Some(d) = &r.difference {
        return match d.stub {
            Some(stub) => format!("stub {stub}\t{}", d.command),
            None => format!("differs {:?}\t{}", d.kind, d.command),
        };
    }
    match (r.not_ported, &r.stopped) {
        (Some(function), _) => format!("stub {function}\t{}", r.commands - 1),
        (None, Some(why)) => format!("unplayed {why}"),
        (None, None) if r.outlived.is_some() => format!("dies\t{}", r.commands),
        (None, None) => format!("whole\t{}", r.commands),
    }
}

/// The traces whose hero's line has the `@magic` fields.
fn magic_traces() -> Vec<String> {
    let files = std::fs::read_dir(format!("{ROOT}/traces")).expect("the traces");
    let mut names: Vec<String> = files
        .map(|e| e.expect("a file").path())
        .filter(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains(" spells=[")))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .collect();
    names.sort();
    names
}

/// The lines of the trace's script.
fn script(name: &str) -> Vec<String> {
    let script = scenario(name, "script");
    script.lines().map(|l| l.trim().to_string()).collect()
}

/// The scenario's file `ext`; "" if there is none. A trace's name may end in the number of
/// a run, which its scenario's does not.
fn scenario(name: &str, ext: &str) -> String {
    let scripts = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/oracle/scenarios"
    );
    let read = |stem: &str| std::fs::read_to_string(format!("{scripts}/{stem}.{ext}")).ok();
    let run_of = || match name.rsplit_once('-') {
        Some((stem, run)) if run.bytes().all(|b| b.is_ascii_digit()) => read(stem),
        _ => None,
    };
    read(name).or_else(run_of).unwrap_or_default()
}

/// `gl.lastinvnr`, which no line tells: the letter of the last object that
/// the setup gave her, or the new game's if it gave none.
// C: invent.c assigninvlet
fn last_letter(name: &str, w: &mut SimulationWorld) {
    let pack = w.invent().into_iter();
    let last = pack.max_by_key(|id| w.arena.items[*id].obj.o_id);
    let letter = last.map(|id| w.inv_letter(id));
    if let Some(l) = letter.filter(|_| scenario(name, "lua").contains("giveobj")) {
        match l {
            'a'..='z' => w.lastinvnr = l as u8 - b'a',
            'A'..='Z' => w.lastinvnr = l as u8 - b'A' + 26,
            _ => {}
        }
    }
    saddle_letter(name, w);
}

/// A saddle that she put on her mount before the log had the last letter, and
/// left the pack with it: the lua gives it last, into an empty pack.
// C: steed.c use_saddle
fn saddle_letter(name: &str, w: &mut SimulationWorld) {
    let lua = scenario(name, "lua");
    let given = lua.matches("u.giveobj(").count();
    let carried = (w.invent().into_iter()).any(|id| w.otyp(id) == Some(K::SADDLE));
    if lua.contains(r#"obj.new("uncursed saddle")"#) && !carried {
        w.lastinvnr = given as u8 - 1;
    }
}

/// The types of what she carries, known without the exercise C gave before
/// the log, and her artifacts, which ^I discovers too: `artifacts` is false
/// when the script made hers after it.
// C: invent.c fully_identify_obj
fn discover_pack(artifacts: bool, w: &mut SimulationWorld) {
    for id in w.invent() {
        if artifacts && w.arena.items[id].artifact_id.is_some() {
            w.fully_identify_obj(id);
        }
        if let Some(kind) = w.otyp(id) {
            w.discover_object(kind, true, true, false);
        }
    }
}

/// The types that C names as they are put on, which she wears since before
/// the log.
// C: do_wear.c Cloak_on, Boots_on
fn discover_worn(w: &mut SimulationWorld) {
    for slot in [WornMask::W_ARMC, WornMask::W_ARMF] {
        let Some(kind) = w.worn().slot(slot).and_then(|id| w.otyp(id)) else {
            continue;
        };
        if [K::CLOAK_OF_PROTECTION, K::LEVITATION_BOOTS].contains(&kind) {
            w.discover_object(kind, true, true, false);
        }
    }
}

/// What the script did before the log and no line of the trace tells:
/// `identify`, the debug mode's ^I; the wounded legs of `wizintrinsic`, a
/// property without `u.atemp`; and the load that C has told her of.
fn before_the_log(name: &str, w: &mut SimulationWorld) {
    let script = script(name);
    let has = |line: &str| script.iter().any(|l| l == line);
    if has("identify") {
        let made = script.iter().position(|l| l.starts_with("set artifact "));
        discover_pack(made < script.iter().position(|l| l == "identify"), w);
    }
    if has("pickrow wounded legs") {
        w.progress.atemp[nethacked_sim::progress::A_DEX] = 0;
    }
    // her load was told if she had a turn before the log, or by set_wounded_legs (do.c)
    let mut before = script.iter().take_while(|l| *l != "log on");
    if before.any(|l| l.starts_with("key ") || l == "pickrow wounded legs") {
        w.progress.last_reported_encumbrance = w.hero_encumbrance();
    }
    discover_worn(w);
    last_letter(name, w);
}

/// Whether her kit had taught her the scroll that she writes, which no line tells: C asks her
/// luck only for a type she does not know (write.c:321). The engine's own kit taught her others.
// C: write.c dowrite
fn written_type(name: &str, trace: &str, w: &mut SimulationWorld) {
    let writes = |l: &String| l.starts_with("line ") && l.ends_with("identify");
    if script(name).iter().any(writes) && trace.contains("\ncmd line ") {
        let known = !trace.contains("@dowrite write.c:321");
        w.set_oc_name_known(K::SCR_IDENTIFY, known);
    }
}

/// A priest's gods are those of a role that C drew before the log. No line tells which, so it is
/// the one role of whose gods her messages name any.
// C: role.c role_init
fn borrowed_gods(trace: &str, w: &mut SimulationWorld) {
    if !trace.contains("# role: Priest\n") {
        return;
    }
    let named = |god: &str| {
        let messages = trace.lines().filter(|l| l.starts_with("msg "));
        messages.into_iter().any(|l| {
            l.match_indices(god).any(|(at, _)| {
                let ends = (
                    l[..at].chars().next_back(),
                    l[at + god.len()..].chars().next(),
                );
                !ends.0.is_some_and(char::is_alphabetic) && !ends.1.is_some_and(char::is_alphabetic)
            })
        })
    };
    let hers = RoleId::ALL.into_iter().filter(|role| {
        let p = get_pantheon_for_role(*role);
        *role != RoleId::Priest
            && [&p.lawful, &p.neutral, &p.chaotic]
                .iter()
                .any(|g| named(&g.name))
    });
    let hers: Vec<RoleId> = hers.collect();
    assert!(hers.len() < 2, "gods of {hers:?}");
    w.pantheon = hers.first().copied().or(w.pantheon);
}

/// The row of a trace whose hero is chosen before there is a world.
fn choice_row(trace: &Trace) -> Option<String> {
    Some(match oracle::replay_choice(trace)? {
        Err(why) => format!("differs Choice {why}"),
        Ok((c, _)) if parts(&c.config()) != parts(&Some(config_of(trace))) => {
            format!("differs Choice {:?}", c.picks)
        }
        Ok((_, answers)) => format!("whole\t{answers}"),
    })
}

/// The trace without the `impossible` of a hero whom the script made a light:
/// `polymon` gives her none, C's `polyself` does, and `rehumanize` misses it.
// C: light.c del_light_source
fn without_lost_light(trace: &str) -> String {
    if !trace.contains("msg del_light_source: not found") {
        return trace.to_string();
    }
    let noise = [
        "msg del_light_source: not found",
        "msg Program in disorder!",
        "msg Please report these messages",
    ];
    let lines = trace.split_inclusive('\n');
    lines
        .filter(|l| !noise.iter().any(|n| l.starts_with(n)))
        .collect()
}

fn replay(name: &str) -> String {
    let trace = std::fs::read_to_string(format!("{ROOT}/traces/{name}.trace")).expect("the trace");
    let trace = without_lost_light(&trace);
    let parsed = oracle::parse(&trace).expect("a trace");
    if let Some(row) = choice_row(&parsed) {
        return row;
    }
    let replayed = replay_turns_from(&parsed, |w| {
        before_the_log(name, w);
        borrowed_gods(&trace, w);
        written_type(name, &trace, w);
    });
    if std::env::var_os("SHOW_MAGIC_REPLAY").is_some() {
        println!("{name}: {:#?}", replayed.difference);
    }
    outcome(&replayed)
}

/// The row of each trace, by card.
fn replay_all(names: &[String]) -> BTreeMap<&'static str, BTreeMap<String, String>> {
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(BTreeMap::<_, BTreeMap<_, _>>::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::SeqCst)) {
                    let row = replay(name);
                    let mut rows = rows.lock().expect("no panic held it");
                    rows.entry(card_of(name))
                        .or_default()
                        .insert(name.clone(), row);
                }
            });
        }
    });
    rows.into_inner().expect("no panic held it")
}

#[test]
fn every_magic_trace_replays_up_to_the_stub_its_table_names() {
    if let Ok(names) = std::env::var("SHOW_MAGIC_REPLAY") {
        for name in names.split(',') {
            println!("{name}: {}", replay(name));
        }
        return;
    }
    let names = magic_traces();
    assert!(!names.is_empty(), "no trace with the @magic fields");
    let bless = std::env::var_os("BLESS_MAGIC_REPLAYS").is_some();
    let mut wrong = Vec::new();
    for (card, rows) in replay_all(&names) {
        let path = format!("{ROOT}/magic/{card}.tsv");
        let text: String = (rows.iter())
            .map(|(name, row)| format!("{name}\t{row}\n"))
            .collect();
        if bless {
            std::fs::write(&path, &text).expect("the table");
            continue;
        }
        let want = std::fs::read_to_string(&path).unwrap_or_default();
        let want: Vec<&str> = want.lines().collect();
        let got: Vec<&str> = text.lines().collect();
        wrong.extend(
            got.iter()
                .filter(|l| !want.contains(l))
                .map(|l| format!("{card} now: {l}")),
        );
        wrong.extend(
            want.iter()
                .filter(|l| !got.contains(l))
                .map(|l| format!("{card} was: {l}")),
        );
    }
    let count = wrong.len();
    wrong.truncate(40);
    assert!(
        wrong.is_empty(),
        "{count} rows differ:\n{}",
        wrong.join("\n")
    );
}

/// A replay that ends at a death C's debug hero outlives, with commands of the trace
/// left, has not played the whole of it.
// C: end.c done
#[test]
fn a_replay_that_ends_at_die_is_not_whole() {
    assert_eq!(replay("ea-cockatrice-die"), "dies\t1");
    // her apply comes before the death: the trace ends there
    assert_eq!(replay("t2-pole-swallowed"), "whole\t4");
}

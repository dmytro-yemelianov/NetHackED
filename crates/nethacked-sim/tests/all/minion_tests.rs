//! M5b C2: demons and minions (C minion.c `msummon`, `summon_minion`,
//! `demon_talk`, `bribe` and the picks; mhitu.c `summonmu`, `doseduce`,
//! `mayberem`), against the `demon-*` and `steal-seduce` traces and C's
//! lines.

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, Emin};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm, Prop, WornMask};
use nethacked_sim::attributes::Attr;
use nethacked_sim::oracle::{
    self, replay_calls, CallDiff, CallOutcome, CallRet, DiffKind, Draw, Trace, TraceEvent,
};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Alignment, Locale, PolymorphForm};

use crate::elements_tests::{carry, draw, lines};

/// The engine's gold is a purse, not an object in the pack (invent/purse.rs;
/// the purse as an object is M7's): it has no `o_id` and no `dknown`, so the
/// coins `money2mon` hands over take the next ident where C's `splitobj`
/// takes `nextoid` (mkobj.c:536-551), whose `oid_price_adjustment` (shk.c:2864)
/// skips ident 64 for gold not yet seen (demon-bribe.trace:70, the gold is
/// `o_id` 63 with no `dknown`). The trace's stack in the loaded pack, the
/// trace's `pack[0]`, is not the purse the engine pays from, so C's is lighter.
/// Only these differences pass, and they are not counted as agreed.
fn purse(d: &CallDiff) -> bool {
    let coins = |text: &str| -> Vec<(i64, i64)> {
        let list: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
        let otyp = |o: &serde_json::Value, k: &str| o[k].as_i64().unwrap_or(0);
        list.iter()
            .map(|o| (otyp(o, "otyp"), otyp(o, "quan")))
            .collect()
    };
    let same_coins = |text: &str| {
        let (_, packs) = text.split_once("minvent: C ")?;
        let (c, rust) = packs.split_once(", Rust ")?;
        Some(coins(c) == coins(rust))
    };
    let split = ["hero ident", "hero pack[0].owt", "hero pack[0].quan"];
    d.diffs.iter().all(|x| match x.kind {
        // the purse's o_id and dknown (M7)
        DiffKind::Hero => split.contains(&x.text.as_str()),
        // the coins' o_id (M7)
        DiffKind::Mon => same_coins(&x.text) == Some(true),
        _ => false,
    })
}

/// `replay_calls` of `func` in each trace: the calls that agree with C, and
/// those that differ only by the purse.
fn replays(
    traces: &[&str],
    func: &str,
    run: impl Fn(&mut SimulationWorld, &oracle::CallArgs, &Trace) -> CallOutcome,
) -> (usize, usize) {
    let (mut agreed, mut by_purse) = (0, 0);
    for name in traces {
        let t = oracle::load(name);
        let r = replay_calls(&t, func, |w, a| run(w, a, &t));
        assert!(r.differed.iter().all(purse), "{name}: {}", r.summary());
        assert!(r.entered.is_empty(), "{name}: {:?}", r.entered.keys());
        agreed += r.agreed;
        by_purse += r.differed.len();
    }
    (agreed, by_purse)
}

#[test]
fn every_doseduce_of_steal_seduce_agrees_with_c() {
    let agreed = replays(&["steal-seduce"], "doseduce", |w, a, _| {
        let mut events = Vec::new();
        let ret = w.doseduce(a.mon.expect("the seducer"), &mut events);
        assert!(!w.monster_asks(), "C asked no question in this trace");
        CallOutcome::new(CallRet::Int(i64::from(ret)), events)
    });
    assert_eq!(agreed, (3, 0));
}

#[test]
fn every_msummon_of_demon_summon_and_demon_bribe_agrees_with_c() {
    let agreed = replays(&["demon-summon", "demon-bribe"], "msummon", |w, a, _| {
        let mut events = Vec::new();
        let ret = w.msummon(a.mon, &mut events);
        CallOutcome::new(CallRet::Int(i64::from(ret)), events)
    });
    assert_eq!(agreed, (21, 0));
}

/// The line C was given at the first `getlin` of the trace.
fn first_line(t: &Trace) -> String {
    let line = |e: &TraceEvent| match e {
        TraceEvent::Cmd(c) => c.strip_prefix("line ").map(str::to_string),
        _ => None,
    };
    t.events.iter().find_map(line).expect("a typed line")
}

#[test]
fn every_demon_talk_of_demon_bribe_agrees_with_c() {
    let agreed = replays(&["demon-bribe"], "demon_talk", |w, a, t| {
        let mut events = Vec::new();
        let mut ret = w.demon_talk(a.mon.expect("the demon"), &mut events);
        if w.monster_asks() {
            let reply = Reply::Text(first_line(t));
            ret = w
                .finish_monster_question(reply, &mut events)
                .expect("bribe's end");
        }
        CallOutcome::new(CallRet::Int(ret), events)
    });
    // the one bribe's gold (M7)
    assert_eq!(agreed, (0, 1));
}

#[test]
fn every_summonmu_of_demon_summon_and_demon_succubus_agrees_with_c() {
    let agreed = replays(
        &["demon-summon", "demon-succubus"],
        "summonmu",
        |w, a, _| {
            let mut events = Vec::new();
            w.summonmu(
                a.mon.expect("the summoner"),
                a.flag("youseeit"),
                &mut events,
            );
            CallOutcome::new(CallRet::Void, events)
        },
    );
    assert_eq!(agreed, (252 + 59, 0));
}

/// C's draws, in order.
fn tape(draws: &[(&str, &[i64], i64)]) -> Vec<Draw> {
    draws.iter().map(|(f, a, r)| draw(f, a, *r)).collect()
}

/// The world of `walk::room` in English, with a peaceful, visible demon of
/// `species` east of the hero; a neutral hero (as in `demon-bribe`) with
/// 1000 zorkmids and 18 Cha.
fn demon(species: Pm) -> (SimulationWorld, ActorId) {
    let mut w = walk::room();
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors[pid].alignment = Alignment::Neutral;
    w.player_gold = 1000;
    w.progress.attr_base[Attr::Cha.index()] = 18;
    w.progress.attr_max[Attr::Cha.index()] = 18;
    let mon = walk::spawn(&mut w, species, walk::at(21, 10));
    let m = &mut w.arena.actors[mon];
    (
        m.is_peaceful,
        m.mon.msleeping,
        m.mon.minvis,
        m.mon.perminvis,
    ) = (true, false, false, false);
    w.vision_recalc();
    (w, mon)
}

/// `demon_talk` of Asmodeus on C's draws `first`, then the world's own.
fn talk(
    w: &mut SimulationWorld,
    mon: ActorId,
    first: &[(&str, &[i64], i64)],
) -> (i64, Vec<String>) {
    w.attach_open_tape(tape(first));
    let mut events = Vec::new();
    let ret = w.demon_talk(mon, &mut events);
    (ret, lines(&events))
}

/// The answer to a pending bribe: `demon_talk`'s result and the lines.
fn offer(w: &mut SimulationWorld, text: &str, then: &[(&str, &[i64], i64)]) -> (i64, Vec<String>) {
    w.attach_open_tape(tape(then));
    let mut events = Vec::new();
    let ret = w.finish_monster_question(Reply::Text(text.into()), &mut events);
    (ret.expect("no question left"), lines(&events))
}

/// C minion.c:309-311, 330: the demand is the purse times `rnd(80)` over
/// 100, over 200 for a co-aligned hero; then `bribe` asks.
#[test]
fn a_demon_prince_demands_cash_times_a_d80() {
    let (mut w, mon) = demon(Pm::ASMODEUS);
    let (ret, said) = talk(&mut w, mon, &[("rnd", &[80], 37)]);
    assert_eq!(
        (ret, said),
        (
            0,
            vec!["Asmodeus demands 370 zorkmids for safe passage.".to_string()]
        )
    );
    let Some(PendingQuestion::Monster(q)) = &w.pending else {
        panic!("bribe's getlin");
    };
    assert_eq!(q.prompt, "How much will you offer?");
    // Asmodeus is lawful (monsters.h: maligntyp 20)
    let (mut w, mon) = demon(Pm::ASMODEUS);
    let pid = w.player_id;
    w.arena.actors[pid].alignment = Alignment::Lawful;
    let (_, said) = talk(&mut w, mon, &[("rnd", &[80], 37)]);
    assert_eq!(said, ["Asmodeus demands 185 zorkmids for safe passage."]);
}

/// C minion.c:338-346, 377-381: the whole demand paid, it vanishes and the
/// gold is its own.
#[test]
fn a_bribe_of_the_whole_demand_sends_it_away() {
    let (mut w, mon) = demon(Pm::ASMODEUS);
    talk(&mut w, mon, &[("rnd", &[80], 37)]);
    let (ret, said) = offer(&mut w, "370", &[("rnd", &[2], 1)]);
    assert_eq!(ret, 1);
    assert_eq!(
        said,
        [
            "You give Asmodeus 370 zorkmids.",
            "Asmodeus vanishes, laughing about cowardly mortals."
        ]
    );
    assert_eq!(w.player_gold, 630);
    assert_eq!(w.arena.actors.get(mon).map_or(0, |m| m.hp), 0, "mongone");
}

/// C minion.c:342: less than the demand works when `rnd(5 * CHA)` beats
/// what is short.
#[test]
fn a_short_bribe_may_still_work() {
    let (mut w, mon) = demon(Pm::ASMODEUS);
    w.player_gold = 100;
    talk(&mut w, mon, &[("rnd", &[80], 80)]);
    let (ret, said) = offer(&mut w, "50", &[("rnd", &[2], 1), ("rnd", &[90], 31)]);
    assert_eq!(ret, 1);
    assert_eq!(said[1], "Asmodeus scowls at you menacingly, then vanishes.");
    let (mut w, mon) = demon(Pm::ASMODEUS);
    w.player_gold = 100;
    talk(&mut w, mon, &[("rnd", &[80], 80)]);
    let (ret, said) = offer(&mut w, "50", &[("rnd", &[2], 1), ("rnd", &[90], 30)]);
    assert_eq!(ret, 0);
    assert_eq!(said[1], "Asmodeus gets angry...");
}

/// C minion.c:370, 346-349: "You refuse." and it turns hostile.
#[test]
fn a_refusal_makes_it_angry() {
    let (mut w, mon) = demon(Pm::ASMODEUS);
    talk(&mut w, mon, &[("rnd", &[80], 37)]);
    let (ret, said) = offer(&mut w, "0", &[]);
    assert_eq!(
        (ret, said),
        (
            0,
            vec![
                "You refuse.".to_string(),
                "Asmodeus gets angry...".to_string()
            ]
        )
    );
    assert!(!w.arena.actors[mon].is_peaceful);
    assert_eq!(w.player_gold, 1000);
}

/// C minion.c:326-335: a deaf hero hears no demand, which is more than her
/// purse, and pays nothing.
#[test]
fn a_deaf_hero_cannot_pay() {
    let (mut w, mon) = demon(Pm::ASMODEUS);
    walk::grant(&mut w, Prop::Deaf);
    let (ret, said) = talk(&mut w, mon, &[("rnd", &[80], 37), ("rn2", &[1000], 0)]);
    assert_eq!(ret, 0);
    assert_eq!(
        said,
        [
            "Asmodeus seems to be demanding something.",
            "Asmodeus gets angry..."
        ]
    );
    assert!(w.pending.is_none() && !w.arena.actors[mon].is_peaceful);
}

/// C minion.c:299-308: a demon hero is not blackmailed (the hero of
/// `one_hero` is female: "Sister").
#[test]
fn a_demon_hero_is_greeted_good_hunting() {
    let (mut w, mon) = demon(Pm::ASMODEUS);
    let form = PolymorphForm {
        monster_id: usize::from(Pm::HORNED_DEVIL.0),
        hp: 50,
        max_hp: 50,
        duration: 500,
    };
    w.hero.polymorph = Some(form);
    let (ret, said) = talk(&mut w, mon, &[]);
    assert_eq!(ret, 1);
    assert_eq!(said[0], "Asmodeus says, \"Good hunting, Sister.\"");
    assert!(w.pending.is_none());
}

/// C minion.c:267-276: Excalibur or Demonbane, and no talk.
#[test]
fn excalibur_angers_a_demon_prince_at_once() {
    let (mut w, mon) = demon(Pm::ASMODEUS);
    let blade = carry(&mut w, K::LONG_SWORD, 1);
    w.arena.items[blade].artifact_id = Some("ART_EXCALIBUR".into());
    w.setworn(Some(blade), WornMask::W_WEP);
    let (ret, said) = talk(&mut w, mon, &[]);
    assert_eq!(
        (ret, said),
        (0, vec!["Asmodeus looks very angry.".to_string()])
    );
    assert!(!w.arena.actors[mon].is_peaceful && w.tape_left() == 0);
}

/// C monmove.c:802-822 (F145): a demon that thinks the hero is elsewhere
/// whispers there, and turns hostile.
#[test]
fn a_peaceful_demon_whispers_at_thin_air() {
    let mut found = false;
    for burn in 0..60 {
        let (mut w, mon) = demon(Pm::ASMODEUS);
        walk::grant(&mut w, Prop::Displaced);
        // it has not seen her yet (set_apparxy keeps a square that is hers)
        (w.arena.actors[mon].mon.mux, w.arena.actors[mon].mon.muy) = (0, 0);
        for _ in 0..burn {
            w.rn2(2);
        }
        let mut events = Vec::new();
        w.dochugw(mon, true, &mut events);
        let said = lines(&events);
        let Some(at) = said
            .iter()
            .position(|l| l.ends_with("whispers at thin air."))
        else {
            continue;
        };
        assert!(
            said[at] == "Asmodeus whispers at thin air." || said[at] == "It whispers at thin air."
        );
        assert_eq!(said[at + 1], "Asmodeus gets angry!");
        assert!(!w.arena.actors[mon].is_peaceful);
        found = true;
        break;
    }
    assert!(found, "no displaced image next to the demon in 60 tries");
}

/// `msummon(mon)` on C's draws `first`, then the world's own: the result,
/// the lines and the monsters made.
fn summon(
    w: &mut SimulationWorld,
    mon: Option<ActorId>,
    first: &[(&str, &[i64], i64)],
) -> (i32, Vec<String>, Vec<ActorId>) {
    let before = w.fmon();
    w.attach_open_tape(tape(first));
    let mut events = Vec::new();
    let ret = w.msummon(mon, &mut events);
    let made = w
        .fmon()
        .into_iter()
        .filter(|m| !before.contains(m))
        .collect();
    (ret, lines(&events), made)
}

/// The species of `mon`.
fn species(w: &SimulationWorld, mon: ActorId) -> Option<Pm> {
    w.ruleset
        .monster_for_actor(&w.arena.actors[mon])
        .and_then(|d| d.id)
}

/// A hostile summoner of `species` east of the hero.
fn summoner(species: Pm) -> (SimulationWorld, ActorId) {
    let (mut w, mon) = demon(species);
    w.arena.actors[mon].is_peaceful = false;
    (w, mon)
}

/// C minion.c:90-94: a demon lord calls a prince on `!rn2(50)`, a lord on
/// `!rn2(20)`, else a minor demon; `!rn2(4)` doubles a minor one.
#[test]
fn a_demon_lord_summons_by_rank() {
    let (mut w, juiblex) = summoner(Pm::JUIBLEX);
    // dprince: rn1(6, PM_ORCUS) = Orcus, chaotic as Juiblex
    let (ret, _, made) = summon(
        &mut w,
        Some(juiblex),
        &[("rn2", &[50], 0), ("rn2", &[6], 0), ("rn2", &[4], 0)],
    );
    assert_eq!((ret, made.len()), (1, 1), "a prince is not doubled");
    assert_eq!(species(&w, made[0]), Some(Pm::ORCUS));
    let (mut w, juiblex) = summoner(Pm::JUIBLEX);
    // dlord: rn1(2, PM_JUIBLEX) = Yeenoghu
    let (_, _, made) = summon(
        &mut w,
        Some(juiblex),
        &[
            ("rn2", &[50], 1),
            ("rn2", &[20], 0),
            ("rn2", &[2], 1),
            ("rn2", &[4], 1),
        ],
    );
    assert_eq!(species(&w, made[0]), Some(Pm::YEENOGHU));
    let (mut w, juiblex) = summoner(Pm::JUIBLEX);
    let (_, _, made) = summon(
        &mut w,
        Some(juiblex),
        &[("rn2", &[50], 1), ("rn2", &[20], 1)],
    );
    let def = w
        .ruleset
        .monster_for_actor(&w.arena.actors[made[0]])
        .unwrap();
    assert!(nethacked_data::mondata::is_ndemon(def), "{:?}", def.id);
}

/// C minion.c:95: a bone devil calls a skeleton, with no draw of its own.
#[test]
fn a_bone_devil_summons_a_skeleton() {
    let (mut w, devil) = summoner(Pm::BONE_DEVIL);
    let (ret, said, made) = summon(&mut w, Some(devil), &[]);
    assert_eq!((ret, made.len()), (1, 1));
    assert_eq!(species(&w, made[0]), Some(Pm::SKELETON));
    assert_eq!(said, ["A skeleton appears in a cloud of smoke!"]);
}

/// C minion.c:70-74: Demonbane wielded, a demon cannot summon.
#[test]
fn a_demonbane_hero_makes_the_summoner_look_puzzled() {
    let (mut w, devil) = summoner(Pm::HORNED_DEVIL);
    let blade = carry(&mut w, K::MACE, 1);
    w.arena.items[blade].artifact_id = Some("ART_DEMONBANE".into());
    w.setworn(Some(blade), WornMask::W_WEP);
    let (ret, said, made) = summon(&mut w, Some(devil), &[]);
    assert_eq!((ret, made.len()), (0, 0));
    assert_eq!(said, ["The horned devil looks puzzled for a moment."]);
    assert_eq!(w.tape_taken(), 0);
}

/// C minion.c:145, 192: the result is how many more monsters there are
/// (`monster_census`), not how many `makemon` calls; none when no monster
/// was made, as on a level with no room.
#[test]
fn the_census_difference_is_the_result() {
    let (mut w, prince) = summoner(Pm::ASMODEUS);
    let census = w.monster_census(false);
    // ndemon, and `!rn2(4)` doubles it
    let (ret, said, made) = summon(&mut w, Some(prince), &[("rn2", &[20], 1), ("rn2", &[4], 1)]);
    assert_eq!(ret, w.monster_census(false) - census);
    assert_eq!(made.len(), ret as usize);
    assert!(
        said.len() <= 1,
        "only the last of two is announced: {said:?}"
    );
    let (mut w, prince) = summoner(Pm::ASMODEUS);
    for x in 5..=30 {
        for y in 5..=15 {
            if w.actor_at(walk::at(x, y)).is_none() && (x, y) != walk::HERO {
                walk::spawn(&mut w, Pm::JACKAL, walk::at(x, y));
            }
        }
    }
    let (ret, said, made) = summon(&mut w, Some(prince), &[("rn2", &[20], 1), ("rn2", &[4], 1)]);
    assert_eq!((ret, said.len(), made.len()), (0, 0, 0));
}

/// C minion.c:108-127, 150-160: a chaotic Angel calls another Angel, a
/// minion of its own god, renegade by `(atyp != u.ualign.type) ^ !mpeaceful`.
#[test]
fn an_angel_summoned_by_an_angel_is_a_minion_of_its_alignment() {
    let (mut w, angel) = summoner(Pm::ANGEL);
    let m = &mut w.arena.actors[angel].mon;
    m.isminion = true;
    m.emin = Some(Emin {
        parentmid: m.m_id,
        min_align: -1,
        renegade: false,
    });
    let (ret, said, made) = summon(&mut w, Some(angel), &[("rn2", &[6], 1), ("rn2", &[4], 1)]);
    assert_eq!((ret, made.len()), (1, 1));
    let new = &w.arena.actors[made[0]];
    assert_eq!(species(&w, made[0]), Some(Pm::ANGEL));
    let e = new.mon.emin.clone().expect("MM_EMIN");
    assert!(new.mon.isminion);
    assert_eq!(e.min_align, -1);
    assert_eq!(e.parentmid, new.mon.m_id);
    // the hero is neutral: another god
    assert_eq!(e.renegade, true ^ !new.is_peaceful);
    assert!(
        said[0].ends_with(" appears in a flash of light!"),
        "{said:?}"
    );
}

/// C minion.c:198-256: the god's minion comes hostile, renegade no, with
/// its voice.
#[test]
fn summon_minion_makes_a_hostile_minion_of_the_god() {
    let (mut w, _) = demon(Pm::ASMODEUS);
    let pid = w.player_id;
    w.arena.actors[pid].alignment = Alignment::Lawful;
    let before = w.fmon();
    let mut events = Vec::new();
    w.summon_minion(1, true, &mut events);
    let made: Vec<_> = w
        .fmon()
        .into_iter()
        .filter(|m| !before.contains(m))
        .collect();
    assert_eq!(made.len(), 1);
    let new = &w.arena.actors[made[0]];
    let e = new.mon.emin.clone().expect("MM_EMIN");
    assert!(new.mon.isminion && !new.is_peaceful);
    assert_eq!((e.min_align, e.renegade), (1, false));
    let def = w.ruleset.monster_for_actor(new).unwrap();
    assert_eq!(def.glyph, 'A', "lminion: an S_ANGEL");
    let said = lines(&events);
    assert!(
        said[0].starts_with("The voice of ") && said[0].ends_with(" booms:"),
        "{said:?}"
    );
    assert_eq!(said[1], "\"Thou shalt pay for thine indiscretion!\"");
    assert!(said[2].ends_with(" appears before you."), "{said:?}");
}

/// C makemon.c:921-927: a clone keeps its god, renegade by its own peace.
#[test]
fn a_clone_of_a_minion_keeps_its_god() {
    let (mut w, angel) = summoner(Pm::ANGEL);
    let m = &mut w.arena.actors[angel].mon;
    m.isminion = true;
    m.emin = Some(Emin {
        parentmid: m.m_id,
        min_align: 0,
        renegade: false,
    });
    let mut events = Vec::new();
    let clone = w
        .clone_mon(angel, None, true, &mut events)
        .expect("a clone");
    let c = &w.arena.actors[clone];
    let e = c.mon.emin.clone().expect("the clone's emin");
    assert!(c.mon.isminion);
    assert_eq!(e.min_align, 0);
    // the neutral hero's god; a hostile clone is a renegade
    assert_eq!(e.renegade, !c.is_peaceful);
}

/// The record of a minion is saved with the world.
#[test]
fn emin_survives_save_and_load() {
    let (mut w, angel) = summoner(Pm::ANGEL);
    let m = &mut w.arena.actors[angel].mon;
    m.isminion = true;
    m.emin = Some(Emin {
        parentmid: 77,
        min_align: -1,
        renegade: true,
    });
    let json = w.to_save_json().unwrap();
    let back = SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert_eq!(
        back.arena.actors[angel].mon.emin,
        w.arena.actors[angel].mon.emin
    );
    assert!(back.arena.actors[angel].mon.isminion);
}

/// C mhitu.c:966-970: a balrog and a foocubus never summon in `mattacku`;
/// another demon does on `!rn2(16)` out of Gehennom.
#[test]
fn a_balrog_and_a_succubus_do_not_summon_in_mattacku() {
    for species in [Pm::BALROG, Pm::AMOROUS_DEMON] {
        let (mut w, mon) = summoner(species);
        w.attach_tape(Vec::new());
        let mut events = Vec::new();
        w.summonmu(mon, true, &mut events);
        assert!(events.is_empty() && w.tape_taken() == 0, "{species:?}");
    }
    let (mut w, devil) = summoner(Pm::HORNED_DEVIL);
    w.attach_tape(tape(&[("rn2", &[16], 3)]));
    let mut events = Vec::new();
    w.summonmu(devil, true, &mut events);
    assert_eq!(w.tape_left(), 0);
}

/// C mhitu.c:974-990: a werejackal in human form changes on `!rn2(5)`
/// (`new_were`, W1), then calls help on `!rn2(10)`.
#[test]
fn a_werejackal_in_human_form_may_change_in_summonmu() {
    let (mut w, were) = summoner(Pm::HUMAN_WEREJACKAL);
    w.attach_open_tape(tape(&[("rn2", &[5], 1), ("rn2", &[10], 1)]));
    let mut events = Vec::new();
    w.summonmu(were, true, &mut events);
    assert_eq!(w.tape_left(), 0);
    let (mut w, were) = summoner(Pm::HUMAN_WEREJACKAL);
    walk::grant(&mut w, Prop::ProtFromShapeChangers);
    w.attach_open_tape(tape(&[("rn2", &[10], 1)]));
    let mut events = Vec::new();
    w.summonmu(were, true, &mut events);
    assert_eq!(w.tape_left(), 0, "no draw for the change under protection");
}

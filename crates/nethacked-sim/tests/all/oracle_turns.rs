//! Replays the C traces of resting (C: allmain.c moveloop_core,
//! maybe_generate_rnd_mon, u_calc_moveamt, regen_hp, regen_pw; eat.c
//! gethungry; attrib.c exerper, exerchk; cmd.c timed_occupation) a count
//! per step: every C draw, the messages and the state at the end. Then the
//! live random spawn, which no trace has (mongen is off in all of them).

#[path = "support/isaac64.rs"]
mod isaac64;

use nethacked_arena::{ItemLocation, ItemRecord};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::Prop;
use nethacked_sim::oracle::{self, Trace, TraceEvent};
use nethacked_sim::{ActionAst, Buc, CharacterConfig, Coord, GameEvent, ItemClass};
use nethacked_sim::{Direction, Gender, RaceId, RoleId, SimulationWorld, Tile};
use nethacked_types::{Alignment, Locale};

const HERE: Coord = Coord::new_unchecked(10, 5);

/// The trace's Valkyrie alone at (10,5) on a floor, her state and C's debug
/// flags from the header.
fn world(t: &Trace) -> SimulationWorld {
    let config = CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    };
    let mut w = SimulationWorld::new_with_character(1, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    for (x, y) in (9..=11).flat_map(|x| (4..=6).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
    }
    w.level.traps.clear();
    w.level.engravings.clear();
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    oracle::hero_from_header(&mut w, t);
    w
}

fn carry(w: &mut SimulationWorld, name: &str, weight: u32) {
    let pid = w.player_id;
    w.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: name.into(),
        class: ItemClass::Ball,
        weight,
        buc: Buc::Uncursed,
        is_container: false,
        is_bag_of_holding: false,
        enchantment: 0,
        erosion: 0,
        proofed: false,
        location: ItemLocation::CarriedBy(pid),
        corpse_no_revive: false,
        corpse_species: None,
        is_ice_box: false,
        corpse_race: None,
        corpse_age: 0,
        rot_threshold: 0,
        recharged: 0,
        quantity: 1,
        poisoned: false,
        locked: false,
        trapped: false,
        trap_known: false,
        obj: Default::default(),
    });
}

/// The counts typed before each `s`, in order.
fn counts(t: &Trace) -> Vec<u32> {
    let mut counts = Vec::new();
    let mut n = 0;
    for e in &t.events {
        let TraceEvent::Cmd(c) = e else { continue };
        match c.strip_prefix("key ") {
            Some("s") => counts.push(std::mem::take(&mut n)),
            Some(k) => n = n * 10 + k.parse::<u32>().unwrap(),
            None => {}
        }
    }
    counts
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// Replays every count of the trace with all of C's draws on the tape: each
/// is one step of the real counted search (cmd.c parse, rhack,
/// timed_occupation), which runs until the count is used up, an interrupt
/// clears it (C searches once more) or hunger stops it (stop_occupation).
fn rest(name: &str, w: &mut SimulationWorld, t: &Trace) -> Vec<GameEvent> {
    w.attach_tape(oracle::draws(t));
    let mut events = Vec::new();
    for count in counts(t) {
        w.moveloop.multi = count;
        events.extend(w.step_player_action(ActionAst::Search));
    }
    assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
    let p = &w.arena.actors[w.player_id];
    let got = [
        ("hp", p.hp as i64),
        ("hpmax", p.max_hp as i64),
        ("pw", w.player_pw as i64),
        ("pwmax", w.player_max_pw as i64),
        ("moves", w.scheduler.turn as i64),
        ("nutrition", w.player_nutrition as i64),
    ];
    for (key, value) in got {
        assert_eq!(value.to_string(), t.end[key], "{name}: {key}");
    }
    events
}

/// The engine's messages against C's, without the count prompt (agent).
fn check_messages(name: &str, events: &[GameEvent], t: &Trace) {
    let c = oracle::messages(t);
    let c: Vec<_> = c.into_iter().filter(|m| !m.starts_with("Count:")).collect();
    assert_eq!(lines(events), c, "{name}: messages");
}

#[test]
fn rest_at_level_1_heals_on_c_draws() {
    let t = oracle::load("rest-xl1");
    let mut w = world(&t);
    let events = rest("rest-xl1", &mut w, &t);
    check_messages("rest-xl1", &events, &t);
}

#[test]
fn rest_at_level_14_takes_the_speed_draw_each_turn() {
    let t = oracle::load("rest-xl14");
    let mut w = world(&t);
    // Her level intrinsics (Fast at 7), as the unrecorded #levelchange gave them.
    w.adjabil(1, 14);
    let events = rest("rest-xl14", &mut w, &t);
    check_messages("rest-xl14", &events, &t);
}

#[test]
fn rest_burdened_regains_energy_and_is_interrupted() {
    let t = oracle::load("rest-burdened");
    let mut w = world(&t);
    carry(&mut w, "heavy iron ball", 480);
    carry(&mut w, "heavy iron ball", 480);
    let burdened = nethacked_core::inventory::EncumbranceTier::Burdened;
    assert_eq!(w.hero_encumbrance(), burdened);
    let events = rest("rest-burdened", &mut w, &t);
    check_messages("rest-burdened", &events, &t);
}

#[test]
fn rest_long_gets_hungry_and_checks_exercise_when_the_count_ends() {
    let t = oracle::load("rest-long");
    let mut w = world(&t);
    let attrs = w.progress.attr_base;
    let events = rest("rest-long", &mut w, &t);
    check_messages("rest-long", &events, &t);
    for k in ["St", "Dx", "Co", "In", "Wi", "Ch"] {
        assert_eq!(t.end[k], t.header[k], "C: {k}");
    }
    assert_eq!(w.progress.attr_base, attrs, "attributes after");
}

#[test]
fn debug_mongen_is_read_after_the_draw() {
    // C makemon returns at once under debug_mongen: a winning rn2(70)
    // makes no monster and no further draw.
    let mut t = oracle::load("rest-xl1");
    for e in &mut t.events {
        if let TraceEvent::Rng(d) = e {
            if d.site.starts_with("maybe_generate_rnd_mon") {
                d.result = 0;
                break;
            }
        }
    }
    let mut w = world(&t);
    rest("rest-xl1 (rn2(70)=0)", &mut w, &t);
    assert_eq!(w.arena.actors.len(), 1, "no monster");
}

#[test]
fn a_random_monster_arrives_out_of_sight() {
    let t = oracle::load("rest-long");
    let mut w = world(&t);
    w.moveloop.debug_mongen = false;
    // C makemon_rnd_goodpos: x = rn1(COLNO - 3, 2), y = rn2(ROWNO), until a
    // good spot out of the hero's sight; rn2(70) = 0 first.
    let mut g = isaac64::seeded(11);
    let raw: Vec<u64> = (0..400).map(|_| g.next_u64()).collect();
    let (seen, _) = w.compute_perception();
    let mut c = isaac64::seeded(11);
    let want = std::iter::from_fn(|| {
        let x = 2 + isaac64::rn2_with(&mut c, 77) as usize;
        Some(Coord::new_unchecked(
            x,
            isaac64::rn2_with(&mut c, 21) as usize,
        ))
    })
    .take(50)
    .find(|&s| w.level.is_passable(s) && !seen.contains(&s) && s != HERE);
    w.attach_raw(std::iter::once(0).chain(raw).collect());
    w.step_player_action(ActionAst::Search);
    let pid = w.player_id;
    let spawned: Vec<Coord> = w
        .arena
        .actors
        .iter()
        .filter(|(id, _)| *id != pid)
        .map(|(_, a)| a.coord)
        .collect();
    assert_eq!(spawned, want.into_iter().collect::<Vec<_>>());
    assert!(!seen.contains(&spawned[0]), "out of sight");
}

/// rest-xl1's first turn with C's engraving wipe forced (allmain.c:360-361
/// `if (!rn2(40 + ACURR(A_DEX) * 3)) u_wipe_engr(rnd(3))`, here 3): 3
/// characters of dust wear, one of an engraved and a marked text when `rn2(1 + 50 / (3 + 1))` is 0
/// (engrave.c wipe_engr_at); burned text and a levitating hero (C
/// `can_reach_floor`) draw nothing more.
#[test]
fn the_turn_wipe_wears_the_engraving_under_the_hero() {
    use nethacked_core::engraving::{Engraving, EngravingMedium as M};
    let t = oracle::load("rest-xl1");
    let turn = "rng rn2(70)=1 @maybe_generate_rnd_mon allmain.c:166\n\
                rng rn2(100)=8 @regen_hp allmain.c:659\n\
                rng rn2(70)=0 @moveloop_core allmain.c:360\n\
                rng rnd(3)=3 @moveloop_core allmain.c:361\n";
    let wipe = |r: u32| format!("rng rn2(13)={r} @wipe_engr_at engrave.c:280\n");
    // engrave.c:134, :135 and :164; 'A' has the one substitute '^'
    let rub = |at: u32, how: u32| {
        format!(
            "rng rn2(4)={at} @wipeout_text engrave.c:134\n\
             rng rn2(4)={how} @wipeout_text engrave.c:135\n"
        )
    };
    let one = "rng rn2(1)=0 @wipeout_text engrave.c:164\n";
    for (medium, levitating, extra, after) in [
        (
            M::Dust(1),
            false,
            rub(1, 1) + one + &rub(1, 1) + &rub(3, 0),
            Some("A?A?"),
        ),
        (
            M::Dust(1),
            false,
            rub(0, 1) + one + &rub(3, 1) + one + &rub(2, 0),
            Some("^A?^"),
        ),
        (M::Burned, false, String::new(), Some("AAAA")),
        (
            M::Carved(0),
            false,
            wipe(0) + &rub(2, 3) + one,
            Some("AA^A"),
        ),
        (M::Carved(0), false, wipe(7), Some("AAAA")),
        (M::Marked(0), false, wipe(0) + &rub(0, 0), Some("?AAA")),
        (M::Carved(0), true, String::new(), Some("AAAA")),
    ] {
        let mut w = world(&t);
        w.level.set_engraving(HERE, Engraving::new("AAAA", medium));
        w.hero_props.get_mut(Prop::Levitation).intrinsic = u32::from(levitating) * FROMOUTSIDE;
        let tape = oracle::parse(&format!("{turn}{extra}")).unwrap();
        w.attach_tape(oracle::draws(&tape));
        w.step_player_action(ActionAst::Search);
        assert_eq!(w.tape_left(), 0, "{medium:?}: C draws Rust did not make");
        let now = w.level.engravings.get(&HERE).map(|e| e.text.as_str());
        assert_eq!(now, after, "{medium:?} levitating {levitating}");
    }
}

/// C allmain.c moveloop_core: a Strained hero who moved loses a hit point
/// every 30 turns; at 1 HP hack.c overexert_hp says "You pass out from
/// exertion!" and calls fall_asleep(-10, FALSE), which stops a count and
/// leaves `nomovemsg` at "You can move again." (timeout.c).
#[test]
fn a_strained_hero_passes_out_and_can_move_again() {
    use nethacked_core::inventory::EncumbranceTier;
    let t = oracle::load("rest-xl1");
    let mut w = world(&t);
    (w.moveloop.debug_mongen, w.moveloop.debug_hunger) = (true, true);
    carry(&mut w, "heavy iron ball", 1);
    let pid = w.player_id;
    let ball = *w.arena.items_carried_by(pid).last().unwrap();
    while w.hero_encumbrance() < EncumbranceTier::Strained {
        w.arena.items.get_mut(ball).unwrap().weight += 10;
    }
    assert_eq!(w.hero_encumbrance(), EncumbranceTier::Strained);
    // at full hit points: C carrying_too_much refuses a Strained step at
    // uhp < 10 && uhp != uhpmax (hack.c:2620-2626)
    w.arena.actors.get_mut(pid).unwrap().hp = 1;
    w.arena.actors.get_mut(pid).unwrap().max_hp = 1;
    w.hero.base_hp = 1;
    w.scheduler.turn = 29;
    w.moveloop.multi = 5;
    let mut log = lines(&w.step_player_action(ActionAst::Move(Direction::East)));
    assert!(
        log.contains(&"You pass out from exertion!".into()),
        "{log:?}"
    );
    assert_eq!(w.moveloop.multi, 0, "fall_asleep stops the count");
    for _ in 0..20 {
        log.extend(lines(&w.step_player_action(ActionAst::Search)));
    }
    assert!(log.contains(&"You can move again.".into()), "{log:?}");
    assert!(!log.contains(&"You wake up.".into()), "{log:?}");
    assert!(!w.moveloop.can_move_again);
}

#[test]
fn turn_state_is_saved_and_old_saves_load_without_it() {
    let t = oracle::load("rest-xl1");
    let w = world(&t);
    assert!(w.moveloop.debug_mongen && w.moveloop.debug_hunger);
    let mut v = serde_json::to_value(&w).unwrap();
    assert!(v.as_object_mut().unwrap().remove("moveloop").is_some());
    let back: SimulationWorld = serde_json::from_value(v).unwrap();
    assert_eq!(back.moveloop, Default::default());

    let mut v = serde_json::to_value(&w).unwrap();
    let moveloop = v["moveloop"].as_object_mut().unwrap();
    assert!(moveloop.remove("can_move_again").is_some());
    let back: SimulationWorld = serde_json::from_value(v).unwrap();
    assert!(!back.moveloop.can_move_again);
}

//! M3 S5: the hero's property effects at C's call sites (allmain.c
//! moveloop_core, regen_hp, regen_pw; eat.c gethungry; timeout.c
//! sleep_dialogue and the SLEEPY timeout; attrib.c adjattrib; teleport.c
//! tele, scrolltele, safe_teleds; detect.c dosearch0), each turn's draws on
//! a tape of C's.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{create_monster_record, CharacterConfig, ItemKindId as K};
use nethacked_data::{MonsterSpeciesId, Prop, RaceId, RoleId};
use nethacked_sim::oracle::{self, Trace};
use nethacked_sim::{
    ActionAst, Attr, Buc, Coord, GameEvent, Gender, SimulationWorld, Tile, WornMask,
};
use nethacked_types::{Alignment, DoorState, Locale, COLNO, ROWNO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(40, 10);

/// C's per-turn draws around the step under test.
const MONGEN: &str = "rng rn2(70)=1 @maybe_generate_rnd_mon allmain.c:166\n";
const WIPE: &str = "rng rn2(88)=1 @moveloop_core allmain.c:360\n";

fn config() -> CharacterConfig {
    CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    }
}

/// A new Valkyrie (Dex 16: the wipe is `rn2(88)`) alone at `HERE` in a
/// room over the map's middle, with C's debug flags (no random monsters,
/// no hunger) and no clairvoyance due.
fn world() -> SimulationWorld {
    let mut w = one_hero::with(1, config());
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena
        .items
        .retain(|_, it| it.location == ItemLocation::CarriedBy(pid));
    for x in 1..COLNO {
        for y in 1..ROWNO - 1 {
            w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    w.level.traps.clear();
    w.level.engravings.clear();
    // the generated level's vault, temple or shop would draw in dosounds
    w.level.flags = Default::default();
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    w.progress.attr_base[3] = 16; // C A_DEX
    w.progress.attr_max = w.progress.attr_base;
    w.moveloop.debug_mongen = true;
    w.moveloop.debug_hunger = true;
    w.moveloop.seer_turn = u64::MAX;
    w
}

fn put_on(w: &mut SimulationWorld, kind: K, spe: i8, mask: WornMask) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w
        .ruleset
        .create_item_record_by_id(kind, at, Buc::Uncursed)
        .expect("vanilla kind");
    item.enchantment = spe;
    let id = w.arena.spawn_item(item);
    w.setworn(Some(id), mask);
    id
}

fn set_hp(w: &mut SimulationWorld, hp: u32, max: u32) {
    let p = w.arena.actors.get_mut(w.player_id).unwrap();
    (p.hp, p.max_hp) = (hp, max);
    (w.hero.base_hp, w.hero.base_max_hp) = (hp as i32, max as i32);
}

fn hp(w: &SimulationWorld) -> u32 {
    w.arena.actors[w.player_id].hp
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// One turn of `action` with exactly `draws` (C trace lines) on the tape.
fn turn(w: &mut SimulationWorld, action: ActionAst, draws: &str) -> Vec<String> {
    let t = oracle::parse(draws).expect("tape");
    w.attach_tape(oracle::draws(&t));
    let events = w.step_player_action(action);
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make:\n{draws}");
    lines(&events)
}

/// A turn of waiting with C's own draws in the middle.
fn wait(w: &mut SimulationWorld, middle: &str) -> Vec<String> {
    turn(w, ActionAst::Wait, &format!("{MONGEN}{middle}{WIPE}"))
}

fn regen(draw: u32) -> String {
    format!("rng rn2(100)={draw} @regen_hp allmain.c:659\n")
}

#[test]
fn regeneration_heals_each_turn() {
    // C regen_hp: heal = (ulevel + Con > rn2(100)) + U_CAN_REGEN(); a draw
    // of 99 gives no natural point, so the ring's point alone.
    let mut w = world();
    set_hp(&mut w, 8, 16);
    wait(&mut w, &regen(99));
    assert_eq!(hp(&w), 8, "no ring: no point on a high draw");
    put_on(&mut w, K::RIN_REGENERATION, 0, WornMask::W_RINGR);
    assert!(w.regeneration());
    wait(&mut w, &regen(99));
    assert_eq!(hp(&w), 9);
    wait(&mut w, &regen(0));
    assert_eq!(hp(&w), 11, "natural point and the ring's");
}

#[test]
fn energy_regeneration_predicate_feeds_regen_pw() {
    // C regen_pw: Energy_regeneration regains Pw every turn, not only when
    // moves % ((MAXULEV + 8 - ulevel) * 4 / 6) is 0 (turn 2 is not).
    let mut w = world();
    (w.player_pw, w.player_max_pw) = (0, 10);
    let upper = (w.acurr(Attr::Wis) + w.acurr(Attr::Int)) / 15 + 1;
    wait(&mut w, "");
    assert_eq!(w.player_pw, 0);
    w.set_intrinsic(Prop::EnergyRegeneration, FROMOUTSIDE);
    assert!(w.energy_regeneration());
    wait(
        &mut w,
        &format!("rng rn2({upper})=0 @regen_pw allmain.c:612\n"),
    );
    assert_eq!(w.player_pw, 1, "rn1(upper, 1) = 0 + 1");
}

#[test]
fn magical_breathing_amulet_adds_two_to_pw_roll() {
    // C regen_pw: `if (EMagical_breathing) upper += 2`; turn 24 is due for
    // a level 1 Valkyrie ((30 + 8 - 1) * 4 / 6 = 24).
    let mut w = world();
    (w.player_pw, w.player_max_pw) = (0, 20);
    w.scheduler.turn = 23;
    put_on(&mut w, K::AMULET_OF_MAGICAL_BREATHING, 0, WornMask::W_AMUL);
    let upper = (w.acurr(Attr::Wis) + w.acurr(Attr::Int)) / 15 + 1 + 2;
    let top = upper - 1;
    wait(
        &mut w,
        &format!("rng rn2({upper})={top} @regen_pw allmain.c:612\n"),
    );
    assert_eq!(w.player_pw, upper as u32, "rn1(upper, 1) at its top");
}

/// The Sleepy timeout runs out on the next turn: "You fall asleep.", then
/// `rnd(20)` turns asleep and the next nap `rnd(100)` later.
fn fall_asleep_draws(sleeptime: u32) -> String {
    format!(
        "rng rnd(20)={sleeptime} @nh_timeout timeout.c:789\n\
         rng rnd(100)=50 @nh_timeout timeout.c:791\n"
    )
}

#[test]
fn restful_sleep_heals_one_more_while_asleep() {
    // C regen_hp: asleep and Sleepy, U_CAN_REGEN() adds one and
    // `if (Sleepy && u.usleep) heal++` one more.
    let mut w = world();
    set_hp(&mut w, 8, 16);
    put_on(&mut w, K::AMULET_OF_RESTFUL_SLEEP, 0, WornMask::W_AMUL);
    w.set_itimeout(Prop::Sleepy, 1);
    let log = wait(&mut w, &format!("{}{}", fall_asleep_draws(5), regen(99)));
    assert_eq!(log, ["You fall asleep."]);
    assert_eq!(hp(&w), 10, "two points asleep on a high draw");
    // Awake with the amulet: no point.
    let mut w = world();
    set_hp(&mut w, 8, 16);
    put_on(&mut w, K::AMULET_OF_RESTFUL_SLEEP, 0, WornMask::W_AMUL);
    w.set_itimeout(Prop::Sleepy, 50);
    wait(&mut w, &regen(99));
    assert_eq!(hp(&w), 8);
}

#[test]
fn sleepy_timeout_runs_sleep_dialogue_and_falls_asleep() {
    // C nh_timeout: sleep_dialogue's "You yawn." at timeout 4, then the
    // SLEEPY case at 0: fall_asleep(-rnd(20), TRUE) and the next nap.
    let mut w = world();
    put_on(&mut w, K::AMULET_OF_RESTFUL_SLEEP, 0, WornMask::W_AMUL);
    w.set_itimeout(Prop::Sleepy, 5);
    assert!(wait(&mut w, "").is_empty());
    assert_eq!(wait(&mut w, ""), ["You yawn."]);
    assert!(wait(&mut w, "").is_empty());
    assert!(wait(&mut w, "").is_empty());
    assert_eq!(wait(&mut w, &fall_asleep_draws(2)), ["You fall asleep."]);
    assert_eq!(w.multi_reason(), Some("sleeping"));
    assert_eq!(w.uprop(Prop::Sleepy).intrinsic, 2 + 50);
    // C multi = -2 counts up at the end of that turn and of the next.
    assert_eq!(wait(&mut w, ""), ["You wake up."]);
    // Sleep resistance keeps her awake another rnd(100) turns.
    let mut w = world();
    put_on(&mut w, K::AMULET_OF_RESTFUL_SLEEP, 0, WornMask::W_AMUL);
    w.set_intrinsic(Prop::SleepRes, FROMOUTSIDE);
    w.set_itimeout(Prop::Sleepy, 1);
    let log = wait(&mut w, "rng rnd(100)=30 @nh_timeout timeout.c:786\n");
    assert!(log.is_empty());
    assert_eq!(w.uprop(Prop::Sleepy).intrinsic, 30);
}

fn hunger(draw: u32) -> String {
    format!("rng rn2(20)={draw} @gethungry eat.c:3191\n")
}

/// Nutrition used by one turn with `rn2(20)` = `draw`.
fn nutrition_used(w: &mut SimulationWorld, draw: u32) -> i32 {
    let before = w.player_nutrition;
    wait(w, &hunger(draw));
    before - w.player_nutrition
}

fn eating_world() -> SimulationWorld {
    let mut w = world();
    w.moveloop.debug_hunger = false;
    w
}

#[test]
fn slow_digestion_stops_base_hunger_but_ring_still_costs() {
    // C gethungry: no base decrement with Slow_digestion; the ring's own
    // point at accessorytime 4 (left hand) or 12 (right hand).
    let mut w = eating_world();
    assert_eq!(nutrition_used(&mut w, 3), 1, "base point");
    put_on(&mut w, K::RIN_SLOW_DIGESTION, 0, WornMask::W_RINGL);
    assert!(w.slow_digestion());
    assert_eq!(nutrition_used(&mut w, 3), 0);
    assert_eq!(nutrition_used(&mut w, 4), 1, "left ring");
    assert_eq!(nutrition_used(&mut w, 12), 0, "no right ring");
    assert_eq!(nutrition_used(&mut w, 0), 0, "case 0: the ring is a ring");
    let mut w = eating_world();
    put_on(&mut w, K::RIN_SLOW_DIGESTION, 0, WornMask::W_RINGR);
    assert_eq!(nutrition_used(&mut w, 12), 1, "right ring");
    assert_eq!(nutrition_used(&mut w, 4), 0);
}

#[test]
fn hunger_ring_costs_one_more_on_even_draws() {
    // C gethungry: Hunger costs one on an even draw; the ring of hunger is
    // not charged, so it costs its own point at 4 (left) or 12 (right).
    let mut w = eating_world();
    put_on(&mut w, K::RIN_HUNGER, 0, WornMask::W_RINGL);
    assert!(w.hunger());
    assert_eq!(nutrition_used(&mut w, 1), 1, "odd: base only");
    assert_eq!(nutrition_used(&mut w, 2), 2, "even: base and Hunger");
    assert_eq!(nutrition_used(&mut w, 4), 3, "and the left ring");
    assert_eq!(nutrition_used(&mut w, 12), 2, "no right ring");
    let mut w = eating_world();
    put_on(&mut w, K::RIN_HUNGER, 0, WornMask::W_RINGR);
    assert_eq!(nutrition_used(&mut w, 12), 3, "the right ring");
    assert_eq!(nutrition_used(&mut w, 4), 2);
}

#[test]
fn charged_rings_cost_only_when_they_do_something() {
    // C gethungry case 4 and 12: a +0 charged ring costs nothing, unless a
    // +0 ring of protection is the only protection (the left one also when
    // the right is a +0 ring of protection too); a meat ring never costs.
    let mut w = eating_world();
    put_on(&mut w, K::RIN_ADORNMENT, 0, WornMask::W_RINGL);
    put_on(&mut w, K::RIN_ADORNMENT, 2, WornMask::W_RINGR);
    assert_eq!(nutrition_used(&mut w, 4), 1, "+0 adornment: base only");
    assert_eq!(nutrition_used(&mut w, 12), 2, "+2 adornment costs");
    let mut w = eating_world();
    put_on(&mut w, K::RIN_PROTECTION, 0, WornMask::W_RINGL);
    put_on(&mut w, K::RIN_PROTECTION, 0, WornMask::W_RINGR);
    assert_eq!(nutrition_used(&mut w, 4), 2, "left +0 protection");
    assert_eq!(
        nutrition_used(&mut w, 12),
        1,
        "right: the left one protects"
    );
    let mut w = eating_world();
    put_on(&mut w, K::MEAT_RING, 0, WornMask::W_RINGL);
    assert_eq!(nutrition_used(&mut w, 4), 1);
}

#[test]
fn hallucination_resistance_keeps_the_plain_hunger_line() {
    // C newuhs tests Hallucination (youprop.h:120: HHallucination &&
    // !Halluc_resistance); finding F46.
    for (resistant, line) in [
        (false, "You are getting the munchies."),
        (true, "You are beginning to feel hungry."),
    ] {
        let mut w = eating_world();
        w.hero.afflictions.transient.hallucinating = 50;
        if resistant {
            w.set_intrinsic(Prop::HallucRes, FROMOUTSIDE);
        }
        w.player_nutrition = 151;
        assert_eq!(wait(&mut w, &hunger(1)), [line], "resistant {resistant}");
    }
}

#[test]
fn free_action_resists_paralysis() {
    // C mhitm_ad_plys (mhitu branch): with Free_action "You momentarily
    // stiffen." and no paralysis.
    for free in [false, true] {
        let mut w = world();
        set_hp(&mut w, 5000, 5000);
        if free {
            put_on(&mut w, K::RIN_FREE_ACTION, 0, WornMask::W_RINGL);
            assert!(w.free_action());
        }
        let at = Coord::new_unchecked(41, 10);
        let rng = &mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
        let cube = create_monster_record(MonsterSpeciesId::GELATINOUS_CUBE, at, rng);
        w.arena.spawn_actor(cube);
        let mut log = Vec::new();
        let mut helpless = false;
        for _ in 0..200 {
            log.extend(lines(&w.step_menu_requested(ActionAst::Wait)));
            helpless |= w.hero.afflictions.transient.helpless > 0;
            set_hp(&mut w, 5000, 5000);
        }
        let stiffen = log.iter().any(|l| l == "You momentarily stiffen.");
        let frozen = log
            .iter()
            .any(|l| l == "You are frozen by the gelatinous cube!");
        assert_eq!(
            (stiffen, frozen, helpless),
            (free, !free, !free),
            "free {free}"
        );
    }
}

#[test]
fn sustain_ability_blocks_loss() {
    // C adjattrib: `if (Fixed_abil || !incr) return FALSE;`, silently.
    let mut w = world();
    let str0 = w.acurr(Attr::Str);
    put_on(&mut w, K::RIN_SUSTAIN_ABILITY, 0, WornMask::W_RINGL);
    assert!(w.fixed_abil());
    let (changed, events) = w.adjattrib(Attr::Str, -1, 0);
    assert!(!changed && events.is_empty());
    assert_eq!(w.acurr(Attr::Str), str0);
    w.setworn(None, WornMask::W_RINGL);
    let (changed, _) = w.adjattrib(Attr::Str, -1, 0);
    assert!(changed);
    assert_eq!(w.acurr(Attr::Str), str0 - 1);
}

fn teleport_draws(x: u32, y: u32) -> String {
    format!(
        "rng rnd(79)={x} @safe_teleds teleport.c:737\n\
         rng rn2(21)={y} @safe_teleds teleport.c:738\n"
    )
}

const TELEPORTITIS: &str = "rng rn2(85)=0 @moveloop_core allmain.c:308\n";

#[test]
fn teleportitis_teleports_at_random() {
    // C moveloop_core: Teleportation && !rn2(85) -> tele -> scrolltele(0)
    // -> safe_teleds: rnd(COLNO - 1), rn2(ROWNO) until teleok; (1, 0) is
    // stone, (60, 15) is floor.
    let mut w = world();
    put_on(&mut w, K::RIN_TELEPORTATION, 0, WornMask::W_RINGL);
    let quiet = "rng rn2(85)=1 @moveloop_core allmain.c:308\n";
    assert!(wait(&mut w, quiet).is_empty());
    assert_eq!(w.hero_coord(), HERE);
    let draws = format!(
        "{TELEPORTITIS}{}{}",
        teleport_draws(1, 0),
        teleport_draws(60, 15)
    );
    let log = wait(&mut w, &draws);
    assert_eq!(log, ["You materialize in a different location!"]);
    assert_eq!(w.hero_coord(), Coord::new_unchecked(60, 15));
}

#[test]
fn teleport_control_asks_where_and_stays() {
    // C scrolltele with Teleport_control: "Where do you want to be
    // teleported?", then getpos, escaped: she stays.
    let mut w = world();
    put_on(&mut w, K::RIN_TELEPORTATION, 0, WornMask::W_RINGL);
    put_on(&mut w, K::RIN_TELEPORT_CONTROL, 0, WornMask::W_RINGR);
    // the rest of the turn, with its draw for the wipe, follows the answer
    let asks = format!("{MONGEN}{TELEPORTITIS}");
    let log = turn(&mut w, ActionAst::Wait, &asks);
    assert_eq!(log, ["Where do you want to be teleported?"]);
    turn(&mut w, ActionAst::Answer(Reply::Quit), WIPE);
    assert_eq!(w.hero_coord(), HERE);
    // On a no-teleport level the force prevents it before any question.
    w.level.no_teleport = true;
    let log = wait(&mut w, TELEPORTITIS);
    assert_eq!(log, ["A mysterious force prevents you from teleporting!"]);
}

#[test]
fn searching_finds_hidden_door() {
    // C moveloop_core: Searching -> dosearch0(1): a secret door next to
    // the hero is found on !rnl(7), with exercise(A_WIS, TRUE).
    let mut w = world();
    let door = Coord::new_unchecked(41, 11);
    w.level.set_tile(
        door,
        Tile::SecretDoor {
            locked: false,
            trapped: false,
        },
    );
    put_on(&mut w, K::RIN_SEARCHING, 0, WornMask::W_RINGL);
    assert!(wait(&mut w, "rng rnl(7)=3 @dosearch0 detect.c:2043\n").is_empty());
    let found = "rng rnl(7)=0 @dosearch0 detect.c:2043\n\
                 rng rn2(19)=0 @exercise attrib.c:509\n";
    assert_eq!(wait(&mut w, found), ["You find a hidden door."]);
    let closed = Tile::Door {
        state: DoorState::Closed,
        trapped: false,
    };
    assert_eq!(*w.level.get_tile(door), closed);
    // Nothing hidden is left: no draw.
    assert!(wait(&mut w, "").is_empty());
}

/// The counts typed before each `s`, in order.
fn counts(t: &Trace) -> Vec<u32> {
    let mut counts = Vec::new();
    let mut n = 0;
    for e in &t.events {
        let oracle::TraceEvent::Cmd(c) = e else {
            continue;
        };
        match c.strip_prefix("key ") {
            Some("s") => counts.push(std::mem::take(&mut n)),
            Some(k) => n = k.parse::<u32>().map_or(n, |d| n * 10 + d),
            None => {}
        }
    }
    counts
}

#[test]
fn ring_regeneration_rest_replays_the_trace() {
    // A Valkyrie at half HP puts an uncursed ring of regeneration on her
    // right hand (Ring_on is S4's: setworn here, and that turn is one
    // search), then 60s twice: C's draws, "You are in full health." when
    // the count stops, and HP, nutrition and moves at the end.
    let t = oracle::load("ring-regeneration-rest");
    let mut w = world();
    w.arena.actors.get_mut(w.player_id).unwrap().coord = Coord::new_unchecked(10, 5);
    oracle::hero_from_header(&mut w, &t);
    put_on(&mut w, K::RIN_REGENERATION, 0, WornMask::W_RINGR);
    w.attach_tape(oracle::draws(&t));
    let mut events = w.step_menu_requested(ActionAst::Search);
    for count in counts(&t) {
        w.moveloop.multi = count;
        events.extend(w.step_menu_requested(ActionAst::Search));
    }
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    let p = &w.arena.actors[w.player_id];
    for (key, value) in [
        ("hp", i64::from(p.hp)),
        ("moves", w.scheduler.turn as i64),
        ("nutrition", i64::from(w.player_nutrition)),
    ] {
        assert_eq!(value.to_string(), t.end[key], "{key}");
    }
    let c: Vec<String> = oracle::messages(&t)
        .into_iter()
        .filter(|m| !m.starts_with("Count:") && !m.contains("(on right hand)"))
        .collect();
    assert_eq!(lines(&events), c);
}

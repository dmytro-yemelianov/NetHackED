//! M6a R1: clouds of gas (C region.c): the replays of their traces, and a
//! cloud through the hero's commands.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[allow(dead_code)]
#[path = "support/pack_hero.rs"]
mod pack_hero;

use nethacked_data::ItemKindId as K;
use nethacked_dungeon::region::NhRegion;
use nethacked_sim::oracle::{self, replay_turns, world_from_trace};
use nethacked_sim::{ActionAst, Buc, SimulationWorld};

use crate::temple_tests::said;
use pack_hero::{act, carry_spe, hero, index};

/// As `REPLAYS` of `e1_teleport_tests`.
#[rustfmt::skip]
const REPLAYS: [(&str, usize, Option<&str>, &str); 9] = [
    ("gas-harmless", 8, None, ""),
    ("gas-mon", 8, None, ""),
    ("gas-poison", 10, None, ""),
    ("gas-resist", 1, Some("Your eyes sting."), "card T2: a region she steps into"),
    ("gas-scroll", 0, Some("exercise"), "M7: seffect_stinking_cloud"),
    ("gas-walk-in", 6, None, ""),
    ("boom-gas", 0, Some("hero ux0"), "card T2: her square before a fight"),
    ("trap-slp-gas-hero", 0, Some("trapeffect_slp_gas_trap"), "card T2: the traps of the hero"),
    ("trap-slp-gas-mon", 3, Some("mintrap"), "card T2: the traps of monsters"),
];

#[test]
fn the_gas_traces_agree_up_to_what_another_card_owns() {
    let mut wrong = Vec::new();
    for (name, agreed, at, owner) in REPLAYS {
        let r = replay_turns(&oracle::load(name));
        let stop = (r.difference.as_ref())
            .map(|d| format!("{}: {}", d.stub.unwrap_or("no stub"), d.text))
            .or(r.stopped.clone());
        let holds = match (&stop, at) {
            (None, None) => r.agreed == r.played,
            (Some(s), Some(at)) => s.contains(at),
            _ => false,
        };
        if !holds || r.agreed != agreed {
            wrong.push(format!(
                "{name} {agreed} ({owner}): {} of {}: {stop:?}",
                r.agreed, r.played
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The world of gas-poison: a hero in a room with one cloud of poison gas.
fn with_cloud() -> (SimulationWorld, NhRegion) {
    let w = world_from_trace(&oracle::load("gas-poison"));
    let cloud = w.level.regions[0].clone();
    (w, cloud)
}

// C: region.c save_regions, rest_regions
#[test]
fn a_saved_game_keeps_its_clouds_and_they_go_on() {
    let (w, cloud) = with_cloud();
    let saved = serde_json::to_string(&w).unwrap();
    let mut again: SimulationWorld = serde_json::from_str(&saved).unwrap();
    assert_eq!(again.level.regions, w.level.regions);
    again.step_player_action(ActionAst::Wait);
    assert_eq!(again.level.regions[0].ttl, cloud.ttl - 1);
}

// C: do_wear.c Amulet_on; invent.c look_here
#[test]
fn magical_breathing_put_on_in_the_gas_is_known() {
    let (_, mut cloud) = with_cloud();
    let mut w = hero();
    let here = w.hero_coord();
    let (x, y) = (here.x as i16, here.y as i16);
    let b = &mut cloud.bounding_box;
    (b.lx, b.hx, b.ly, b.hy) = (x, x, y, y);
    (cloud.rects, cloud.ttl) = (vec![*b], 9);
    cloud.player_flags |= nethacked_dungeon::region::REG_HERO_INSIDE;
    w.level.regions.push(cloud);
    let mut events = Vec::new();
    w.look_here(0, false, &mut events);
    assert_eq!(said(&events)[0], "There is a poison gas cloud here.");
    let id = carry_spe(&mut w, K::AMULET_OF_MAGICAL_BREATHING, Buc::Uncursed, 0);
    let item = index(&w, id);
    let lines = act(&mut w, ActionAst::PutOn { item, hand: None });
    let line = "You are no longer bothered by the poison gas.";
    assert!(lines.iter().any(|l| *l == line), "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("cough")), "{lines:?}");
}

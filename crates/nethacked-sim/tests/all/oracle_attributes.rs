//! Replays the C traces of quaffing a blessed potion of gain ability and an
//! uncursed potion of restore ability (C: potion.c peffect_gain_ability,
//! peffect_restore_ability; attrib.c adjattrib) through
//! `step_player_action(ActionAst::Quaff)`.

use nethacked_arena::{ItemLocation, ItemRecord, ObjState};
use nethacked_sim::oracle::{self, Draw, Trace};
use nethacked_sim::{attr_text, ActionAst, Attr, Buc, Coord, GameEvent, ItemClass};
use nethacked_sim::{SimulationWorld, Tile};
use nethacked_types::Locale;

const HERE: Coord = Coord::new_unchecked(10, 5);
const KEYS: [(Attr, &str); 6] = [
    (Attr::Str, "St"),
    (Attr::Int, "In"),
    (Attr::Wis, "Wi"),
    (Attr::Dex, "Dx"),
    (Attr::Con, "Co"),
    (Attr::Cha, "Ch"),
];

/// C's draws without `dodrink`'s ghost-in-a-milky-potion check
/// (potion.c:603), which depends on the game's random appearances.
fn own_draws(t: &Trace) -> Vec<Draw> {
    let own = |d: &Draw| !d.site.starts_with("dodrink ");
    oracle::draws(t).into_iter().filter(own).collect()
}

/// The hero at (10,5) on a lit floor, no monsters, her state from the
/// trace header, carrying `potion`.
fn world(t: &Trace, potion: &str, buc: Buc) -> (SimulationWorld, usize) {
    let mut w = SimulationWorld::new_with_seed(1);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    let others: Vec<_> = w.arena.actors.iter().map(|(id, _)| id).collect();
    for id in others.into_iter().filter(|id| *id != pid) {
        w.arena.destroy_actor(id);
    }
    w.level.set_tile(HERE, Tile::Room);
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    oracle::hero_from_header(&mut w, t);
    let id = w.arena.spawn_item(ItemRecord {
        link: 0,
        definition: None,
        saved_monster_traits: None,
        artifact_id: None,
        name: potion.into(),
        class: ItemClass::Potion,
        weight: 20,
        buc,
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
        // the scenario never shows the potion, so drinking it teaches nothing
        obj: ObjState {
            dknown: false,
            ..Default::default()
        },
    });
    let idx = w.arena.items_carried_by(pid).iter().position(|&i| i == id);
    (w, idx.expect("carried"))
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// Quaffs, then checks C's draws, messages, attributes and turn count.
fn replay(name: &str, mut w: SimulationWorld, idx: usize) {
    let t = oracle::load(name);
    w.attach_tape(own_draws(&t));
    let events = w.step_player_action(ActionAst::Quaff(Some(idx)));
    assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
    assert_eq!(lines(&events), oracle::messages(&t), "{name}: messages");
    for (a, key) in KEYS {
        assert_eq!(attr_text(a, w.acurr(a)), t.end[key], "{name}: {key}");
    }
    let moves: u64 = t.end["moves"].parse().unwrap();
    assert_eq!(w.scheduler.turn, moves, "{name}: moves");
}

#[test]
fn a_blessed_potion_of_gain_ability_raises_every_attribute() {
    let t = oracle::load("quaff-gain-ability-blessed");
    let (w, idx) = world(&t, "potion of gain ability", Buc::Blessed);
    replay("quaff-gain-ability-blessed", w, idx);
}

#[test]
fn a_potion_of_restore_ability_restores_the_lost_attribute() {
    let t = oracle::load("quaff-restore-ability");
    let (mut w, idx) = world(&t, "potion of restore ability", Buc::Uncursed);
    // The scenario's potion of sickness took Dex from 11 to 6; the other
    // attributes are at their maximum, which the end state shows.
    w.progress.attr_max[Attr::Dex.index()] = 11;
    assert_eq!(t.end["Dx"], "11");
    replay("quaff-restore-ability", w, idx);
}

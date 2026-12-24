//! Card Q1 of M6c: the repairs of the review of its first wave (GR26).

use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::{ActionAst, EndHow, GameEvent, Killer, SimulationWorld, WornMask};
use nethacked_types::{Alignment, Coord, Direction, DoorState, MountState, Tile};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/made.rs"]
mod support_made;
#[path = "support/turn.rs"]
mod turn;
#[path = "support/walk.rs"]
mod walk;

use walk::{at, give, grant, put_hero, room, spawn, HERO};

const HERE: Coord = Coord::new_unchecked(HERO.0, HERO.1);

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let text = |e: GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    let events = w.step_player_action(action);
    events.into_iter().filter_map(text).collect()
}

/// A quiet room, a hero of 500 points, and the seed.
fn quiet(seed: u64) -> SimulationWorld {
    let mut w = room();
    turn::quiet(&mut w);
    w.rng = ChaCha8Rng::seed_from_u64(seed);
    let hero = &mut w.arena.actors[w.player_id];
    (hero.hp, hero.max_hp, hero.level) = (500, 500, 30);
    w
}

/// GR26-2. The chasm opens under the rider, not under the steed, which is on no square.
// C: music.c do_earthquake, do_pit: m_at
#[test]
fn a_chasm_takes_the_rider_not_the_steed() {
    let mut fell = 0;
    for seed in 0..40 {
        let mut w = quiet(seed);
        let pony = spawn(&mut w, M::PONY, HERE);
        let steed = &mut w.arena.actors[pony];
        (steed.is_tame, steed.is_peaceful) = (true, true);
        (steed.hp, steed.max_hp) = (100, 100);
        w.hero.mount = Some(MountState {
            steed_id: pony,
            saddle_equipped: true,
        });
        let pid = w.player_id;
        let drum = give(&mut w, pid, K::DRUM_OF_EARTHQUAKE);
        w.arena.items[drum].enchantment = 3;
        let said = act(&mut w, ActionAst::Apply(0));
        fell += usize::from(said.iter().any(|l| l == "You fall into a chasm!"));
        let steeds = |l: &&String| l.contains("pony") && l.contains("chasm");
        assert_eq!(said.iter().find(steeds), None);
    }
    assert!(fell > 0);
}

//! The loop of a bot's game, shared by the benchmark and the batch.

use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};

use super::AgentPolicy;
use crate::bot_step::Stuck;
use crate::GameObservation;

/// When a game stops short of its end: `inputs` guards a batch against a bot
/// whose commands all take no time.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    pub(crate) turns: u64,
    pub(crate) inputs: u64,
}

/// What a game counts on the way.
#[derive(Debug, Default)]
pub(crate) struct Tally {
    pub(crate) max_depth: usize,
    pub(crate) monsters_slain: u32,
    pub(crate) food_eaten: u32,
    pub(crate) spells_cast: u32,
    pub(crate) victory: bool,
}

/// Why a bot's game is over, if it is.
pub(super) fn over(world: &SimulationWorld) -> Option<&'static str> {
    match world.arena.actors.get(world.player_id) {
        None => Some("Player removed from arena"),
        Some(hero) if hero.is_dead => Some("Killed in dungeon"),
        Some(_) => world.game_end().map(|_| "Left the dungeon"),
    }
}

/// How a game that has had `inputs` inputs stands: the words of its end.
pub(crate) fn ending(
    world: &SimulationWorld,
    victory: bool,
    inputs: u64,
    limits: Limits,
) -> &'static str {
    if victory {
        return "Ascended with the Amulet of Yendor!";
    }
    if world.scheduler.turn >= limits.turns {
        return "Turn limit reached";
    }
    match over(world) {
        Some(why) => why,
        None if inputs >= limits.inputs => "Input limit reached",
        None => "Not over",
    }
}

/// Observes `world` again for a bot that reads what it is given.
pub(super) fn refresh<P: AgentPolicy + ?Sized>(
    obs: &mut GameObservation,
    policy: &P,
    world: &SimulationWorld,
) {
    if policy.reads_observation() {
        // Legacy oracle path: observe without installing an owner runtime.
        *obs = crate::session::observe_world(world, &[]);
    }
}

/// Plays `world` with `policy` to the end of the game or a limit.
pub(crate) fn drive<P: AgentPolicy + ?Sized>(
    world: &mut SimulationWorld,
    policy: &mut P,
    limits: Limits,
    stuck: &mut Stuck,
) -> Tally {
    let mut tally = Tally {
        max_depth: 1,
        ..Tally::default()
    };
    let mut obs = crate::session::observe_world(world, &[]);
    while !tally.victory && world.scheduler.turn < limits.turns {
        tally.max_depth = tally.max_depth.max(world.deepest_level() as usize);
        if over(world).is_some() || stuck.tape.sent >= limits.inputs {
            break;
        }
        refresh(&mut obs, policy, world);
        let action = policy.decide_action(&obs, world);
        match &action {
            ActionAst::Eat(_) => tally.food_eaten += 1,
            ActionAst::Cast { .. } | ActionAst::CastAt { .. } | ActionAst::CastAsk(_) => {
                tally.spells_cast += 1
            }
            _ => {}
        }
        for e in stuck.step(world, action) {
            count(&mut tally, world, &e);
        }
    }
    tally
}

fn count(tally: &mut Tally, world: &SimulationWorld, event: &GameEvent) {
    match event {
        GameEvent::Victory => tally.victory = true,
        GameEvent::AttackLanded {
            lethal: true,
            attacker,
            ..
        } if *attacker == world.player_id => tally.monsters_slain += 1,
        _ => {}
    }
}

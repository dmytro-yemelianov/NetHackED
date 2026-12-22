//! One command of a bot (arena.rs), with the answer to what the engine asks,
//! and the way out of a command that the engine refuses.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::WornMask;
use nethacked_sim::question::QuestionKind;
use nethacked_sim::{ActionAst, GameEvent, GoldUse, SimulationWorld};

/// How many commands in a row may take no time before a bot waits a turn: a
/// policy that sees the same world chooses the same refused command again.
const FREE_COMMANDS: u32 = 10;

/// Counts the commands that took no time, and gets a bot out of them.
#[derive(Debug, Default)]
pub(crate) struct Stuck(u32);

impl Stuck {
    /// [`step`], then what a refused bot does: it lightens a load that C's
    /// `check_capacity` refuses, or it waits once [`FREE_COMMANDS`] are free.
    pub(crate) fn step(
        &mut self,
        world: &mut SimulationWorld,
        action: ActionAst,
    ) -> Vec<GameEvent> {
        let clock = |w: &SimulationWorld| (w.scheduler.turn, w.scheduler.hero_energy);
        let before = clock(world);
        let mut events = step(world, action);
        if clock(world) != before || world.game_end().is_some() {
            self.0 = 0;
            return events;
        }
        self.0 += 1;
        if self.0 >= FREE_COMMANDS {
            self.0 = 0;
            // `m .`: a rest next to a monster is forced (cmd_safety_prevention)
            events.extend(world.step_menu_requested(ActionAst::Wait));
        } else if world.loaded_too_much() {
            events.extend(step(world, heaviest(world)));
        }
        events
    }
}

/// Drops the heaviest of the gold and of what the hero carries but does not
/// use.
fn heaviest(world: &SimulationWorld) -> ActionAst {
    let pack = world.invent();
    let unused = |id: &ItemId| world.owornmask(*id) == WornMask(0);
    let weight = |id: &ItemId| world.arena.calculate_total_weight(*id);
    let free = pack.iter().enumerate().filter(|(_, id)| unused(id));
    let item = free.map(|(i, id)| (weight(id), i)).max();
    let gold = (world.player_gold + 50) / 100; // C GOLD_WT
    match item {
        Some((w, i)) if w >= gold => ActionAst::Drop(i),
        _ => ActionAst::Gold(GoldUse::Drop { count: None }),
    }
}

/// Runs `action`. A bot says yes to the question it may lead to (C pickup.c
/// `lift_object`, about a heavy load) and leaves any other one: it climbs out
/// of the dungeon (C do.c `doup`) only by its own will.
pub(crate) fn step(world: &mut SimulationWorld, action: ActionAst) -> Vec<GameEvent> {
    let climbs = action == ActionAst::Ascend;
    let mut events = world.step_player_action(action);
    if let Some(question) = world.pending_question() {
        let reply = match question.kind {
            QuestionKind::YesNoQuit => Reply::Yes,
            QuestionKind::YesNo if climbs => Reply::Yes,
            QuestionKind::YesNo => Reply::No,
            QuestionKind::Text | QuestionKind::Menu | QuestionKind::Position => Reply::Quit,
        };
        events.extend(world.step_player_action(ActionAst::Answer(reply)));
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_arena::ItemLocation;
    use nethacked_data::{create_item_record, ItemKindId as K};
    use nethacked_types::Buc;

    /// The potion's question about the way out is not a heavy load's.
    #[test]
    fn a_bot_does_not_climb_out_of_the_dungeon() {
        let mut w = SimulationWorld::new_with_seed(42);
        assert_eq!(w.hero_coord(), w.level.stairs_up);
        let at = ItemLocation::CarriedBy(w.player_id);
        let potion = create_item_record(K::POT_LEVITATION, at, Buc::Cursed);
        let potion = w.arena.spawn_item(potion);
        let i = w.invent().iter().position(|id| *id == potion).unwrap();
        step(&mut w, ActionAst::Quaff(Some(i)));
        assert!(w.pending_question().is_none() && w.game_end().is_none());
        assert!(!w.invent().contains(&potion));
    }

    /// C's `check_capacity` refuses the command and takes no time: the bot
    /// lightens its load, and a refusal it can do nothing about costs a turn.
    #[test]
    fn a_refused_bot_gets_out_of_it() {
        let mut w = SimulationWorld::new_with_seed(42);
        w.player_gold = 300_000;
        let mut stuck = Stuck::default();
        stuck.step(&mut w, ActionAst::Eat(0));
        assert!(w.player_gold == 0 && !w.loaded_too_much());
        let turn = w.scheduler.turn;
        for _ in 0..3 * FREE_COMMANDS {
            stuck.step(&mut w, ActionAst::Read(usize::MAX));
        }
        assert!(w.scheduler.turn > turn);
    }
}

//! One command of a bot (arena.rs), with the answer to what the engine asks.

use nethacked_core::Reply;
use nethacked_sim::question::QuestionKind;
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};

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
            QuestionKind::Text | QuestionKind::Menu => Reply::Quit,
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
        step(&mut w, ActionAst::Quaff(i));
        assert!(w.pending_question().is_none() && w.game_end().is_none());
        assert!(!w.invent().contains(&potion));
    }
}

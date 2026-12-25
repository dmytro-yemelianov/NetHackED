//! One command of a bot (arena.rs), with the answer to what the engine asks,
//! and the way out of a command that the engine refuses.

use nethacked_arena::ItemId;
use nethacked_core::Reply;
use nethacked_data::WornMask;
use nethacked_sim::question::{MagicAsk, MagicQuestion, PendingQuestion, QuestionKind};
use nethacked_sim::{ActionAst, GameEvent, GoldUse, SimulationWorld};
use serde::{Deserialize, Serialize};

/// How many commands in a row may take no time before a bot waits a turn: a
/// policy that sees the same world chooses the same refused command again.
const FREE_COMMANDS: u32 = 10;

/// One input the engine got; `menu` is C's `m` prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Input {
    action: ActionAst,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    menu: bool,
}

impl Input {
    pub(crate) fn apply(self, world: &mut SimulationWorld) -> Vec<GameEvent> {
        if self.menu {
            world.step_menu_requested(self.action)
        } else {
            world.step_player_action(self.action)
        }
    }
}

/// The one way from a bot to the world: it counts every input and, for a
/// recording, keeps it. A recorded input is kept before the engine gets it, so
/// that the one that panics is in the record.
#[derive(Debug, Default)]
pub(crate) struct Tape {
    record: Option<Vec<Input>>,
    pub(crate) sent: u64,
    /// The engine has an input and has not come back.
    pub(crate) in_engine: bool,
}

impl Tape {
    pub(crate) fn recording() -> Self {
        let record = Some(Vec::new());
        Self {
            record,
            ..Self::default()
        }
    }

    pub(crate) fn record(&self) -> &[Input] {
        self.record.as_deref().unwrap_or_default()
    }

    fn send(
        &mut self,
        world: &mut SimulationWorld,
        action: ActionAst,
        menu: bool,
    ) -> Vec<GameEvent> {
        let input = Input { action, menu };
        if let Some(record) = &mut self.record {
            record.push(input.clone());
        }
        self.sent += 1;
        self.in_engine = true;
        let events = input.apply(world);
        self.in_engine = false;
        events
    }
}

/// Counts the commands that took no time, and gets a bot out of them.
#[derive(Debug, Default)]
pub(crate) struct Stuck {
    free: u32,
    pub(crate) tape: Tape,
}

impl Stuck {
    /// One whose inputs are kept for a recording.
    pub(crate) fn recording() -> Self {
        Self {
            free: 0,
            tape: Tape::recording(),
        }
    }

    /// [`step`], then what a refused bot does: it lightens a load that C's
    /// `check_capacity` refuses, or it waits once [`FREE_COMMANDS`] are free.
    pub(crate) fn step(
        &mut self,
        world: &mut SimulationWorld,
        action: ActionAst,
    ) -> Vec<GameEvent> {
        let clock = |w: &SimulationWorld| (w.scheduler.turn, w.scheduler.hero_energy);
        let before = clock(world);
        let mut events = step(&mut self.tape, world, action);
        if clock(world) != before || world.game_end().is_some() {
            self.free = 0;
            return events;
        }
        self.free += 1;
        if self.free >= FREE_COMMANDS {
            self.free = 0;
            // `m .`: a rest next to a monster is forced (cmd_safety_prevention)
            events.extend(self.tape.send(world, ActionAst::Wait, true));
        } else if world.loaded_too_much() {
            let drop = heaviest(world);
            events.extend(step(&mut self.tape, world, drop));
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
/// of the dungeon (C do.c `doup`) only by its own will, and leaves an
/// instrument's questions (C music.c `do_play_instrument`): to improvise may
/// spend a charge it did not mean to. A scroll of charging (C read.c
/// `seffect_charging`) is spent by the reading, and charges nothing. To the
/// question whether to add to an engraving (C engrave.c `doengrave`) it says
/// no: the dust is wiped out and written anew, so an Elbereth still wards.
fn step(tape: &mut Tape, world: &mut SimulationWorld, action: ActionAst) -> Vec<GameEvent> {
    let climbs = action == ActionAst::Ascend;
    let mut events = tape.send(world, action, false);
    if let Some(question) = world.pending_question() {
        let music = matches!(world.pending, Some(PendingQuestion::Music(_)));
        let adds = matches!(
            world.pending,
            Some(PendingQuestion::Magic(MagicQuestion {
                ask: MagicAsk::AddToEngraving { .. },
                ..
            }))
        );
        let reply = match question.kind {
            _ if music => Reply::Quit,
            _ if adds => Reply::No,
            QuestionKind::YesNoQuit => Reply::Yes,
            QuestionKind::YesNo if climbs => Reply::Yes,
            QuestionKind::YesNo => Reply::No,
            QuestionKind::Text | QuestionKind::Menu | QuestionKind::Position => Reply::Quit,
        };
        events.extend(tape.send(world, ActionAst::Answer(reply), false));
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_arena::ItemLocation;
    use nethacked_core::engraving::EngravingMedium;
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
        step(&mut Tape::default(), &mut w, ActionAst::Quaff(Some(i)));
        assert!(w.pending_question().is_none() && w.game_end().is_none());
        assert!(!w.invent().contains(&potion));
    }

    /// A second Elbereth on the square replaces the first one (C's 'n').
    #[test]
    fn a_second_elbereth_does_not_add_to_the_first() {
        let mut w = SimulationWorld::new_with_seed(45);
        let engrave = || ActionAst::Engrave {
            text: "Elbereth".into(),
            medium: EngravingMedium::Dust,
        };
        for _ in 0..2 {
            step(&mut Tape::default(), &mut w, engrave());
            assert!(w.pending_question().is_none());
        }
        let written = w.level.get_engraving(w.hero_coord()).unwrap();
        assert_eq!(written.text, "Elbereth");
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
    /// The endgame's questions spend nothing: no charge of a magic flute, no
    /// candle of the pack.
    #[test]
    fn a_bot_spends_no_item_by_surprise() {
        let mut w = SimulationWorld::new_with_seed(42);
        let give = |w: &mut SimulationWorld, kind, quantity| {
            let at = ItemLocation::CarriedBy(w.player_id);
            let mut item = create_item_record(kind, at, Buc::Uncursed);
            item.enchantment = 3;
            item.quantity = quantity;
            w.arena.spawn_item(item)
        };
        let flute = give(&mut w, K::MAGIC_FLUTE, 1);
        let candelabrum = give(&mut w, K::CANDELABRUM_OF_INVOCATION, 1);
        w.arena.items.get_mut(candelabrum).unwrap().enchantment = 0;
        let candles = give(&mut w, K::WAX_CANDLE, 3);
        for id in [flute, candles] {
            let i = w.invent().iter().position(|at| *at == id).unwrap();
            step(&mut Tape::default(), &mut w, ActionAst::Apply(i));
            assert!(w.pending_question().is_none());
        }
        let scroll = give(&mut w, K::SCR_CHARGING, 1);
        let wand = give(&mut w, K::WAN_LIGHT, 1);
        let i = w.invent().iter().position(|at| *at == scroll).unwrap();
        step(&mut Tape::default(), &mut w, ActionAst::Read(i));
        assert!(w.pending_question().is_none());
        assert!(!w.invent().contains(&scroll));
        assert_eq!(w.arena.items[wand].enchantment, 3);
        assert_eq!(w.arena.items[flute].enchantment, 3);
        assert_eq!(w.arena.items[candles].quantity, 3);
        assert_eq!(w.arena.items[candelabrum].enchantment, 0);
    }

    /// A recording holds what the bot did not choose: the answer to the
    /// question, and the rest that gets it out of commands that take no time.
    #[test]
    fn a_recording_holds_the_forced_rest_and_replays() {
        let mut w = SimulationWorld::new_with_seed(42);
        let mut stuck = Stuck::recording();
        for _ in 0..FREE_COMMANDS {
            stuck.step(&mut w, ActionAst::Read(usize::MAX));
        }
        let record = stuck.tape.record().to_vec();
        assert_eq!(record.len() as u64, stuck.tape.sent);
        let rest = record.last().unwrap();
        assert!(rest.menu && rest.action == ActionAst::Wait);
        let mut again = SimulationWorld::new_with_seed(42);
        for input in record {
            input.apply(&mut again);
        }
        assert_eq!(again.scheduler.turn, w.scheduler.turn);
    }
}

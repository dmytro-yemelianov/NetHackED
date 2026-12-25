//! T19 moved the pending questions and the dispatch of the actions into files
//! of their own. A move of code changes no byte on the wire: the JSON of every
//! action and of every pending question, alone and inside a save, is what it was
//! (`tests/fixtures/t19/*.jsonl`, written before the move).

use nethacked_arena::ItemId;
use nethacked_core::{ActionAst as A, EngravingMedium, GoldUse, Reply};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::SimulationWorld;
use nethacked_types::{Coord, Direction as D, RingHand, Skill};

const ACTIONS: &str = include_str!("fixtures/t19/actions.jsonl");
const QUESTIONS: &str = include_str!("fixtures/t19/questions.jsonl");

/// One action of every variant, with values that no default hides.
fn every_action(world: &SimulationWorld, item: ItemId) -> Vec<A> {
    let at = Coord::new(5, 6).unwrap();
    vec![
        A::Move(D::NorthEast),
        A::MeleeAttack(at),
        A::OpenDoor(at),
        A::CloseDoor(at),
        A::Kick(at),
        A::PickUp,
        A::Drop(3),
        A::Wield(4),
        A::Wear(5),
        A::Remove(6),
        A::Dip {
            item_index: Some(1),
            potion: Some(2),
        },
        A::PutInContainer {
            item_index: 2,
            container_index: 3,
        },
        A::TakeFromContainer {
            container_index: 4,
            item_index: 5,
        },
        A::Quaff(Some(7)),
        A::Read(8),
        A::Engrave {
            text: "Elbereth".into(),
            medium: EngravingMedium::Dust,
        },
        A::ZapWand {
            dir: D::Up,
            energy: 12,
        },
        A::ZapSelectedWand {
            item_index: 3,
            expected_item: Some(item),
            dir: D::West,
            energy: 12,
        },
        A::ZapSelectedWand {
            item_index: 3,
            expected_item: None,
            dir: D::Down,
            energy: 12,
        },
        A::CancelZapSelection,
        A::Wait,
        A::Pray,
        A::Pay,
        A::Sacrifice(2),
        A::Ascend,
        A::Descend,
        A::Eat(9),
        A::Cast {
            spell_index: 1,
            dir: D::South,
        },
        A::Wish("2 blessed +3 daggers".into()),
        A::Rub(10),
        A::Apply(12),
        A::Quiver(item),
        A::Fire(D::SouthWest),
        A::Mount(world.player_id),
        A::Dismount,
        A::Search,
        A::Untrap(at),
        A::PutOn {
            item: 2,
            hand: Some(RingHand::Left),
        },
        A::PutOn {
            item: 3,
            hand: None,
        },
        A::TakeOff(4),
        A::TakeOffAll(vec![1, 2, 3]),
        A::WieldHands,
        A::WieldCount { item: 2, count: 7 },
        A::QuiverEmpty,
        A::QuiverCount { item, count: 4 },
        A::Swap,
        A::TwoWeapon,
        A::Throw {
            item: 1,
            count: Some(2),
            shotlimit: Some(3),
            dir: Some(D::North),
        },
        A::Throw {
            item: 1,
            count: None,
            shotlimit: None,
            dir: None,
        },
        A::FireRefill {
            item,
            count: 5,
            shotlimit: Some(2),
            dir: Some(D::East),
        },
        A::Enhance(Skill::Dagger),
        A::DropCount { item: 2, count: 3 },
        A::PickUpSome {
            picks: vec![(0, 0), (2, 3)],
        },
        A::CallType {
            item: 3,
            name: "sharp".into(),
        },
        A::NameItem {
            item: 4,
            name: "Sting".into(),
        },
        A::CallFloor {
            name: "pointy".into(),
            at: Some(at),
        },
        A::CallFloor {
            name: "pointy".into(),
            at: None,
        },
        A::RenameDiscovery {
            number: 12,
            name: "rod".into(),
        },
        A::Adjust {
            from: 'a',
            to: 'c',
            count: Some(2),
        },
        A::Adjust {
            from: 'b',
            to: 'd',
            count: None,
        },
        A::Answer(Reply::Yes),
        A::Answer(Reply::No),
        A::Answer(Reply::Quit),
        A::Answer(Reply::Text("a wand".into())),
        A::Answer(Reply::Picks(vec![(1, 0), (3, 2)])),
        // card A5
        A::Gold(GoldUse::Drop { count: Some(3) }),
        A::Gold(GoldUse::Throw {
            count: None,
            dir: Some(D::East),
        }),
        A::Gold(GoldUse::Ready { count: None }),
        A::Gold(GoldUse::Read),
        A::Gold(GoldUse::Flip),
        A::Gold(GoldUse::Eat),
        // card X1
        A::Chat(D::North),
        A::Run(D::East, nethacked_core::RunMode::Run),
        A::Travel(at),
        A::Retravel,
        A::InventoryBill,
        // M6a
        A::Sit,
        A::Force,
        A::Teleport,
        // M6b
        A::Overview,
        A::Annotate,
        A::Loot,
        A::Tip,
        // M7a
        A::CastAt { spell_index: 1, at },
        A::TurnUndead,
        A::Jump,
        A::KnownSpells,
        A::OfferHere,
        A::EngraveWith {
            item_index: 2,
            text: "Elbereth".into(),
        },
        A::BreakWand(3),
        A::CastAsk(2),
        // M7b
        A::Invoke(3),
        A::EatHere,
        A::TinHere,
        A::Terrain,
        A::ListGenocided,
    ]
}

/// A number for each variant, so that a variant left out of the list above, or
/// added to `ActionAst`, fails here and not silently.
fn variant(action: &A) -> usize {
    match action {
        A::Move(_) => 0,
        A::MeleeAttack(_) => 1,
        A::OpenDoor(_) => 2,
        A::CloseDoor(_) => 3,
        A::Kick(_) => 4,
        A::PickUp => 5,
        A::Drop(_) => 6,
        A::Wield(_) => 7,
        A::Wear(_) => 8,
        A::Remove(_) => 9,
        A::Dip { .. } => 10,
        A::PutInContainer { .. } => 11,
        A::TakeFromContainer { .. } => 12,
        A::Quaff(_) => 13,
        A::Read(_) => 14,
        A::Engrave { .. } => 15,
        A::ZapWand { .. } => 16,
        A::ZapSelectedWand { .. } => 17,
        A::CancelZapSelection => 18,
        A::Wait => 19,
        A::Pray => 20,
        A::Pay => 21,
        A::Sacrifice(_) => 22,
        A::Ascend => 23,
        A::Descend => 24,
        A::Eat(_) => 25,
        A::Cast { .. } => 26,
        A::Wish(_) => 27,
        A::Rub(_) => 28,
        A::Apply(_) => 29,
        A::Quiver(_) => 30,
        A::Fire(_) => 31,
        A::Mount(_) => 32,
        A::Dismount => 33,
        A::Search => 34,
        A::Untrap(_) => 35,
        A::PutOn { .. } => 36,
        A::TakeOff(_) => 37,
        A::TakeOffAll(_) => 38,
        A::WieldHands => 39,
        A::WieldCount { .. } => 40,
        A::QuiverEmpty => 41,
        A::QuiverCount { .. } => 42,
        A::Swap => 43,
        A::TwoWeapon => 44,
        A::Throw { .. } => 45,
        A::FireRefill { .. } => 46,
        A::Enhance(_) => 47,
        A::DropCount { .. } => 48,
        A::PickUpSome { .. } => 49,
        A::CallType { .. } => 50,
        A::NameItem { .. } => 51,
        A::CallFloor { .. } => 52,
        A::RenameDiscovery { .. } => 53,
        A::Adjust { .. } => 54,
        A::Answer(_) => 55,
        A::Gold(_) => 56,
        A::Chat(_) => 57,
        A::Run(..) => 58,
        A::Travel(_) => 59,
        A::Retravel => 60,
        A::InventoryBill => 61,
        A::Sit => 62,
        A::Force => 63,
        A::Teleport => 64,
        A::Overview => 65,
        A::Annotate => 66,
        A::Loot => 67,
        A::Tip => 68,
        A::CastAt { .. } => 69,
        A::TurnUndead => 70,
        A::Jump => 71,
        A::KnownSpells => 72,
        A::OfferHere => 73,
        A::EngraveWith { .. } => 74,
        A::BreakWand(_) => 75,
        A::CastAsk(_) => 76,
        A::Invoke(_) => 77,
        A::EatHere => 78,
        A::TinHere => 79,
        A::Terrain => 80,
        A::ListGenocided => 81,
    }
}

/// The number of a question, so that a list of them can be checked for a gap.
fn question(q: &PendingQuestion) -> usize {
    // No catch-all: a new question must be added to the fixture.
    match q {
        PendingQuestion::Lift(_) => 0,
        PendingQuestion::Identify(_) => 1,
        PendingQuestion::Wish(_) => 2,
        PendingQuestion::Call(_) => 3,
        PendingQuestion::Climb(_) => 4,
        PendingQuestion::Attack(_) => 5,
        PendingQuestion::Monster(_) => 6,
        PendingQuestion::PayDamage(_) => 7,
        PendingQuestion::Pay(_) => 8,
        PendingQuestion::Sell(_) => 9,
        PendingQuestion::Priest(_) => 10,
        PendingQuestion::Position(_) => 11,
        PendingQuestion::Direction(_) => 12,
        PendingQuestion::Trap(_) => 13,
        PendingQuestion::Teleport(_) => 14,
        PendingQuestion::Feature(_) => 15,
        PendingQuestion::Lock(_) => 16,
        PendingQuestion::Untrap(_) => 17,
        PendingQuestion::Annotate(_) => 18,
        PendingQuestion::Music(_) => 19,
        PendingQuestion::Candle(_) => 20,
        PendingQuestion::Loot(_) => 21,
        PendingQuestion::Charge(_) => 22,
        PendingQuestion::Tip(_) => 23,
        PendingQuestion::Magic(_) => 24,
        PendingQuestion::Items(_) => 25,
    }
}

/// Each family of `dispatch` ends in a `debug_assert!` for an action that is
/// not its own: one that `dispatch` hands to a family without an arm for it
/// fails here.
#[test]
fn every_action_has_an_arm_in_its_family() {
    let world = SimulationWorld::new_with_seed(9);
    let item = world.arena.items_carried_by(world.player_id)[1];
    for action in every_action(&world, item) {
        world.clone().step_player_action(action);
    }
}

#[test]
fn the_json_of_every_action_is_what_it_was() {
    let world = SimulationWorld::new_with_seed(9);
    // the item is the one of the fixture, whatever a new game's pack holds
    let item = serde_json::from_str(r#"{"idx":10,"version":1}"#).unwrap();
    let actions = every_action(&world, item);
    let seen: std::collections::BTreeSet<_> = actions.iter().map(variant).collect();
    assert_eq!(seen.len(), 82, "an action is missing from the list");
    assert_eq!(seen.last(), Some(&81));
    let want: Vec<&str> = ACTIONS.lines().collect();
    assert_eq!(actions.len(), want.len());
    for (action, line) in actions.iter().zip(&want) {
        assert_eq!(&serde_json::to_string(action).unwrap(), line);
        let back: A = serde_json::from_str(line).unwrap();
        assert_eq!(&back, action);
    }
}

#[test]
fn the_json_of_every_pending_question_is_what_it_was_alone_and_in_a_save() {
    let mut world = SimulationWorld::new_with_seed(9);
    let lines: Vec<&str> = QUESTIONS.lines().collect();
    assert_eq!(
        lines.len(),
        31,
        "lift, identify (two), wish (two), call (two), climb, attack, monster (three), \
         pay for damage, pay, sell, priest, position, \
         trap, fountain, lock, untrap, direction, teleport, music (two), candle, loot, \
         charge, tip, magic, items"
    );
    let mut seen = std::collections::BTreeSet::new();
    for line in lines {
        let pending: PendingQuestion = serde_json::from_str(line).unwrap();
        seen.insert(question(&pending));
        assert_eq!(serde_json::to_string(&pending).unwrap(), line);
        world.pending = Some(pending);
        let save = serde_json::to_string(&world).unwrap();
        assert!(
            save.contains(&format!("\"pending\":{line},")),
            "the save holds the question as it was: {line}"
        );
        let back: SimulationWorld = serde_json::from_str(&save).unwrap();
        assert_eq!(back.pending, world.pending);
    }
    assert_eq!(seen.len(), 25, "a question is missing from the fixture");
    world.pending = None;
    assert!(serde_json::to_string(&world)
        .unwrap()
        .contains("\"pending\":null,"));
}

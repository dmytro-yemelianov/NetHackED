//! M3 S6: what the hero's load stops (C do.c doup, hack.c pickup_checks
//! and weight_cap, pickup.c lift_object's question).

#[path = "support/made.rs"]
mod support_made;
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{CharacterConfig, ItemKindId as K, RaceId, RoleId};
use nethacked_sim::{ActionAst, Buc, Coord, GameEvent, Gender, SimulationWorld, Tile, WornMask};
use nethacked_types::{Alignment, Locale};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(40, 10);

/// A Valkyrie with Str 10 and Con 10: C `weight_cap` is 25 * (10 + 10) +
/// 50 = 550, so 551..825 is Burdened, ..1100 Stressed, ..1375 Strained,
/// ..1650 Overtaxed.
fn world() -> SimulationWorld {
    let config = CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    };
    let mut w = one_hero::with(1, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena
        .items
        .retain(|_, it| it.location == ItemLocation::CarriedBy(pid));
    for x in 30..50 {
        for y in 5..15 {
            w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
        }
    }
    w.level.traps.clear();
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    w.progress.attr_base[0] = 10; // C A_STR
    w.progress.attr_base[4] = 10; // C A_CON
    w.progress.attr_max = w.progress.attr_base;
    w.moveloop.debug_mongen = true;
    assert_eq!(w.hero_weight_capacity(), 550);
    w
}

/// A rock of `weight` at `at`.
fn rock(w: &mut SimulationWorld, weight: u32, at: ItemLocation) -> ItemId {
    let mut item = w
        .ruleset
        .create_item_record_by_id(K::ROCK, at, Buc::Uncursed)
        .unwrap();
    item.weight = weight;
    item.obj.bknown = false;
    w.arena.spawn_item(item)
}

/// The pack weighs `total` in all.
fn carry(w: &mut SimulationWorld, total: u32) {
    let extra = total - w.hero_carried_weight();
    rock(w, extra, ItemLocation::CarriedBy(w.player_id));
    assert_eq!(w.hero_carried_weight(), total);
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

#[test]
fn stressed_cannot_climb() {
    // C doup: near_capacity() > SLT_ENCUMBER -> "Your load is too heavy to
    // climb the stairs." and ECMD_TIME.
    let mut w = world();
    support_made::stairs_at(&mut w, HERE, true);
    carry(&mut w, 900);
    // C told her when she took the load up.
    let log = lines(&w.step_player_action(ActionAst::Wait));
    assert_eq!(log, ["You rebalance your load.  Movement is difficult."]);
    let (depth, turn) = (w.depth, w.scheduler.turn);
    let log = lines(&w.step_player_action(ActionAst::Ascend));
    assert_eq!(log, ["Your load is too heavy to climb the stairs."]);
    assert_eq!(w.depth, depth);
    // ECMD_TIME: the move is spent (Stressed, C u_calc_moveamt halves it).
    assert!(w.scheduler.turn > turn, "time passes");
    assert_eq!(w.hero_coord(), HERE);
}

#[test]
fn stressed_can_descend() {
    // C dodown has no load check.
    let mut w = world();
    support_made::stairs_at(&mut w, HERE, false);
    carry(&mut w, 900);
    let depth = w.depth;
    let log = lines(&w.step_player_action(ActionAst::Descend));
    assert!(!log.iter().any(|l| l.contains("too heavy")), "{log:?}");
    assert_eq!(w.depth, depth + 1);
}

/// `,`, and the question it leads to.
fn pickup_question(w: &mut SimulationWorld) -> Option<String> {
    w.step_player_action(ActionAst::PickUp);
    w.pending_question().map(|q| q.text)
}

#[test]
fn pickup_question_when_it_would_strain() {
    // C lift_object: next_encumbr (Strained) > max(near_capacity(),
    // pickup_burden = Stressed) asks, with nearloadpfx and C's two spaces.
    let mut w = world();
    carry(&mut w, 700);
    rock(&mut w, 450, ItemLocation::Floor(HERE));
    let question = pickup_question(&mut w);
    let want = "You have much trouble lifting a rock.  Continue?";
    assert_eq!(question.as_deref(), Some(want));
    // Overtaxed: overloadpfx.
    let mut w = world();
    carry(&mut w, 700);
    rock(&mut w, 700, ItemLocation::Floor(HERE));
    let want = "You have extreme difficulty lifting a rock.  Continue?";
    assert_eq!(pickup_question(&mut w).as_deref(), Some(want));
}

#[test]
fn pickup_to_burdened_or_stressed_asks_nothing() {
    // Up to pickup_burden (Stressed) C does not ask; nor when the lift
    // leaves the hero no worse than she is.
    for (carried, lifted) in [(300, 300), (700, 200), (1150, 10)] {
        let mut w = world();
        carry(&mut w, carried);
        rock(&mut w, lifted, ItemLocation::Floor(HERE));
        assert_eq!(pickup_question(&mut w), None, "{carried} + {lifted}");
    }
    // Nothing on the floor: no question.
    assert_eq!(pickup_question(&mut world()), None);
}

#[test]
fn levitating_cannot_pick_up() {
    // C pickup_checks: !can_reach_floor -> "You cannot reach the floor."
    // and ECMD_OK (no time); the rock stays.
    let mut w = world();
    let at = ItemLocation::CarriedBy(w.player_id);
    let lev = w
        .ruleset
        .create_item_record_by_id(K::RIN_LEVITATION, at, Buc::Uncursed)
        .unwrap();
    let lev = w.arena.spawn_item(lev);
    w.setworn(Some(lev), WornMask::W_RINGL);
    assert!(w.levitation());
    let floor = rock(&mut w, 10, ItemLocation::Floor(HERE));
    let turn = w.scheduler.turn;
    let log = lines(&w.step_player_action(ActionAst::PickUp));
    assert_eq!(log, ["You cannot reach the floor."]);
    assert_eq!(w.arena.items[floor].location, ItemLocation::Floor(HERE));
    assert_eq!(w.scheduler.turn, turn, "no time");
    assert_eq!(w.pending_question(), None);
    // Without the ring she picks it up.
    w.setworn(None, WornMask::W_RINGL);
    w.step_player_action(ActionAst::PickUp);
    assert_eq!(
        w.arena.items[floor].location,
        ItemLocation::CarriedBy(w.player_id)
    );
}

#[test]
fn levitation_carries_the_most() {
    // C weight_cap: Levitation gives MAX_CARR_CAP (1000).
    let mut w = world();
    let at = ItemLocation::CarriedBy(w.player_id);
    let lev = w
        .ruleset
        .create_item_record_by_id(K::RIN_LEVITATION, at, Buc::Uncursed)
        .unwrap();
    let lev = w.arena.spawn_item(lev);
    w.setworn(Some(lev), WornMask::W_RINGL);
    assert_eq!(w.hero_weight_capacity(), 1000);
}

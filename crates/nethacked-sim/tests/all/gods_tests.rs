//! M7a P2: sacrifice at an altar and `#turn`, through the actions of a player.
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{CharacterConfig, MonsterSpeciesId as M, RoleId};
use nethacked_sim::{ActionAst, Alignment, Coord, GameEvent, SimulationWorld, Tile};
use rand::SeedableRng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERO: Coord = Coord::new_unchecked(20, 10);
const NEXT: Coord = Coord::new_unchecked(21, 10);

fn world(seed: u64, role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..Default::default()
    };
    let mut w = one_hero::with(seed, config);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = HERO;
    w
}

/// Lays the corpse of a `species`, dead `age` turns, on the shrine of `god`.
fn shrine(w: &mut SimulationWorld, god: Alignment, species: M, age: u32) -> ItemId {
    w.level.set_tile(HERO, Tile::shrine(god));
    let rules = w.ruleset.clone();
    let name = &rules.monster_by_id(species).unwrap().name;
    let floor = ItemLocation::Floor(HERO);
    let mut corpse = rules.create_corpse_record(name, floor).unwrap();
    corpse.corpse_age = age;
    w.arena.spawn_item(corpse)
}

fn said(events: Vec<GameEvent>) -> Vec<String> {
    let text = |e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    };
    events.into_iter().filter_map(text).collect()
}

fn offer(w: &mut SimulationWorld) -> Vec<String> {
    w.step_player_action(ActionAst::OfferHere);
    said(w.step_player_action(ActionAst::Answer(nethacked_core::Reply::Yes)))
}

/// C `offer_different_alignment_altar`: the altar turns to her god, a shrine still, or she
/// loses luck.
#[test]
fn a_strange_altar_turns_or_resists() {
    let (mut turned, mut held) = (0, 0);
    for seed in 0..12 {
        let mut w = world(seed, RoleId::Valkyrie);
        let ours = w.arena.actors[w.player_id].alignment;
        let theirs = match ours {
            Alignment::Chaotic => Alignment::Lawful,
            _ => Alignment::Chaotic,
        };
        let corpse = shrine(&mut w, theirs, M::SOLDIER_ANT, 1);
        let lines = offer(&mut w);
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("You sense a conflict between")),
            "{lines:?}"
        );
        assert!(w.arena.items.get(corpse).is_none());
        if *w.level.get_tile(HERO) == Tile::shrine(ours) {
            assert_eq!(w.player_luck, 1);
            turned += 1;
        } else {
            assert_eq!(w.player_luck, -1);
            held += 1;
        }
    }
    assert!(turned > 0 && held > 0);
}

/// C `sacrifice_value`: a corpse of more than fifty turns is worth nothing, and stays.
#[test]
fn an_old_corpse_is_no_offering() {
    let mut w = world(3, RoleId::Valkyrie);
    let ours = w.arena.actors[w.player_id].alignment;
    let corpse = shrine(&mut w, ours, M::SOLDIER_ANT, 51);
    let lines = offer(&mut w);
    assert_eq!(lines[0], "Nothing happens.");
    assert!(w.arena.items.get(corpse).is_some());
}

/// C `offer_corpse`: an appeased god is a little less angry.
#[test]
fn a_fresh_corpse_soothes_her_god() {
    let mut w = world(3, RoleId::Valkyrie);
    let ours = w.arena.actors[w.player_id].alignment;
    shrine(&mut w, ours, M::SOLDIER_ANT, 1);
    w.gods.ugangr = 9;
    let lines = offer(&mut w);
    assert!(w.gods.ugangr < 9, "{lines:?}");
}

/// C `doturn`: a Knight of her level destroys the zombie, a Valkyrie does not know how.
#[test]
fn a_knight_turns_the_undead() {
    let turned = |role| {
        let mut w = world(5, role);
        w.arena.actors[w.player_id].level = 14;
        let mut rng = rand::rngs::StdRng::seed_from_u64(0);
        let zombie = w
            .ruleset
            .create_monster_record_by_id(M::KOBOLD_ZOMBIE, NEXT, &mut rng)
            .unwrap();
        let zombie = w.arena.spawn_actor(zombie);
        w.vision_recalc();
        let lines = said(w.step_player_action(ActionAst::TurnUndead));
        let gone = w.arena.actors.get(zombie).is_none_or(|z| z.is_dead);
        (gone, lines)
    };
    let (gone, lines) = turned(RoleId::Knight);
    assert!(gone && lines[0].starts_with("Calling upon "), "{lines:?}");
    let (gone, lines) = turned(RoleId::Valkyrie);
    assert!(!gone && lines[0].contains("turn undead"), "{lines:?}");
}

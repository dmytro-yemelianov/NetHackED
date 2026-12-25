//! A hero with an empty pack who knows no object type, for the tests of what
//! her actions say and teach.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{CharacterConfig, ItemKindId as K, RaceId, RoleId};
use nethacked_sim::obj_classes::ObjClasses;
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::{ActionAst, Buc, Coord, GameEvent, Gender, SimulationWorld, Tile};
use nethacked_types::{Alignment, Locale};

/// A Valkyrie with an empty pack, alone on a lit floor, who has discovered
/// nothing.
pub fn hero() -> SimulationWorld {
    let config = CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: nethacked_data::PetType::None, // she is alone
    };
    let mut w = super::one_hero::with(23, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    // not destroyed: a freed slot would reorder the pack
    for id in w.arena.items_carried_by(pid) {
        w.arena.items[id].location = ItemLocation::Limbo;
    }
    // nor anything on the floor, or in the ground
    let lies = |at: &ItemLocation| matches!(at, ItemLocation::Floor(_) | ItemLocation::Buried(_));
    for (_, item) in w.arena.items.iter_mut() {
        if lies(&item.location) {
            item.location = ItemLocation::Limbo;
        }
    }
    // stone but for her floor, x 8 to 12 and y 3 to 7; without rooms or a
    // grid of light the whole level is lit, unless it `is_dark`
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Stone);
    for (x, y) in (8..=12).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
    }
    w.arena.actors.get_mut(pid).unwrap().coord = Coord::new_unchecked(10, 5);
    super::one_hero::dice(&mut w, 14);
    w.objects = ObjClasses::new(&w.ruleset);
    w.init_objects();
    w.find_ac();
    w
}

/// A new object the hero has looked at and knows nothing more about.
pub fn new_object(w: &mut SimulationWorld, kind: K, at: ItemLocation, buc: Buc, spe: i8) -> ItemId {
    let mut item = w.ruleset.create_item_record_by_id(kind, at, buc).unwrap();
    item.enchantment = spe;
    (item.obj.known, item.obj.bknown, item.obj.dknown) = (false, false, true);
    w.arena.spawn_item(item)
}

/// [`new_object`] in the hero's pack.
#[allow(dead_code)] // not every test that has this hero fills her pack
pub fn carry_spe(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    new_object(w, kind, at, buc, spe)
}

/// Her inventory index of `id`.
#[allow(dead_code)] // not every test has her use an object
pub fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

/// The texts of `events`.
pub fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// Leaves the question of C's `trycall` with Escape, if one waits: the type
/// keeps no name, and the turn ends.
#[allow(dead_code)] // not every test that has this hero is asked
pub fn call_nothing(w: &mut SimulationWorld) -> Vec<GameEvent> {
    match &w.pending {
        Some(PendingQuestion::Call(_)) => w.step_player_action(ActionAst::Answer(Reply::Quit)),
        _ => Vec::new(),
    }
}

/// The lines of one action.
#[allow(dead_code)] // not every test asks for the lines alone
pub fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    lines(&w.step_player_action(action))
}

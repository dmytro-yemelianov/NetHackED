//! `Look` key mapping for creatures, corpses, statues, objects and mimic disguises.

use nethacked_arena::{ActorId, ActorRecord, ActorSex, ItemId, MApType};
use nethacked_data::{monster_color, pmname, MonGender, MonsterDef, MonsterSpeciesId, NO_COLOR};
use nethacked_dungeon::{SeenObject, SeenShape};
use nethacked_scene::{Creature, Look, Sense};
use nethacked_sim::sight::{MONSEEN_INFRAVIS, MONSEEN_NORMAL, MONSEEN_SEEINVIS, MONSEEN_XRAYVIS};
use nethacked_sim::{SimulationWorld, CLR_GRAY};
use nethacked_types::ItemClass;

use crate::scene::pos;
use crate::scene_state::state_of;

const SEEN_BITS: u32 = MONSEEN_NORMAL | MONSEEN_SEEINVIS | MONSEEN_INFRAVIS | MONSEEN_XRAYVIS;

pub(crate) fn creature_from_actor(
    world: &SimulationWorld,
    id: ActorId,
    m: &ActorRecord,
) -> Option<Creature> {
    let look = match world.disguise_shown(id) {
        // the square shows it (`sight_of`)
        Some((MApType::Furniture | MApType::Object, _)) => return None,
        Some((MApType::Monster, species)) => monster_look_by_species(world, species),
        Some((MApType::Nothing, _)) | None => monster_look(world, m),
    };
    let sense = if (world.howmonseen(m) & SEEN_BITS) != 0 {
        Sense::Seen
    } else {
        Sense::Detected
    };
    let pet = (m.is_tame || m.tameness > 0) && !world.hallucination();
    Some(Creature {
        at: pos(m.coord),
        sense,
        look: Some(look),
        pet,
        ridden: false,
        track: None,
    })
}

pub(crate) fn monster_look(world: &SimulationWorld, m: &ActorRecord) -> Look {
    let def = world.ruleset.monster_for_actor(m);
    let mut look = def_look(def, &m.name);
    let female = match m.sex {
        Some(ActorSex::Female) => true,
        Some(ActorSex::Male | ActorSex::Neuter) => false,
        None => def.is_some_and(|d| d.has_flag("female")),
    };
    if female {
        look = look.female();
    }
    look
}

fn monster_look_by_species(world: &SimulationWorld, raw_species: u32) -> Look {
    let def = u16::try_from(raw_species)
        .ok()
        .and_then(|s| world.ruleset.monster_by_id(MonsterSpeciesId(s)));
    def_look(def, "monster")
}

pub(crate) fn def_look(def: Option<&MonsterDef>, fallback_name: &str) -> Look {
    let name = def.map_or(fallback_name, neutral_name).trim();
    let name = if name.is_empty() { "monster" } else { name };
    let ch = def.map_or('I', |d| d.glyph);
    let color = def
        .and_then(|d| d.id)
        .map_or(NO_COLOR, monster_color)
        .min(15);
    Look::new(format!("mon:{name}"), ch, color)
}

/// The contract's name of a species: C's `pmnames[NEUTRAL]` ("gnome leader",
/// where the ruleset has the male "gnome lord"); a rule pack's own species
/// keeps the name it has.
fn neutral_name(def: &MonsterDef) -> &str {
    match def.id {
        Some(id) => pmname(id, MonGender::Neutral),
        None => def.name.as_str(),
    }
}

pub(crate) fn item_look(world: &SimulationWorld, id: ItemId) -> Look {
    seen_look(world, &world.seen_object(id, false))
}

/// The look of an object the hero sees or remembers, with what she knows of its state. While
/// she hallucinates it has none.
pub(crate) fn seen_look(world: &SimulationWorld, seen: &SeenObject) -> Look {
    let look = plain_look(world, seen);
    if world.hallucination() {
        return look;
    }
    look.with(state_of(&seen.state))
}

fn plain_look(world: &SimulationWorld, seen: &SeenObject) -> Look {
    let species = seen
        .corpsenm
        .and_then(|mndx| world.ruleset.monsters.get(mndx));
    let name = species.map_or("unknown", |d| neutral_name(d).trim());
    let ch = seen.class.symbol();
    match seen.shape {
        SeenShape::Object => object_look(world, seen),
        SeenShape::Corpse => {
            let color = species.and_then(|d| d.id).map_or(NO_COLOR, monster_color);
            Look::new(format!("body:{name}"), ch, color.min(15))
        }
        SeenShape::Statue { .. } if species.is_none() => Look::new("obj:rock:statue", ch, CLR_GRAY),
        SeenShape::Statue { female } => {
            let look = Look::new(format!("statue:{name}"), ch, CLR_GRAY);
            if female {
                look.female()
            } else {
                look
            }
        }
    }
}

fn object_look(world: &SimulationWorld, seen: &SeenObject) -> Look {
    let class = class_slug(seen.class);
    let ch = seen.class.symbol();
    if seen.generic {
        // objects.h GENERIC: the description is the class's name, but for this one
        let app = if class == "spbook" {
            "spellbook"
        } else {
            class
        };
        return Look::new(format!("obj:{class}:{app}"), ch, CLR_GRAY);
    }
    let def = match &seen.definition {
        Some(identity) => world.ruleset.item_for_definition(identity),
        None => world.ruleset.item(&seen.name),
    };
    let kind = def.and_then(|d| d.id);
    let descr = kind.and_then(|k| world.oc_descr(k));
    let fallback = def.map_or(seen.name.as_str(), |d| d.name.as_str());
    let app = descr.unwrap_or(fallback).trim();
    let app = if app.is_empty() { class } else { app };
    let color = match kind {
        Some(kind) => world.oc_color(kind).min(15),
        None if seen.class == ItemClass::Illegal => 0, // objects[0], the strange object
        None => NO_COLOR,
    };
    Look::new(format!("obj:{class}:{app}"), ch, color)
}

fn class_slug(class: ItemClass) -> &'static str {
    match class {
        ItemClass::Illegal => "illobj",
        ItemClass::Weapon => "weapon",
        ItemClass::Armor => "armor",
        ItemClass::Ring => "ring",
        ItemClass::Amulet => "amulet",
        ItemClass::Tool => "tool",
        ItemClass::Food => "food",
        ItemClass::Potion => "potion",
        ItemClass::Scroll => "scroll",
        ItemClass::Spellbook => "spbook",
        ItemClass::Wand => "wand",
        ItemClass::Coin => "coin",
        ItemClass::Gem => "gem",
        ItemClass::Rock => "rock",
        ItemClass::Ball => "ball",
        ItemClass::Chain => "chain",
        ItemClass::Venom => "venom",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names the ruleset has are the male ones; the contract's are not.
    #[test]
    fn a_species_goes_by_its_neutral_name() {
        let world = SimulationWorld::new_with_seed(1);
        let key = |name: &str| {
            let def = world.ruleset.monsters.iter().find(|d| d.name == name);
            def_look(Some(def.unwrap()), "").key
        };
        assert_eq!(key("gnome lord"), "mon:gnome leader");
        assert_eq!(key("jackal"), "mon:jackal");
        let unknown: Vec<String> = (world.ruleset.monsters.iter())
            .map(|d| def_look(Some(d), "monster"))
            .filter(|l| !l.known())
            .map(|l| l.key)
            .collect();
        assert!(unknown.is_empty(), "{unknown:?}");
    }
}

//! `Look` key mapping for creatures, corpses, statues, objects and mimic disguises.

use nethacked_arena::{
    ActorId, ActorRecord, ActorSex, CorpseSpecies, ItemDefinition, ItemRecord, MApType,
};
use nethacked_data::{
    monster_color, pmname, ItemKindId as K, MonGender, MonsterDef, MonsterSpeciesId, ObjIdx,
    NO_COLOR,
};
use nethacked_scene::{Cell, Creature, Look, Objects, Sense};
use nethacked_sim::sight::{MONSEEN_INFRAVIS, MONSEEN_NORMAL, MONSEEN_SEEINVIS, MONSEEN_XRAYVIS};
use nethacked_sim::{SimulationWorld, CLR_GRAY, COLNO};
use nethacked_types::ItemClass;

use crate::scene::pos;

const SEEN_BITS: u32 = MONSEEN_NORMAL | MONSEEN_SEEINVIS | MONSEEN_INFRAVIS | MONSEEN_XRAYVIS;

pub(crate) fn creature_from_actor(
    world: &SimulationWorld,
    id: ActorId,
    m: &ActorRecord,
    in_sight: bool,
    cells: &mut [Cell],
) -> Option<Creature> {
    let look = match world.disguise_shown(id) {
        Some((MApType::Furniture, _)) => return None,
        Some((MApType::Object, _)) => {
            if in_sight {
                if let Some((ch, color)) = world.disguise_glyph(id) {
                    let idx = m.coord.y * COLNO + m.coord.x;
                    if cells[idx].objects.is_none() {
                        let key = disguise_object_key(world, m.mon.mappearance);
                        cells[idx].objects = Some(Objects {
                            top: Look::new(key, ch, color.min(15)),
                            pile: false,
                        });
                    }
                }
            }
            return None;
        }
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

pub(crate) fn item_look(world: &SimulationWorld, item: &ItemRecord) -> Look {
    if item.is_corpse() {
        let sp = item.corpse_species.as_ref().or(item.obj.corpsenm.as_ref());
        let name = species_name(world, sp);
        let color = corpse_color(world, sp);
        return Look::new(format!("body:{name}"), item.class.symbol(), color);
    }
    if is_statue(item) {
        if let Some(species) = item.obj.corpsenm.as_ref() {
            let name = species_name(world, Some(species));
            let mut look = Look::new(format!("statue:{name}"), item.class.symbol(), CLR_GRAY);
            if item
                .saved_monster_traits
                .as_ref()
                .is_some_and(|t| t.actor.sex == Some(ActorSex::Female))
            {
                look = look.female();
            }
            return look;
        }
        return Look::new("obj:tool:statue", item.class.symbol(), CLR_GRAY);
    }
    object_look(world, item)
}

fn object_look(world: &SimulationWorld, item: &ItemRecord) -> Look {
    let class = class_slug(item.class);
    let def = match &item.definition {
        Some(identity) => world.ruleset.item_for_definition(identity),
        None => world.ruleset.item(&item.name),
    };
    let kind = def.and_then(|d| d.id);
    let (appearance, color) = if !item.obj.dknown && is_generic_item(item.class, kind) {
        // objects.h GENERIC: the description is the class's name, but for this one
        let app = if class == "spbook" {
            "spellbook"
        } else {
            class
        };
        (app, CLR_GRAY)
    } else {
        let descr = kind.and_then(|k| world.oc_descr(k));
        let fallback = def.map_or(item.name.as_str(), |d| d.name.as_str()).trim();
        let app = descr.unwrap_or(fallback).trim();
        let app = if app.is_empty() { class } else { app };
        let color = kind.map_or(NO_COLOR, |k| world.oc_color(k)).min(15);
        (app, color)
    };
    Look::new(
        format!("obj:{class}:{appearance}"),
        item.class.symbol(),
        color,
    )
}

fn is_generic_item(class: ItemClass, kind: Option<K>) -> bool {
    if class == ItemClass::Potion {
        return true;
    }
    let Some(otyp) = kind.map(K::obj_index) else {
        return false;
    };
    let in_range = |first: K, last: K| (first.obj_index()..=last.obj_index()).contains(&otyp);
    in_range(K::DILITHIUM_CRYSTAL, K::WORTHLESS_VIOLET_GLASS)
        || in_range(K::SPE_DIG, K::SPE_BLANK_PAPER)
}

fn is_statue(item: &ItemRecord) -> bool {
    matches!(&item.definition, Some(ItemDefinition::Vanilla(sym)) if sym == "STATUE")
}

fn disguise_object_key(world: &SimulationWorld, raw_otyp: u32) -> String {
    let idx = u16::try_from(raw_otyp).ok().and_then(ObjIdx::from_c_otyp);
    if let Some(idx) = idx.filter(|i| i.kind().is_some()) {
        let class = class_slug(world.objects.row(idx).class);
        let app = world.oc_descr_at(idx).unwrap_or(class).trim();
        let app = if app.is_empty() { class } else { app };
        format!("obj:{class}:{app}")
    } else {
        "obj:illobj:strange object".to_string()
    }
}

fn species_name<'a>(world: &'a SimulationWorld, species: Option<&'a CorpseSpecies>) -> &'a str {
    let found = species.and_then(|s| match s {
        CorpseSpecies::Unspecified => None,
        CorpseSpecies::Vanilla(key) => world
            .ruleset
            .monsters
            .iter()
            .find(|d| d.id.is_some_and(|i| i.c_name() == key))
            .map(neutral_name),
        CorpseSpecies::Custom(key) => Some(key.as_str()),
    });
    let name = found.unwrap_or("unknown").trim();
    if name.is_empty() {
        "unknown"
    } else {
        name
    }
}

fn corpse_color(world: &SimulationWorld, species: Option<&CorpseSpecies>) -> u8 {
    let found = species.and_then(|s| match s {
        CorpseSpecies::Unspecified => None,
        CorpseSpecies::Vanilla(key) => world
            .ruleset
            .monsters
            .iter()
            .find(|d| d.id.is_some_and(|i| i.c_name() == key))
            .and_then(|d| d.id),
        CorpseSpecies::Custom(_) => None,
    });
    found.map_or(NO_COLOR, monster_color).min(15)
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

//! The hero's part of a scene: the face, the hands, the numbers, hunger,
//! burden, conditions and the pack (`nethacked-scene` contract 3).

use nethacked_arena::ItemId;
use nethacked_core::ac::ArmorSlot;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_core::nutrition::HungerState;
use nethacked_data::mondata::nohands;
use nethacked_data::{RaceId, RoleId, NO_COLOR};
use nethacked_scene::{Burden, Condition, Hands, Hero, Hud, Hunger, InvItem, Look, Vitals};
use nethacked_sim::{Coord, InvRow, InvView, SimulationWorld};

use crate::getobj::carried_ids;
use crate::naming::{doname, letter};
use crate::rip::is_female;
use crate::scene::pos;
use crate::scene_look::{def_look, item_look, monster_look};
use crate::screen::hero_form;
use crate::status::{conditions, status_of};

pub(crate) fn build_hero(world: &SimulationWorld, hero_coord: Coord) -> Hero {
    let engulfed = world.plight.uswallow.then(|| {
        world
            .plight
            .ustuck
            .and_then(|id| world.arena.actors.get(id))
            .map(|m| monster_look(world, m))
    });
    Hero {
        at: pos(hero_coord),
        engulfed: engulfed.flatten(),
        // not modelled: `Underwater`, the core does not track it
        underwater: false,
        blind: world.blind(),
        hallucinating: world.hallucination(),
        levitating: world.levitation(),
        riding: world.hero.mount.is_some(),
        hands: hands(world),
        face: face(world),
    }
}

/// C `uwep`, then `uarms` or, while two-weaponing, `uswapwep`, and `uarmg`.
/// A form without hands (C `nohands`) shows none.
fn hands(world: &SimulationWorld) -> Option<Hands> {
    let formed = world.hero.polymorph.is_some();
    if formed && hero_form(world).is_some_and(nohands) {
        return None;
    }
    let look = |id: Option<ItemId>| {
        id.and_then(|id| world.arena.items.get(id))
            .map(|item| held_look(world, item))
    };
    let off = world
        .worn_in(ArmorSlot::Shield)
        .or_else(|| world.uswapwep().filter(|_| world.worn().twoweap()));
    Some(Hands {
        main: look(world.uwep()),
        off: look(off),
        gloves: look(world.worn_in(ArmorSlot::Gloves)),
    })
}

/// The look of a thing in the pack or in hand. The contract wants an object
/// there, and a corpse's or a statue's look is not one: they go by the
/// object's own name.
fn held_look(world: &SimulationWorld, item: &nethacked_arena::ItemRecord) -> Look {
    let look = item_look(world, item);
    let key = if look.key.starts_with("body:") {
        "obj:food:corpse"
    } else if look.key.starts_with("statue:") {
        "obj:rock:statue"
    } else {
        return look;
    };
    Look::new(key, look.ch, look.color)
}

/// The hero's portrait: the form's look while polymorphed (C `Upolyd`),
/// else the role and race (C `gu.urole`, `gu.urace`).
fn face(world: &SimulationWorld) -> Option<Look> {
    let look = if world.hero.polymorph.is_some() {
        def_look(Some(hero_form(world)?), "monster")
    } else {
        let role = role_key(world.role_id?);
        let race = race_key(world.hero_race);
        let color = hero_form(world)
            .and_then(|d| d.id)
            .map_or(NO_COLOR, nethacked_data::monster_color);
        Look::new(format!("hero:{role}:{race}"), '@', color.min(15))
    };
    Some(if is_female(world) {
        look.female()
    } else {
        look
    })
}

/// C's name of the role (role.c `roles[]`), as `nethacked_scene::ROLES`
/// spells it.
fn role_key(role: RoleId) -> &'static str {
    match role {
        RoleId::Valkyrie => "valkyrie",
        RoleId::Wizard => "wizard",
        RoleId::Barbarian => "barbarian",
        RoleId::Rogue => "rogue",
        RoleId::Knight => "knight",
        RoleId::Monk => "monk",
        RoleId::Healer => "healer",
        RoleId::Tourist => "tourist",
        RoleId::Archaeologist => "archeologist",
    }
}

/// C's name of the race (role.c `races[]`).
fn race_key(race: RaceId) -> &'static str {
    match race {
        RaceId::Human => "human",
        RaceId::Elf => "elf",
        RaceId::Dwarf => "dwarf",
        RaceId::Gnome => "gnome",
        RaceId::Orc => "orc",
    }
}

pub(crate) fn build_hud(world: &SimulationWorld, messages: &[String], status: &[String]) -> Hud {
    let st = status_of(world);
    let (fatal, others) = conditions(world);
    Hud {
        messages: messages.to_vec(),
        status: status.to_vec(),
        vitals: Some(Vitals {
            hp: st.hp,
            hp_max: st.hpmax,
            pw: st.pw,
            pw_max: st.pwmax,
            ac: st.ac,
            xl: st.xl as i32,
            depth: world.depth as i32,
            gold: st.gold,
        }),
        hunger: hunger(world),
        burden: burden(world),
        conditions: fatal
            .into_iter()
            .chain(others)
            .filter_map(condition)
            .collect(),
        inventory: inventory(world),
    }
}

/// The condition C's status line writes as `word` (botl.c `conditions[]`).
pub(crate) fn condition(word: &str) -> Option<Condition> {
    Condition::ALL.into_iter().find(|c| c.words()[0] == word)
}

/// C `u.uhs`; `FAINTED` while the hero lies fainted (eat.c `is_fainted`).
fn hunger(world: &SimulationWorld) -> Hunger {
    if world.fainted() {
        return Hunger::Fainted;
    }
    match world.hunger_state() {
        HungerState::Satiated => Hunger::Satiated,
        HungerState::Normal => Hunger::NotHungry,
        HungerState::Hungry => Hunger::Hungry,
        HungerState::Weak => Hunger::Weak,
        HungerState::Fainting => Hunger::Fainting,
        HungerState::Starved => Hunger::Starved,
    }
}

/// C `near_capacity()`.
fn burden(world: &SimulationWorld) -> Burden {
    match world.hero_encumbrance() {
        EncumbranceTier::Unencumbered => Burden::Unencumbered,
        EncumbranceTier::Burdened => Burden::Burdened,
        EncumbranceTier::Stressed => Burden::Stressed,
        EncumbranceTier::Strained => Burden::Strained,
        EncumbranceTier::Overtaxed => Burden::Overtaxed,
        EncumbranceTier::Overloaded => Burden::Overloaded,
    }
}

/// The pack in the order `display_inventory` shows it, without the class
/// headings; the purse is its `$` row.
fn inventory(world: &SimulationWorld) -> Vec<InvItem> {
    let row = |id: ItemId, letter: char, text: String| {
        let look = held_look(world, world.arena.items.get(id)?);
        let letter = letter.to_string();
        Some(InvItem { letter, text, look })
    };
    match world.display_pickinv(None, None) {
        InvView::Menu(rows) => rows
            .into_iter()
            .filter_map(|r| match r {
                InvRow::Heading(_) => None,
                InvRow::Item {
                    id: Some(id),
                    letter,
                    text,
                    ..
                } => row(id, letter, text),
                InvRow::Item {
                    id: None,
                    letter,
                    text,
                    color,
                } => Some(InvItem {
                    letter: letter.to_string(),
                    text,
                    look: Look::new("obj:coin:gold piece", '$', color.min(15)),
                }),
            })
            .collect(),
        // C shows a single thing as a line, not as a menu.
        _ => carried_ids(world)
            .into_iter()
            .filter_map(|id| row(id, letter(world, id), doname(world, id)))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nethacked_scene::{RACES, ROLES};

    #[test]
    fn every_role_and_race_of_the_engine_has_a_face() {
        use RoleId::*;
        for role in [
            Valkyrie,
            Wizard,
            Barbarian,
            Rogue,
            Knight,
            Monk,
            Healer,
            Tourist,
            Archaeologist,
        ] {
            assert!(ROLES.contains(&role_key(role)), "{role:?}");
        }
        for race in [
            RaceId::Human,
            RaceId::Elf,
            RaceId::Dwarf,
            RaceId::Gnome,
            RaceId::Orc,
        ] {
            assert!(RACES.contains(&race_key(race)), "{race:?}");
        }
    }

    /// The words `status::conditions` writes: a word the contract does not
    /// know would vanish from the scene without a trace.
    #[test]
    fn every_condition_word_of_the_status_line_is_known() {
        for word in [
            "Stone", "Slime", "Strngl", "FoodPois", "TermIll", "Blind", "Stun", "Conf", "Hallu",
            "Lev", "Fly", "Ride", "Grab",
        ] {
            assert!(condition(word).is_some(), "{word}");
        }
        assert_eq!(condition("Conf"), Some(Condition::Confused));
        assert_eq!(condition("conf"), None);
    }
}

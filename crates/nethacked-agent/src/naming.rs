//! C `objnam.c doname` of a carried object as the see-worn and `A` menus
//! show it: count or article, enchantment, name and the phrase of the slot
//! it fills. The engine builds the same names for its own lines, but its
//! naming is private to the core; this copy reads only public state.
//! Not modelled: identification (`known`, `bknown`; the name is the
//! object's own, M4), user-given names, lit lamps and leashes (M7).

use nethacked_arena::{CorpseSpecies, ItemId};
use nethacked_data::{item_skill_id, ItemKindId as K, MonsterSpeciesId, WornMask};
use nethacked_i18n::{Messages, ObjName, WornPhrase};
use nethacked_sim::SimulationWorld;
use nethacked_types::{ItemClass, Skill};

use crate::command::inventory_letter;
use crate::filters::otyp;
use crate::getobj::carried_ids;

/// What `doname` reads of an object, owned.
pub(crate) struct Named {
    name: String,
    quan: u32,
    spe: Option<i32>,
}

impl Named {
    pub(crate) fn obj(&self) -> ObjName<'_> {
        ObjName {
            name: &self.name,
            quan: self.quan,
            spe: self.spe,
        }
    }
}

/// C `objects[otyp].oc_skill` of `id`, with whether C negates it.
fn skill(w: &SimulationWorld, id: ItemId) -> Option<(Skill, bool)> {
    otyp(w, id).and_then(item_skill_id)
}

fn class(w: &SimulationWorld, id: ItemId) -> ItemClass {
    w.arena
        .items
        .get(id)
        .map_or(ItemClass::Illegal, |i| i.class)
}

/// C `is_ammo`.
pub(crate) fn is_ammo(w: &SimulationWorld, id: ItemId) -> bool {
    matches!(class(w, id), ItemClass::Weapon | ItemClass::Gem)
        && matches!(
            skill(w, id),
            Some((Skill::Bow | Skill::Sling | Skill::Crossbow, true))
        )
}

/// C `is_missile`.
fn is_missile(w: &SimulationWorld, id: ItemId) -> bool {
    matches!(class(w, id), ItemClass::Weapon | ItemClass::Tool)
        && matches!(
            skill(w, id),
            Some((Skill::Dart | Skill::Shuriken | Skill::Boomerang, true))
        )
}

/// C `is_weptool`.
fn is_weptool(w: &SimulationWorld, id: ItemId) -> bool {
    class(w, id) == ItemClass::Tool && skill(w, id).is_some()
}

/// The naming facts of `id`: name (a corpse by its species), count and,
/// for a weapon, a weapon-tool or armor, its enchantment.
pub(crate) fn obj_name(w: &SimulationWorld, id: ItemId) -> Named {
    let Some(item) = w.arena.items.get(id) else {
        return Named {
            name: String::new(),
            quan: 0,
            spe: None,
        };
    };
    let shows = matches!(item.class, ItemClass::Weapon | ItemClass::Armor) || is_weptool(w, id);
    let species = match &item.corpse_species {
        Some(CorpseSpecies::Vanilla(c)) => MonsterSpeciesId::from_c_name(c)
            .and_then(|m| w.ruleset.monster_by_id(m))
            .map(|m| m.name.clone()),
        Some(CorpseSpecies::Custom(n)) => w.ruleset.monster(n).map(|m| m.name.clone()),
        _ => None,
    };
    Named {
        name: species.map_or_else(|| item.name.clone(), |s| format!("{s} corpse")),
        quan: item.quantity,
        spe: shows.then_some(i32::from(item.enchantment)),
    }
}

/// `doname`'s weapon-slot phrase of `id` (objnam.c:1561-1645).
pub(crate) fn worn_phrase(w: &SimulationWorld, id: ItemId) -> WornPhrase {
    let mask = w.owornmask(id);
    let twoweap = w.worn().twoweap();
    if mask.intersects(WornMask::W_WEP) {
        let odd = match class(w, id) {
            ItemClass::Weapon => is_ammo(w, id) || is_missile(w, id),
            _ => !is_weptool(w, id),
        };
        let quan = w.arena.items.get(id).map_or(1, |i| i.quantity);
        if (quan != 1 || odd) && !twoweap {
            return WornPhrase::Wielded;
        }
        return WornPhrase::InHand {
            hands: w.bimanual(Some(id)),
            twoweap,
            tethered: otyp(w, id) == Some(K::AKLYS),
        };
    }
    if mask.intersects(WornMask::W_SWAPWEP) {
        return if twoweap {
            WornPhrase::LeftHand
        } else {
            WornPhrase::Alternate
        };
    }
    if mask.intersects(WornMask::W_QUIVER) {
        return WornPhrase::Quiver(quiver_type(w, id));
    }
    WornPhrase::None
}

/// `doname`'s quiver phrase (objnam.c:1621-1640): 1 "in quiver" for bow
/// ammunition, 2 "in quiver pouch" for other ammunition and small things,
/// 3 "at the ready".
fn quiver_type(w: &SimulationWorld, id: ItemId) -> u8 {
    match class(w, id) {
        ItemClass::Weapon if !is_ammo(w, id) => 3,
        ItemClass::Weapon if skill(w, id) != Some((Skill::Bow, true)) => 2,
        ItemClass::Weapon => 1,
        ItemClass::Ring | ItemClass::Amulet | ItemClass::Wand | ItemClass::Coin => 2,
        ItemClass::Gem => 2,
        _ => 3,
    }
}

/// `doname`'s armor or accessory phrase (objnam.c:1382-1500), by class
/// with a weapon-tool as a weapon: worn armor " (being doffed)" while it
/// comes off, " (being donned)" while it goes on (C tests `doffing`
/// first: `donning` holds for both), else " (being worn)"; an amulet or a
/// worn tool (a blindfold, towel or lenses) " (being worn)"; a ring or the
/// meat ring " (on left hand)". Not modelled: armor's " (embedded in your
/// skin)" (uskin, M7), Glib's "; slippery" (no text yet) and a lit
/// artifact's light (M7), and the hand of a form whose `body_part(HAND)`
/// differs (M7).
// C: objnam.c doname_base
pub(crate) fn slot_suffix(w: &SimulationWorld, id: ItemId) -> &'static str {
    let mask = w.owornmask(id);
    let class = match is_weptool(w, id) {
        true => ItemClass::Weapon,
        false => class(w, id),
    };
    // C: the meat ring jumps to the ring case (`goto ring`)
    let meat_ring = class == ItemClass::Food && otyp(w, id) == Some(K::MEAT_RING);
    let ring = class == ItemClass::Ring || meat_ring;
    let worn = Messages::being_worn(w.locale);
    match class {
        ItemClass::Amulet if mask.intersects(WornMask::W_AMUL) => worn,
        ItemClass::Armor if mask.intersects(WornMask::W_ARMOR) => match () {
            _ if w.doffing(id) => Messages::being_doffed(w.locale),
            _ if w.donning(id) => Messages::being_donned(w.locale),
            _ => worn,
        },
        ItemClass::Tool if mask.intersects(WornMask::W_TOOL | WornMask::W_SADDLE) => worn,
        _ if ring && mask.intersects(WornMask::W_RING) => {
            Messages::on_hand(mask.intersects(WornMask::W_RINGL), w.locale)
        }
        _ => "",
    }
}

/// The inventory letter of a carried `id`.
pub(crate) fn letter(w: &SimulationWorld, id: ItemId) -> char {
    let index = carried_ids(w).iter().position(|c| *c == id);
    index.map_or('#', inventory_letter)
}

/// C `xprname(obj, NULL, let, dot, 0, 0)`: "x - <doname>", with C's
/// period when `dot` (`prinv`'s line).
pub(crate) fn xprname(w: &SimulationWorld, id: ItemId, dot: bool) -> String {
    let named = obj_name(w, id);
    let (phrase, suffix) = (worn_phrase(w, id), slot_suffix(w, id));
    Messages::in_use_line(letter(w, id), named.obj(), phrase, suffix, dot, w.locale)
}

/// C `doname(obj)` of a carried `id`.
pub(crate) fn doname(w: &SimulationWorld, id: ItemId) -> String {
    let line = xprname(w, id, false);
    line.split_once(" - ")
        .map_or(line.clone(), |(_, d)| d.to_string())
}

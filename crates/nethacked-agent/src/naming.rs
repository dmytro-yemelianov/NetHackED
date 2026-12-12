//! C `objnam.c doname` of a carried object as the see-worn and `A` menus
//! show it, with its inventory letter: the names are
//! `nethacked_i18n::objnam`'s, of the engine's view of the object.

use nethacked_arena::ItemId;
use nethacked_data::{item_skill_id, ItemKindId as K, WornMask};
use nethacked_i18n::objnam::{self, ObjKind};
use nethacked_i18n::Messages;
use nethacked_sim::SimulationWorld;
use nethacked_types::{ItemClass, Locale, Skill};

use crate::command::inventory_letter;
use crate::filters::otyp;
use crate::getobj::carried_ids;

/// An object for the stack questions: its name and count.
pub(crate) struct Named {
    name: String,
    quan: u32,
}

/// What [`Named::obj`] lends.
pub(crate) struct NamedObj<'a> {
    pub(crate) name: &'a str,
    pub(crate) quan: u32,
}

impl Named {
    pub(crate) fn obj(&self) -> NamedObj<'_> {
        NamedObj {
            name: &self.name,
            quan: self.quan,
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

/// C `is_weptool`.
fn is_weptool(w: &SimulationWorld, id: ItemId) -> bool {
    class(w, id) == ItemClass::Tool && skill(w, id).is_some()
}

/// The name and count of `id` for the stack questions: what C's
/// `simpleonames` keeps of `xname` (no own name, user's type name or state),
/// a corpse with its species.
// not modelled: minimal_xname's other rules, card N3 (objnam.c:1038)
pub(crate) fn obj_name(w: &SimulationWorld, id: ItemId) -> Named {
    let mut view = w.obj_view(id).singular();
    (view.oname, view.typ.uname) = (None, None);
    (view.poisoned, view.diluted, view.bknown) = (false, false, false);
    let name = objnam::xname(&view, Locale::En);
    let corpse = view.typ.kind == ObjKind::Corpse;
    Named {
        name: match view.monster.filter(|_| corpse) {
            Some(m) => format!("{} {name}", m.name),
            None => name,
        },
        quan: w.arena.items.get(id).map_or(0, |i| i.quantity),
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
    Messages::in_use_line(letter(w, id), &w.obj_view(id), dot, w.locale)
}

/// C `doname(obj)` of a carried `id`.
pub(crate) fn doname(w: &SimulationWorld, id: ItemId) -> String {
    objnam::doname(&w.obj_view(id), w.locale)
}

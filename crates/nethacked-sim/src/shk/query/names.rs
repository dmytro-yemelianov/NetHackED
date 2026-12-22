//! A shopkeeper's name and what his shop sells (card H0): C shknam.c
//! `shkname`, `Shknam`, `shkname_is_pname`, `is_izchak`, `saleable`,
//! `veggy_item`; and whose an object is, C shk.c `shk_your` with
//! `shk_owns` and `mon_owns`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::mondata::vegetarian;
use nethacked_data::monster_tables::{ShopClass, ShopItem, SHTYPES};
use nethacked_data::{objclass_of, ItemKindId as K, Material, MonsterSpeciesId as M};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::{noit_mon_nam, y_monnam};
use nethacked_i18n::objnam::{self, ObjKind, ObjView};
use nethacked_types::ItemClass;

use crate::wizard::highc;
use crate::world::SimulationWorld;

/// C `letter(c)` (hacklib.c): '@' to 'Z' or 'a' to 'z'.
fn letter(c: char) -> bool {
    ('@'..='Z').contains(&c) || c.is_ascii_lowercase()
}

/// A shopkeeper's name without its first character when that is not a
/// letter (the '+', '-' or '=' that marks some names).
pub(crate) fn without_prefix(shknm: &str) -> &str {
    match shknm.chars().next() {
        Some(c) if !letter(c) => &shknm[c.len_utf8()..],
        _ => shknm,
    }
}

impl SimulationWorld {
    /// C `veggy_item(obj, otyp)`: `obj` (or, with none, the type `otyp`) is
    /// vegetarian food; a type that may go either way is.
    // C: shknam.c veggy_item
    pub fn veggy_item(&self, obj: Option<ItemId>, otyp: Option<K>) -> bool {
        let (otyp, oclass, corpsenm) = match obj {
            // actual object; will check tin content and corpse species
            Some(o) => (self.otyp(o), self.oclass(o), self.corpsenm(o)),
            // just a type; caller will have to handle tins and corpses
            None => (
                otyp,
                otyp.map(|k| objclass_of(k).class),
                self.species_index(M::LICHEN), // veggy standin
            ),
        };
        if oclass != Some(ItemClass::Food) {
            return false;
        }
        let Some(otyp) = otyp else {
            return false;
        };
        if self.oc_material(otyp) == Material::Veggy || otyp == K::EGG {
            return true;
        }
        if otyp == K::TIN && corpsenm.is_none() {
            // implies obj is non-null; 0 = empty, 1 = spinach
            return obj.is_some_and(|o| self.arena.items[o].enchantment == 1);
        }
        if otyp == K::TIN || otyp == K::CORPSE {
            let species = corpsenm.and_then(|m| self.ruleset.monsters.get(m));
            return species.is_some_and(vegetarian);
        }
        false
    }

    /// C `saleable(shkp, obj)`: `shkp`'s shop stocks `obj`'s type.
    // C: shknam.c saleable
    pub fn saleable(&self, shkp: ActorId, obj: ItemId) -> bool {
        let shoptype = self.eshk(shkp).map_or(0, |e| e.shoptype);
        let Some(shp) = SHTYPES.get((shoptype - i32::from(SHOPBASE)) as usize) else {
            return false;
        };
        if shp.class == ShopClass::Random {
            return true;
        }
        for (_, itype) in shp.goods {
            match *itype {
                // pseudo-class needs special handling
                ShopItem::Class(ShopClass::Vegetarian) => {
                    if self.veggy_item(Some(obj), None) {
                        return true;
                    }
                }
                ShopItem::Object(k) if self.otyp(obj) == Some(k) => return true,
                ShopItem::Class(ShopClass::Class(c)) if self.oclass(obj) == Some(c) => return true,
                _ => {}
            }
        }
        // not found
        false
    }

    /// C `shkname(mtmp)`: the shopkeeper's name without its mark, seen or not.
    // C: shknam.c shkname
    pub fn shkname(&self, mtmp: ActorId) -> String {
        let m = &self.arena.actors[mtmp];
        let eshk = m.mon.eshk.as_deref().filter(|_| m.mon.isshk);
        let Some(eshk) = eshk else {
            // impossible("shkname: \"%s\" is not a shopkeeper."), or panic:
            // a shopkeeper without ESHK; the name is noit_mon_nam's
            return noit_mon_nam(&self.monster_view(mtmp), self.locale);
        };
        if self.hallucination() && self.game_end().is_none() {
            // not modelled: another shopkeeper's name, rn2 of the shop
            // types and rn2 of their names (`shknam::names::shknms`): the
            // callers hold the world shared, and a draw changes it (M6)
        }
        // strip prefix if present
        without_prefix(&eshk.shknam).to_string()
    }

    /// C `Shknam(mtmp)`: [`Self::shkname`] for the beginning of a sentence.
    // C: shknam.c Shknam
    pub fn shknam_cap(&self, mtmp: ActorId) -> String {
        highc(&self.shkname(mtmp))
    }

    /// C `shkname_is_pname(mtmp)`: the name is marked a personal one ('-',
    /// '+' or '=').
    // C: shknam.c shkname_is_pname
    pub fn shkname_is_pname(&self, mtmp: ActorId) -> bool {
        let shknm = self.eshk(mtmp).map_or("", |e| e.shknam.as_str());
        matches!(shknm.chars().next(), Some('-' | '+' | '='))
    }

    /// C `is_izchak(shkp, override_hallucination)`: Izchak, in his town.
    // C: shknam.c is_izchak
    pub fn is_izchak(&self, shkp: ActorId, override_hallucination: bool) -> bool {
        if self.hallucination() && !override_hallucination {
            return false;
        }
        if !self.arena.actors[shkp].mon.isshk {
            return false;
        }
        // outside of town, Izchak becomes just an ordinary shopkeeper
        if !self.in_town(self.arena.actors[shkp].coord) {
            return false;
        }
        let shknm = self.eshk(shkp).map_or("", |e| e.shknam.as_str());
        // typed: C's own test of the name, shknam.c:923 strcmp(shknm, "Izchak")
        without_prefix(shknm) == "Izchak"
    }

    /// C `shk_owns(buf, obj)`: "Izchak's" (or "the" with no keeper) for an
    /// unpaid object, or one for sale on a shop's floor.
    // C: shk.c shk_owns
    pub fn shk_owns(&mut self, obj: ItemId) -> Option<String> {
        let at = self.get_obj_location(obj)?;
        let o = &self.arena.items[obj];
        let on_floor = matches!(o.location, ItemLocation::Floor(_));
        let for_sale = on_floor && !o.obj.no_charge;
        if !(self.is_unpaid(obj) || (for_sale && self.costly_spot(at))) {
            return None;
        }
        let shkp = self.shop_keeper(self.inside_shop(at));
        Some(shkp.map_or_else(|| "the".into(), |k| s_suffix(&self.shkname(k))))
    }

    /// C `mon_owns(buf, obj)`: "the goblin's" for what a monster carries.
    // C: shk.c mon_owns
    pub fn mon_owns(&self, obj: ItemId) -> Option<String> {
        match self.arena.items[obj].location {
            ItemLocation::CarriedBy(m) if m != self.player_id => {
                let view = self.monster_view(m);
                Some(s_suffix(&y_monnam(&view, self.locale)))
            }
            _ => None,
        }
    }

    /// `view` of `obj` with its owner for C `shk_your`: `shk_owns`, else
    /// `mon_owns`; neither is asked of a corpse that names its monster.
    pub(crate) fn with_owner(&mut self, mut view: ObjView, obj: ItemId) -> ObjView {
        let corpse = view.typ.kind == ObjKind::Corpse;
        let named = view.monster.as_ref().is_some_and(|m| m.pname || m.unique);
        if !(corpse && named) {
            view.owner = match self.shk_owns(obj) {
                Some(owner) => Some(owner),
                None => self.mon_owns(obj),
            };
        }
        view
    }

    /// `view` for C `yname` and `yobjnam`: with its owner, unless C skips
    /// `shk_your` for an artifact with a personal name that the hero carries
    /// and that is no quest artifact.
    pub(crate) fn owned_view(&mut self, view: ObjView, obj: ItemId) -> ObjView {
        let whose = self.whose(obj);
        if whose.carried && objnam::obj_is_pname(&view) && !whose.quest_artifact {
            return view;
        }
        self.with_owner(view, obj)
    }

    /// C `shk_your(buf, obj)`: "your ", "the ", "Izchak's ", "the goblin's ",
    /// or nothing before a corpse that has its owner's name.
    // C: shk.c shk_your
    pub fn shk_your(&mut self, obj: ItemId) -> String {
        let view = self.obj_view_unobserved(obj);
        let view = self.with_owner(view, obj);
        objnam::shk_your(&view, self.whose(obj))
    }

    /// C `Shk_Your(buf, obj)`: [`Self::shk_your`] for the beginning of a
    /// sentence.
    // C: shk.c Shk_Your
    pub fn shk_your_cap(&mut self, obj: ItemId) -> String {
        highc(&self.shk_your(obj))
    }
}

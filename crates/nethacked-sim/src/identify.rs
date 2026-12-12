//! Identification (C `invent.c` `identify` and its callees, `objnam.c`
//! `not_fully_identified`, `end.c` `really_done`'s disclosure).

mod by_use;
mod by_zap;

use nethacked_arena::ItemId;
use nethacked_data::{item_skill_id, ItemKindId as K, Material, Prop};
use nethacked_i18n::Messages;
use nethacked_types::ItemClass;

use crate::actions::equipment::resolve_item_def;
use crate::end::EndHow;
use crate::events::GameEvent;
use crate::weapon::is_weptool;
use crate::world::{say, SimulationWorld};

/// C `Is_container(o)` (obj.h:337).
fn is_container(otyp: K) -> bool {
    let bags = K::LARGE_BOX.obj_index()..=K::BAG_OF_TRICKS.obj_index();
    bags.contains(&otyp.obj_index())
}

/// C `Is_box(o)` (obj.h:338).
fn is_box(otyp: K) -> bool {
    matches!(otyp, K::LARGE_BOX | K::CHEST)
}

impl SimulationWorld {
    /// Sets the contents-known and lock-known flags where they apply.
    // C: invent.c set_cknown_lknown
    pub(crate) fn set_cknown_lknown(&mut self, id: ItemId) {
        let Some(otyp) = self.otyp(id) else {
            return;
        };
        let obj = &mut self.arena.items[id].obj;
        if is_container(otyp) || otyp == K::STATUE {
            obj.cknown = true;
            obj.lknown = true;
        } else if otyp == K::TIN {
            obj.cknown = true;
        }
    }

    /// Makes an object actually be identified; nothing is shown.
    // C: invent.c fully_identify_obj
    pub fn fully_identify_obj(&mut self, id: ItemId) {
        if let Some(otyp) = self.otyp(id) {
            self.makeknown(otyp);
        }
        // not modelled: discover_artifact, the artifacts the hero knows (M7)
        self.observe_object(id);
        let Some(item) = self.arena.items.get_mut(id) else {
            return;
        };
        item.obj.known = true;
        item.obj.bknown = true;
        item.obj.rknown = true;
        self.set_cknown_lknown(id);
        // not modelled: learn_egg_type, the egg types the hero knows (M7)
    }

    /// Identifies an object and gives immediate feedback.
    // C: invent.c identify
    pub fn identify(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        self.fully_identify_obj(id);
        let phrase = self.slot_phrase(id);
        say(events, &self.prinv(None, id, Some(phrase)));
    }

    /// Whether the hero has something left to learn of the object.
    // C: objnam.c not_fully_identified
    pub fn not_fully_identified(&self, id: ItemId) -> bool {
        let Some(item) = self.arena.items.get(id) else {
            return false;
        };
        // gold doesn't have any interesting attributes [yet?]
        if item.class == ItemClass::Coin {
            return false;
        }
        let (otyp, obj) = (self.otyp(id), &item.obj);
        let name_known = self.obj_idx(id).is_none_or(|i| self.oc_name_known_at(i));
        let bknown = obj.bknown || otyp == Some(K::SCR_MAIL);
        if !obj.known || !obj.dknown || !bknown || !name_known {
            return true;
        }
        let contents = otyp.is_some_and(|k| is_container(k) || k == K::STATUE);
        if (!obj.cknown && contents) || (!obj.lknown && otyp.is_some_and(is_box)) {
            return true;
        }
        // not modelled: undiscovered_artifact (M7)
        // `rknown' only matters if xname() will provide the info about it
        let skill = otyp.and_then(item_skill_id);
        let erodes = matches!(
            item.class,
            ItemClass::Armor | ItemClass::Weapon | ItemClass::Ball
        ) || is_weptool(item.class, skill);
        !obj.rknown && erodes && self.is_damageable(id)
    }

    /// C `is_damageable(otmp)` (objclass.h:209): subject to any damage.
    // C: objclass.h is_damageable
    pub(crate) fn is_damageable(&self, id: ItemId) -> bool {
        let Some(item) = self.arena.items.get(id) else {
            return false;
        };
        let def = resolve_item_def(item, &self.ruleset);
        let material = def.map_or(Material::NoMaterial, |d| self.def_material(d));
        let otyp = def.and_then(|d| d.id);
        // mkobj.c is_flammable
        let organic = material <= Material::Wood && material != Material::Liquid;
        let candle = matches!(otyp, Some(K::TALLOW_CANDLE | K::WAX_CANDLE));
        let fireproof =
            def.is_some_and(|d| d.oprop == Some(Prop::FireRes)) || otyp == Some(K::WAN_FIRE);
        let flammable = !candle && !fireproof && (organic || material == Material::Plastic);
        // mkobj.c is_rottable
        let rottable = organic || material == Material::DragonHide;
        // is_rustprone, is_corrodeable
        let rusts = matches!(material, Material::Iron | Material::Copper);
        let crackable = material == Material::Glass && item.class == ItemClass::Armor;
        flammable || rottable || rusts || crackable
    }

    /// The hero's objects that are not fully identified, in pack order.
    fn unidentified_pack(&self) -> Vec<ItemId> {
        let mut pack = self.arena.items_carried_by(self.player_id);
        pack.retain(|id| self.not_fully_identified(*id));
        pack
    }

    /// Counts the unidentified objects of the hero's pack.
    // C: invent.c count_unidentified
    pub fn count_unidentified(&self) -> usize {
        self.unidentified_pack().len()
    }

    /// Identifies up to `id_limit` objects of the pack; 0 means all. When the
    /// hero has more than that, C asks which: the limit is returned and
    /// nothing is identified yet. `learning_id`: the hero just read an unknown
    /// scroll of identify.
    // C: invent.c identify_pack
    pub fn identify_pack(
        &mut self,
        id_limit: usize,
        learning_id: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<usize> {
        let unid_cnt = self.count_unidentified();
        if unid_cnt == 0 {
            say(
                events,
                &Messages::already_identified(learning_id, self.locale),
            );
        } else if id_limit == 0 || id_limit >= unid_cnt {
            // identify everything
            // each object is tested in its turn: its type may be known by then
            for id in self.arena.items_carried_by(self.player_id) {
                if self.not_fully_identified(id) {
                    self.identify(id, events);
                }
            }
        } else {
            // not modelled: ggetobj("identify"), the traditional menu style (the engine has one style)
            // not modelled: menu_identify (D3)
            return Some(id_limit);
        }
        None
    }

    /// Called when the hero regains sight: what she picked up while blind is
    /// now seen. C's `xname` does it; its two side effects are here.
    // C: invent.c learn_unseen_invent
    pub fn learn_unseen_invent(&mut self) {
        if self.blind() {
            return; // sanity check
        }
        let cleric = self.role_named("Priest");
        let archeologist = self.role_id == Some(nethacked_data::RoleId::Archaeologist);
        for id in self.arena.items_carried_by(self.player_id) {
            let item = &self.arena.items[id];
            if item.obj.dknown
                && (item.obj.bknown || !cleric)
                && (item.class != ItemClass::Scroll || !archeologist)
            {
                continue; // already seen
            }
            // objnam.c:627-630, xname_flags
            self.observe_object(id);
            if cleric {
                self.arena.items[id].obj.bknown = true;
            }
            // not modelled: addinv_core2 (K1)
        }
    }

    /// The end of the game identifies the pack, for the disclosure and the
    /// dump; a hero who escaped or ascended then learns the artifacts and
    /// unique items listed for points, in containers too.
    // C: end.c really_done
    pub fn identify_at_end(&mut self, how: EndHow) {
        if how == EndHow::Panicked {
            return;
        }
        let pack = self.arena.items_carried_by(self.player_id);
        for &id in &pack {
            self.disclose(id);
            self.set_cknown_lknown(id);
            // not modelled: SchroedingersBox, the quantum cat (M7)
        }
        if matches!(how, EndHow::Escaped | EndHow::Ascended) {
            self.artifact_score(&pack);
            // not modelled: the valuables list's discoveries, end.c:1507 (M8)
        }
    }

    /// `discover_object(otyp, TRUE, TRUE, FALSE)` and the four knowledge bits,
    /// as `really_done` and `artifact_score` set them.
    // C: end.c really_done
    fn disclose(&mut self, id: ItemId) {
        if let Some(idx) = self.obj_idx(id) {
            self.discover_object_at(idx, true, true, false);
        }
        let obj = &mut self.arena.items[id].obj;
        obj.known = true;
        obj.bknown = true;
        obj.dknown = true;
        obj.rknown = true;
    }

    /// What `artifact_score` learns of the artifacts and unique items of
    /// `list` and its containers. Not modelled: their score and lines (M8).
    // C: end.c artifact_score
    fn artifact_score(&mut self, list: &[ItemId]) {
        for &id in list {
            let unique = matches!(
                self.otyp(id),
                Some(K::BELL_OF_OPENING | K::SPE_BOOK_OF_THE_DEAD | K::CANDELABRUM_OF_INVOCATION)
            );
            if unique || self.arena.items[id].artifact_id.is_some() {
                self.disclose(id);
            }
            let contents = self.arena.items_in_container(id);
            self.artifact_score(&contents);
        }
    }
}

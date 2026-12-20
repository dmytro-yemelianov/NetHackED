//! Objects that break on landing: C `breaktest`, `breakmsg`, `breakobj`,
//! `hero_breaks` and `obj_resists`.

use nethacked_arena::ItemId;
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId};
use nethacked_i18n::{BreakLine, Messages};
use nethacked_types::{Coord, ItemClass};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// Whether `obj` resists: the invocation items and Riders' corpses
    /// always, others with `ochance` percent (`achance` for artifacts).
    // C: zap.c obj_resists
    pub(crate) fn obj_resists(&mut self, obj: ItemId, ochance: u32, achance: u32) -> bool {
        let Some(item) = self.arena.items.get(obj) else {
            return true;
        };
        let otyp = self.weapon_obj(obj).and_then(|o| o.otyp);
        let rider = otyp == Some(K::CORPSE)
            && self.corpse_def(item).and_then(|d| d.id).is_some_and(|id| {
                matches!(
                    id,
                    MonsterSpeciesId::DEATH
                        | MonsterSpeciesId::PESTILENCE
                        | MonsterSpeciesId::FAMINE
                )
            });
        let artifact = item.artifact_id.is_some();
        if rider
            || matches!(
                otyp,
                Some(
                    K::AMULET_OF_YENDOR
                        | K::SPE_BOOK_OF_THE_DEAD
                        | K::CANDELABRUM_OF_INVOCATION
                        | K::BELL_OF_OPENING
                )
            )
        {
            return true;
        }
        let chance = self.rn2(100);
        chance < if artifact { achance } else { ochance }
    }

    /// Whether `obj`, having hit something hard, breaks.
    // C: dothrow.c breaktest
    pub(crate) fn breaktest(&mut self, obj: ItemId) -> bool {
        let Some(o) = self.weapon_obj(obj) else {
            return false;
        };
        let glass = o.material == Material::Glass;
        let nonbreakchance = if o.class == ItemClass::Armor && glass {
            90
        } else {
            1
        };
        if self.obj_resists(obj, nonbreakchance, 99) {
            return false;
        }
        if glass && o.artifact.is_none() && o.class != ItemClass::Gem {
            return true;
        }
        o.class == ItemClass::Potion
            || matches!(
                o.otyp,
                Some(
                    K::EXPENSIVE_CAMERA
                        | K::EGG
                        | K::CREAM_PIE
                        | K::MELON
                        | K::ACID_VENOM
                        | K::BLINDING_VENOM
                )
            )
    }

    /// The breaking message. Not modelled: crackable glass armor, which
    /// `erode_obj` cracks instead (M6).
    // C: dothrow.c breakmsg
    pub(crate) fn breakmsg(&mut self, obj: ItemId, in_view: bool, events: &mut Vec<GameEvent>) {
        let Some(o) = self.weapon_obj(obj) else {
            return;
        };
        // only the "shatters" lines name it, by Doname2 (dothrow.c:2637)
        let shatters = in_view
            && (o.class == ItemClass::Potion
                || !matches!(
                    o.otyp,
                    Some(K::EGG | K::MELON | K::CREAM_PIE | K::ACID_VENOM | K::BLINDING_VENOM)
                ));
        if shatters {
            self.observe_for_name(obj);
        }
        let name = self.obj_name(obj);
        let line = match (o.class, o.otyp) {
            (ItemClass::Potion, _) if !in_view => BreakLine::HearShatter,
            (ItemClass::Potion, _) => BreakLine::Shatter(name.obj(), false),
            (_, Some(K::EGG | K::MELON)) => BreakLine::Splat,
            (_, Some(K::CREAM_PIE)) if in_view => BreakLine::Mess,
            (_, Some(K::CREAM_PIE)) => return,
            (_, Some(K::ACID_VENOM | K::BLINDING_VENOM)) => BreakLine::Splash,
            _ if !in_view => BreakLine::HearShatter,
            _ => BreakLine::Shatter(name.obj(), true),
        };
        say(events, &Messages::breakmsg(line, self.locale));
    }

    /// Break `obj` at `at`. Not modelled: crackable glass armor (`erode_obj`,
    /// M6); potion vapours (`potionbreathe`, M7); the camera's
    /// demon (M7); a pyrolisk egg's explosion (M7); shop charges (M5c).
    // C: dothrow.c breakobj
    pub(crate) fn breakobj(
        &mut self,
        obj: ItemId,
        at: Coord,
        hero_caused: bool,
        _from_invent: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        self.check_shop_obj(obj, at, true, events);
        if let Some(shkp) = self.any_shopkeeper() {
            self.make_angry_shk(shkp, at, events);
        }
        let _ = self.stolen_value(obj, at, false, false, events);
        let Some(o) = self.weapon_obj(obj) else {
            return false;
        };
        if o.class == ItemClass::Potion && self.hero_coord().chebyshev_distance(at) <= 1 {
            let breathless = self
                .youmonst_data()
                .is_some_and(nethacked_data::mondata::breathless);
            if !breathless && o.otyp != Some(K::POT_WATER) {
                say(events, Messages::peculiar_odor(self.locale));
            }
        }
        if hero_caused {
            self.breaking_luck(obj, o.otyp);
        }
        self.arena.destroy_item(obj);
        true
    }

    /// `breakobj`'s mirror, and the hero's own egg: breaking it is bad luck.
    // C: dothrow.c breakobj
    fn breaking_luck(&mut self, obj: ItemId, otyp: Option<K>) {
        let Some(item) = self.arena.items.get(obj) else {
            return;
        };
        match otyp {
            Some(K::MIRROR) => self.change_luck(-2),
            Some(K::EGG) if item.enchantment != 0 && item.obj.corpsenm.is_some() => {
                let quan = item.quantity.min(5) as i32;
                self.change_luck(-quan);
            }
            _ => {}
        }
    }

    /// The hero's object hits something hard and may break.
    // C: dothrow.c hero_breaks
    pub(crate) fn hero_breaks(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.breaktest(obj) {
            return false;
        }
        let in_view = !self.blind();
        self.breakmsg(obj, in_view, events);
        self.breakobj(obj, at, true, true, events)
    }
}

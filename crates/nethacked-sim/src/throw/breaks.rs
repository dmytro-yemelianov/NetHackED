//! Objects that break on landing: C `breaktest`, `breakmsg`, `breakobj`,
//! `hero_breaks` and `obj_resists`.

use nethacked_arena::ItemId;
use nethacked_data::attack_tables::EXPL_FIERY;
use nethacked_data::{ItemKindId as K, Material, MonsterSpeciesId};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{BreakLine, Messages};
use nethacked_types::{Coord, ItemClass};

use crate::elements::{ErodeResult, ErodeType, EF_DESTROY, EF_VERBOSE};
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

    /// C `is_crackable(obj)`: glass armor, which cracks before it breaks.
    // C: objclass.h is_crackable
    fn is_crackable(&self, obj: ItemId) -> bool {
        let class = self.arena.items[obj].class;
        self.damageable(class, self.otyp(obj)).crackable
    }

    /// The breaking message; for glass armor `erode_obj` has its own.
    // C: dothrow.c breakmsg
    pub(crate) fn breakmsg(&mut self, obj: ItemId, in_view: bool, events: &mut Vec<GameEvent>) {
        let Some(o) = self.weapon_obj(obj) else {
            return;
        };
        if self.is_crackable(obj) {
            return; // breakobj() will call erode_obj() for message
        }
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

    /// Break `obj` at `at`: what breaking it does, the shop's charge for it,
    /// and the object is gone; a boulder or a statue its caller disposes of.
    /// Glass armor cracks one step instead: false while it is still there.
    // C: dothrow.c breakobj
    pub(crate) fn breakobj(
        &mut self,
        obj: ItemId,
        at: Coord,
        hero_caused: bool,
        from_invent: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(o) = self.weapon_obj(obj) else {
            return false;
        };
        if self.is_crackable(obj) {
            // if erodeproof, erode_obj() will say so
            let name = self.armor_simple_name(obj);
            let flags = EF_DESTROY | EF_VERBOSE;
            return self.erode_obj(obj, Some(name), ErodeType::Crack, flags, events)
                == ErodeResult::Destroyed;
        }
        let potion = o.class == ItemClass::Potion;
        if potion {
            self.potion_breaks(obj, at, events);
        } else if o.otyp == Some(K::EXPENSIVE_CAMERA) {
            self.release_camera_demon(obj, at, events);
        }
        if hero_caused {
            self.breaking_luck(obj, o.otyp);
        }
        let mndx = self.corpsenm(obj).and_then(|m| self.ruleset.monsters[m].id);
        let explosion =
            !potion && o.otyp == Some(K::EGG) && mndx == Some(MonsterSpeciesId::PYROLISK);
        let fracture = !potion && matches!(o.otyp, Some(K::BOULDER | K::STATUE));
        if hero_caused {
            self.broken_in_shop(obj, at, from_invent, events);
        }
        if !fracture {
            self.delobj(obj, events);
        }
        if explosion {
            let dam = self.d(3, 6) as i32;
            self.explode(at, -11, dam, 0, EXPL_FIERY, events);
        }
        true
    }

    /// `breakobj`'s potions: lit oil explodes, and the hero who is near
    /// breathes the others.
    // C: dothrow.c breakobj
    fn potion_breaks(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        self.arena.items[obj].obj.in_use = true; // in case it's fatal
        let otyp = self.otyp(obj);
        if otyp == Some(K::POT_OIL) && self.arena.items[obj].obj.lamplit {
            self.explode_oil(obj, at, events);
        } else if self.hero_coord().chebyshev_distance(at) <= 1 && self.takes_vapors() {
            // a wet towel protects both eyes and breathing
            if otyp != Some(K::POT_WATER) && !self.half_gas_damage() {
                if self.hero_breathless() {
                    self.eyes_smart(false, events);
                } else {
                    // [what about "familiar odor" when known?]
                    say(events, Messages::peculiar_odor(self.locale));
                }
            }
            self.potionbreathe(obj, events);
        }
        // monster breathing isn't handled... [yet?]
    }

    /// `breakobj`'s charge: what the hero broke of a shop's.
    // not modelled: `gh.hero_seq`, which the engine does not count: every
    // breakage is the first of her move (M8)
    // C: dothrow.c breakobj
    fn broken_in_shop(
        &mut self,
        obj: ItemId,
        at: Coord,
        from_invent: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let (unpaid, no_charge) = {
            let o = &self.arena.items[obj].obj;
            (o.unpaid, o.no_charge)
        };
        if from_invent || unpaid {
            if self.hero_rooms.ushops[0] != 0 || unpaid {
                self.check_shop_obj(obj, at, true, events);
            }
            return;
        }
        if no_charge || !self.costly_spot(at) {
            return;
        }
        let o_shop = self.in_rooms(at, SHOPBASE).first().copied().unwrap_or(0);
        let Some(shkp) = self.shop_keeper(o_shop) else {
            return;
        };
        let peaceful = self.arena.actors[shkp].is_peaceful;
        if let Some(e) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
            e.seq_peaceful = peaceful;
        }
        let here = self.hero_coord();
        if self.stolen_value(obj, at, peaceful, false, events) > 0
            && (o_shop != self.hero_rooms.ushops[0] || self.inside_shop(here) == 0)
        {
            self.make_angry_shk(shkp, at, events);
        }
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
        self.breaktest(obj) && self.breaks_known(obj, at, (true, true), events)
    }

    /// C `breaks(obj, x, y)`: an object that the hero did not send may break.
    // C: dothrow.c breaks
    pub(crate) fn breaks(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        self.breaktest(obj) && self.breaks_known(obj, at, (false, false), events)
    }

    /// `hero_breaks` and `breaks` of an object that is known to break.
    // C: dothrow.c hero_breaks, breaks
    pub(crate) fn breaks_known(
        &mut self,
        obj: ItemId,
        at: Coord,
        (by_hero, from_inv): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let in_view = !self.blind() && (from_inv || self.cansee(at));
        self.breakmsg(obj, in_view, events);
        self.breakobj(obj, at, by_hero, from_inv, events)
    }
}

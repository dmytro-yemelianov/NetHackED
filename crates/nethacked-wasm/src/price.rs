//! The handbook's price calculator (H1): which types of item a shop's price
//! fits. Every price is the engine's: `get_cost` and `set_cost`, asked in a
//! world of its own with one keeper and one object at a time.
//!
//! Assumed: a type the hero has not identified, no artifact, whole food, an
//! unused candle, an empty container, a keeper who has the money. Corpses, tins and eggs are left
//! out, and so is what no shop deals in (coins, iron balls, chains, venom).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{objclass, ItemKindId as K, Material, RoleId, WornMask};
use nethacked_sim::{Attr, SimulationWorld, ALL_WORN};
use nethacked_types::{Buc, ItemClass, MAXULEV};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

/// Weapons and armor are tried with an enchantment from 0 to this.
const MAX_ENCHANTMENT: i32 = 7;
/// What the form lets in; `priceLimits` gives it to the page. The price asked
/// of the calculator may be above `MAX_PRICE` when it is that of one of a stack
/// multiplied by the number.
const CHARISMA: (i32, i32) = (3, 25);
const MAX_PRICE: i64 = 1_000_000;
const MAX_QUANTITY: u32 = 10_000;
/// The keepers' numbers tried: a price depends on the number modulo 3 (an
/// unidentified gem) or 4 (the quarter that some take off).
const KEEPERS: u32 = 12;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Keeper {
    /// The price is what the keeper asks.
    Sells,
    /// The price is what the keeper offers.
    Buys,
}

fn one() -> u32 {
    1
}

fn not_hungry() -> String {
    "normal".to_owned()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    price: i64,
    keeper: Keeper,
    #[serde(default = "one")]
    quantity: u32,
    charisma: i32,
    level: u32,
    role: String,
    #[serde(default = "not_hungry")]
    hunger: String,
    #[serde(default)]
    angry: bool,
    #[serde(default)]
    dunce_cap: bool,
    #[serde(default)]
    shirt: bool,
}

/// Why a type has the price.
#[derive(Default, PartialEq, Serialize)]
struct Cause {
    #[serde(skip_serializing_if = "Option::is_none")]
    enchantment: Option<i32>,
    /// Whether the third that some objects' numbers add is in the price.
    #[serde(skip_serializing_if = "Option::is_none")]
    surcharge: Option<bool>,
    /// A glass gem at the price of a real one that it can pass for.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    priced_as_gem: bool,
    /// A potion of water that is blessed or cursed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    holy_or_unholy: bool,
    /// The keepers' numbers, of 0 to 11, that offer the price; absent when all do.
    #[serde(skip_serializing_if = "Option::is_none")]
    keepers: Option<Vec<u32>>,
}

#[derive(Serialize)]
struct Fit {
    item: &'static str,
    causes: Vec<Cause>,
}

#[derive(Serialize)]
struct Answer {
    max_enchantment: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
    matches: Vec<Fit>,
}

/// The world a price is asked in: the hero of the query and one keeper.
struct Shop {
    world: SimulationWorld,
    keeper: ActorId,
}

/// Makes the engine's hunger state the one named, with a nutrition of it.
fn feed(world: &mut SimulationWorld, hunger: &str) -> Result<(), String> {
    let state = |n: i32| nethacked_core::hunger_of_nutrition(n, 10);
    let found = (-1000..=5000).find(|&n| format!("{:?}", state(n)).eq_ignore_ascii_case(hunger));
    let n = found.ok_or_else(|| format!("unknown hunger '{hunger}'"))?;
    (world.player_nutrition, world.uhs) = (n, state(n));
    Ok(())
}

fn dress(world: &mut SimulationWorld, kind: K, mask: WornMask) {
    let id = world.mksobj(kind, false, false);
    world.setworn(Some(id), mask);
}

impl Shop {
    fn new(q: &Query) -> Result<Self, String> {
        let (low, high) = CHARISMA;
        if !(low..=high).contains(&q.charisma) {
            return Err(format!("charisma is from {low} to {high}"));
        }
        if !(1..=MAXULEV).contains(&q.level) {
            return Err(format!("the level is from 1 to {MAXULEV}"));
        }
        if q.quantity > MAX_QUANTITY {
            return Err(format!("the number is at most {MAX_QUANTITY}"));
        }
        let mut world = SimulationWorld::new_with_seed(0);
        // forget what the new game's hero knows of her kit and her race's things
        world.init_objects();
        // of the roles only a Tourist pays differently
        world.role_id = q
            .role
            .eq_ignore_ascii_case("TOURIST")
            .then_some(RoleId::Tourist);
        let hero = world.player_id;
        world.arena.actors[hero].level = q.level;
        let cha = Attr::Cha.index();
        world.progress.attr_base[cha] = q.charisma;
        (world.progress.abon[cha], world.progress.atemp[cha]) = (0, 0);
        feed(&mut world, &q.hunger)?;
        world.setworn(None, ALL_WORN);
        if q.dunce_cap {
            dress(&mut world, K::DUNCE_CAP, WornMask::W_ARMH);
        }
        if q.shirt {
            dress(&mut world, K::HAWAIIAN_SHIRT, WornMask::W_ARMU);
        }
        let mut shkp = world.arena.actors[hero].clone();
        shkp.is_peaceful = true;
        shkp.mon.eshk = Some(Box::default());
        let keeper = world.arena.actors.insert(shkp);
        if q.angry {
            world.rile_shk(keeper);
        }
        Ok(Shop { world, keeper })
    }

    /// `quantity` of `kind`, seen and uncursed; `None` if they make no stack.
    fn object(&mut self, kind: K, quantity: u32) -> Option<ItemId> {
        if quantity > 1 && !objclass(kind.obj_index()).merge {
            return None;
        }
        // as a shop's goods are made: a candle unused, a wand with charges
        let id = self.world.mksobj(kind, true, false);
        let item = &mut self.world.arena.items[id];
        (item.obj.dknown, item.buc, item.quantity) = (true, Buc::Uncursed, quantity);
        // a glob is priced by its weight, so it has no quantity
        (self.world.get_pricing_units(id) == i64::from(quantity)).then_some(id)
    }

    /// The causes for which the keeper asks `price` for `id`.
    fn asked(&mut self, id: ItemId, kind: K, price: i64) -> Vec<Cause> {
        let glass = self.world.arena.items[id].class == ItemClass::Gem
            && self
                .world
                .ruleset
                .item_by_id(kind)
                .is_some_and(|d| d.material() == Material::Glass);
        // which real gem a glass one passes for goes by the game's number
        let games = [0, u64::from(kind.obj_index().c_otyp()) - 1];
        let mut causes = Vec::new();
        for seed in games {
            self.world.seed = seed;
            // an object's number that adds the third, and one that does not
            let prices = [4, 1].map(|oid| {
                self.world.arena.items[id].obj.o_id = oid;
                self.world.get_pricing_units(id) * self.world.get_cost(id, self.keeper)
            });
            for (i, _) in prices.iter().enumerate().filter(|(_, &p)| p == price) {
                let cause = Cause {
                    surcharge: (prices[0] != prices[1]).then_some(i == 0),
                    priced_as_gem: glass,
                    ..Cause::default()
                };
                if !causes.contains(&cause) {
                    causes.push(cause);
                }
            }
        }
        causes
    }

    /// The cause for which some keeper offers `price` for `id`, if one does.
    fn offered(&mut self, id: ItemId, price: i64) -> Vec<Cause> {
        let keepers: Vec<u32> = (0..KEEPERS)
            .filter(|&m_id| {
                self.world.arena.actors[self.keeper].mon.m_id = m_id;
                self.world.set_cost(id, self.keeper) == price
            })
            .collect();
        if keepers.is_empty() {
            return Vec::new();
        }
        let keepers = (keepers.len() < KEEPERS as usize).then_some(keepers);
        vec![Cause {
            keepers,
            ..Cause::default()
        }]
    }

    fn causes(&mut self, kind: K, q: &Query) -> Vec<Cause> {
        let Some(id) = self.object(kind, q.quantity) else {
            return Vec::new();
        };
        let class = self.world.arena.items[id].class;
        let enchanted = matches!(class, ItemClass::Weapon | ItemClass::Armor);
        let blessings: &[Buc] = match kind {
            K::POT_WATER => &[Buc::Uncursed, Buc::Blessed],
            _ => &[Buc::Uncursed],
        };
        let mut causes = Vec::new();
        for &buc in blessings {
            for spe in 0..=if enchanted { MAX_ENCHANTMENT } else { 0 } {
                self.world.arena.items[id].buc = buc;
                if enchanted {
                    self.world.arena.items[id].enchantment = spe as i8;
                }
                let found = match q.keeper {
                    Keeper::Sells => self.asked(id, kind, q.price),
                    Keeper::Buys => self.offered(id, q.price),
                };
                causes.extend(found.into_iter().map(|c| Cause {
                    enchantment: enchanted.then_some(spe),
                    holy_or_unholy: buc != Buc::Uncursed,
                    ..c
                }));
            }
        }
        self.world.arena.items.remove(id);
        causes
    }
}

/// Whether a shop's price can be asked of the type.
fn dealt_in(kind: K) -> bool {
    let class = objclass(kind.obj_index()).class;
    let no_class = matches!(
        class,
        ItemClass::Coin | ItemClass::Ball | ItemClass::Chain | ItemClass::Venom
    );
    !no_class && !matches!(kind, K::CORPSE | K::TIN | K::EGG)
}

fn answer(query: &str) -> Result<String, String> {
    let q: Query = serde_json::from_str(query).map_err(|e| e.to_string())?;
    let mut shop = Shop::new(&q)?;
    // C shk.c sellobj: an angry keeper takes what is dropped and pays nothing
    let unpaid = q.angry && matches!(q.keeper, Keeper::Buys);
    let mut matches = Vec::new();
    // the artifacts' kinds share their base object's row
    let kinds = K::all().filter(|k| k.obj_index().kind() == Some(*k) && dealt_in(*k));
    for kind in kinds.filter(|_| !unpaid && q.price > 0 && q.quantity > 0) {
        let causes = shop.causes(kind, &q);
        if !causes.is_empty() {
            matches.push(Fit {
                item: kind.c_name(),
                causes,
            });
        }
    }
    let answer = Answer {
        max_enchantment: MAX_ENCHANTMENT,
        note: unpaid.then_some("angry"),
        matches,
    };
    serde_json::to_string(&answer).map_err(|e| e.to_string())
}

fn limits() -> String {
    let range = |min: i64, max: i64| serde_json::json!({ "min": min, "max": max });
    serde_json::json!({
        "price": range(1, MAX_PRICE),
        "quantity": range(1, MAX_QUANTITY.into()),
        "charisma": range(CHARISMA.0.into(), CHARISMA.1.into()),
        "level": range(1, MAXULEV.into()),
    })
    .to_string()
}

/// The least and the most of each number of the query, as JSON.
#[wasm_bindgen(js_name = priceLimits)]
pub fn price_limits() -> String {
    limits()
}

/// The types of item that a shop's price fits, as JSON; `query` is JSON too.
#[wasm_bindgen(js_name = priceCandidates)]
pub fn price_candidates(query: &str) -> Result<String, JsError> {
    answer(query).map_err(|e| JsError::new(&e))
}

#[cfg(test)]
#[path = "price_tests.rs"]
mod tests;

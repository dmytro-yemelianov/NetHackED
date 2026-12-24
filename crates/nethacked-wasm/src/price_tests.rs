//! The calculator against a real shop: a general store staged in the engine
//! quotes an object, and its type is among the answers to that price.

use nethacked_agent::AgentSession;
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{objclass, ItemKindId as K, ObjIdx, RoleId};
use nethacked_sim::{Attr, SimulationWorld};
use nethacked_types::Buc;
use serde_json::{json, Value};

use super::answer;

/// Twenty types and more, of every class a shop prices, with a stack of some.
const GOODS: [(K, u32); 24] = [
    (K::LONG_SWORD, 1),
    (K::DAGGER, 3),
    (K::ARROW, 7),
    (K::PLATE_MAIL, 1),
    (K::ELVEN_CLOAK, 1),
    (K::LEATHER_GLOVES, 1),
    (K::POT_HEALING, 2),
    (K::POT_WATER, 1),
    (K::SCR_IDENTIFY, 4),
    (K::SPE_MAGIC_MISSILE, 1),
    (K::WAN_STRIKING, 1),
    (K::RIN_REGENERATION, 1),
    (K::AMULET_OF_ESP, 1),
    (K::BAG_OF_HOLDING, 1),
    (K::PICK_AXE, 1),
    (K::TALLOW_CANDLE, 2),
    (K::OIL_LAMP, 1),
    (K::FOOD_RATION, 3),
    (K::DIAMOND, 1),
    (K::AMBER, 2),
    (K::WORTHLESS_WHITE_GLASS, 1),
    (K::WORTHLESS_VIOLET_GLASS, 5),
    (K::FLINT, 6),
    (K::LEASH, 1),
];

fn general_store(seed: u64) -> SimulationWorld {
    let mut s = AgentSession::new(seed).expect("a game");
    s.set_dev(true);
    s.stage(r#"{"room":{"shop":{"type":"general store"}}}"#)
        .expect("a shop");
    s.world().clone()
}

/// An empty object of the type on the hero's square, as she sees it in the shop.
fn lay(w: &mut SimulationWorld, kind: K, quantity: u32) -> ItemId {
    let id = w.mksobj(kind, true, false);
    let inside: Vec<ItemId> = w.arena.items_in_container(id).into_iter().collect();
    for held in inside {
        w.arena.items.remove(held);
    }
    let here = w.hero_coord();
    let item = &mut w.arena.items[id];
    if kind == K::POT_WATER {
        item.buc = Buc::Blessed; // plain water is worth nothing
    }
    (item.quantity, item.obj.dknown) = (quantity, true);
    w.arena.set_location(id, ItemLocation::Floor(here));
    id
}

fn number_after(line: &str, before: &str) -> Option<i64> {
    let rest = &line[line.find(before)? + before.len()..];
    rest.split_whitespace()
        .next()?
        .trim_end_matches(',')
        .parse()
        .ok()
}

/// What the shop asks: the price in the object's name.
fn asks(w: &SimulationWorld, obj: ItemId) -> i64 {
    let name = w.doname_with_price(obj);
    number_after(&name, "(for sale, ").unwrap_or_else(|| panic!("no price: {name}"))
}

/// What the keeper offers when the object is dropped.
fn offers(w: &mut SimulationWorld, obj: ItemId) -> i64 {
    w.sellobj_state(1); // SELL_DELIBERATE: he asks
    let here = w.hero_coord();
    w.sellobj(obj, here, &mut Vec::new());
    let name = w.doname_with_price(obj);
    let ask = w.pending_question().map(|q| q.text);
    let ask = ask.unwrap_or_else(|| panic!("no offer: {name}"));
    number_after(&ask, " offers ").unwrap_or_else(|| panic!("no offer: {ask}"))
}

fn types(query: &Value) -> Vec<String> {
    let text = answer(&query.to_string()).expect("an answer");
    let answer: Value = serde_json::from_str(&text).expect("json");
    let item = |m: &Value| m["item"].as_str().expect("an id").to_owned();
    answer["matches"]
        .as_array()
        .expect("a list")
        .iter()
        .map(item)
        .collect()
}

fn check(shop: &SimulationWorld, role: &str, angry: bool) {
    let level = shop.arena.actors[shop.player_id].level;
    for (kind, quantity) in GOODS {
        for keeper in ["sells", "buys"] {
            if keeper == "buys" && angry {
                continue;
            }
            let mut w = shop.clone();
            let obj = lay(&mut w, kind, quantity);
            let price = match keeper {
                "sells" => asks(&w, obj),
                _ => offers(&mut w, obj),
            };
            let query = json!({
                "price": price, "keeper": keeper, "quantity": quantity,
                "charisma": shop.acurr(Attr::Cha), "level": level, "role": role,
                "angry": angry,
            });
            let found = types(&query);
            let id = kind.c_name();
            assert!(
                found.iter().any(|t| t == id),
                "{id} {keeper} {price}: {found:?}"
            );
        }
    }
}

// C: shk.c get_cost, set_cost
#[test]
fn a_shops_quote_is_among_the_answers_both_ways() {
    for seed in [1, 2, 3] {
        check(&general_store(seed), "VALKYRIE", false);
    }
}

// C: shk.c get_cost
#[test]
fn an_angry_keepers_price_for_a_tourist_is_among_the_answers() {
    let mut w = general_store(4);
    w.role_id = Some(RoleId::Tourist);
    let keeper = w.fmon().into_iter().find(|&m| w.arena.actors[m].mon.isshk);
    w.rile_shk(keeper.expect("a keeper"));
    check(&w, "TOURIST", true);
}

// C: shk.c sellobj
#[test]
fn an_angry_keeper_buys_nothing_and_a_bad_query_says_why() {
    let query = json!({
        "price": 50, "keeper": "buys", "charisma": 10, "level": 1,
        "role": "MONK", "angry": true,
    });
    let text = answer(&query.to_string()).expect("an answer");
    assert!(text.contains(r#""note":"angry","matches":[]"#), "{text}");
    assert!(answer(r#"{"price":50}"#).is_err());
}

/// The page says the types are unidentified: the new game's hero must not
/// have taught the calculator's world any.
#[test]
fn the_calculators_hero_has_identified_nothing() {
    let query = json!({
        "price": 1, "keeper": "sells", "charisma": 10, "level": 1, "role": "VALKYRIE",
    });
    let query = serde_json::from_value(query).expect("a query");
    let shop = super::Shop::new(&query).expect("a shop");
    let known: Vec<_> = ObjIdx::all()
        .filter(|&i| shop.world.type_view(i).name_known != objclass(i).name_known)
        .collect();
    assert!(known.is_empty(), "{known:?}");
}

#[test]
fn the_forms_limits_are_the_ones_the_calculator_keeps() {
    let limits: Value = serde_json::from_str(&super::limits()).expect("json");
    assert_eq!(limits["charisma"], json!({ "min": 3, "max": 25 }));
    // C global.h MAXULEV
    assert_eq!(limits["level"], json!({ "min": 1, "max": 30 }));
    let ask = |key: &str, value: i64| {
        let mut q = json!({ "price": 40, "keeper": "sells", "quantity": 1,
                            "charisma": 11, "level": 1, "role": "VALKYRIE" });
        q[key] = json!(value);
        answer(&q.to_string())
    };
    for key in ["quantity", "charisma", "level"] {
        let max = limits[key]["max"].as_i64().expect("a number");
        assert!(ask(key, max).is_ok(), "{key} {max}");
        assert!(ask(key, max + 1).is_err(), "{key} {max} + 1");
    }
}

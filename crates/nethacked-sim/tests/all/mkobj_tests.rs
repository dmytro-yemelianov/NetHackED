//! Random objects and containers as C's `mkobj` and `mkbox_cnts` make them,
//! replayed from the kit's traces, and the probabilities and weights they
//! read (C `mkobj.c`, `o_init.c`).

#[path = "support/objects.rs"]
mod objects;
#[path = "support/made.rs"]
mod support_made;

use std::sync::Arc;

use nethacked_arena::ItemLocation;
use nethacked_data::{objclass, objclass_of, ItemKindId as K, ObjIdx, Ruleset, RulesetRef};
use nethacked_sim::oracle::{self, Trace};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{BranchId, ItemClass};

const DOOM: BranchId = BranchId::DungeonsOfDoom;

/// The trace's world with the gem probabilities of its level.
fn world(t: &Trace) -> SimulationWorld {
    let mut w = objects::world(t);
    w.setgemprobs(Some((DOOM, w.depth)));
    w
}

// C: mkobj.c mkobj
// C: o_init.c setgemprobs
#[test]
fn random_objects_are_cs() {
    for name in ["mkobj-random-01", "mkobj-random-02", "mkobj-random-03"] {
        let t = oracle::load(name);
        let mut w = world(&t);
        let made = objects::objects(&t);
        assert_eq!(made.len(), 300, "{name}");
        w.ident = objects::num(&made[0].line, "o_id") as u32;
        w.attach_tape(made.iter().flat_map(|o| o.draws.clone()).collect());
        for object in &made {
            // a wand of nothing, in a box or not: the trace's game drew its
            // own direction in init_objects (o_init.c:234) and its charges
            // tell it: rn1(5, 11) is NODIR's, rn1(5, 4) IMMEDIATE's
            // (mkobj.c:1123); the traces have spe 6 (-02, in a box) and 8
            let lines = std::iter::once(&object.line).chain(&object.contents);
            for line in lines.filter(|l| objects::kind(l) == K::WAN_NOTHING) {
                let nodir = objects::num(line, "spe") >= 11;
                w.set_wan_nothing_dir(if nodir { 1 } else { 2 });
            }
            let id = w.mkobj(None, false);
            objects::check_with_contents(&w, id, object);
        }
        assert_eq!(w.tape_left(), 0, "{name}");
    }
}

/// Makes the trace's objects of `kinds` one by one; returns how many.
fn containers(name: &str, kinds: &[K]) -> usize {
    let t = oracle::load(name);
    let mut w = world(&t);
    let mut made = 0;
    for object in objects::objects(&t) {
        let kind = objects::kind(&object.line);
        if !kinds.contains(&kind) {
            continue;
        }
        // the first number the object's draws use is its own
        w.ident = objects::num(&object.line, "o_id") as u32;
        w.attach_tape(object.draws.clone());
        let id = w.mksobj(kind, true, false);
        assert_eq!(w.tape_left(), 0, "C drew more for {}", object.line);
        objects::check_with_contents(&w, id, &object);
        made += 1;
    }
    made
}

const BOXES: [K; 6] = [
    K::LARGE_BOX,
    K::CHEST,
    K::ICE_BOX,
    K::SACK,
    K::OILSKIN_SACK,
    K::BAG_OF_HOLDING,
];

// C: mkobj.c mkbox_cnts
// C: mkobj.c add_to_container
#[test]
fn boxes_hold_what_c_puts_in_them() {
    assert_eq!(containers("mkbox-contents", &BOXES), 100);
    for name in ["mksobj-all-01", "mksobj-all-02", "mksobj-all-03"] {
        assert_eq!(containers(name, &BOXES), BOXES.len(), "{name}");
    }
}

// C: mkobj.c mkbox_cnts (the hero's first sack is empty)
#[test]
fn a_sack_of_the_first_move_is_empty() {
    assert_eq!(containers("mksobj-all-move1", &BOXES), BOXES.len());
}

fn gem_probs(w: &SimulationWorld) -> Vec<i16> {
    let (first, last) = (K::DILITHIUM_CRYSTAL.obj_index().0, K::JADE.obj_index().0);
    (first..=last).map(|i| w.oc_prob_at(ObjIdx(i))).collect()
}

// C: o_init.c setgemprobs
#[test]
fn gem_probabilities_follow_depth() {
    let mut w = SimulationWorld::new_with_seed(1);
    support_made::made(&mut w);
    for (level, barred) in [
        (None, 9),
        (Some((DOOM, 1)), 9),
        (Some((DOOM, 3)), 8),
        (Some((DOOM, 14)), 5),
        (Some((DOOM, 26)), 1),
        (Some((DOOM, 27)), 0),
        (Some((BranchId::Gehennom, 1)), 1), // ledger level 26 at least
        (Some((BranchId::GnomishMines, 1)), 0), // after Gehennom's levels
    ] {
        w.setgemprobs(level);
        let probs = gem_probs(&w);
        let zero = probs.iter().take_while(|&&p| p == 0).count();
        assert_eq!(zero, barred, "{level:?}");
        // (171 + j) / n over the n gems left: 171 in all, or a little more
        let sum: i32 = probs.iter().map(|&p| i32::from(p)).sum();
        let n = (probs.len() - barred) as i32;
        assert_eq!(sum, (0..n).map(|j| (171 + j) / n).sum::<i32>());
        let all = ObjIdx::all().filter(|&i| objclass(i).class == ItemClass::Gem);
        let total: i32 = all.map(|i| i32::from(w.oc_prob_at(i))).sum();
        assert_eq!(w.oclass_prob_total(ItemClass::Gem), total);
    }
}

// C: o_init.c oinit (every arrival: mklev.c, do.c goto_level)
#[test]
fn gem_probabilities_follow_the_level_on_a_return() {
    let mut w = SimulationWorld::new_with_seed(1);
    (w.depth, w.arena.actors[w.player_id].hp) = (2, 5000);
    w.setgemprobs(Some((DOOM, 2)));
    assert_eq!(gem_probs(&w)[8], 0);
    let down = w.level.stairs_down;
    support_made::stairs_at(&mut w, down, false);
    w.arena.actors[w.player_id].coord = down;
    w.step_player_action(ActionAst::Descend); // a new level: the third
    assert_eq!(w.depth, 3);
    assert_ne!(gem_probs(&w)[8], 0, "the ninth gem appears on level 3");
    w.arena.actors[w.player_id].coord = w.level.stairs_up;
    w.step_player_action(ActionAst::Ascend); // the level she left
    assert_eq!(w.depth, 2);
    assert_eq!(gem_probs(&w)[8], 0);
}

// C: mkobj.c weight
// C: mkobj.c container_weight
#[test]
fn weight_of_a_stack_and_a_full_box() {
    let mut w = SimulationWorld::new_with_seed(1);
    let weigh = |k: K| nethacked_data::get_item_archetype(k).weight; // static-ok: the expected values
    let arrows = w.mksobj(K::ARROW, false, false);
    w.arena.items[arrows].quantity = 12;
    w.container_weight(arrows);
    assert_eq!(w.weight(arrows), 12 * weigh(K::ARROW));
    let gold = w.mksobj(K::GOLD_PIECE, false, false);
    w.arena.items[gold].quantity = 260;
    w.container_weight(gold);
    assert_eq!(w.weight(gold), 3, "(260 + 50) / 100");
    let bag = w.mksobj(K::BAG_OF_HOLDING, false, false);
    w.add_to_container(bag, arrows);
    w.add_to_container(bag, gold);
    // 15 of its own, and half of what is in it, double or a quarter, up
    assert_eq!(w.weight(bag), 15 + 8);
    w.curse(bag);
    assert_eq!(w.weight(bag), 15 + 30);
    w.uncurse(bag);
    w.bless(bag);
    assert_eq!(w.weight(bag), 15 + 4);
    let chest = w.mksobj(K::CHEST, false, false);
    w.add_to_container(chest, bag);
    assert_eq!(w.weight(chest), 600 + 15 + 4);
    // the record keeps the chest's own weight; the arena adds the rest
    assert_eq!(w.arena.items[chest].weight, 600);
    assert_eq!(w.arena.calculate_total_weight(chest), w.weight(chest));
}

// C: mkobj.c add_to_container (merged)
#[test]
fn equal_objects_in_a_box_make_one_stack() {
    let mut w = SimulationWorld::new_with_seed(1);
    let chest = w.mksobj(K::CHEST, false, false);
    let first = w.mksobj(K::APPLE, false, false);
    let second = w.mksobj(K::APPLE, false, false);
    let cursed = w.mksobj(K::APPLE, false, false);
    w.curse(cursed);
    assert_eq!(w.add_to_container(chest, first), first);
    assert_eq!(w.add_to_container(chest, second), first);
    assert_eq!(w.add_to_container(chest, cursed), cursed);
    assert_eq!(w.arena.items[first].quantity, 2);
    assert!(!w.arena.items.contains_key(second));
    assert_eq!(objects::contents(&w, chest).len(), 2);
}

// C: objects.h (oc_prob of objects[]: an artifact is none of them)
// C: o_init.c init_oclass_probs
#[test]
fn a_new_game_has_cs_probabilities() {
    let w = SimulationWorld::new_with_seed(9);
    for (kind, prob) in [
        (K::LONG_SWORD, 50),
        (K::MACE, 40),
        (K::SKELETON_KEY, 80),
        (K::AMULET_OF_ESP, 120),
    ] {
        assert_eq!(w.oc_prob(kind), prob, "{kind:?}");
    }
    // a new game ran `init_objects`, which ran `setgemprobs(0)` (o_init.c:54):
    // with no level (lev 0) the first nine real gems have none and the rest
    // share 171, as the formula of o_init.c:75 says
    let (base, last) = (K::DILITHIUM_CRYSTAL.obj_index().0, K::JADE.obj_index().0);
    let first = base + 9;
    for idx in ObjIdx::all() {
        let want = match idx.0 {
            j if (base..first).contains(&j) => 0,
            j if (first..=last).contains(&j) => (171 + j - first) / (last + 1 - first),
            _ => objclass(idx).prob as u16,
        };
        assert_eq!(w.oc_prob_at(idx), want as i16, "{idx:?}");
    }
    for class in [ItemClass::Armor, ItemClass::Amulet, ItemClass::Tool] {
        assert_eq!(w.oclass_prob_total(class), 1000, "{class:?}");
    }
}

/// A new world under vanilla's rules changed by `edit`, as a pack changes
/// them.
fn under(edit: impl FnOnce(&mut Ruleset)) -> SimulationWorld {
    let mut rules = (*Ruleset::vanilla()).clone();
    edit(&mut rules);
    rules.reindex();
    let config = nethacked_data::CharacterConfig::default();
    let reference = RulesetRef::vanilla();
    SimulationWorld::new_with_character_and_ruleset(3, config, Arc::new(rules), reference)
}

/// The vanilla item `kind` under another name, as a pack's own.
fn own_item(rules: &Ruleset, kind: K, name: &str) -> nethacked_data::ItemDef {
    let def = rules.item_by_id(kind).expect("in vanilla").clone();
    nethacked_data::ItemDef {
        id: None,
        name: name.into(),
        ..def
    }
}

// C: mkobj.c:842 clear_dknown, the `oc_merge` term: an object that stacks
// looks like the others of its kind until the hero sees it.
#[test]
fn a_packs_own_food_is_unseen_and_its_armor_is_not() {
    let vanilla = Ruleset::vanilla();
    let pemmican = own_item(&vanilla, K::FOOD_RATION, "pemmican");
    let jerkin = own_item(&vanilla, K::LEATHER_ARMOR, "quilted jerkin");
    let (food, armor) = (pemmican.clone(), jerkin.clone());
    let mut w = under(|rules| rules.items.extend([pemmican, jerkin]));
    let dknown = |w: &SimulationWorld, id| w.arena.items[id].obj.dknown;
    let ration = w.mksobj(K::FOOD_RATION, false, false);
    assert!(!dknown(&w, ration), "as C's food");
    let food = w.mksobj_pack(&food, false, false);
    assert!(!dknown(&w, food));
    let armor = w.mksobj_pack(&armor, false, false);
    assert!(dknown(&w, armor));
}

#[test]
fn a_pack_removes_a_type_or_moves_it_to_another_class() {
    let mut w = under(|rules| {
        rules.items.retain(|d| d.id != Some(K::PICK_AXE));
        let whistle = |d: &&mut nethacked_data::ItemDef| d.id == Some(K::TIN_WHISTLE);
        let whistle = rules.items.iter_mut().find(whistle).expect("in vanilla");
        whistle.class = ItemClass::Food;
    });
    let whistle = K::TIN_WHISTLE.obj_index();
    let (pick, horn) = (
        objclass_of(K::PICK_AXE).prob,
        objclass_of(K::TIN_WHISTLE).prob,
    );
    assert!(pick > 0 && horn > 0);
    assert_eq!(w.oc_prob(K::PICK_AXE), 0);
    assert_eq!(w.objects.row(whistle).class, ItemClass::Food);
    let left = 1000 - i32::from(pick) - i32::from(horn);
    assert_eq!(w.oclass_prob_total(ItemClass::Tool), left);
    assert_eq!(w.oclass_prob_total(ItemClass::Food), 1000 + i32::from(horn));
    w.init_oclass_probs();
    assert_eq!(w.oclass_prob_total(ItemClass::Tool), left);
    for _ in 0..500 {
        let id = w.mkobj(Some(ItemClass::Tool), false);
        let name = &w.arena.items[id].name;
        assert!(name != "pick-axe" && name != "tin whistle", "{name}");
    }
}

// C: mkobj.c mkgold
// C: mkobj.c mkobj_at, mksobj_at
#[test]
fn gold_joins_the_gold_on_the_floor() {
    let mut w = SimulationWorld::new_with_seed(1);
    let at = w.level.stairs_down;
    let gold = w.mkgold(70, at);
    assert_eq!(w.mkgold(30, at), gold);
    let item = &w.arena.items[gold];
    assert_eq!((item.quantity, item.weight), (100, 1));
    assert_eq!(item.location, ItemLocation::Floor(at));
    let more = w.mkgold(0, at);
    assert_eq!(more, gold);
    assert!(w.arena.items[gold].quantity > 100);
    let apple = w.mksobj_at(K::APPLE, at, false, false);
    assert_eq!(w.arena.items[apple].location, ItemLocation::Floor(at));
    let book = w.mkobj_at(Some(ItemClass::Spellbook), at, false);
    assert_eq!(w.arena.items[book].class, ItemClass::Spellbook);
}

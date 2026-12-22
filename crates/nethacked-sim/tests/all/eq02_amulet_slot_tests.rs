//! EQ02-amulet-slot-API1: the worn-amulet slot for the amulet of life saving
//! (fixtures F-EQ02-01..12; F-EQ02-13 is in-crate in
//! the deleted owner runtime). C authority: NetHack 5.0 `do_wear.c`
//! (`accessory_or_armor_on`, `Amulet_on`'s `on_msg`; `armor_or_accessory_off`,
//! `Amulet_off`'s `off_msg`; `cursed`), `youprop.h:387`, `worn.c:120-125`.
//! M3 S3 put the amulet on C's route: any amulet is worn, in one move, with
//! C's lines; each amulet's own effect is S4.
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::{ac::ArmorSlot, ActionAst};
use nethacked_data::{CharacterConfig, ItemKindId, MonsterSpeciesId, RoleId};
use nethacked_sim::{Buc, Direction, GameEvent, SimulationWorld};
use nethacked_types::{ItemDefinition, PolymorphForm};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

// ---- helpers copied from equipment_occupation_tests.rs ----

fn world() -> SimulationWorld {
    let mut sim = one_hero::with(
        42,
        CharacterConfig {
            role: RoleId::Valkyrie,
            ..Default::default()
        },
    );
    let others: Vec<_> = sim
        .arena
        .actors
        .iter()
        .filter(|(id, _)| *id != sim.player_id)
        .map(|(id, _)| id)
        .collect();
    for id in others {
        sim.arena.actors.remove(id);
    }
    let items: Vec<_> = sim.arena.items.iter().map(|(id, _)| id).collect();
    for id in items {
        sim.arena.destroy_item(id);
    }
    sim.setworn(None, nethacked_sim::ALL_WORN);
    sim.scheduler.monster_speed = 0;
    sim.scheduler.monster_energy = 0;
    sim.rng = ChaCha8Rng::seed_from_u64(7);
    // a test of the slot, not of names: every type is known
    sim.discover_all();
    sim
}
fn add(sim: &mut SimulationWorld, kind: ItemKindId) -> ItemId {
    add_buc(sim, kind, Buc::Uncursed)
}
fn add_buc(sim: &mut SimulationWorld, kind: ItemKindId, buc: Buc) -> ItemId {
    sim.arena.spawn_item(
        sim.ruleset
            .create_item_record_by_id(kind, ItemLocation::CarriedBy(sim.player_id), buc)
            .unwrap(),
    )
}
fn index(sim: &SimulationWorld, id: ItemId) -> usize {
    sim.arena
        .items_carried_by(sim.player_id)
        .iter()
        .position(|item| *item == id)
        .unwrap()
}
fn complete(sim: &mut SimulationWorld) {
    while sim.dressing().is_some() {
        sim.step_player_action(ActionAst::Wait);
    }
}

// ---- helper copied from eq03_zap_halfphys_tests.rs ----

fn set_polymorphed(world: &mut SimulationWorld, form: (i32, i32), base: (i32, i32)) {
    world.hero.base_hp = base.0;
    world.hero.base_max_hp = base.1;
    world.hero.polymorph = Some(PolymorphForm {
        monster_id: usize::from(MonsterSpeciesId::GOBLIN.0),
        hp: form.0,
        max_hp: form.1,
        duration: 100,
    });
    let pid = world.player_id;
    let actor = world.arena.actors.get_mut(pid).unwrap();
    actor.hp = form.0 as u32;
    actor.max_hp = form.1 as u32;
}

// ---- helpers copied from runtime/tests/game_session.rs ----

// ---- EQ02 helpers ----

#[derive(Clone, Copy)]
enum Step {
    Wear(ItemId),
    Remove(ItemId),
    Drop(ItemId),
}

fn ast(w: &SimulationWorld, step: Step) -> ActionAst {
    match step {
        Step::Wear(id) => ActionAst::Wear(index(w, id)),
        Step::Remove(id) => ActionAst::Remove(index(w, id)),
        Step::Drop(id) => ActionAst::Drop(index(w, id)),
    }
}

/// C's line: `on_msg` (`prinv`, "a - an amulet of life saving (being
/// worn).") or `Amulet_off`'s `off_msg` ("You were wearing ...").
fn dressed(sim: &SimulationWorld, item: ItemId, putting_on: bool) -> Vec<GameEvent> {
    // a staged object is wholly known
    let item_ref = &sim.arena.items[item];
    let name = &item_ref.name;
    let buc = match item_ref.buc {
        _ if name == "Amulet of Yendor" => "the",
        Buc::Blessed => "a blessed",
        Buc::Uncursed => "an uncursed",
        Buc::Cursed => "a cursed",
    };
    let text = if putting_on {
        let letter = (b'a' + index(sim, item) as u8) as char;
        format!("{letter} - {buc} {name} (being worn).")
    } else {
        format!("You were wearing {buc} {name}.")
    };
    log(&text)
}

fn log(text: &str) -> Vec<GameEvent> {
    vec![GameEvent::LogMessage { text: text.into() }]
}

/// A record whose persisted identity is a custom definition named like the
/// vanilla kind; the shared resolver never maps it to a canonical id.
fn add_custom_life_saving(sim: &mut SimulationWorld) -> ItemId {
    let mut record = sim
        .ruleset
        .create_item_record_by_id(
            ItemKindId::AMULET_OF_LIFE_SAVING,
            ItemLocation::CarriedBy(sim.player_id),
            Buc::Uncursed,
        )
        .unwrap();
    record.definition = Some(ItemDefinition::Custom("amulet of life saving".into()));
    sim.arena.spawn_item(record)
}

/// Wait baseline: success is exactly C's line followed by the events of a
/// Wait from a cloned pre-state, with scheduler, RNG and nutrition equal to
/// that baseline (one action, zero RNG).
fn assert_one_move(sim: &mut SimulationWorld, step: Step, item: ItemId, putting_on: bool) {
    let action = ast(sim, step);
    let mut baseline = sim.clone();
    let waited = baseline.step_player_action(ActionAst::Wait);
    let events = sim.step_player_action(action);
    let mut expected = dressed(sim, item, putting_on);
    expected.extend(waited);
    assert_eq!(events, expected);
    assert_eq!(sim.scheduler, baseline.scheduler);
    assert_eq!(sim.rng, baseline.rng);
    assert_eq!(sim.player_nutrition, baseline.player_nutrition);
    assert!(sim.dressing().is_none());
}

/// Refusal: exactly one message; no time, no RNG and no equipment change.
fn assert_refused(sim: &mut SimulationWorld, step: Step, text: &str) {
    let action = ast(sim, step);
    let before = sim.clone();
    let events = sim.step_player_action(action);
    assert_eq!(events, log(text));
    assert_eq!(sim.scheduler, before.scheduler);
    assert_eq!(sim.rng, before.rng);
    assert_eq!(sim.player_nutrition, before.player_nutrition);
    assert_eq!(sim.worn(), before.worn());
    assert_eq!(sim.uwep(), before.uwep());
    assert_eq!(sim.uquiver(), before.uquiver());
}

fn wear_amulet(sim: &mut SimulationWorld, id: ItemId) {
    assert_one_move(sim, Step::Wear(id), id, true);
}

// ---- F-EQ02-01..08, 10, 11 (legacy route) ----

#[test]
fn eq02_f01_wear_life_saving_sets_lifesaved_in_one_move() {
    let mut sim = world();
    let id = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    assert!(!sim.lifesaved());
    wear_amulet(&mut sim, id);
    assert_eq!(sim.uamul(), Some(id));
    assert!(sim.lifesaved());
    assert!(sim.dressing().is_none());
    assert!(sim.worn().armor().next().is_none());
    assert_eq!(sim.compute_hero_ac(), 10);
}

#[test]
fn eq02_f02_remove_clears_lifesaved_in_one_move() {
    let mut sim = world();
    let id = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    wear_amulet(&mut sim, id);
    assert_one_move(&mut sim, Step::Remove(id), id, false);
    assert_eq!(sim.uamul(), None);
    assert!(!sim.lifesaved());
    assert_eq!(
        sim.arena.items.get(id).unwrap().location,
        ItemLocation::CarriedBy(sim.player_id)
    );
}

#[test]
fn eq02_f03_carried_but_unworn_never_sets_lifesaved_for_any_buc() {
    for buc in [Buc::Blessed, Buc::Uncursed, Buc::Cursed] {
        let mut sim = world();
        let id = add_buc(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING, buc);
        assert_eq!(sim.uamul(), None);
        assert!(!sim.lifesaved());
        sim.step_player_action(ActionAst::Wait);
        assert!(!sim.lifesaved());
        // BUC-independent once worn.
        wear_amulet(&mut sim, id);
        assert!(sim.lifesaved());
    }
}

#[test]
fn eq02_f04_cursed_amulet_wears_but_cannot_be_removed() {
    let mut sim = world();
    let id = add_buc(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING, Buc::Cursed);
    wear_amulet(&mut sim, id);
    assert!(sim.lifesaved());
    assert_refused(&mut sim, Step::Remove(id), "You can't.  It is cursed.");
    assert_eq!(sim.uamul(), Some(id));
    assert!(sim.lifesaved());
}

#[test]
fn eq02_f05_slot_refusals_spend_no_time() {
    // (a) re-wear and (b) a second amulet of life saving.
    let mut sim = world();
    let worn = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    let spare = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    wear_amulet(&mut sim, worn);
    assert_refused(&mut sim, Step::Wear(worn), "You are already wearing that!");
    assert_refused(
        &mut sim,
        Step::Wear(spare),
        "You are already wearing an amulet.",
    );
    assert_refused(&mut sim, Step::Remove(spare), "You are not wearing that.");
    assert_eq!(sim.uamul(), Some(worn));

    // (c) an unworn amulet while a suit is worn: the C-reachable state.
    let mut sim = world();
    let suit = add(&mut sim, ItemKindId::LEATHER_ARMOR);
    let amulet = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    sim.step_player_action(ActionAst::Wear(index(&sim, suit)));
    complete(&mut sim);
    assert_eq!(sim.worn_in(ArmorSlot::Suit), Some(suit));
    assert_refused(&mut sim, Step::Remove(amulet), "You are not wearing that.");
    assert_eq!(sim.worn_in(ArmorSlot::Suit), Some(suit));

    // Nothing worn at all: `R` is C doremring, do_wear.c:1880.
    let mut sim = world();
    let amulet = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    assert_refused(
        &mut sim,
        Step::Remove(amulet),
        "Not wearing any accessories or armor.",
    );
}

#[test]
fn eq02_f06_other_kinds_are_worn_and_identity_is_canonical() {
    // (a) ESP, (b) the real Amulet of Yendor: worn, no life saving (C
    // Amulet_on; strangulation's throat is S4's accessory_tests).
    for kind in [ItemKindId::AMULET_OF_ESP, ItemKindId::AMULET_OF_YENDOR] {
        let mut sim = world();
        let id = add(&mut sim, kind);
        let events = sim.step_player_action(ast(&sim, Step::Wear(id)));
        assert_eq!(events[0], dressed(&sim, id, true)[0]);
        assert_eq!(sim.uamul(), Some(id));
        assert!(!sim.lifesaved());
    }

    // (d) a custom definition named like the vanilla kind: worn, but no
    // canonical identity, so no life saving.
    let mut sim = world();
    let custom = add_custom_life_saving(&mut sim);
    sim.step_player_action(ast(&sim, Step::Wear(custom)));
    assert_eq!(sim.uamul(), Some(custom));
    assert!(!sim.lifesaved());

    // (e) occupancy is not identity.
    let mut sim = world();
    let esp = add(&mut sim, ItemKindId::AMULET_OF_ESP);
    sim.setworn(Some(esp), nethacked_sim::WornMask::W_AMUL);
    assert!(!sim.lifesaved());
    assert_eq!(sim.uamul(), Some(esp));

    // (f) a worn amulet that left the inventory.
    let mut sim = world();
    let id = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    wear_amulet(&mut sim, id);
    let here = sim.hero_coord();
    // A raw relocation skips C's freeinv/setnotworn; the turn's reconcile
    // takes the amulet off and with it the W_AMUL bit.
    sim.arena.items.get_mut(id).unwrap().location = ItemLocation::Floor(here);
    sim.step_player_action(ActionAst::Wait);
    assert_eq!(sim.uamul(), None);
    assert!(!sim.lifesaved());
}

#[test]
fn eq02_f07_wear_clears_weapon_and_quiver() {
    let mut sim = world();
    let id = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    // C's `Q` of the wielded item unwields it (wield.c:608), so both
    // slots are staged directly.
    sim.set_uwep(Some(id));
    sim.set_uquiver(Some(id));
    assert_eq!(sim.uwep(), Some(id));
    assert_eq!(sim.uquiver(), Some(id));
    wear_amulet(&mut sim, id);
    assert_eq!(sim.uwep(), None);
    assert_eq!(sim.uquiver(), None);
    assert_eq!(sim.uamul(), Some(id));
}

// Template: equipment_occupation_tests.rs public_inventory_routes_cannot_remove_a_worn_or_cursed_suit.
#[test]
fn eq02_f07_public_inventory_routes_cannot_remove_a_worn_amulet() {
    for cursed in [false, true] {
        for route in 0..4 {
            let mut sim = world();
            let amulet = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
            let sack = add(&mut sim, ItemKindId::SACK);
            wear_amulet(&mut sim, amulet);
            if cursed {
                sim.arena.items.get_mut(amulet).unwrap().buc = Buc::Cursed;
            }
            if route == 3 {
                sim.set_uquiver(Some(amulet));
            } // defensive bound: injected stale selection
            let (action, text) = match route {
                0 => (
                    ActionAst::Drop(index(&sim, amulet)),
                    "You cannot drop something you are wearing.",
                ),
                1 => (
                    ActionAst::PutInContainer {
                        item_index: index(&sim, amulet),
                        container_index: index(&sim, sack),
                    },
                    "You cannot stash something you are wearing.",
                ),
                2 => (ActionAst::Quiver(amulet), "You cannot ready that!"),
                _ => (
                    ActionAst::Fire(Direction::East),
                    "You cannot throw something you are wearing.",
                ),
            };
            let turn = sim.scheduler.turn;
            let nutrition = sim.player_nutrition;
            let energy = sim.scheduler.hero_energy;
            let rng = sim.rng.clone();
            let events = sim.step_player_action(action);
            let cost = u64::from(route == 1); // menu_loot n=1 (pre-existing sim time)
            assert_eq!(events[0], log(text)[0]);
            if cost == 0 {
                assert_eq!(events, log(text));
            }
            assert_eq!(sim.scheduler.turn - turn, cost);
            assert_eq!(nutrition - sim.player_nutrition, cost as i32);
            assert_eq!(sim.scheduler.hero_energy, energy);
            // The refusal draws nothing; menu_loot's turn makes the turn's draws.
            if cost == 0 {
                assert_eq!(sim.rng, rng);
            }
            assert_eq!(sim.uamul(), Some(amulet));
            assert!(sim.lifesaved());
            assert_eq!(
                sim.arena.items.get(amulet).unwrap().location,
                ItemLocation::CarriedBy(sim.player_id)
            );
            assert!(!events.iter().any(|e| matches!(
                e,
                GameEvent::ItemDropped { .. }
                    | GameEvent::AttackLanded { .. }
                    | GameEvent::DressingStarted { .. }
            )));
        }
    }
}

#[test]
fn eq02_f07_suit_and_cloak_are_independent_of_the_amulet() {
    let mut sim = world();
    let suit = add(&mut sim, ItemKindId::LEATHER_ARMOR);
    let amulet = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    sim.step_player_action(ActionAst::Wear(index(&sim, suit)));
    complete(&mut sim);
    let cloak = add(&mut sim, ItemKindId::CLOAK_OF_MAGIC_RESISTANCE);
    sim.setworn(
        Some(cloak),
        nethacked_sim::worn::armor_mask(ArmorSlot::Cloak),
    );
    let armor: Vec<_> = sim.worn().armor().collect();
    let ac = sim.compute_hero_ac();
    // A worn cloak blocks the suit, never the amulet.
    wear_amulet(&mut sim, amulet);
    assert_eq!(sim.worn().armor().collect::<Vec<_>>(), armor);
    assert_eq!(sim.compute_hero_ac(), ac);
    assert_refused(
        &mut sim,
        Step::Remove(suit),
        "You can't take that off without taking off your cloak first.",
    );
    assert_refused(
        &mut sim,
        Step::Drop(suit),
        "You cannot drop something you are wearing.",
    );
    assert_one_move(&mut sim, Step::Remove(amulet), amulet, false);
    assert_eq!(sim.worn().armor().collect::<Vec<_>>(), armor);
    assert_eq!(sim.worn_in(ArmorSlot::Suit), Some(suit));
    assert_eq!(sim.compute_hero_ac(), ac);
}

#[test]
fn eq02_f10_polymorphed_hero_puts_on_keeps_and_removes() {
    // A goblin has a neck: C accessory_or_armor_on refuses no form an amulet.
    let mut sim = world();
    let id = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    set_polymorphed(&mut sim, (10, 10), (16, 16));
    wear_amulet(&mut sim, id);
    assert_eq!(sim.uamul(), Some(id));

    let mut sim = world();
    let id = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    wear_amulet(&mut sim, id);
    set_polymorphed(&mut sim, (10, 10), (16, 16));
    assert!(sim.lifesaved());
    sim.step_player_action(ActionAst::Wait);
    assert_eq!(sim.uamul(), Some(id));
    assert!(sim.lifesaved());
    assert_one_move(&mut sim, Step::Remove(id), id, false);
    assert_eq!(sim.uamul(), None);
    assert!(!sim.lifesaved());
}

#[test]
fn eq02_f11_destroyed_amulet_clears_at_once_and_reconciles() {
    let mut sim = world();
    let id = add(&mut sim, ItemKindId::AMULET_OF_LIFE_SAVING);
    wear_amulet(&mut sim, id);
    // A raw destroy skips C's setnotworn (useup -> freeinv); the turn's
    // reconcile clears the slot and the W_AMUL bit.
    sim.arena.destroy_item(id);
    sim.step_player_action(ActionAst::Wait);
    assert_eq!(sim.uamul(), None);
    assert!(!sim.lifesaved());
}

// ---- F-EQ02-09 (facade route parity) ----

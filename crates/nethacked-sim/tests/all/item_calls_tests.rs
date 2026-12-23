//! The C calls the item ports make (card Q1): the stairs' passage and the
//! arrival, the look after a move, the label an Archeologist reads, what a
//! container refuses, and the cockatrice a blind hero feels in a pile.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/stacks.rs"]
mod stacks;
#[path = "support/made.rs"]
mod support_made;

use nethacked_arena::CorpseSpecies;
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::{CharacterConfig, ItemKindId as K, MonsterSpeciesId as M, Prop, RoleId};
use nethacked_sim::{ActionAst, SimulationWorld, WornMask};
use nethacked_types::{Buc, Coord, Direction, Locale, Tile};
use stacks::{act, carry, floor, hero, index, HERE};

const EAST: Coord = Coord::new_unchecked(11, 5);

/// `role` with an empty pack at `HERE` of a lit floor.
fn hero_as(role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    w.arena.items.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.arena.actors[pid].coord = HERE;
    w.lastinvnr = 51; // C u.clear_inventory
    w
}

fn blind(w: &mut SimulationWorld) {
    w.hero_props.get_mut(Prop::Blinded).extrinsic = WornMask::W_TOOL.bits();
}

// C: do.c goto_level (do.c:1780-1795)
#[test]
fn a_burdened_hero_falls_down_the_stairs() {
    let mut w = hero();
    w.rng = rand::SeedableRng::seed_from_u64(10);
    support_made::stairs_at(&mut w, HERE, false);
    let rocks = carry(&mut w, K::ROCK, 1);
    let cap = w.hero_weight_capacity();
    w.arena.items[rocks].quantity = cap / 10 + 1;
    let wt = w.weight(rocks);
    w.arena.items[rocks].weight = wt;
    assert!(w.hero_carried_weight() > cap && w.hero_carried_weight() * 2 < cap * 3);
    let pid = w.player_id;
    w.arena.actors[pid].hp = 50;
    let log = act(&mut w, ActionAst::Descend);
    assert_eq!(log[0], "You fall down the stairs.", "{log:?}");
    let lost = 50 - w.arena.actors[pid].hp;
    assert!((1..=3).contains(&lost), "rnd(3): {lost}");
    assert_eq!(w.depth, 2);
}

// C: do.c goto_level (do.c:1960-1964); exper.c more_experienced
#[test]
fn a_tourist_learns_from_a_new_level_only() {
    let mut w = hero_as(RoleId::Tourist);
    support_made::stairs_at(&mut w, HERE, false);
    let exp = w.progress.exp;
    act(&mut w, ActionAst::Descend);
    assert_eq!(w.depth, 2);
    assert_eq!(w.progress.exp, exp + 2, "level_difficulty() of depth 2");
    act(&mut w, ActionAst::Ascend);
    assert_eq!(w.depth, 1);
    assert_eq!(
        w.progress.exp,
        exp + 2,
        "a level seen before teaches nothing"
    );
}

// C: hack.c spoteffects; pickup.c pickup, check_here; engrave.c read_engr_at
#[test]
fn a_step_reads_what_is_written_there() {
    let mut w = hero();
    let dust = Engraving::new("ad aerarium", EngravingMedium::Dust(0));
    w.level.engravings.insert(EAST, dust);
    let log = act(&mut w, ActionAst::Move(Direction::East));
    let read = [
        "Something is written here in the dust.",
        "You read: \"ad aerarium\".",
    ];
    assert_eq!(log, read);
    // Blind, she feels what is burned into the floor, and not the dust.
    let mut w = hero();
    blind(&mut w);
    w.level.engravings.insert(
        EAST,
        Engraving::new("ad aerarium", EngravingMedium::Dust(0)),
    );
    assert!(act(&mut w, ActionAst::Move(Direction::East)).is_empty());
    let mut w = hero();
    blind(&mut w);
    let burned = Engraving::new("Elbereth", EngravingMedium::Burned);
    w.level.engravings.insert(EAST, burned);
    let log = act(&mut w, ActionAst::Move(Direction::East));
    let felt = [
        "Some text has been burned into the floor here.",
        "You feel the words: \"Elbereth\".",
    ];
    assert_eq!(log, felt);
}

// C: hack.c spoteffects; pickup.c pickup, check_here; invent.c look_here
#[test]
fn a_step_onto_an_object_looks_at_it() {
    let mut w = hero();
    floor(&mut w, K::DAGGER, 1, EAST);
    assert_eq!(
        act(&mut w, ActionAst::Move(Direction::East)),
        ["You see here a dagger."]
    );
}

// C: invent.c addinv_core2 (invent.c:1036-1046)
#[test]
fn an_archeologist_deciphers_the_label_of_a_scroll() {
    let mut w = hero_as(RoleId::Archaeologist);
    floor(&mut w, K::SCR_ENCHANT_ARMOR, 1, HERE);
    let log = act(&mut w, ActionAst::PickUp);
    let label = "You decipher the label on your scroll labeled ";
    assert!(log[0].starts_with(label), "{log:?}");
    assert_eq!(log[1], "a - a scroll of enchant armor.");
    // Blind, she reads no label.
    let mut w = hero_as(RoleId::Archaeologist);
    blind(&mut w);
    floor(&mut w, K::SCR_ENCHANT_ARMOR, 1, HERE);
    let log = act(&mut w, ActionAst::PickUp);
    assert!(
        !log.iter().any(|l| l.starts_with("You decipher")),
        "{log:?}"
    );
}

// C: pickup.c in_container (pickup.c:2569-2621)
#[test]
fn a_container_refuses_what_c_refuses() {
    let mut w = hero();
    let sack = carry(&mut w, K::SACK, 1);
    let put = |w: &mut SimulationWorld, obj| {
        let (item_index, container_index) = (index(w, obj), index(w, sack));
        let line = act(
            w,
            ActionAst::PutInContainer {
                item_index,
                container_index,
            },
        );
        assert_eq!(
            w.arena.items[obj].location,
            nethacked_arena::ItemLocation::CarriedBy(w.player_id)
        );
        line
    };
    let topology = ["That would be an interesting topological exercise."];
    assert_eq!(put(&mut w, sack), topology);
    let stone = carry(&mut w, K::LOADSTONE, 1);
    w.arena.items[stone].buc = Buc::Cursed;
    assert_eq!(put(&mut w, stone), ["The stone won't leave your person."]);
    assert!(w.arena.items[stone].obj.bknown, "C set_bknown");
    let bell = carry(&mut w, K::BELL_OF_OPENING, 1);
    assert_eq!(
        put(&mut w, bell),
        ["The silver bell cannot be confined in such trappings."]
    );
    let ice_box = carry(&mut w, K::ICE_BOX, 1);
    // Its weight burdens her at the end of the turn.
    let log = put(&mut w, ice_box);
    assert_eq!(log[0], "You cannot fit the ice box into the bag.");
}

// C: pickup.c query_objlist (pickup.c:1111-1116); invent.c look_here
#[test]
fn a_blind_hero_feels_a_cockatrice_in_the_pile_before_she_picks() {
    let mut w = hero();
    blind(&mut w);
    let corpse = floor(&mut w, K::CORPSE, 1, HERE);
    let species = CorpseSpecies::Vanilla(M::COCKATRICE.c_name().into());
    w.arena.items[corpse].corpse_species = Some(species);
    floor(&mut w, K::DAGGER, 1, HERE);
    let log = act(
        &mut w,
        ActionAst::PickUpSome {
            picks: vec![(1, 1)],
        },
    );
    assert!(log.iter().any(|l| l.starts_with("Touching ")), "{log:?}");
    assert!(w.arena.actors[w.player_id].is_dead, "{log:?}");
    assert!(w.invent().is_empty(), "nothing was picked up");
}

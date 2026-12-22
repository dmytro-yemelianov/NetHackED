//! M3 review repairs, theft and stacks: a stolen accessory comes off
//! through C's `worn_item_removal` and `remove_worn_item` (steal.c), a
//! drink or a read uses up one of a stack (invent.c `useup`), and the
//! enchant armor scroll keeps the armor's attribute bonus (read.c
//! `seffect_enchant_armor`, do_wear.c `adj_abon`).

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::props::intrinsic::{FROMOUTSIDE, I_SPECIAL};
use nethacked_data::{
    ruleset::PackManifest, CharacterConfig, ItemKindId as K, Prop, RaceId, RoleId,
};
use nethacked_sim::{ActionAst, Attr, Buc, Coord, GameEvent, Ruleset, SimulationWorld, Tile};
use nethacked_sim::{Gender, ALL_WORN};
use nethacked_types::{Attack, AttackType, DamageType, Locale, RingHand};
use rand::SeedableRng;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn hero(role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        race: RaceId::Human,
        gender: Gender::Female,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.level.set_tile(w.hero_coord(), Tile::Room);
    w
}

/// A naked Valkyrie who carries nothing.
fn naked() -> SimulationWorld {
    let mut w = hero(RoleId::Valkyrie);
    w.setworn(None, ALL_WORN);
    let items: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    for id in items {
        w.arena.destroy_item(id);
    }
    w.find_ac();
    w
}

fn carry(w: &mut SimulationWorld, kind: K, spe: i8) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w
        .ruleset
        .create_item_record_by_id(kind, at, Buc::Uncursed)
        .unwrap();
    item.enchantment = spe;
    w.arena.spawn_item(item)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn put_on(w: &mut SimulationWorld, id: ItemId) {
    let item = index(w, id);
    let hand = Some(RingHand::Left);
    w.step_player_action(ActionAst::PutOn { item, hand });
}

/// A wood nymph next to the hero whose one attack steals an item and
/// always hits.
fn thief(w: &mut SimulationWorld) -> ActorId {
    let vanilla = Arc::clone(&w.ruleset);
    let mut monsters = vanilla.monsters.clone();
    let def = monsters
        .iter_mut()
        .find(|m| m.name == "wood nymph")
        .unwrap();
    def.attacks = vec![Attack {
        at: AttackType::Claw,
        ad: DamageType::StealItem,
        n: 0,
        d: 0,
    }];
    def.level = 100;
    let manifest = PackManifest {
        id: "test-thief".into(),
        name: "Test thief".into(),
        version: "1".into(),
        base: "vanilla".into(),
        description: String::new(),
    };
    let rules = Ruleset::from_parts(
        manifest,
        monsters,
        vanilla.items.clone(),
        vanilla.roles.clone(),
        vanilla.races.clone(),
        vanilla.mechanics.clone(),
    );
    w.ruleset = Arc::new(rules);
    let coord = Coord::new(w.hero_coord().x + 1, w.hero_coord().y).unwrap();
    w.level.set_tile(coord, Tile::Room);
    let id = w.spawn_monster_by_name("wood nymph", coord).unwrap();
    w.arena.actors.get_mut(id).unwrap().is_peaceful = false;
    w.arena.actors[id].movement = 12;
    w.arena.actors[id].speed = 0;
    w.level.no_teleport = true;
    id
}

/// The nymph's turn: she steals the one thing the hero has.
fn robbed(w: &mut SimulationWorld, worn: ItemId) -> Vec<String> {
    let nymph = thief(w);
    let events = w.step_menu_requested(ActionAst::Wait);
    let stolen = GameEvent::ItemStolen {
        actor: nymph,
        item: worn,
    };
    assert!(events.contains(&stolen), "{events:?}");
    lines(&events)
}

#[test]
fn stolen_amulet_of_strangulation_frees_the_throat() {
    // C steal.c worn_item_removal -> remove_worn_item -> Amulet_off
    let mut w = naked();
    let amulet = carry(&mut w, K::AMULET_OF_STRANGULATION, 0);
    put_on(&mut w, amulet);
    assert!(w.strangled());
    let got = robbed(&mut w, amulet);
    assert_eq!(
        got[0],
        "The wood nymph removes your uncursed amulet of strangulation."
    );
    assert_eq!(
        got[1],
        "You were wearing an uncursed amulet of strangulation."
    );
    assert_eq!(got[2], "You can breathe more easily!");
    assert!(!w.strangled());
    for _ in 0..8 {
        w.step_menu_requested(ActionAst::Search);
    }
    assert!(w.game_end().is_none(), "no suffocation after the theft");
}

#[test]
fn stolen_ring_of_gain_strength_takes_its_bonus() {
    // C Ring_gone -> Ring_off_or_gone: adj_attrib(A_STR, -spe)
    let mut w = naked();
    let base = w.acurr(Attr::Str);
    let ring = carry(&mut w, K::RIN_GAIN_STRENGTH, 3);
    put_on(&mut w, ring);
    assert_eq!(w.progress.abon[Attr::Str.index()], 3);
    let got = robbed(&mut w, ring);
    assert_eq!(
        got[0],
        "The wood nymph removes your uncursed +3 ring of gain strength (from left hand)."
    );
    assert_eq!(w.progress.abon[Attr::Str.index()], 0);
    assert_eq!(w.acurr(Attr::Str), base);
}

#[test]
fn stolen_ring_of_levitation_lands_the_hero() {
    // C Ring_gone -> float_down, and Flying is no longer blocked
    let mut w = naked();
    let ring = carry(&mut w, K::RIN_LEVITATION, 0);
    put_on(&mut w, ring);
    assert!(w.levitation());
    let got = robbed(&mut w, ring);
    assert!(
        got.iter().any(|l| l == "You float gently to the floor."),
        "{got:?}"
    );
    assert!(!w.levitation());
    assert_eq!(w.hero_props.get(Prop::Flying).blocked & I_SPECIAL, 0);
}

/// The first carried stack named `name`, and how many it holds.
fn stack(w: &SimulationWorld, name: &str) -> (ItemId, u32) {
    let carried = w.arena.items_carried_by(w.player_id);
    let id = carried
        .into_iter()
        .find(|id| w.arena.items[*id].name == name)
        .unwrap();
    (id, w.arena.items[id].quantity)
}

fn left(w: &SimulationWorld, name: &str) -> u32 {
    let carried = w.arena.items_carried_by(w.player_id);
    let same = carried
        .into_iter()
        .filter(|id| w.arena.items[*id].name == name);
    same.map(|id| w.arena.items[id].quantity).sum()
}

#[test]
fn drinking_one_of_a_stack_leaves_the_rest() {
    // C potion.c dodrink -> useup: quan--
    let mut w = hero(RoleId::Healer);
    // u_init.c Healer[]: four potions, each with its own BUC (UNDEF_BLESS),
    // so they may be three stacks
    assert_eq!(left(&w, "potion of healing"), 4);
    let carried = w.arena.items_carried_by(w.player_id).into_iter();
    let healing = carried.filter(|id| w.arena.items[*id].name == "potion of healing");
    let id = healing
        .max_by_key(|id| w.arena.items[*id].quantity)
        .unwrap();
    assert!(w.arena.items[id].quantity > 1);
    w.step_player_action(ActionAst::Quaff(Some(index(&w, id))));
    assert_eq!(left(&w, "potion of healing"), 3);
}

#[test]
fn reading_one_of_a_stack_leaves_the_rest() {
    // C read.c doread -> useup: quan--
    let mut w = hero(RoleId::Tourist);
    let before = left(&w, "scroll of magic mapping");
    let (id, quan) = stack(&w, "scroll of magic mapping");
    assert!(quan > 1);
    w.step_player_action(ActionAst::Read(index(&w, id)));
    assert_eq!(left(&w, "scroll of magic mapping"), before - 1);
}

/// Worn gauntlets of dexterity of `spe` and a scroll of enchant armor.
fn gauntlets(spe: i8) -> (SimulationWorld, ItemId, ItemId) {
    let mut w = naked();
    let gloves = carry(&mut w, K::GAUNTLETS_OF_DEXTERITY, spe);
    w.step_player_action(ActionAst::Wear(index(&w, gloves)));
    while w.dressing().is_some() {
        w.step_menu_requested(ActionAst::Wait);
    }
    let scroll = carry(&mut w, K::SCR_ENCHANT_ARMOR, 0);
    (w, gloves, scroll)
}

#[test]
fn enchanted_gauntlets_of_dexterity_raise_dex() {
    // C read.c seffect_enchant_armor: spe += s; adj_abon(otmp, s)
    let (mut w, gloves, scroll) = gauntlets(0);
    let base = w.acurr(Attr::Dex);
    w.rng = rand_chacha::ChaCha8Rng::seed_from_u64(3);
    w.step_player_action(ActionAst::Read(index(&w, scroll)));
    // C: s = rnd((4 - 0) / 2) for an uncursed scroll and +0 magic gloves
    let spe = w.arena.items[gloves].enchantment;
    assert!((1..=2).contains(&spe));
    assert_eq!(w.progress.abon[Attr::Dex.index()], i32::from(spe));
    w.step_player_action(ActionAst::TakeOff(index(&w, gloves)));
    assert_eq!(w.progress.abon[Attr::Dex.index()], 0);
    assert_eq!(w.acurr(Attr::Dex), base);
}

#[test]
fn evaporated_gauntlets_of_dexterity_take_their_bonus() {
    // C read.c seffect_enchant_armor: remove_worn_item(otmp, FALSE); useup
    let (w, gloves, scroll) = gauntlets(5);
    assert_eq!(w.progress.abon[Attr::Dex.index()], 5);
    let mut evaporated = false;
    for seed in 0..40 {
        let mut t = w.clone();
        t.rng = rand_chacha::ChaCha8Rng::seed_from_u64(seed);
        let events = t.step_player_action(ActionAst::Read(index(&t, scroll)));
        if lines(&events)
            .iter()
            .any(|l| l.ends_with(", then evaporates."))
        {
            assert!(t.arena.items.get(gloves).is_none());
            assert_eq!(t.progress.abon[Attr::Dex.index()], 0);
            evaporated = true;
            break;
        }
    }
    assert!(evaporated, "no seed evaporated the +5 gauntlets");
}

#[test]
fn a_stolen_wielded_weapon_keeps_its_slot_in_the_line() {
    // C worn_item_removal: doname keeps " (weapon in right hand)"; only
    // " (being worn)" and the alternate weapon's phrase are cut
    let mut w = naked();
    let sword = carry(&mut w, K::LONG_SWORD, 0);
    w.step_player_action(ActionAst::Wield(index(&w, sword)));
    let got = robbed(&mut w, sword);
    assert_eq!(
        got[0],
        "The wood nymph disarms your +0 long sword (weapon in right hand)."
    );
    // C steal: "She" after the line that told who; doname
    assert_eq!(got[1], "She stole a +0 long sword.");
}

#[test]
fn a_stolen_object_is_named_by_its_look() {
    // C steal: Monnam, doname
    let mut w = naked();
    let wand = carry(&mut w, K::WAN_SLEEP, 3);
    w.set_oc_name_known(K::WAN_SLEEP, false);
    let item = &mut w.arena.items[wand].obj;
    (item.known, item.bknown, item.dknown) = (false, false, true);
    let look = nethacked_i18n::grammar::an(w.oc_descr(K::WAN_SLEEP).unwrap());
    let got = robbed(&mut w, wand);
    assert_eq!(got[0], format!("The wood nymph stole {look} wand."));
}

/// What a thief takes is marked as stolen, and a hero who does not see the
/// thief loses what she knew of it.
// C: steal.c steal, mpickobj; mkobj.c unknow_object
#[test]
fn a_blind_hero_loses_track_of_what_is_stolen() {
    for blind in [false, true] {
        let mut w = naked();
        let wand = carry(&mut w, K::WAN_SLEEP, 3);
        w.arena.items[wand].obj.known = true;
        w.arena.items[wand].obj.bknown = true;
        w.arena.items[wand].obj.dknown = true;
        if blind {
            w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
        }
        let got = robbed(&mut w, wand);
        // do_name.c Some_Monnam: a humanoid she cannot see is "someone"
        let who = if blind { "Someone" } else { "The wood nymph" };
        assert!(got[0].starts_with(&format!("{who} stole ")), "{got:?}");
        let obj = &w.arena.items[wand].obj;
        assert_eq!(obj.how_lost, nethacked_arena::HowLost::Stolen);
        assert_eq!([obj.known, obj.bknown, obj.dknown], [!blind; 3], "{blind}");
    }
}

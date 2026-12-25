//! M7a W1: the scrolls of light, earth, punishment, stinking cloud, magic
//! mapping and mail read by the hero, her ball and chain, and what the
//! Bell of Opening does to them.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_sim::obj_classes::ObjClasses;
use nethacked_sim::{ActionAst, Buc, Coord, GameEvent, SimulationWorld, Tile, WornMask, ALL_WORN};
use nethacked_types::Locale;

#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(10, 5);

/// A Valkyrie with an empty pack, alone in a dark room, who knows no scroll.
fn hero() -> SimulationWorld {
    let mut w = one_hero::new(5);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    for id in w.arena.items_carried_by(pid) {
        w.arena.items[id].location = ItemLocation::Limbo;
    }
    for (x, y) in (7..=13).flat_map(|x| (2..=8).map(move |y| (x, y))) {
        let at = Coord::new_unchecked(x, y);
        for id in w.arena.items_at_floor(at) {
            w.arena.items[id].location = ItemLocation::Limbo;
        }
        w.level.set_tile(at, Tile::Room);
    }
    w.level.traps.clear();
    w.level.engravings.clear();
    w.arena.actors.get_mut(pid).unwrap().coord = HERE;
    w.objects = ObjClasses::new(&w.ruleset);
    w.init_objects();
    w.vision_recalc();
    w
}

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w.ruleset.create_item_record_by_id(kind, at, buc).unwrap();
    item.obj.dknown = true;
    w.arena.spawn_item(item)
}

/// Reads a new scroll; the scroll and what was said.
fn read(w: &mut SimulationWorld, kind: K, buc: Buc) -> (ItemId, Vec<String>) {
    let scroll = carry(w, kind, buc);
    let index = w.invent().iter().position(|id| *id == scroll).unwrap();
    let events = w.step_player_action(ActionAst::Read(index));
    (scroll, lines(&events))
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

fn said(lines: &[String], text: &str) -> bool {
    lines.iter().any(|l| l == text)
}

fn on_floor(w: &SimulationWorld, at: Coord, kind: K) -> usize {
    let pile = w.arena.items_at_floor(at);
    pile.iter().filter(|o| w.otyp(**o) == Some(kind)).count()
}

#[test]
fn a_confused_scroll_of_light_makes_tame_lights() {
    let mut w = hero();
    w.level.lit = Some(vec![vec![false; 21]; 80]);
    let (scroll, _) = read(&mut w, K::SCR_LIGHT, Buc::Uncursed);
    assert!(w.level.lit.as_ref().unwrap()[HERE.x][HERE.y] && w.oc_name_known(K::SCR_LIGHT));
    assert!(!w.arena.items.contains_key(scroll));

    let mut w = hero();
    w.make_confused(50, false, &mut Vec::new());
    let (_, text) = read(&mut w, K::SCR_LIGHT, Buc::Blessed);
    assert!(said(&text, "Lights appear all around you!"), "{text:?}");
    let lights: Vec<_> = (w.arena.actors.iter())
        .filter(|(id, _)| *id != w.player_id)
        .map(|(_, m)| m.is_cancelled && m.is_tame)
        .collect();
    assert!((5..=6).contains(&lights.len()) && lights.iter().all(|ok| *ok));
}

#[test]
fn the_boulders_of_a_scroll_of_earth_fall_by_its_blessing() {
    for (buc, around, on_her) in [
        (Buc::Blessed, 1, 0),
        (Buc::Uncursed, 1, 1),
        (Buc::Cursed, 0, 1),
    ] {
        let mut w = hero();
        let helmet = carry(&mut w, K::DWARVISH_IRON_HELM, Buc::Uncursed);
        w.setworn(Some(helmet), WornMask::W_ARMH);
        let (_, text) = read(&mut w, K::SCR_EARTH, buc);
        assert_eq!(on_floor(&w, Coord::new_unchecked(9, 4), K::BOULDER), around);
        assert_eq!(on_floor(&w, HERE, K::BOULDER), on_her);
        let hit = said(&text, "You are hit by a boulder!");
        assert_eq!(hit, on_her == 1, "{text:?}");
        // the helmet of an uncursed scroll alone protects
        let hard = said(&text, "Fortunately, you are wearing a hard helmet.");
        assert_eq!(hard, buc == Buc::Uncursed, "{text:?}");
        assert!(w.oc_name_known(K::SCR_EARTH));
    }
}

#[test]
fn a_scroll_of_punishment_chains_her_and_remove_curse_frees_her() {
    let mut w = hero();
    w.makeknown(K::SCR_REMOVE_CURSE); // no question of its name
    let (_, text) = read(&mut w, K::SCR_PUNISHMENT, Buc::Uncursed);
    assert!(said(&text, "You are being punished for your misbehavior!"));
    assert!(w.punished());
    let pile = w.arena.items_at_floor(HERE);
    assert_eq!(w.otyp(pile[0]), Some(K::IRON_CHAIN)); // on top of the ball
    assert_eq!(w.otyp(pile[1]), Some(K::HEAVY_IRON_BALL));

    let before = w.weight(pile[1]);
    let (_, text) = read(&mut w, K::SCR_PUNISHMENT, Buc::Cursed);
    assert!(said(&text, "Your iron ball gets heavier."), "{text:?}");
    assert_eq!(w.weight(pile[1]), before + 320);

    read(&mut w, K::SCR_REMOVE_CURSE, Buc::Uncursed);
    assert!(!w.punished());
    assert_eq!(w.arena.items_at_floor(HERE), vec![pile[1]]);

    let (_, text) = read(&mut w, K::SCR_PUNISHMENT, Buc::Blessed);
    assert!(said(&text, "You feel guilty."), "{text:?}");
    assert!(!w.punished());
}

#[test]
fn a_stinking_cloud_waits_for_its_square_with_the_scroll_in_the_pack() {
    let far = Coord::new_unchecked(40, 5); // out of sight
    for (reply, clouds, line) in [
        (Reply::Position(HERE), 1, None),
        (Reply::Quit, 0, Some("Never mind.")),
        (
            Reply::Position(far),
            0,
            Some("The scroll crumbles with a whiff of rotten eggs."),
        ),
    ] {
        let mut w = hero();
        let (scroll, text) = read(&mut w, K::SCR_STINKING_CLOUD, Buc::Uncursed);
        assert!(said(&text, "You have found a scroll of stinking cloud!"));
        assert!(w.pending.is_some() && w.arena.items.contains_key(scroll));
        let text = lines(&w.step_player_action(ActionAst::Answer(reply)));
        assert!(!w.arena.items.contains_key(scroll));
        assert!(w.oc_name_known(K::SCR_STINKING_CLOUD));
        assert_eq!(w.level.regions.len(), clouds, "{text:?}");
        assert!(line.is_none_or(|l| said(&text, l)), "{text:?}");
    }
}

#[test]
fn a_level_without_a_map_confuses_who_reads_magic_mapping() {
    let mut w = hero();
    w.level.flags.nommap = true;
    let (scroll, text) = read(&mut w, K::SCR_MAGIC_MAPPING, Buc::Blessed);
    assert!(said(&text, "Your mind is filled with crazy lines!"));
    assert!(said(&text, "Your head spins in bewilderment."), "{text:?}");
    assert!(w.hero.afflictions.transient.confused > 0);
    assert!(!w.oc_name_known(K::SCR_MAGIC_MAPPING));
    assert!(!w.arena.items.contains_key(scroll));
}

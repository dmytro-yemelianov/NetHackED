//! M3 review repairs, properties: teleportitis lands only where C's
//! `goodpos` allows (teleport.c, monmove.c `accessible`), a flying hero
//! passes over floor traps (trap.c `check_in_air`), eyewear stops a
//! raven's claw (mondata.c `can_blnd`) and the timed blindness ends as
//! potion.c `make_blinded` says.

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_data::{
    ruleset::PackManifest, CharacterConfig, ItemKindId as K, RaceId, RoleId, WornMask,
};
use nethacked_sim::{ActionAst, Buc, Coord, GameEvent, Ruleset, SimulationWorld, Tile};
use nethacked_sim::{Gender, ALL_WORN};
use nethacked_types::{Attack, AttackType, DamageType, Direction, DoorState, Locale, RingHand};
use nethacked_types::{TrapRecord, TrapType};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A naked Valkyrie alone, carrying nothing, on a floor tile.
fn naked() -> SimulationWorld {
    let config = CharacterConfig {
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(11, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    let items: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    for id in items {
        w.arena.destroy_item(id);
    }
    w.level.set_tile(w.hero_coord(), Tile::Room);
    w.find_ac();
    w
}

fn carry(w: &mut SimulationWorld, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let item = w
        .ruleset
        .create_item_record_by_id(kind, at, Buc::Uncursed)
        .unwrap();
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

fn put_on(w: &mut SimulationWorld, id: ItemId) -> Vec<GameEvent> {
    let item = index(w, id);
    let hand = Some(RingHand::Left);
    w.step_player_action(ActionAst::PutOn { item, hand })
}

#[test]
fn teleportitis_never_lands_in_a_closed_door() {
    // C goodpos: accessible(x, y) = ACCESSIBLE(typ) && !closed_door(x, y)
    let mut w = naked();
    let here = w.hero_coord();
    for x in 1..80u8 {
        for y in 0..21u8 {
            let c = Coord::new_unchecked(x.into(), y.into());
            if c != here {
                w.level.set_tile(c, Tile::Stone);
            }
        }
    }
    let doors = [(5, 5, DoorState::Locked), (40, 10, DoorState::Closed)];
    for (x, y, state) in doors {
        let c = Coord::new_unchecked(x, y);
        w.level.set_tile(
            c,
            Tile::Door {
                state,
                trapped: false,
            },
        );
    }
    let ring = carry(&mut w, K::RIN_TELEPORTATION);
    put_on(&mut w, ring);
    for _ in 0..1500 {
        w.player_nutrition = 900;
        w.step_menu_requested(ActionAst::Wait);
        let tile = w.level.get_tile(w.hero_coord()).clone();
        assert!(!matches!(tile, Tile::Door { .. }), "landed on {tile:?}");
    }
}

#[test]
fn flying_hero_passes_over_a_floor_trap() {
    // C dotrap: floor_trigger && check_in_air (Flying && !plunged)
    let mut w = naked();
    let amulet = carry(&mut w, K::AMULET_OF_FLYING);
    put_on(&mut w, amulet);
    assert!(w.flying() && !w.levitation());
    let east = Coord::new(w.hero_coord().x + 1, w.hero_coord().y).unwrap();
    w.level.set_tile(east, Tile::Room);
    let trap = TrapRecord::new(TrapType::Arrow, east);
    w.level.traps.insert(east, trap);
    let mut again = w.clone();
    let events = w.step_player_action(ActionAst::Move(Direction::East));
    assert_eq!(w.hero_coord(), east);
    assert!(
        lines(&events).iter().all(|l| !l.contains("trap")),
        "{events:?}"
    );
    assert!(!w.level.traps[&east].tseen);
    // one she has seen: "You %s over %s %s." (F61)
    again.level.traps.get_mut(&east).unwrap().tseen = true;
    again.step_player_action(ActionAst::Move(Direction::East)); // she is asked
    let yes = ActionAst::Answer(nethacked_core::Reply::Yes);
    let events = again.step_player_action(yes);
    let said = lines(&events);
    assert!(
        said.iter().any(|l| l == "You fly over an arrow trap."),
        "{said:?}"
    );
}

/// A raven next to the hero whose one attack is a sure blinding claw.
fn raven(w: &mut SimulationWorld) -> ActorId {
    let vanilla = Arc::clone(&w.ruleset);
    let mut monsters = vanilla.monsters.clone();
    let def = monsters.iter_mut().find(|m| m.name == "raven").unwrap();
    def.attacks = vec![Attack {
        at: AttackType::Claw,
        ad: DamageType::Blind,
        n: 1,
        d: 6,
    }];
    def.level = 100;
    let manifest = PackManifest {
        id: "test-raven".into(),
        name: "Test raven".into(),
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
    let id = w.spawn_monster_by_name("raven", coord).unwrap();
    w.arena.actors.get_mut(id).unwrap().is_peaceful = false;
    w.arena.actors[id].speed = 0;
    id
}

/// Ten raven claws; the lines and the hits.
fn clawed(w: &mut SimulationWorld, id: ActorId) -> (Vec<String>, usize) {
    let (mut got, mut hits) = (Vec::new(), 0);
    for _ in 0..10 {
        w.arena.actors[id].movement = 12;
        let events = w.step_menu_requested(ActionAst::Wait);
        let landed = |e: &&GameEvent| matches!(e, GameEvent::AttackLanded { attacker, .. } if *attacker == id);
        hits += events.iter().filter(landed).count();
        got.extend(lines(&events));
    }
    (got, hits)
}

#[test]
fn eyewear_stops_a_ravens_claw() {
    // C can_blnd, AT_CLAW: "all ublindf, including LENSES, protect"
    for eyewear in [K::LENSES, K::BLINDFOLD, K::TOWEL] {
        let mut w = naked();
        let worn = carry(&mut w, eyewear);
        put_on(&mut w, worn);
        let id = raven(&mut w);
        let (got, hits) = clawed(&mut w, id);
        assert!(hits > 0, "{eyewear:?}: the raven never hit");
        assert!(got.iter().all(|l| !l.contains("blinds you")), "{got:?}");
        assert_eq!(w.hero.afflictions.transient.blinded, 0, "{eyewear:?}");
    }
    // and without eyewear the claw blinds
    let mut w = naked();
    let id = raven(&mut w);
    let (got, _) = clawed(&mut w, id);
    assert!(got.iter().any(|l| l.contains("blinds you")), "{got:?}");
}

#[test]
fn a_visor_stops_a_ravens_claw_whatever_the_helmet_is() {
    // C can_blnd: objdescr_is(o, "visored helmet"), a look of this game;
    // obj_shuffle_range shuffles HELMET to HELM_OF_TELEPATHY
    let helmets = [
        K::HELMET,
        K::HELM_OF_CAUTION,
        K::HELM_OF_OPPOSITE_ALIGNMENT,
        K::HELM_OF_TELEPATHY,
    ];
    let mut visors = 0;
    for kind in helmets {
        let mut w = naked();
        let helmet = carry(&mut w, kind);
        w.setworn(Some(helmet), WornMask::W_ARMH);
        let visor = w.oc_descr(kind) == Some("visored helmet");
        visors += usize::from(visor);
        let id = raven(&mut w);
        let (got, hits) = clawed(&mut w, id);
        assert!(hits > 0, "{kind:?}: the raven never hit");
        let blinded = got.iter().any(|l| l.contains("blinds you"));
        assert_eq!(blinded, !visor, "{kind:?}: {got:?}");
    }
    assert_eq!(visors, 1, "one of the four has the visor");
}

#[test]
fn blindness_running_out_under_a_blindfold_itches() {
    // C timeout.c BLINDED -> make_blinded(0L, TRUE): Blindfolded keeps the
    // hero blind, so "Your eyes momentarily itch."
    let mut w = naked();
    w.hero.afflictions.transient.blinded = 4;
    let fold = carry(&mut w, K::BLINDFOLD);
    let mut got = lines(&put_on(&mut w, fold));
    while w.hero.afflictions.transient.blinded > 0 {
        got.extend(lines(&w.step_menu_requested(ActionAst::Wait)));
    }
    assert!(w.blind());
    assert!(
        got.iter().any(|l| l == "Your eyes momentarily itch."),
        "{got:?}"
    );
    assert!(got.iter().all(|l| l != "You can see again."), "{got:?}");
    let off = lines(&w.step_player_action(ActionAst::Remove(index(&w, fold))));
    let seen = off.iter().filter(|l| *l == "You can see again.").count();
    assert_eq!(seen, 1, "{off:?}");
}

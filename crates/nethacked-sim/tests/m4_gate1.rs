//! M4 gate 1 (F1): what the lanes of wave 1 say together. Each test uses
//! one world and runs the steps in C's order: the unseen object that a name
//! marks seen, the start of `startup-valkyrie-01`, and the `names-events`
//! trace, whose pick up, drop and wield lines need the stacks of K1 (wave 2).

#[path = "support/objects.rs"]
mod objects;

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{objclass, CharacterConfig, ItemKindId as K, ObjIdx, RaceId, RoleId, WandDir};
use nethacked_i18n::Messages;
use nethacked_sim::obj_classes::ObjClasses;
use nethacked_sim::oracle::{self, probe_field, Draw, Trace, TraceEvent};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld, ALL_WORN};
use nethacked_types::{ItemClass, Locale, RingHand, Tile};

/// `MAXOCLASSES`: C's generic objects have no [`ObjIdx`].
const GENERIC: u16 = 18;

fn hero(seed: u64, role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        race: RaceId::Human,
        ..CharacterConfig::default()
    };
    let mut w = SimulationWorld::new_with_character(seed, config);
    w.set_locale(Locale::En);
    w
}

fn carry_unseen(w: &mut SimulationWorld, kind: K) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let rec = w.ruleset.create_item_record_by_id(kind, at, Buc::Uncursed);
    let id = w.arena.spawn_item(rec.unwrap());
    let o = &mut w.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
    (o.rknown, o.cknown, o.lknown) = (false, false, false);
    id
}

// C: objnam.c xname_flags (observe_object), o_init.c observe_object
#[test]
fn xname_observe_of_an_unseen_object_marks_it_seen() {
    let mut w = hero(5, RoleId::Valkyrie);
    let kind = K::RIN_PROTECTION;
    w.set_oc_name_known(kind, false);
    w.set_oc_encountered(kind, false);
    let ring = carry_unseen(&mut w, kind);
    let look = format!("{} ring", w.oc_descr(kind).unwrap());

    // the `&self` name is what C gives after it looked, and stores nothing
    assert_eq!(w.xname(ring), look);
    assert_eq!(w.doname(ring), nethacked_i18n::an(&look));
    assert!(!w.arena.items[ring].obj.dknown);
    assert!(!w.oc_encountered(kind));

    // the one that observes marks the object seen and the type encountered,
    // and not the type's name known
    assert_eq!(w.xname_observe(ring), look);
    assert!(w.arena.items[ring].obj.dknown);
    assert!(w.oc_encountered(kind));
    assert!(!w.oc_name_known(kind));
    assert!(!w.arena.items[ring].obj.known && !w.arena.items[ring].obj.bknown);

    // a blind hero looks at nothing
    let other = K::RIN_FREE_ACTION;
    w.set_oc_name_known(other, false);
    w.set_oc_encountered(other, false);
    let second = carry_unseen(&mut w, other);
    w.hero.afflictions.transient.blinded = 10;
    assert_eq!(w.xname_observe(second), "ring");
    assert!(!w.arena.items[second].obj.dknown && !w.oc_encountered(other));
}

/// The draws of one step of a startup trace.
fn step_draws(t: &Trace, step: &str) -> Vec<Draw> {
    let is_step = |e: &TraceEvent| matches!(e, TraceEvent::Step { name, .. } if name == step);
    let at = t.events.iter().position(is_step).unwrap();
    let body = t.events[at + 1..].iter();
    let draw = |e: &TraceEvent| match e {
        TraceEvent::Rng(d) => Some(d.clone()),
        _ => None,
    };
    body.take_while(|e| !matches!(e, TraceEvent::Step { .. }))
        .filter_map(draw)
        .collect()
}

/// The ident the trace gives a step.
fn step_ident(t: &Trace, step: &str) -> u32 {
    let found = t.events.iter().find_map(|e| match e {
        TraceEvent::Step { name, ident } if name == step => Some(*ident as u32),
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no step {step}"))
}

fn material_name(m: nethacked_data::Material) -> String {
    use nethacked_data::Material as M;
    match m {
        M::NoMaterial => "mysterious".into(),
        M::Veggy => "organic".into(),
        M::Wood => "wooden".into(),
        M::Mineral => "stone".into(),
        m => format!("{m:?}").to_lowercase(),
    }
}

// C: allmain.c newgame (init_objects, then the kit and its knowledge)
// C: o_init.c init_objects; u_init.c u_init_inventory_attrs
#[test]
fn the_steps_of_a_startup_trace_run_in_one_world_in_order() {
    // -01 has the types and its draws; -03 and -04 have the pack lines whole
    // (O4b), with one and two food rations
    for name in [
        "startup-valkyrie-01",
        "startup-valkyrie-03",
        "startup-valkyrie-04",
    ] {
        let t = oracle::load(name);
        let mut w = hero(1, RoleId::Valkyrie);
        // a world with nothing yet: no pack, the types as objects.h has them
        w.setworn(None, ALL_WORN);
        for id in w.arena.items_carried_by(w.player_id) {
            w.arena.items[id].location = ItemLocation::Limbo;
        }
        w.objects = ObjClasses::new(&w.ruleset);

        // step 1, init_objects: the looks and the direction of the wand of
        // nothing, every draw of C's
        let draws = step_draws(&t, "init_objects");
        w.attach_tape(draws.clone());
        w.init_objects();
        assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
        // o_init.c:234: rn2(2) ? NODIR : IMMEDIATE, from the trace's own draw
        let dir = draws.iter().find(|d| d.site.ends_with("o_init.c:234"));
        let dir = dir.unwrap_or_else(|| panic!("{name}: no draw at o_init.c:234"));
        let want = if dir.result != 0 {
            WandDir::NoDir
        } else {
            WandDir::Immediate
        };
        assert_eq!(w.wan_nothing_oc_dir(), want, "{name}");
        for p in oracle::probes(&t) {
            let Some(rest) = p.strip_prefix("type ") else {
                continue;
            };
            let otyp: u16 = rest.split(' ').next().unwrap().parse().unwrap();
            let Some(idx) = otyp.checked_sub(GENERIC).map(ObjIdx) else {
                continue;
            };
            let field = |k: &str| probe_field(&p, k).unwrap();
            assert_eq!(w.oc_descr_at(idx).unwrap_or(""), field("descr"), "{p}");
            assert_eq!(w.oc_color_at(idx).to_string(), field("color"), "{p}");
            assert_eq!(material_name(w.oc_material_at(idx)), field("material"));
        }

        // step 4, u_init_inventory_attrs: the kit from C's draws, in this
        // world, with the numbers C gave it
        w.ident = step_ident(&t, "u_init_inventory_attrs");
        let kit = step_draws(&t, "u_init_inventory_attrs");
        w.attach_tape(kit.clone());
        w.u_init_inventory_attrs();
        // what is left is C's vary_init_attr, which the engine has not
        let left = kit[kit.len() - w.tape_left()..].to_vec();
        let vary = |d: &&Draw| d.site.starts_with("vary_init_attr ");
        assert_eq!(left.iter().filter(vary).count(), left.len(), "{name}");
        assert_eq!(
            w.ident,
            step_ident(&t, "u_init_skills_discoveries"),
            "{name}"
        );

        // step 5, u_init_skills_discoveries: what the hero knows, the types
        // of the trace one by one, and the pack
        for p in oracle::probes(&t) {
            let Some(rest) = p.strip_prefix("type ") else {
                continue;
            };
            let otyp: u16 = rest.split(' ').next().unwrap().parse().unwrap();
            let Some(idx) = otyp.checked_sub(GENERIC).map(ObjIdx) else {
                continue;
            };
            let field = |k: &str| probe_field(&p, k).unwrap() == "1";
            assert_eq!(w.oc_name_known_at(idx), field("name_known"), "{p}");
            assert_eq!(w.oc_encountered_at(idx), field("encountered"), "{p}");
        }
        let lines: Vec<String> = oracle::probes(&t)
            .into_iter()
            .filter(|p| p.starts_with("pack "))
            .collect();
        let carried = w.arena.items_carried_by(w.player_id);
        assert_eq!(carried.len(), lines.len(), "{name}");
        for (id, line) in carried.into_iter().zip(&lines) {
            objects::check(&w, id, line);
            if !line.contains("...") {
                let worn = i64::from(w.owornmask(id).bits());
                assert_eq!(worn, objects::num(line, "owornmask"), "{line}");
            }
        }
    }
}

/// One `cmd key` of a trace and what followed it, up to the next one.
struct Segment {
    key: String,
    menus: Vec<String>,
    asks: Vec<String>,
    said: Vec<String>,
    draws: Vec<Draw>,
}

fn segments(t: &Trace) -> Vec<Segment> {
    let mut all: Vec<Segment> = Vec::new();
    // a key after a question answers it, and is no command
    let mut answering = false;
    for e in &t.events {
        match e {
            TraceEvent::Cmd(c) if c.starts_with("key ") && !answering => all.push(Segment {
                key: c["key ".len()..].to_string(),
                menus: vec![],
                asks: vec![],
                said: vec![],
                draws: vec![],
            }),
            TraceEvent::Menu(m) => all.last_mut().unwrap().menus.push(m.trim().into()),
            TraceEvent::Ask(a) => {
                answering = true;
                all.last_mut().unwrap().asks.push(a.clone());
            }
            TraceEvent::Msg(m) => {
                answering = false;
                all.last_mut().unwrap().said.push(m.clone());
            }
            TraceEvent::Rng(d) => all.last_mut().unwrap().draws.push(d.clone()),
            _ => {}
        }
    }
    all
}

/// Gives `kind` the `look` that the trace's game shows, and its old look to
/// the type that had it.
fn set_look(w: &mut SimulationWorld, kind: K, look: &str) {
    let idx = kind.obj_index();
    let same = |i: &ObjIdx| objclass(*i).class == objclass(idx).class;
    let mut rows = (0..ObjIdx::COUNT as u16).map(ObjIdx);
    let other = rows.find(|i| same(i) && w.oc_descr_at(*i) == Some(look));
    let other = other.expect(look);
    let (a, b) = (w.oc_descr_idx_at(idx), w.oc_descr_idx_at(other));
    w.set_oc_descr_idx_at(idx, b);
    w.set_oc_descr_idx_at(other, a);
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// C's menu of the pack: a heading per class, then its objects.
fn pack_menu(w: &mut SimulationWorld) -> Vec<String> {
    let order = [
        ItemClass::Amulet,
        ItemClass::Weapon,
        ItemClass::Armor,
        ItemClass::Food,
        ItemClass::Scroll,
        ItemClass::Spellbook,
        ItemClass::Potion,
        ItemClass::Ring,
        ItemClass::Wand,
        ItemClass::Tool,
        ItemClass::Gem,
        ItemClass::Rock,
    ];
    let pack = w.arena.items_carried_by(w.player_id);
    let mut rows = Vec::new();
    for class in order {
        let of_class: Vec<ItemId> = pack
            .iter()
            .copied()
            .filter(|id| w.arena.items[*id].class == class)
            .collect();
        if of_class.is_empty() {
            continue;
        }
        rows.push(Messages::class_name(class, Locale::En).to_string());
        rows.extend(of_class.into_iter().map(|id| w.doname_observe(id)));
    }
    rows
}

/// The hero of `names-events` on her square, with what the trace's game
/// showed: the five objects of the floor in her pack, as the pick up leaves
/// them.
fn names_events_world(t: &Trace) -> (SimulationWorld, Vec<ItemId>) {
    let mut w = hero(1, RoleId::Valkyrie);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    for id in w.arena.items_carried_by(pid) {
        w.arena.items[id].location = ItemLocation::Limbo;
    }
    let here = w.hero_coord();
    w.level.set_tile(here, Tile::Room);
    oracle::hero_from_header(&mut w, t);
    for (kind, look) in [
        (K::FUMBLE_BOOTS, "riding boots"),
        (K::RIN_PROTECTION, "black onyx"),
        (K::POT_SLEEPING, "effervescent"),
        (K::SCR_TELEPORTATION, "ETAOIN SHRDLU"),
    ] {
        w.set_oc_name_known(kind, false);
        set_look(&mut w, kind, look);
    }
    let mut made = Vec::new();
    // in the order of the pick up menu: weapons, armor, scrolls, potions, rings
    for (kind, quan) in [
        (K::DAGGER, 3),
        (K::FUMBLE_BOOTS, 1),
        (K::SCR_TELEPORTATION, 1),
        (K::POT_SLEEPING, 1),
        (K::RIN_PROTECTION, 1),
    ] {
        let id = carry_unseen(&mut w, kind);
        w.arena.items[id].quantity = quan;
        made.push(id);
    }
    // the setup names no enchantment for the ring: the trace's game drew the
    // +1 that its `P` line shows
    w.arena.items[made[4]].enchantment = 1;
    (w, made)
}

/// The turn of a step whose command is staged: the draws C made after the
/// command itself, so that the move counter (attrib.c exerper reads it) is
/// C's when the next step starts.
fn staged_turn(w: &mut SimulationWorld, draws: &[Draw]) {
    w.attach_tape(draws.to_vec());
    assert_eq!(lines(&w.step_player_action(ActionAst::Wait)), [""; 0]);
    assert_eq!(w.tape_left(), 0, "staged: C draws Rust did not make");
}

/// What a section of `names-events` is, after the staged ones.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Upto {
    Wield,
    Boots,
    Ring,
    Drop,
}

/// Runs `names-events` in one world, in order, through `upto`. The pick up
/// and the drop of one dagger are K1's and K2's (wave 2): see the notes.
fn replay_names_events(upto: Upto) {
    let t = oracle::load("names-events");
    let seg = segments(&t);
    let keys: Vec<&str> = seg.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(keys, [",", "i", "d", "w", "W", "P", "d"]);
    let (mut w, made) = names_events_world(&t);
    let letter = |w: &SimulationWorld, id: ItemId| {
        let carried = w.arena.items_carried_by(w.player_id);
        (b'a' + carried.iter().position(|c| *c == id).unwrap() as u8) as char
    };
    let position = |w: &SimulationWorld, id: ItemId| {
        let carried = w.arena.items_carried_by(w.player_id);
        carried.iter().position(|c| *c == id).unwrap()
    };

    // `,`: C picks the five up from one menu. The engine's `,` takes one
    // object and its `PickUpSome` is K2's (wave 2): the objects are in the
    // pack already, and each pick's line is checked as `prinv` makes it.
    let got: Vec<String> = made
        .iter()
        .map(|id| format!("{} - {}.", letter(&w, *id), w.doname_observe(*id)))
        .collect();
    assert_eq!(got, seg[0].said, "the lines of the pick up");
    let floor_menu = [
        "Weapons",
        "3 daggers",
        "Armor",
        "a pair of riding boots",
        "Scrolls",
        "a scroll labeled ETAOIN SHRDLU",
        "Potions",
        "an effervescent potion",
        "Rings",
        "a black onyx ring",
    ];
    assert_eq!(seg[0].menus, floor_menu);
    staged_turn(&mut w, &seg[0].draws);
    // `i`: the pack with its headings, unidentified
    assert_eq!(
        pack_menu(&mut w),
        floor_menu,
        "the pack lists as the floor did"
    );
    assert_eq!(seg[1].menus, floor_menu);

    // `d`, count 1 of the three daggers: K1's stacks split one off ("You drop
    // a dagger.", the id draw `rnd(2)` of `next_ident`). The pack is staged as
    // C leaves it: two daggers, her `a`.
    assert_eq!(seg[2].said, ["You drop a dagger."]);
    w.arena.items[made[0]].quantity = 2;
    // the split's id draw is K1's; the rest of the step is its turn
    let (split, turn) = seg[2].draws.split_first().unwrap();
    assert_eq!(split.site, "next_ident mkobj.c:521");
    staged_turn(&mut w, turn);

    // `w`, `a`: wield the daggers
    w.attach_tape(seg[3].draws.clone());
    let item = position(&w, made[0]);
    let said = lines(&w.step_player_action(ActionAst::Wield(item)));
    assert_eq!(said, seg[3].said);
    assert_eq!(w.tape_left(), 0, "wield: C draws Rust did not make");
    if upto == Upto::Wield {
        return;
    }

    // `W`, `b`: the boots, with their delay
    w.attach_tape(seg[4].draws.clone());
    let item = position(&w, made[1]);
    let mut said = lines(&w.step_player_action(ActionAst::Wear(item)));
    while w.dressing().is_some() {
        said.extend(lines(&w.step_player_action(ActionAst::Wait)));
    }
    assert_eq!(said, seg[4].said);
    assert_eq!(w.tape_left(), 0, "wear: C draws Rust did not make");
    if upto == Upto::Boots {
        return;
    }

    // `P`, `e`, right: the ring teaches its type and shows its +1
    w.attach_tape(seg[5].draws.clone());
    let item = position(&w, made[4]);
    let hand = Some(RingHand::Right);
    let said = lines(&w.step_player_action(ActionAst::PutOn { item, hand }));
    assert_eq!(said, seg[5].said);
    assert_eq!(w.tape_left(), 0, "put on: C draws Rust did not make");
    if upto == Upto::Ring {
        return;
    }

    // `d`, `d`: the potion, named by its look
    w.attach_tape(seg[6].draws.clone());
    let item = position(&w, made[3]);
    let said = lines(&w.step_player_action(ActionAst::Drop(item)));
    assert_eq!(said, seg[6].said);
    assert_eq!(w.tape_left(), 0, "drop: C draws Rust did not make");
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
}

// C: pickup.c pickup, invent.c display_inventory, wield.c ready_weapon
#[test]
fn names_events_pick_up_inventory_and_wield() {
    replay_names_events(Upto::Wield);
}

// C: do_wear.c dowear, Boots_on, attrib.c exerper
#[test]
fn names_events_wear_the_boots() {
    replay_names_events(Upto::Boots);
}

// C: do_wear.c doputon, Ring_on
#[test]
fn names_events_put_on_the_ring() {
    replay_names_events(Upto::Ring);
}

// C: do.c dodrop (the line names what the hero knows)
#[test]
fn names_events_drop_the_potion() {
    replay_names_events(Upto::Drop);
}

/// A Valkyrie alone, with a wand of nothing and her Wisdom 10.
fn zapper(nodir: bool) -> (SimulationWorld, ItemId) {
    let mut w = hero(5, RoleId::Valkyrie);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    w.arena.items.clear();
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.progress.attr_base[nethacked_sim::Attr::Wis.index()] = 10;
    w.progress.attr_exercise = [0; 6];
    // C o_init.c:234: NODIR is 1, IMMEDIATE 2
    w.set_wan_nothing_dir(if nodir { 1 } else { 2 });
    let at = ItemLocation::CarriedBy(pid);
    let rec = w
        .ruleset
        .create_item_record_by_id(K::WAN_NOTHING, at, Buc::Uncursed);
    let mut rec = rec.unwrap();
    rec.enchantment = 4;
    let id = w.arena.spawn_item(rec);
    (w, id)
}

// C: zap.c weffects (exercise(A_WIS, TRUE)), dozap ("." with a directional
// wand is zapyourself), o_init.c:234 (the direction is this game's)
#[test]
fn the_zap_of_a_wand_of_nothing_reads_this_games_direction() {
    let zap = |nodir| {
        let (mut w, wand) = zapper(nodir);
        let before = w.rng.get_word_pos();
        w.step_player_action(ActionAst::ZapSelectedWand {
            item_index: 0,
            expected_item: Some(wand),
            dir: nethacked_sim::Direction::None,
            energy: 6,
        });
        w.rng.get_word_pos() - before
    };
    // a NODIR wand is zapped without a direction: weffects exercises Wisdom
    // (one more draw); an IMMEDIATE one asked for a direction, and "." made it
    // zapyourself, which does not
    let (nodir, immediate) = (zap(true), zap(false));
    assert!(nodir > immediate, "{nodir} draws against {immediate}");
}

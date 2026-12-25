//! M3 S4: rings, amulets and eyewear (C do_wear.c `doputon`, `doremring`,
//! `Ring_on`, `Ring_off_or_gone`, `Amulet_on`, `Amulet_off`, `Blindf_on`,
//! `Blindf_off`; trap.c `float_up`, `float_down`; timeout.c
//! `choke_dialogue`), at the public API, and the `ring-levitation` and
//! `amulet-strangulation` traces replayed.

#[path = "support/made.rs"]
mod support_made;
use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{objclass, CharacterConfig, ItemKindId as K, ObjIdx, Prop, RaceId, RoleId};
use nethacked_sim::oracle::{self, Trace};
use nethacked_sim::{ActionAst, Attr, Buc, GameEvent, ItemClass, SimulationWorld, ALL_WORN};
use nethacked_sim::{Coord, Gender, Tile, WornMask};
use nethacked_types::{Alignment, Locale, RingHand};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A hero of `role` alone with nothing worn or wielded.
fn naked_as(role: RoleId, gender: Gender) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        race: RaceId::Human,
        gender,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(11, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    w.find_ac();
    one_hero::dice(&mut w, 11);
    w
}

/// A naked Valkyrie standing on the floor.
fn naked() -> SimulationWorld {
    let mut w = naked_as(RoleId::Valkyrie, Gender::Female);
    w.level.set_tile(w.hero_coord(), Tile::Room);
    w
}

fn carry_spe(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w.ruleset.create_item_record_by_id(kind, at, buc).unwrap();
    item.enchantment = spe;
    w.arena.spawn_item(item)
}

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    carry_spe(w, kind, buc, 0)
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

fn put_on(w: &mut SimulationWorld, id: ItemId, hand: Option<RingHand>) -> Vec<GameEvent> {
    let item = index(w, id);
    w.step_player_action(ActionAst::PutOn { item, hand })
}

fn remove(w: &mut SimulationWorld, id: ItemId) -> Vec<GameEvent> {
    let idx = index(w, id);
    w.step_player_action(ActionAst::Remove(idx))
}

fn worn(w: &SimulationWorld, id: ItemId) -> bool {
    w.owornmask(id).intersects(WornMask::W_ACCESSORY)
}

/// The move's clock and generator, to check that no time passed.
fn clock(w: &SimulationWorld) -> (u64, String) {
    (w.scheduler.turn, format!("{:?}", w.rng))
}

#[test]
fn third_ring_refused() {
    // Review Focus 1: C accessory_or_armor_on (do_wear.c:2259).
    let mut w = naked();
    let a = carry(&mut w, K::RIN_SEARCHING, Buc::Uncursed);
    let b = carry(&mut w, K::RIN_STEALTH, Buc::Uncursed);
    let c = carry(&mut w, K::RIN_WARNING, Buc::Uncursed);
    put_on(&mut w, a, Some(RingHand::Left));
    put_on(&mut w, b, None);
    assert!(worn(&w, a) && worn(&w, b));
    let before = clock(&w);
    let events = put_on(&mut w, c, Some(RingHand::Right));
    assert_eq!(lines(&events), ["There are no more ring-fingers to fill."]);
    assert_eq!(clock(&w), before);
    assert!(!worn(&w, c));
}

#[test]
fn cursed_ring_stays() {
    // Review Focus 2: a cursed ring of teleportation cannot be removed.
    let mut w = naked();
    let ring = carry(&mut w, K::RIN_TELEPORTATION, Buc::Cursed);
    put_on(&mut w, ring, Some(RingHand::Right));
    assert!(w.uprop(Prop::Teleport).extrinsic != 0);
    let before = clock(&w);
    let events = remove(&mut w, ring);
    assert_eq!(lines(&events), ["You can't.  It is cursed."]);
    assert_eq!(clock(&w), before);
    assert!(worn(&w, ring));
}

#[test]
fn levitation_ring_floats_and_lands() {
    let mut w = naked();
    let ring = carry(&mut w, K::RIN_LEVITATION, Buc::Uncursed);
    let events = put_on(&mut w, ring, Some(RingHand::Left));
    assert_eq!(lines(&events)[0], "You start to float in the air!");
    assert!(w.levitation());
    let events = remove(&mut w, ring);
    let got = lines(&events);
    assert!(got[0].starts_with("You were wearing "), "{got:?}");
    assert_eq!(got[1], "You float gently to the floor.");
    assert!(!w.levitation());
}

#[test]
fn levitating_cannot_go_down() {
    let mut w = naked();
    let here = w.hero_coord();
    support_made::stairs_at(&mut w, here, false);
    let ring = carry(&mut w, K::RIN_LEVITATION, Buc::Uncursed);
    put_on(&mut w, ring, Some(RingHand::Left));
    let (depth, before) = (w.depth, clock(&w));
    let events = w.step_player_action(ActionAst::Descend);
    assert_eq!(lines(&events), ["You are floating high above the stairs."]);
    assert_eq!((w.depth, clock(&w)), (depth, before));
}

#[test]
fn cursed_levitation_ring_comes_off_after_uncurse_and_lands() {
    // Review Focus 5: the sim has no remove curse yet; the test uncurses.
    let mut w = naked();
    let ring = carry(&mut w, K::RIN_LEVITATION, Buc::Cursed);
    put_on(&mut w, ring, Some(RingHand::Right));
    let events = remove(&mut w, ring);
    assert_eq!(lines(&events), ["You can't.  It is cursed."]);
    assert!(w.levitation());
    w.arena.items.get_mut(ring).unwrap().buc = Buc::Uncursed;
    let events = remove(&mut w, ring);
    assert_eq!(lines(&events)[1], "You float gently to the floor.");
    assert!(!w.levitation() && !worn(&w, ring));
    assert!(w.game_end().is_none());
}

/// `s` until the game ends or `n` turns pass: every event.
fn search(w: &mut SimulationWorld, n: usize) -> Vec<GameEvent> {
    let mut events = Vec::new();
    for _ in 0..n {
        if w.game_end().is_some() {
            break;
        }
        events.extend(w.step_menu_requested(ActionAst::Search));
    }
    events
}

#[test]
fn strangulation_kills_on_sixth_turn() {
    // Review Focus 5: C Strangled = 6; nh_timeout's STRANGLED case.
    let mut w = naked();
    let amulet = carry(&mut w, K::AMULET_OF_STRANGULATION, Buc::Uncursed);
    let events = put_on(&mut w, amulet, None);
    assert_eq!(lines(&events)[1], "It constricts your throat!");
    assert!(w.strangled());
    let start = w.scheduler.turn;
    let events = search(&mut w, 10);
    let end = w.game_end().expect("strangled to death");
    assert_eq!(end.how, nethacked_sim::EndHow::Died);
    assert_eq!(w.killer_text().unwrap(), "killed by strangulation");
    assert_eq!(
        w.scheduler.turn - start,
        5,
        "the putting-on turn is the first"
    );
    let got = lines(&events);
    assert_eq!(got.last().unwrap(), "You suffocate.");
    assert!(
        w.step_menu_requested(ActionAst::Search).is_empty(),
        "the end flow ran once"
    );
}

#[test]
fn removing_the_amulet_frees_the_throat() {
    let mut w = naked();
    let amulet = carry(&mut w, K::AMULET_OF_STRANGULATION, Buc::Uncursed);
    put_on(&mut w, amulet, None);
    let events = remove(&mut w, amulet);
    let got = lines(&events);
    assert_eq!(got[1], "You can breathe more easily!");
    assert!(!w.strangled());
}

#[test]
fn strangled_survives_a_save() {
    // Review Focus 3: saved while strangled, the game plays on as if never
    // saved.
    let mut w = naked();
    let amulet = carry(&mut w, K::AMULET_OF_STRANGULATION, Buc::Uncursed);
    put_on(&mut w, amulet, None);
    search(&mut w, 2);
    let json = w.to_save_json().unwrap();
    let mut back =
        SimulationWorld::from_save_json(&json, w.ruleset.clone(), &w.ruleset_ref).unwrap();
    assert!(back.strangled());
    for _ in 0..5 {
        let a = w.step_menu_requested(ActionAst::Search);
        assert_eq!(a, back.step_menu_requested(ActionAst::Search));
    }
    assert_eq!(back.killer_text(), w.killer_text());
    assert!(back.game_end().is_some());
}

#[test]
fn amulet_of_change_changes_sex_and_is_used_up() {
    let mut w = naked_as(RoleId::Wizard, Gender::Male);
    assert!(!w.hero_female());
    let amulet = carry(&mut w, K::AMULET_OF_CHANGE, Buc::Uncursed);
    let events = put_on(&mut w, amulet, None);
    let got = lines(&events);
    assert_eq!(
        got[1..],
        [
            "You are suddenly very feminine!",
            "The amulet disintegrates!"
        ]
    );
    assert!(w.hero_female());
    assert!(w.arena.items.get(amulet).is_none());
    assert_eq!(w.uamul(), None);
}

#[test]
fn gain_strength_ring_adds_spe() {
    let mut w = naked();
    let str0 = w.acurr(Attr::Str);
    let con0 = w.acurr(Attr::Con);
    let ring = carry_spe(&mut w, K::RIN_GAIN_STRENGTH, Buc::Uncursed, -2);
    put_on(&mut w, ring, Some(RingHand::Left));
    assert_eq!(w.acurr(Attr::Str), str0 - 2);
    let con = carry_spe(&mut w, K::RIN_GAIN_CONSTITUTION, Buc::Uncursed, 1);
    put_on(&mut w, con, None);
    assert_eq!(w.acurr(Attr::Con), con0 + 1);
    remove(&mut w, ring);
    remove(&mut w, con);
    assert_eq!((w.acurr(Attr::Str), w.acurr(Attr::Con)), (str0, con0));
}

#[test]
fn accuracy_and_damage_rings_add_spe() {
    let mut w = naked();
    let hit = carry_spe(&mut w, K::RIN_INCREASE_ACCURACY, Buc::Uncursed, 3);
    let dam = carry_spe(&mut w, K::RIN_INCREASE_DAMAGE, Buc::Uncursed, -1);
    put_on(&mut w, hit, Some(RingHand::Left));
    put_on(&mut w, dam, None);
    assert_eq!((w.progress.uhitinc, w.progress.udaminc), (3, -1));
    remove(&mut w, hit);
    remove(&mut w, dam);
    assert_eq!((w.progress.uhitinc, w.progress.udaminc), (0, 0));
}

#[test]
fn eyewear_blinds_and_lenses_do_not() {
    let mut w = naked();
    let fold = carry(&mut w, K::BLINDFOLD, Buc::Uncursed);
    let events = put_on(&mut w, fold, None);
    assert_eq!(lines(&events)[1], "You can't see any more.");
    assert!(w.blind());
    let lenses = carry(&mut w, K::LENSES, Buc::Uncursed);
    let events = put_on(&mut w, lenses, None);
    let want = "You can't wear lenses because you're wearing a blindfold there already.";
    assert_eq!(lines(&events), [want]);
    let events = remove(&mut w, fold);
    assert_eq!(lines(&events)[1], "You can see again.");
    assert!(!w.blind());
    let towel = carry(&mut w, K::TOWEL, Buc::Uncursed);
    put_on(&mut w, towel, None);
    assert!(w.blind());
    remove(&mut w, towel);
    let events = put_on(&mut w, lenses, None);
    assert_eq!(lines(&events).len(), 1);
    assert!(!w.blind());
}

#[test]
fn every_ring_and_amulet_puts_on() {
    let catalog: Vec<K> = {
        let w = naked();
        let class = |c: ItemClass| {
            let defs = w.ruleset.items.iter().filter(move |d| d.class == c);
            // the artifacts (the Eye of the Aethiopica) are M7's
            let kinds = defs.filter_map(|d| d.id);
            kinds
                .filter(|k| !format!("{k:?}").starts_with("ART_"))
                .collect::<Vec<_>>()
        };
        let mut all = class(ItemClass::Ring);
        all.extend(class(ItemClass::Amulet));
        all
    };
    assert_eq!(catalog.len(), 28 + 13, "{catalog:?}");
    for kind in catalog {
        let mut w = naked();
        let it = carry(&mut w, kind, Buc::Uncursed);
        put_on(&mut w, it, Some(RingHand::Left));
        // The amulet of change is used up as it goes on.
        let gone = w.arena.items.get(it).is_none();
        assert!(
            worn(&w, it) || (gone && kind == K::AMULET_OF_CHANGE),
            "{kind:?}"
        );
    }
}

/// The trace's Valkyrie, her starting kit with its oil lamp (`e`), at (10,5)
/// on a lit floor.
fn trace_world(t: &Trace) -> SimulationWorld {
    let config = CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    };
    let mut w = (1..)
        .map(|seed| SimulationWorld::new_with_character(seed, config.clone()))
        .find(|w| w.arena.items_carried_by(w.player_id).len() == 5)
        .unwrap();
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    let here = Coord::new_unchecked(10, 5);
    for (x, y) in (9..=11).flat_map(|x| (4..=6).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
    }
    w.level.traps.clear();
    w.level.engravings.clear();
    w.arena.actors.get_mut(pid).unwrap().coord = here;
    oracle::hero_from_header(&mut w, t);
    w
}

/// `id` as C stages it for a trace: the hero knows nothing of it.
fn unidentified(w: &mut SimulationWorld, id: ItemId) {
    let o = &mut w.arena.items[id].obj;
    (o.known, o.dknown, o.bknown) = (false, false, false);
}

#[test]
fn ring_levitation_replays_the_trace() {
    let t = oracle::load("ring-levitation");
    let mut w = trace_world(&t);
    let way = w.hero_coord();
    support_made::stairs_at(&mut w, way, false);
    let ring = carry(&mut w, K::RIN_LEVITATION, Buc::Uncursed);
    unidentified(&mut w, ring);
    // the trace's game shows levitation as a granite ring
    let granite = ObjIdx::all().find(|i| objclass(*i).descr == Some("granite"));
    w.set_oc_descr_idx(K::RIN_LEVITATION, granite.unwrap());
    assert!(!w.oc_name_known(K::RIN_LEVITATION));
    w.attach_tape(oracle::draws(&t));
    let mut events = put_on(&mut w, ring, Some(RingHand::Right));
    assert!(!w.oc_name_known(K::RIN_LEVITATION), "an unseen ring");
    events.extend(w.step_player_action(ActionAst::Descend));
    events.extend(remove(&mut w, ring));
    assert!(w.oc_name_known(K::RIN_LEVITATION), "she floats down");
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    assert_eq!(lines(&events), oracle::messages(&t));
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
}

#[test]
fn amulet_strangulation_replays_the_trace() {
    let t = oracle::load("amulet-strangulation");
    let mut w = trace_world(&t);
    let amulet = carry(&mut w, K::AMULET_OF_STRANGULATION, Buc::Uncursed);
    unidentified(&mut w, amulet);
    // C's end flow (Die?, bones, disclosure) draws past the death.
    let mut draws = oracle::draws(&t);
    let bones = draws.iter().position(|d| d.site.contains("can_make_bones"));
    draws.truncate(bones.expect("the trace dies"));
    w.attach_tape(draws);
    let mut events = put_on(&mut w, amulet, None);
    assert!(w.oc_name_known(K::AMULET_OF_STRANGULATION));
    events.extend(search(&mut w, 10));
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    assert_eq!(lines(&events), oracle::messages(&t));
    assert_eq!(w.killer_text().unwrap(), "killed by strangulation");
}

/// C `RING_ON_PRIMARY` (you.h:566): a welded one-handed weapon holds the ring of the hero's
/// own hand alone.
#[test]
fn a_left_handed_heros_welded_weapon_holds_her_left_ring() {
    let mut w = naked();
    w.hero.uhandedness = nethacked_types::Handedness::Left;
    let left = carry(&mut w, K::RIN_SEARCHING, Buc::Uncursed);
    let right = carry(&mut w, K::RIN_STEALTH, Buc::Uncursed);
    put_on(&mut w, left, Some(RingHand::Left));
    put_on(&mut w, right, Some(RingHand::Right));
    let sword = carry(&mut w, K::LONG_SWORD, Buc::Cursed);
    w.setworn(Some(sword), WornMask::W_WEP);
    let said = lines(&remove(&mut w, left));
    assert!(worn(&w, left), "{said:?}");
    remove(&mut w, right);
    assert!(!worn(&w, right));
}

/// C `u_init_role`: every one of the thirteen roles begins a game and can rest in it.
#[test]
fn every_role_of_c_begins_a_game() {
    for role in RoleId::ALL {
        let gender = role.allowed().genders[0];
        let mut w = SimulationWorld::new_with_character(
            5,
            CharacterConfig {
                role,
                gender,
                alignment: role.allowed().aligns[0],
                ..CharacterConfig::default()
            },
        );
        assert!(w.arena.items_carried_by(w.player_id).len() > 1, "{role:?}");
        w.step_player_action(ActionAst::Wait);
    }
}

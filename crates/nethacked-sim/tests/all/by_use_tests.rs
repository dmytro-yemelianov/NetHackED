//! M4 I3: identification by use (C `do_wear.c learnring`, `zap.c learnwand`,
//! `read.c learnscroll`, `potion.c dopotion` and `speed_up`), the curses the
//! hero finds out about, and the `discover-by-use` trace replayed.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::{FROMOUTSIDE, TIMEOUT};
use nethacked_data::{CharacterConfig, ItemKindId as K, ObjIdx, Prop, RaceId, RoleId};
use nethacked_sim::obj_classes::ObjClasses;
use nethacked_sim::oracle::{self, TraceEvent};
use nethacked_sim::{attr_text, ActionAst, Attr, Buc, GameEvent, SimulationWorld, ALL_WORN};
use nethacked_sim::{Coord, Direction, Gender, Tile, WornMask};
use nethacked_types::{Alignment, ItemClass, Locale, RingHand};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A Valkyrie with an empty pack, alone on a lit floor, who has discovered
/// nothing.
fn hero() -> SimulationWorld {
    let config = CharacterConfig {
        name: "wizard".into(),
        role: RoleId::Valkyrie,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: Alignment::Neutral,
        pettype: Default::default(),
    };
    let mut w = one_hero::with(5, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, ALL_WORN);
    // not destroyed: a freed slot would reorder the pack
    for id in w.arena.items_carried_by(pid) {
        w.arena.items[id].location = ItemLocation::Limbo;
    }
    for (x, y) in (8..=12).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        w.level.set_tile(Coord::new_unchecked(x, y), Tile::Room);
    }
    w.level.traps.clear();
    w.level.engravings.clear();
    w.arena.actors.get_mut(pid).unwrap().coord = Coord::new_unchecked(10, 5);
    w.objects = ObjClasses::new(&w.ruleset);
    w.init_objects();
    w.find_ac();
    w
}

/// A carried object the hero has looked at and knows nothing more about.
fn carry_spe(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w.ruleset.create_item_record_by_id(kind, at, buc).unwrap();
    item.enchantment = spe;
    (item.obj.known, item.obj.bknown, item.obj.dknown) = (false, false, true);
    w.arena.spawn_item(item)
}

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    carry_spe(w, kind, buc, 0)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    let carried = w.arena.items_carried_by(w.player_id);
    carried.iter().position(|c| *c == id).unwrap()
}

fn put_on(w: &mut SimulationWorld, id: ItemId, hand: RingHand) -> Vec<GameEvent> {
    let item = index(w, id);
    let hand = Some(hand);
    w.step_player_action(ActionAst::PutOn { item, hand })
}

fn quaff(w: &mut SimulationWorld, id: ItemId) -> Vec<GameEvent> {
    let item = index(w, id);
    w.step_player_action(ActionAst::Quaff(Some(item)))
}

fn read(w: &mut SimulationWorld, id: ItemId) -> Vec<GameEvent> {
    let item = index(w, id);
    w.step_player_action(ActionAst::Read(item))
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn said(events: &[GameEvent], text: &str) -> bool {
    lines(events).iter().any(|l| l == text)
}

/// The discoveries a `\` menu of the trace shows of the four classes used,
/// by look: "ring of protection (iron)" is known, "ring (iron)" only seen.
fn discoveries(t: &oracle::Trace, nth: usize) -> Vec<String> {
    let start = |e: &TraceEvent| matches!(e, TraceEvent::Win(l) if l.starts_with("Discoveries,"));
    let starts: Vec<usize> = (0..t.events.len())
        .filter(|i| start(&t.events[*i]))
        .collect();
    let win = t.events[starts[nth]..].iter().map_while(|e| match e {
        TraceEvent::Win(l) => Some(l.trim().to_string()),
        _ => None,
    });
    let used = ["amulet", "potion", "ring"];
    let used = |l: &String| used.iter().any(|u| l.starts_with(u));
    win.filter(used).collect()
}

#[test]
fn discover_by_use_replays_the_trace() {
    let t = oracle::load("discover-by-use");
    let mut w = hero();
    oracle::hero_from_header(&mut w, &t);
    let pack = [
        (K::RIN_PROTECTION, Buc::Uncursed, 2),
        (K::RIN_PROTECTION, Buc::Uncursed, 1),
        (K::AMULET_OF_CHANGE, Buc::Uncursed, 0),
        (K::POT_GAIN_ABILITY, Buc::Blessed, 0),
        (K::POT_RESTORE_ABILITY, Buc::Uncursed, 0),
        (K::POT_GAIN_LEVEL, Buc::Uncursed, 0),
    ];
    let pack = pack.map(|(kind, buc, spe)| carry_spe(&mut w, kind, buc, spe));
    let blue = ObjIdx::all().find(|i| w.oc_descr_at(*i) == Some("brilliant blue"));
    let (blue, had) = (blue.unwrap(), w.oc_descr_idx(K::POT_RESTORE_ABILITY));
    w.set_oc_descr_idx(K::POT_RESTORE_ABILITY, w.oc_descr_idx_at(blue));
    w.set_oc_descr_idx_at(blue, had);
    for id in pack {
        w.observe_object(id); // `i` shows the pack to her
    }
    let [two, one, amulet, ability, restore, level] = pack;
    let mut events = Vec::new();
    w.attach_tape(oracle::draws(&t));
    events.extend(put_on(&mut w, two, RingHand::Right));
    assert!(w.oc_name_known(K::RIN_PROTECTION) && w.arena.items[two].obj.known);
    events.extend(put_on(&mut w, one, RingHand::Left));
    assert!(w.arena.items[one].obj.known);
    events.extend(put_on(&mut w, amulet, RingHand::Left));
    events.extend(quaff(&mut w, ability));
    events.extend(quaff(&mut w, restore));
    // C asks before the turn's draws
    let in_c = t.events.iter().find_map(|e| match e {
        TraceEvent::Ask(l) if l.starts_with("Call ") => Some(l.clone()),
        _ => None,
    });
    assert_eq!(w.pending_question().map(|q| q.text), in_c);
    let name = Reply::Text("fizz".into());
    events.extend(w.step_player_action(ActionAst::Answer(name)));
    events.extend(quaff(&mut w, level));
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");

    assert_eq!(lines(&events), oracle::messages(&t));

    let known = |k| w.oc_name_known(k);
    let last = discoveries(&t, 2);
    assert_eq!(last.len(), 5, "{last:?}");
    assert!(last[0].starts_with("amulet of change (") && known(K::AMULET_OF_CHANGE));
    assert!(last[1].starts_with("potion of gain ability (") && known(K::POT_GAIN_ABILITY));
    // it changed nothing she can see: C asks what to call it
    assert!(last[2].starts_with("potion called fizz (") && !known(K::POT_RESTORE_ABILITY));
    assert!(last[3].starts_with("potion of gain level (") && known(K::POT_GAIN_LEVEL));
    assert!(last[4].starts_with("ring of protection (") && known(K::RIN_PROTECTION));
    let order = [
        K::POT_GAIN_ABILITY,
        K::POT_RESTORE_ABILITY,
        K::POT_GAIN_LEVEL,
    ];
    assert_eq!(w.disco(ItemClass::Potion), order.map(K::obj_index));

    for (a, key) in [
        (Attr::Str, "St"),
        (Attr::Int, "In"),
        (Attr::Wis, "Wi"),
        (Attr::Dex, "Dx"),
        (Attr::Con, "Co"),
        (Attr::Cha, "Ch"),
    ] {
        assert_eq!(attr_text(a, w.acurr(a)), t.end[key], "{key}");
    }
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
}

#[test]
fn ring_shows_itself_and_is_discovered() {
    let mut w = hero();
    let ring = carry(&mut w, K::RIN_LEVITATION, Buc::Uncursed);
    put_on(&mut w, ring, RingHand::Left);
    assert!(w.oc_name_known(K::RIN_LEVITATION));
    // an uncharged ring has no enchantment to learn
    assert!(!w.arena.items[ring].obj.known);

    // a ring she never saw does not say which ring it is
    let mut w = hero();
    let ring = carry(&mut w, K::RIN_LEVITATION, Buc::Uncursed);
    w.arena.items[ring].obj.dknown = false;
    put_on(&mut w, ring, RingHand::Left);
    assert!(!w.oc_name_known(K::RIN_LEVITATION));
}

#[test]
fn ring_with_no_visible_effect_stays_unknown() {
    let mut w = hero();
    let ring = carry(&mut w, K::RIN_SLOW_DIGESTION, Buc::Uncursed);
    put_on(&mut w, ring, RingHand::Left);
    assert!(!w.oc_name_known(K::RIN_SLOW_DIGESTION));

    // a +0 ring of protection changes no armor class
    let ring = carry(&mut w, K::RIN_PROTECTION, Buc::Uncursed);
    put_on(&mut w, ring, RingHand::Right);
    assert!(!w.oc_name_known(K::RIN_PROTECTION));
    assert!(!w.arena.items[ring].obj.known);

    // but once the type is known, the +0 is too
    w.makeknown(K::RIN_PROTECTION);
    w.step_player_action(ActionAst::Remove(index(&w, ring)));
    assert!(w.arena.items[ring].obj.known);
}

#[test]
fn a_ring_at_the_attribute_limit_says_nothing() {
    for (cha, spe, known) in [(10, 2, true), (10, 0, false), (25, 2, false)] {
        let mut w = hero();
        w.progress.attr_base[Attr::Cha.index()] = cha;
        w.progress.attr_max[Attr::Cha.index()] = cha;
        let ring = carry_spe(&mut w, K::RIN_ADORNMENT, Buc::Uncursed, spe);
        put_on(&mut w, ring, RingHand::Left);
        assert_eq!(w.oc_name_known(K::RIN_ADORNMENT), known, "{cha} {spe:+}");
    }
}

#[test]
fn known_curse_refuses_without_a_move() {
    // cursed gloves keep a ring off; the first try finds out and costs a move
    let mut w = hero();
    let gloves = carry(&mut w, K::LEATHER_GLOVES, Buc::Cursed);
    w.setworn(Some(gloves), WornMask::W_ARMG);
    let ring = carry(&mut w, K::RIN_SLOW_DIGESTION, Buc::Uncursed);
    let refusal = "You cannot remove your gloves to put on the ring.";
    let turn = w.scheduler.turn;
    assert!(said(&put_on(&mut w, ring, RingHand::Left), refusal));
    assert!(w.arena.items[gloves].obj.bknown, "the curse is known now");
    assert_eq!(w.scheduler.turn, turn + 1);
    assert!(said(&put_on(&mut w, ring, RingHand::Left), refusal));
    assert_eq!(w.scheduler.turn, turn + 1, "the known curse is free");

    // a welded weapon keeps itself out of the quiver the same way
    let mut w = hero();
    let sword = carry(&mut w, K::LONG_SWORD, Buc::Cursed);
    w.setworn(Some(sword), WornMask::W_WEP);
    let turn = w.scheduler.turn;
    w.step_player_action(ActionAst::Quiver(sword));
    assert!(w.arena.items[sword].obj.bknown);
    assert_eq!(w.scheduler.turn, turn + 1);
    w.step_player_action(ActionAst::Quiver(sword));
    assert_eq!(w.scheduler.turn, turn + 1);
}

#[test]
fn a_cursed_item_that_stays_on_is_known_to_be_cursed() {
    let mut w = hero();
    let helmet = carry(&mut w, K::DWARVISH_IRON_HELM, Buc::Cursed);
    w.setworn(Some(helmet), WornMask::W_ARMH);
    let item = index(&w, helmet);
    let events = w.step_player_action(ActionAst::TakeOff(item));
    assert!(said(&events, "You can't.  It is cursed."));
    assert!(w.arena.items[helmet].obj.bknown);
}

#[test]
fn worn_armor_shows_its_enchantment() {
    let mut w = hero();
    let cloak = carry_spe(&mut w, K::CLOAK_OF_PROTECTION, Buc::Uncursed, 3);
    let item = index(&w, cloak);
    w.step_player_action(ActionAst::Wear(item));
    while w.hero.afflictions.transient.helpless > 0 {
        w.step_player_action(ActionAst::Wait);
    }
    assert!(w.arena.items[cloak].obj.known);
    assert!(w.oc_name_known(K::CLOAK_OF_PROTECTION));
}

#[test]
fn speed_up_lasts() {
    let mut w = hero();
    w.hero_props.get_mut(Prop::Fast).intrinsic = 0; // a Valkyrie's own speed
    let potion = carry(&mut w, K::POT_SPEED, Buc::Cursed);
    let events = quaff(&mut w, potion);
    assert!(said(&events, "You are suddenly moving much faster."));
    let fast = |w: &SimulationWorld| w.uprop(Prop::Fast).intrinsic;
    // rn1(10, 40) moves, and nothing for good from a cursed potion
    assert!((39..50).contains(&(fast(&w) & TIMEOUT)), "{}", fast(&w));
    assert_eq!(fast(&w) & FROMOUTSIDE, 0);
    assert!(w.very_fast() && w.oc_name_known(K::POT_SPEED));

    let potion = carry(&mut w, K::POT_SPEED, Buc::Blessed);
    let events = quaff(&mut w, potion);
    assert!(said(&events, "Your legs get new energy."));
    assert!(said(&events, "Your quickness feels very natural."));
    assert_ne!(fast(&w) & FROMOUTSIDE, 0);
    assert!((39 + 159..50 + 170).contains(&(fast(&w) & TIMEOUT)));

    let expire = |w: &mut SimulationWorld| w.set_itimeout(Prop::Fast, 0);
    expire(&mut w);
    assert!(w.fast() && !w.very_fast(), "the natural quickness stays");
}

#[test]
fn a_potion_that_does_nothing_teaches_nothing() {
    let mut w = hero();
    let ring = carry(&mut w, K::RIN_SUSTAIN_ABILITY, Buc::Uncursed);
    put_on(&mut w, ring, RingHand::Left);
    let potion = carry(&mut w, K::POT_GAIN_ABILITY, Buc::Uncursed);
    let events = quaff(&mut w, potion);
    let peculiar = "You have a peculiar feeling for a moment, then it passes.";
    assert_eq!(lines(&events), [peculiar]);
    assert!(!w.oc_name_known(K::POT_GAIN_ABILITY));
}

#[test]
fn a_learned_wand_must_have_been_seen() {
    let mut w = hero();
    let wand = carry(&mut w, K::WAN_FIRE, Buc::Uncursed);
    w.arena.items[wand].obj.dknown = false;
    w.hero.afflictions.transient.blinded = 10;
    w.learnwand(wand);
    assert!(!w.oc_name_known(K::WAN_FIRE), "blind, she never saw it");
    w.hero.afflictions.transient.blinded = 0;
    w.learnwand(wand);
    assert!(w.oc_name_known(K::WAN_FIRE) && w.arena.items[wand].obj.dknown);

    // a spell's fake book teaches nothing
    let book = carry(&mut w, K::SPE_FORCE_BOLT, Buc::Uncursed);
    w.learnwand(book);
    assert!(!w.oc_name_known(K::SPE_FORCE_BOLT));
}

#[test]
fn scrolls_teach_what_they_show() {
    // charging says what it is, and is worth a little experience
    let mut w = hero();
    let scroll = carry(&mut w, K::SCR_CHARGING, Buc::Uncursed);
    let urexp = w.progress.urexp;
    assert!(said(&read(&mut w, scroll), "This is a charging scroll."));
    assert!(w.oc_name_known(K::SCR_CHARGING));
    assert_eq!(w.progress.urexp, urexp + 10);

    // remove curse shows itself on an object known to be cursed
    for bknown in [false, true] {
        let mut w = hero();
        let helmet = carry(&mut w, K::DWARVISH_IRON_HELM, Buc::Cursed);
        w.arena.items[helmet].obj.bknown = bknown;
        let scroll = carry(&mut w, K::SCR_REMOVE_CURSE, Buc::Blessed);
        read(&mut w, scroll);
        assert_eq!(w.arena.items[helmet].buc, Buc::Uncursed);
        assert_eq!(w.oc_name_known(K::SCR_REMOVE_CURSE), bknown);
    }

    // enchant armor shows itself on armor of known enchantment
    for known in [false, true] {
        let mut w = hero();
        let helmet = carry(&mut w, K::DWARVISH_IRON_HELM, Buc::Uncursed);
        w.arena.items[helmet].obj.known = known;
        w.setworn(Some(helmet), nethacked_sim::WornMask::W_ARMH);
        let scroll = carry(&mut w, K::SCR_ENCHANT_ARMOR, Buc::Uncursed);
        read(&mut w, scroll);
        assert_ne!(w.arena.items[helmet].enchantment, 0);
        assert_eq!(w.oc_name_known(K::SCR_ENCHANT_ARMOR), known);
    }
}

#[test]
fn sight_shows_what_was_picked_up_blind() {
    let mut w = hero();
    let blindfold = carry(&mut w, K::BLINDFOLD, Buc::Uncursed);
    put_on(&mut w, blindfold, RingHand::Left);
    let potion = carry(&mut w, K::POT_SPEED, Buc::Uncursed);
    w.arena.items[potion].obj.dknown = false;
    w.step_player_action(ActionAst::Remove(index(&w, blindfold)));
    assert!(!w.blind() && w.arena.items[potion].obj.dknown);
    assert!(w.oc_encountered(K::POT_SPEED));
}

#[test]
fn breaking_a_mirror_is_bad_luck() {
    let mut w = hero();
    let mirror = carry(&mut w, K::MIRROR, Buc::Uncursed);
    let action = ActionAst::Throw {
        item: index(&w, mirror),
        dir: Some(Direction::East),
        count: None,
        shotlimit: None,
    };
    w.step_player_action(action);
    assert!(w.arena.items.get(mirror).is_none(), "it shatters");
    assert_eq!(w.player_luck, -2);
}

/// C `silly_thing_to` (`invent.c silly_thing`, `read.c doread`) for an object
/// that is no potion or scroll, and `getobj`'s line for one she has not got.
#[test]
fn a_silly_thing_is_refused_in_the_language_of_the_hero() {
    let told = [
        (
            Locale::En,
            "That is a silly thing to drink.",
            "That is a silly thing to read.",
            "You don't have that object.",
        ),
        (
            Locale::Uk,
            "Безглуздо таке випити.",
            "Безглуздо таке прочитати.",
            "У вас немає такого предмета.",
        ),
    ];
    for (locale, drink, reads, none) in told {
        let mut w = hero();
        w.set_locale(locale);
        let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed);
        let turn = w.scheduler.turn;
        assert_eq!(lines(&quaff(&mut w, dagger)), [drink]);
        assert_eq!(lines(&read(&mut w, dagger)), [reads]);
        for action in [ActionAst::Quaff(Some(9)), ActionAst::Read(9)] {
            assert_eq!(lines(&w.step_player_action(action)), [none]);
        }
        // C: ECMD_OK, the refusal takes no move
        assert_eq!(w.scheduler.turn, turn);
    }
}

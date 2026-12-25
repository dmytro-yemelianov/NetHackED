//! M6c Y1 (GR27-1): the scroll of charging asks what to charge, and charges wands, rings and
//! tools as read.c `recharge` does.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::ItemId;
use nethacked_core::{ActionAst, Reply};
use nethacked_data::{ItemKindId as K, WornMask};
use nethacked_sim::question::{GetobjOk, PendingQuestion};
use nethacked_sim::{Buc, GameEvent, SimulationWorld};
use walk::{give, room};

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8) -> ItemId {
    let id = give(w, w.player_id, kind);
    let item = &mut w.arena.items[id];
    (item.buc, item.enchantment) = (buc, spe);
    id
}

fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let events = w.step_player_action(action);
    let said = events.into_iter().filter_map(|e| match e {
        GameEvent::LogMessage { text } => Some(text),
        _ => None,
    });
    said.collect()
}

fn read(w: &mut SimulationWorld, buc: Buc) -> Vec<String> {
    let scroll = carry(w, K::SCR_CHARGING, buc, 0);
    let at = w.invent().iter().position(|i| *i == scroll).unwrap();
    act(w, ActionAst::Read(at))
}

fn answer(w: &mut SimulationWorld, text: &str) -> Vec<String> {
    act(w, ActionAst::Answer(Reply::Text(text.into())))
}

fn charge(w: &mut SimulationWorld, obj: ItemId, buc: Buc) -> String {
    w.pending = None;
    read(w, buc);
    let letter = w.inv_letter(obj).to_string();
    answer(w, &letter).first().cloned().unwrap_or_default()
}

fn spe(w: &SimulationWorld, obj: ItemId) -> i8 {
    w.arena.items[obj].enchantment
}

// C: read.c seffect_charging, invent.c getobj
#[test]
fn the_scroll_goes_first_and_a_save_keeps_its_blessing() {
    let mut w = room();
    let bell = carry(&mut w, K::BELL_OF_OPENING, Buc::Uncursed, 4);
    let turn = w.scheduler.turn;
    let said = read(&mut w, Buc::Cursed);
    assert!(
        said.contains(&"This is a charging scroll.".into()),
        "{said:?}"
    );
    assert!(w.oc_name_known(K::SCR_CHARGING));
    assert_eq!(w.invent(), [bell]);
    assert_eq!(answer(&mut w, "z"), ["You don't have that object."]);
    assert_eq!(
        answer(&mut w, "2a"),
        ["You don't have that many!  You have only 1."]
    );
    assert_eq!(w.scheduler.turn, turn, "the read is not over");

    let rules = std::sync::Arc::clone(&w.ruleset);
    let saved = w.to_save_json().unwrap();
    let mut back = SimulationWorld::from_save_json(&saved, rules, &w.ruleset_ref).unwrap();
    answer(&mut back, "a");
    assert_eq!(spe(&back, bell), 0, "the scroll was cursed");
    assert!(back.pending.is_none() && back.scheduler.turn > turn);

    let said = act(&mut w, ActionAst::Answer(Reply::Quit));
    assert_eq!(said.first().unwrap(), "Never mind.");
    assert_eq!((spe(&w, bell), w.invent()), (4, vec![bell]));
}

// C: read.c charge_ok
#[test]
fn charge_ok_tells_what_is_offered() {
    use GetobjOk::*;
    let mut w = room();
    for (kind, unknown, known) in [
        (K::WAN_SLEEP, Suggest, Suggest),
        (K::RIN_PROTECTION, ExcludeSelectable, Suggest),
        (K::RIN_CONFLICT, ExcludeSelectable, ExcludeSelectable),
        (K::PICK_AXE, Exclude, Exclude),
        (K::OIL_LAMP, Suggest, Suggest),
        (K::MAGIC_LAMP, Suggest, Exclude),
        (K::MAGIC_FLUTE, Downplay, Suggest),
        (K::SKELETON_KEY, Exclude, Exclude),
        (K::APPLE, ExcludeSelectable, ExcludeSelectable),
    ] {
        let obj = carry(&mut w, kind, Buc::Uncursed, 0);
        w.arena.items[obj].obj.dknown = true;
        assert_eq!(w.charge_ok(obj), unknown, "{kind:?}");
        w.makeknown(kind);
        assert_eq!(w.charge_ok(obj), known, "{kind:?}, known");
    }
    let apple = carry(&mut w, K::APPLE, Buc::Uncursed, 0);
    w.arena.items[apple].obj.invlet = 'Z';
    assert_eq!(
        charge(&mut w, apple, Buc::Blessed),
        "You have a feeling of loss."
    );
}

// C: read.c recharge, the tools
#[test]
fn a_tool_gains_by_the_blessing_of_the_scroll() {
    use Buc::{Blessed, Cursed, Uncursed};
    for (kind, before, scroll, least, most, line) in [
        (K::BELL_OF_OPENING, 0, Uncursed, 1, 1, ""),
        (K::BELL_OF_OPENING, 4, Blessed, 5, 5, ""),
        (
            K::MAGIC_MARKER,
            10,
            Blessed,
            50,
            50,
            "glows blue for a moment.",
        ),
        (
            K::MAGIC_MARKER,
            90,
            Uncursed,
            99,
            99,
            "glows white for a moment.",
        ),
        (
            K::TINNING_KIT,
            48,
            Uncursed,
            58,
            68,
            "glows white for a moment.",
        ),
        (
            K::MAGIC_FLUTE,
            3,
            Blessed,
            5,
            11,
            "glows blue for a moment.",
        ),
        (
            K::DRUM_OF_EARTHQUAKE,
            19,
            Uncursed,
            20,
            20,
            "glows briefly.",
        ),
        (
            K::BAG_OF_TRICKS,
            5,
            Blessed,
            11,
            20,
            "glows blue for a moment.",
        ),
        (K::CAN_OF_GREASE, 5, Uncursed, 7, 11, "glows briefly."),
        (
            K::CRYSTAL_BALL,
            1,
            Blessed,
            7,
            7,
            "glows light blue for a moment.",
        ),
        (
            K::CRYSTAL_BALL,
            3,
            Cursed,
            0,
            0,
            "glows black for a moment.",
        ),
        (K::OIL_LAMP, 0, Blessed, 1, 1, "glows blue for a moment."),
        (K::FIRE_HORN, 6, Cursed, 0, 0, "vibrates briefly."),
        (K::SKELETON_KEY, 0, Blessed, 0, 0, ""),
    ] {
        let mut w = room();
        let obj = carry(&mut w, kind, Uncursed, before);
        let said = charge(&mut w, obj, scroll);
        assert!(said.ends_with(line), "{kind:?}: {said}");
        let now = spe(&w, obj);
        assert!((least..=most).contains(&now), "{kind:?} {scroll:?}: {now}");
    }
    let mut w = room();
    let marker = carry(&mut w, K::MAGIC_MARKER, Uncursed, 2);
    w.arena.items[marker].recharged = 1;
    let said = charge(&mut w, marker, Blessed);
    assert_eq!(said, "Your marker seems permanently dried out.");
    let lamp = carry(&mut w, K::BRASS_LANTERN, Uncursed, 1);
    let item = &mut w.arena.items[lamp];
    item.obj.age = 1000;
    charge(&mut w, lamp, Uncursed);
    assert!((1490..=1500).contains(&w.arena.items[lamp].obj.age));
    let slot = w.arena.items_carried_by(w.player_id);
    let slot = slot.iter().position(|&i| i == lamp).unwrap();
    act(&mut w, ActionAst::Apply(slot));
    assert!(w.arena.items[lamp].obj.lamplit);
    charge(&mut w, lamp, Cursed);
    let item = &w.arena.items[lamp];
    // stripspe takes the age, then end_burn gives back what the timer held
    assert!(!item.obj.lamplit && (1340..=1350).contains(&item.obj.age));
}

// C: read.c recharge, the rings
#[test]
fn a_ring_spins_on_her_finger_or_explodes() {
    let mut w = room();
    let ring = carry(&mut w, K::RIN_PROTECTION, Buc::Uncursed, 0);
    w.setworn(Some(ring), WornMask::W_RINGL);
    let said = charge(&mut w, ring, Buc::Uncursed);
    assert!(said.ends_with(" spins clockwise for a moment."), "{said}");
    assert_eq!(spe(&w, ring), 1);
    assert_eq!(w.owornmask(ring), WornMask::W_RINGL);
    assert_eq!(w.arena.actors[w.player_id].ac, 9);
    let said = charge(&mut w, ring, Buc::Cursed);
    assert!(
        said.ends_with(" spins counterclockwise for a moment."),
        "{said}"
    );
    assert!(spe(&w, ring) < 1);

    w.arena.items[ring].enchantment = 7; // above every rn2(7)
    w.arena.actors[w.player_id].hp = 1;
    let said = charge(&mut w, ring, Buc::Blessed);
    assert!(
        said.ends_with(" pulsates momentarily, then explodes!"),
        "{said}"
    );
    assert!(!w.arena.items.contains_key(ring));
    if let Some(end) = w.game_end() {
        assert_eq!(end.killer.name, "exploding ring");
    }
}

// C: read.c seffect_charging, Confusion
#[test]
fn a_confused_reader_is_charged_herself() {
    for (buc, line) in [
        (Buc::Cursed, "You feel discharged."),
        (Buc::Blessed, "You feel charged up!"),
    ] {
        let mut w = room();
        w.hero.afflictions.transient.confused = 50;
        (w.player_pw, w.player_max_pw) = (3, 5);
        let said = read(&mut w, buc);
        assert!(said.contains(&line.into()), "{said:?}");
        // the scroll stays unknown: she may call it
        assert!(!matches!(w.pending, Some(PendingQuestion::Charge(_))));
        match buc {
            Buc::Cursed => assert_eq!((w.player_pw, w.player_max_pw), (0, 5)),
            _ => assert!(w.player_max_pw >= 9 && w.player_pw == w.player_max_pw),
        }
    }
}

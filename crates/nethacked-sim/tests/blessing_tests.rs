//! GR2-12: where C looks at a potion's blessing before it says its line
//! (`potion.c` `peffects`), by the trace `quaff-by-blessing` and by the sheet.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::{I_SPECIAL, TIMEOUT};
use nethacked_data::{
    create_monster_record, ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask,
};
use nethacked_sim::oracle::{self, Trace};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Buc, Coord, ItemClass, Tile};
use rand::{rngs::StdRng, SeedableRng};

#[path = "support/pack.rs"]
mod pack;
use pack::{act, floor, hero, set_look, steps, Step, HERE};

const PECULIAR: &str = "You have a peculiar feeling for a moment, then it passes.";
const STRANGE: &str = "You have a strange feeling for a moment, then it passes.";
const LONELY: &str = "You feel lonely.";

/// `quan` of `kind` in the pack, which she has seen, or not yet.
fn carry(w: &mut SimulationWorld, kind: K, quan: u32, buc: Buc, seen: bool) -> ItemId {
    w.set_oc_name_known(kind, false);
    let id = floor(w, kind, quan, HERE);
    w.arena.items[id].buc = buc;
    if seen {
        w.observe_object(id);
    }
    w.addinv_nomerge(id, &mut Vec::new())
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    w.invent().iter().position(|i| *i == id).unwrap()
}

fn quaff(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    act(w, ActionAst::Quaff(index(w, id)))
}

/// The hero drinks one `kind` she has seen, and calls it nothing if C asks:
/// what she reads, and whether the type is known then.
fn drink(w: &mut SimulationWorld, kind: K, buc: Buc) -> (Vec<String>, bool) {
    let potion = carry(w, kind, 1, buc, true);
    let mut said = quaff(w, potion);
    if w.pending_question().is_some() {
        said.extend(act(w, ActionAst::Answer(Reply::Quit)));
    }
    (said, w.oc_name_known(kind))
}

fn intrinsic(w: &SimulationWorld, p: Prop) -> u32 {
    w.uprop(p).intrinsic
}

/// A newt at `at` that never moves.
fn newt(w: &mut SimulationWorld, at: Coord) -> ActorId {
    let mut newt = create_monster_record(M::NEWT, at, &mut StdRng::seed_from_u64(0));
    newt.speed = 0;
    w.arena.spawn_actor(newt)
}

/// What C said and asked in each of those commands, and the tape of them all.
fn script(t: &Trace, keys: &str) -> Vec<Step> {
    let steps = steps(t);
    let typed: Vec<&str> = steps.iter().map(|s| s.key.as_str()).collect();
    assert_eq!(typed.join(""), keys);
    steps
}

// C: potion.c peffect_monster_detection, peffect_levitation, dopotion
// C: detect.c object_detect
#[test]
fn the_potions_of_the_trace_look_at_their_blessing() {
    let t = oracle::load("quaff-by-blessing");
    let mut w = hero();
    oracle::hero_from_header(&mut w, &t);
    set_look(&mut w, K::POT_OBJECT_DETECTION, "swirly");
    set_look(&mut w, K::POT_LEVITATION, "effervescent");
    let monsters = carry(&mut w, K::POT_MONSTER_DETECTION, 2, Buc::Blessed, false);
    let objects = carry(&mut w, K::POT_OBJECT_DETECTION, 1, Buc::Blessed, false);
    let levitation = carry(&mut w, K::POT_LEVITATION, 1, Buc::Cursed, false);
    w.attach_tape(oracle::draws(&t));
    let c = script(&t, "qqqqs\\");
    assert_eq!(quaff(&mut w, monsters), c[0].said);
    assert_eq!(quaff(&mut w, monsters), c[1].said);
    assert!(w.pending_question().is_none()); // she never saw it

    assert_eq!(quaff(&mut w, objects), c[2].said);
    let asked = w.pending_question().map(|q| q.text);
    assert_eq!(asked.as_ref(), c[2].asks.last());
    let name = Reply::Text("buzz".into());
    act(&mut w, ActionAst::Answer(name));

    assert_eq!(quaff(&mut w, levitation), c[3].said);
    assert!(act(&mut w, ActionAst::Wait).is_empty() && c[4].said.is_empty());
    assert_eq!(w.tape_left(), 0, "C draws Rust did not make");
    assert!(w.oc_name_known(K::POT_LEVITATION)); // the detection showed it
    assert!(!w.oc_name_known(K::POT_MONSTER_DETECTION));
    let found = [K::POT_OBJECT_DETECTION, K::POT_LEVITATION];
    assert_eq!(w.disco(ItemClass::Potion), found.map(K::obj_index));
    assert_eq!(w.arena.actors[w.player_id].hp.to_string(), t.end["hp"]);
    assert_eq!(w.scheduler.turn.to_string(), t.end["moves"]);
}

// C: potion.c peffect_monster_detection
#[test]
fn a_blessed_monster_detection_lasts_and_shows_itself() {
    let far = Coord::new_unchecked(70, 18);
    // (its time so far, whether a newt is there, the lines, the type known)
    let cases: [(i64, bool, &[&str], bool); 6] = [
        (0, false, &[LONELY], false),
        (0, true, &[], true),
        (40, false, &[LONELY, PECULIAR], false),
        (40, true, &[PECULIAR], false),
        (299, true, &[PECULIAR], false),
        (300, true, &[PECULIAR], false),
    ];
    for (had, someone, said, known) in cases {
        let mut w = hero();
        w.moveloop.debug_mongen = true;
        w.set_itimeout(Prop::DetectMonsters, had);
        if someone {
            newt(&mut w, far);
        }
        w.attach_raw(vec![63]);
        let (lines, now_known) = drink(&mut w, K::POT_MONSTER_DETECTION, Buc::Blessed);
        assert_eq!(lines, said, "{had}");
        assert_eq!(now_known, known, "{had}");
        let more = if had >= 300 { 1 } else { 163 };
        let now = i64::from(intrinsic(&w, Prop::DetectMonsters) & TIMEOUT);
        assert_eq!(now, had + more - 1, "{had}"); // and one turn went by
    }
    // the others have C's monster_detect, and no time
    for buc in [Buc::Uncursed, Buc::Cursed] {
        let mut w = hero();
        let (lines, known) = drink(&mut w, K::POT_MONSTER_DETECTION, buc);
        assert_eq!((lines, known), (vec![STRANGE.to_string()], false));
        assert_eq!(intrinsic(&w, Prop::DetectMonsters), 0);
    }
}

// C: detect.c object_detect, observe_recursively
#[test]
fn a_blessed_object_detection_shows_every_object() {
    for (buc, shown) in [
        (Buc::Blessed, true),
        (Buc::Uncursed, false),
        (Buc::Cursed, false),
    ] {
        let mut w = hero();
        let far = Coord::new_unchecked(70, 18);
        let monster = newt(&mut w, far);
        let mine = carry(&mut w, K::WAN_SLEEP, 1, Buc::Uncursed, false);
        let sack = floor(&mut w, K::SACK, 1, far);
        let theirs = floor(&mut w, K::SCR_FIRE, 1, far);
        let inside = floor(&mut w, K::RIN_ADORNMENT, 1, far);
        w.arena.items[theirs].location = ItemLocation::CarriedBy(monster);
        w.arena.items[inside].location = ItemLocation::InContainer(sack);
        let (_, known) = drink(&mut w, K::POT_OBJECT_DETECTION, buc);
        assert!(!known);
        for id in [mine, sack, theirs, inside] {
            assert_eq!(w.arena.items[id].obj.dknown, shown, "{buc:?}");
        }
    }
}

/// The lines of a cursed potion of levitation, with the hero's first draw.
fn rise(set: impl Fn(&mut SimulationWorld), draw: u64) -> (SimulationWorld, Vec<String>, bool) {
    let mut w = hero();
    w.arena.actors[w.player_id].hp = 16;
    w.arena.actors[w.player_id].max_hp = 16;
    set(&mut w);
    w.attach_raw(vec![draw]);
    let (said, known) = drink(&mut w, K::POT_LEVITATION, Buc::Cursed);
    (w, said, known)
}

const FLOAT: &str = "You start to float in the air!";
const HEAD: &str = "You hit your head on the ceiling.";
const DOWN: &str = "You float gently to the floor.";

// C: potion.c peffect_levitation
#[test]
fn a_cursed_levitation_hits_the_ceiling() {
    let wear = |kind: Option<K>| {
        move |w: &mut SimulationWorld| {
            if let Some(kind) = kind {
                let id = carry(w, kind, 1, Buc::Uncursed, true);
                w.setworn(Some(id), WornMask::W_ARMH);
            }
        }
    };
    // rnd(10), or rnd(6) under a soft hat, or rnd(3) under a hard one
    for (helmet, hurt) in [(None, 10), (Some(K::FEDORA), 4), (Some(K::HELMET), 1)] {
        let (w, said, known) = rise(wear(helmet), 9);
        assert_eq!(said, [FLOAT, HEAD, DOWN], "{helmet:?}");
        assert_eq!(16 - w.arena.actors[w.player_id].hp, hurt, "{helmet:?}");
        assert!(known);
    }
    // she levitates already: no peculiar feeling, and no more control
    let floating = |w: &mut SimulationWorld| w.set_intrinsic(Prop::Levitation, 50 | I_SPECIAL);
    let (w, said, known) = rise(floating, 0);
    assert_eq!((said, known), (vec![HEAD.to_string()], true));
    assert_eq!(intrinsic(&w, Prop::Levitation), 49);
    // levitation is blocked: nothing happens
    let blocked = |w: &mut SimulationWorld| w.hero_props.get_mut(Prop::Levitation).blocked = 1;
    let (_, said, known) = rise(blocked, 0);
    assert_eq!((said, known), (vec![PECULIAR.to_string()], false));
    // her last hit point
    let (w, said, _) = rise(|w| w.arena.actors[w.player_id].hp = 1, 0);
    assert_eq!(said[..3], [FLOAT, HEAD, "You die..."]);
    assert!(!w.oc_name_known(K::POT_LEVITATION));
    let killer = "killed by colliding with the ceiling";
    assert_eq!(w.killer_text().as_deref(), Some(killer));
}

// C: potion.c peffect_levitation, do.c doup
#[test]
fn a_cursed_levitation_goes_up_the_stairs() {
    for floating in [false, true] {
        let mut w = hero();
        w.depth = 3;
        w.level.set_tile(HERE, Tile::Stairs { up: true });
        if floating {
            w.set_itimeout(Prop::Levitation, 50);
        }
        let (moves, potion) = (w.scheduler.turn, K::POT_LEVITATION);
        let (said, known) = drink(&mut w, potion, Buc::Cursed);
        assert_eq!((w.depth, known), (2, true), "{said:?}");
        assert_eq!(said.contains(&FLOAT.to_string()), !floating, "{said:?}");
        assert!(!said.contains(&HEAD.to_string()) && !said.contains(&PECULIAR.to_string()));
        assert_eq!(w.scheduler.turn, moves + 1); // one command
    }
}

// C: potion.c peffect_levitation
#[test]
fn a_levitation_lasts_by_its_blessing() {
    for (buc, lasts) in [(Buc::Blessed, 250 + 7), (Buc::Uncursed, 10 + 7)] {
        for had in [0, 30] {
            let mut w = hero();
            w.set_itimeout(Prop::Levitation, had);
            w.attach_raw(vec![7]);
            let (said, known) = drink(&mut w, K::POT_LEVITATION, buc);
            let line = if had == 0 { FLOAT } else { PECULIAR };
            assert_eq!((said, known), (vec![line.to_string()], had == 0));
            let now = intrinsic(&w, Prop::Levitation);
            assert_eq!(i64::from(now & TIMEOUT), had.max(1) + lasts - 1);
            assert_eq!(now & I_SPECIAL != 0, buc == Buc::Blessed); // `>` ends it
        }
    }
}

// C: potion.c peffect_invisibility
#[test]
fn a_cursed_invisibility_is_felt_before_it_passes() {
    let presence = "For some reason, you feel your presence is known.";
    for (buc, said) in [
        (Buc::Cursed, vec![presence, PECULIAR]),
        (Buc::Uncursed, vec![PECULIAR]),
        (Buc::Blessed, vec![PECULIAR]),
    ] {
        let (lines, known) = drink(&mut hero(), K::POT_INVISIBILITY, buc);
        assert_eq!(lines, said, "{buc:?}");
        assert!(!known);
    }
}

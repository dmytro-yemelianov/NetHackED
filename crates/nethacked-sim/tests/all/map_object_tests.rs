//! Pointing at an object from afar (C `pager.c` `object_from_map` and
//! `look_at_object`, `do_name.c` `namefloorobj`): what the hero is told is
//! what the map shows. C's lines and draws are quoted from recordings with the
//! oracle kit (`scripts/oracle`) of a hero at (10, 5) on a lit floor.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::ItemKindId as K;
use nethacked_sim::oracle::Draw;
use nethacked_sim::{ActionAst, Buc, Coord, SimulationWorld, Tile};

#[path = "support/pack_hero.rs"]
#[allow(dead_code)]
mod pack_hero;
use pack_hero::{act, hero, new_object};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// The hero of `pack_hero`, at (10, 5), with `quantity` unseen objects of
/// `kind` on the floor five columns east.
fn afar(kind: K, quantity: u32) -> (SimulationWorld, ItemId) {
    let mut w = hero();
    for (x, y) in (8..=16).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        w.level.set_tile(at(x, y), Tile::Room);
    }
    let id = new_object(&mut w, kind, ItemLocation::Floor(FAR), Buc::Uncursed, 0);
    w.arena.items[id].obj.dknown = false;
    w.arena.items[id].quantity = quantity;
    w.update_memory();
    (w, id)
}

const FAR: Coord = Coord { x: 15, y: 5 };

fn call_floor(w: &mut SimulationWorld, at: Coord) -> Vec<String> {
    let name = "x".into();
    act(w, ActionAst::CallFloor { name, at: Some(at) })
}

fn rnd2(result: i64) -> Draw {
    Draw {
        func: "rnd".into(),
        args: vec![2],
        result,
        site: "next_ident mkobj.c:521".into(),
    }
}

/// C draws the number of a made-up object for the look of the cursor and
/// again for the choice: `rng rnd(2)=1 @next_ident mkobj.c:521`, `msg a
/// potion`, `cmd key .`, `rng rnd(2)=2 @next_ident mkobj.c:521`, `msg You
/// don't know that potion well enough to name it.`
#[test]
fn an_unseen_stack_is_one_made_up_object() {
    for (kind, quantity, word) in [
        (K::POT_BOOZE, 3, "potion"),
        (K::RUBY, 2, "gem"),
        (K::WORTHLESS_GREEN_GLASS, 2, "gem"),
        (K::SPE_SLEEP, 2, "spellbook"),
    ] {
        let (mut w, id) = afar(kind, quantity);
        // the question would cost the draws of its answer: there is none
        w.attach_tape(Vec::new());
        assert_eq!(w.namefloorobj_prompt(Some(FAR)), None);

        w.attach_tape(vec![rnd2(1), rnd2(2)]);
        let line = format!("You don't know that {word} well enough to name it.");
        assert_eq!(call_floor(&mut w, FAR), [line]);
        assert_eq!(w.tape_left(), 0, "{word}");

        w.attach_tape(vec![rnd2(1)]);
        assert_eq!(w.look_at_object(FAR), Some(format!("a {word}")));
        assert_eq!(w.tape_left(), 0, "{word}");
        assert!(!w.arena.items[id].obj.dknown && w.oc_uname(kind).is_none());
    }
}

/// The map tells the type of everything else: the object is the real one.
#[test]
fn any_other_unseen_stack_is_itself() {
    for (kind, look, line) in [
        (
            K::SCR_FIRE,
            "some scrolls",
            "You don't know those scrolls well enough to name them.",
        ),
        (
            K::DART,
            "some darts",
            "Those darts can't be assigned a type name.",
        ),
        (
            K::LUCKSTONE,
            "some stones",
            "You don't know those stones well enough to name them.",
        ),
    ] {
        let (mut w, _) = afar(kind, 2);
        w.attach_tape(Vec::new());
        assert_eq!(w.look_at_object(FAR).as_deref(), Some(look));
        assert_eq!(call_floor(&mut w, FAR), [line]);
    }
}

/// Once seen up close the stack is itself from afar too, and can be called.
#[test]
fn a_seen_stack_is_itself_again() {
    let (mut w, id) = afar(K::POT_BOOZE, 3);
    w.observe_object(id);
    w.update_memory();
    w.attach_tape(Vec::new());
    let look = w.look_at_object(FAR).unwrap();
    assert!(
        look.starts_with("3 ") && look.ends_with(" potions"),
        "{look}"
    );
    assert!(w.namefloorobj_prompt(Some(FAR)).is_some());
    assert!(call_floor(&mut w, FAR).is_empty());
    assert_eq!(w.oc_uname(K::POT_BOOZE), Some("x"));
}

/// What a hallucinating hero's command says of the object at [`FAR`].
fn who_calls_her(w: &mut SimulationWorld) -> String {
    assert_eq!(w.namefloorobj_prompt(Some(FAR)), None);
    let said = call_floor(w, FAR);
    let [line] = &said[..] else {
        panic!("one line: {said:?}");
    };
    let (what, _) = line
        .split_once(" decides to call you \"")
        .or_else(|| line.split_once(" decide to call you \""))
        .unwrap_or_else(|| panic!("{line}"));
    what.to_string()
}

/// The map shows her a random object, and C makes one of that type. Four
/// recordings with a ring there: `msg The gem decides to call you ...`, `The
/// concave amulet ...`, `The set of gray dragon scales ...`, `The pronged
/// polearm ...`, with `next_ident` for the look and again for the choice, then
/// `roguename`.
#[test]
fn a_hallucinating_hero_is_not_told_what_lies_there() {
    let (mut w, id) = afar(K::RIN_ADORNMENT, 1);
    w.hero.afflictions.transient.hallucinating = 1000;
    let mut named = std::collections::BTreeSet::new();
    let (mut rings, mut plain) = (0, 0);
    for _ in 0..100 {
        let mut c = w.clone();
        c.rnd(2);
        c.rnd(2);
        if c.rn2(3) != 0 {
            c.rn2(2);
        }
        let what = who_calls_her(&mut w);
        rings += usize::from(what.ends_with(" ring"));
        plain += usize::from(state(&w) == state(&c));
        named.insert(what);
    }
    assert!(named.len() > 40, "{named:?}");
    // 28 of C's 463 types are rings
    assert!(rings < 20, "{rings} rings");
    // the few others are corpses and such, whose species is drawn too, and
    // the looks without a type
    assert!((80..100).contains(&plain), "{plain}");
    assert!(!w.arena.items[id].obj.dknown);
}

/// The draws to come.
fn state(w: &SimulationWorld) -> String {
    serde_json::to_string(&w.rng).unwrap()
}

/// C's `sobj_at`: an object of the type she sees, if one lies there, is named
/// itself, with no draw.
#[test]
fn a_type_she_sees_that_lies_there_is_the_real_one() {
    let (mut w, _) = afar(K::STATUE, 1);
    for kind in K::all().filter(|k| *k != K::STATUE) {
        let on_floor = ItemLocation::Floor(FAR);
        new_object(&mut w, kind, on_floor, Buc::Uncursed, 0);
    }
    w.update_memory();
    w.hero.afflictions.transient.hallucinating = 1000;
    let mut real = 0;
    for _ in 0..100 {
        let before = state(&w);
        w.look_at_object(FAR).unwrap();
        real += usize::from(state(&w) == before);
        w.rn2(2); // the next look is another one
    }
    // but for the 23 looks without a type
    assert!((85..100).contains(&real), "{real}");
}

/// The made-up object goes: nothing of it stays in the world.
#[test]
fn a_hallucinated_object_leaves_nothing_behind() {
    let (mut w, _) = afar(K::RIN_ADORNMENT, 1);
    w.hero.afflictions.transient.hallucinating = 1000;
    let left = |w: &SimulationWorld| {
        // the number of its timer stays taken, as C's svt.timer_id does
        (w.arena.items.len(), w.object_timers.entries().len())
    };
    let before = left(&w);
    for _ in 0..200 {
        w.look_at_object(FAR).unwrap();
    }
    assert_eq!(left(&w), before);
}

/// A statue in sight looks like a monster to her: `msg ettin zombie`, `cmd
/// key .`, `msg There doesn't seem to be any object there.`
#[test]
fn a_hallucinated_statue_is_no_object() {
    let (mut w, _) = afar(K::STATUE, 1);
    w.hero.afflictions.transient.hallucinating = 1000;
    let none = ["There doesn't seem to be any object there."];
    assert_eq!(call_floor(&mut w, FAR), none);
    assert_eq!(w.look_at_object(FAR), None);
    // nor is an empty square an object
    assert_eq!(call_floor(&mut w, at(14, 5)), none);
}

// F132: pager.c object_from_map (pager.c:343-345): a mimic posing as a corpse
// or a statue (has_mcorpsenm) is looked at as one of its species
#[test]
fn a_mimic_posing_as_a_corpse_or_a_statue_shows_its_species() {
    use nethacked_data::MonsterSpeciesId as M;
    for (kind, said) in [
        (K::CORPSE, "a newt corpse"),
        (K::STATUE, "a statue of a newt"),
    ] {
        let mut w = hero();
        let next = at(w.hero_coord().x + 1, w.hero_coord().y);
        w.level.set_tile(next, Tile::Room);
        let rec = nethacked_data::create_monster_record(M::GIANT_MIMIC, next, &mut w.rng.clone());
        let mimic = w.arena.spawn_actor(rec);
        let mon = &mut w.arena.actors[mimic].mon;
        mon.m_ap_type = nethacked_arena::MApType::Object;
        mon.mappearance = u32::from(kind.obj_index().c_otyp());
        mon.mcorpsenm = Some(i32::from(M::NEWT.0));
        w.update_memory();
        assert_eq!(w.look_at_object(next).as_deref(), Some(said));
        // a real one of the type under it is not what she looks at
        let real = new_object(&mut w, kind, ItemLocation::Floor(next), Buc::Uncursed, 0);
        w.arena.items[real].corpse_species =
            Some(nethacked_arena::CorpseSpecies::Vanilla("JACKAL".into()));
        w.update_memory();
        assert_eq!(w.look_at_object(next).as_deref(), Some(said));
    }
}

// F148, C: display.c display_monster: a mimic posing as a monster
// (`M_AP_MONSTER`) shows `monnum_to_glyph(mappearance)`, but what she
// remembers of the square is not that glyph (`disguise_glyph` has no monster).
#[test]
fn a_mimic_posing_as_a_monster_shows_that_species_and_is_not_remembered() {
    use nethacked_data::MonsterSpeciesId as M;
    let mut w = hero();
    let next = at(w.hero_coord().x + 1, w.hero_coord().y);
    w.level.set_tile(next, Tile::Room);
    let rec = nethacked_data::create_monster_record(M::GIANT_MIMIC, next, &mut w.rng.clone());
    let mimic = w.arena.spawn_actor(rec);
    assert_eq!(w.disguise_monster_glyph(mimic), None);
    let mon = &mut w.arena.actors[mimic].mon;
    mon.m_ap_type = nethacked_arena::MApType::Monster;
    mon.mappearance = u32::from(M::NEWT.0);
    let def = w.ruleset.monster_by_id(M::NEWT).unwrap();
    let want = (def.glyph, nethacked_data::monster_color(M::NEWT));
    assert_eq!(w.disguise_monster_glyph(mimic), Some(want));
    assert_eq!(w.disguise_glyph(mimic), None);
}

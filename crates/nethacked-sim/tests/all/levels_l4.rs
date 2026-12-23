//! Card L4: the monsters, the objects and the gold of a level file, each field and each form on
//! a file of its own. The draws are what C makes for the line, up to the making of the thing.

use nethacked_arena::{ActorId, ActorRecord, ActorSex, ItemId, ItemLocation, ItemRecord};
use nethacked_data::ItemKindId as K;
use nethacked_sim::oracle::{Draw, LevelMode};
use nethacked_sim::world::SimulationWorld;
use nethacked_types::{Alignment, Buc, Coord, Tile};

use super::oracle_levels::replay;

type Rolls<'a> = &'a [(&'a str, i64, i64)];

/// C's draws for the place of a thing the file gives none: `rn2` of the map's size.
const ANYWHERE: [(&str, i64, i64); 2] = [("rn2", 79, 10), ("rn2", 21, 5)];

/// `nhlib.lua` shuffles the three alignments before each file.
const SHUFFLE: [(&str, i64, i64); 2] = [("rn2", 3, 2), ("rn2", 2, 1)];

/// The file's {10, 5}: without a map its columns begin at 1.
const SPOT: Coord = Coord { x: 11, y: 5 };

/// A lit level of floor, then `text`; the draws after `rolls` are the engine's own.
fn load(text: &str, rolls: Rolls) -> Result<SimulationWorld, String> {
    let mut w = SimulationWorld::new_with_seed(5);
    let hero = w.player_id;
    w.arena.items.clear();
    w.arena.actors.retain(|id, _| id == hero);
    w.in_mklev = true;
    w.clear_level_structures();
    let draw = |&(func, arg, result): &(&str, i64, i64)| Draw {
        func: func.into(),
        args: vec![arg],
        result,
        site: "sp_lev.c".into(),
    };
    w.attach_open_tape(SHUFFLE.iter().chain(rolls).map(draw).collect());
    let head =
        r#"des.level_init({ style = "solidfill", fg = ".", lit = 1 }) des.level_flags("noflip")"#;
    let text = format!("{head}\n{text}");
    let loaded = w.load_level_text("t.lua", Some(&text), &mut Vec::new());
    loaded.map_err(|e| e.to_string())?;
    assert_eq!(w.tape_left(), 0, "{text}");
    Ok(w)
}

/// The one monster of the level.
fn monster(w: &SimulationWorld) -> (ActorId, &ActorRecord) {
    let others = w.arena.actors.iter().filter(|(id, _)| *id != w.player_id);
    let all: Vec<_> = others.collect();
    assert_eq!(all.len(), 1);
    all[0]
}

fn species(w: &SimulationWorld) -> String {
    monster(w).1.name.to_lowercase()
}

fn on_floor(w: &SimulationWorld) -> Vec<(ItemId, &ItemRecord)> {
    let floor = |(_, o): &(ItemId, &ItemRecord)| matches!(o.location, ItemLocation::Floor(_));
    w.arena.items.iter().filter(floor).collect()
}

/// The one object on the floor.
fn object(w: &SimulationWorld) -> (ItemId, &ItemRecord) {
    let all = on_floor(w);
    assert_eq!(all.len(), 1);
    all[0]
}

fn error(text: &str) -> String {
    load(text, &[])
        .map(drop)
        .expect_err("a mistake of the file")
}

#[test]
fn every_form_of_a_monster_with_a_place_makes_the_same() {
    // the sex by chance, then the alignment, which only a roamer uses
    let rolls = [("rn2", 2, 1), ("rn2", 3, 0)];
    for form in [
        r#"des.monster("jackal", 10, 5)"#,
        r#"des.monster("jackal", {10, 5})"#,
        r#"des.monster({ id = "jackal", coord = {10, 5} })"#,
        r#"des.monster({ id = "jackal", x = 10, y = 5 })"#,
    ] {
        let w = load(form, &rolls).unwrap();
        let mon = monster(&w).1;
        assert_eq!(
            (species(&w).as_str(), mon.coord),
            ("jackal", SPOT),
            "{form}"
        );
        assert_eq!(mon.sex, Some(ActorSex::Female));
    }
}

#[test]
fn a_monster_without_a_place_or_a_species_is_drawn() {
    let align = [("rn2", 3, 0)];
    let sex = [("rn2", 2, 1)];
    let w = load(
        r#"des.monster("jackal")"#,
        &[&sex[..], &align, &ANYWHERE].concat(),
    )
    .unwrap();
    assert_eq!(
        (species(&w).as_str(), monster(&w).1.coord),
        ("jackal", SPOT)
    );
    // no species: the place comes first; an unknown name still draws the sex
    load("des.monster()", &[&align[..], &ANYWHERE].concat()).unwrap();
    let unknown = [&sex[..], &align, &ANYWHERE].concat();
    load(r#"des.monster("no such thing")"#, &unknown).unwrap();
    for class in [
        r#"des.monster("F", 10, 5)"#,
        r#"des.monster({ class = "F", x = 10, y = 5 })"#,
    ] {
        let w = load(class, &align).unwrap();
        let def = w.ruleset.monster_for_actor(monster(&w).1).unwrap();
        assert_eq!((def.glyph, monster(&w).1.coord), ('F', SPOT));
    }
    assert!(error(r#"des.monster({ id = "no such thing" })"#).contains("Unknown monster id"));
}

#[test]
fn a_monster_has_each_field_of_its_table() {
    type Check = fn(&ActorRecord) -> bool;
    let fields: [(&str, Check); 18] = [
        ("peaceful = 1", |m| m.is_peaceful),
        ("peaceful = 0", |m| !m.is_peaceful),
        ("asleep = 1", |m| m.mon.msleeping),
        ("asleep = 0", |m| !m.mon.msleeping),
        (r#"name = "Rex""#, |m| {
            m.mon.mgivenname.as_deref() == Some("Rex")
        }),
        ("female = 1", |m| m.sex == Some(ActorSex::Female)),
        ("female = 0", |m| m.sex == Some(ActorSex::Male)),
        ("invisible = 1", |m| m.mon.minvis && m.mon.perminvis),
        ("cancelled = 1", |m| m.is_cancelled),
        ("revived = 1", |m| m.mon.mrevived),
        ("avenge = 1", |m| m.mon.mavenge),
        ("fleeing = 130", |m| m.is_fleeing && m.mon.mfleetim == 3),
        ("blinded = 5", |m| !m.mon.mcansee && m.mon.mblinded == 5),
        ("paralyzed = 6", |m| !m.mon.mcanmove && m.mon.mfrozen == 6),
        ("stunned = 1", |m| m.mon.mstun),
        ("confused = 1", |m| m.mon.mconf),
        ("m_lev_adj = 60", |m| m.level == 49),
        ("m_lev_adj = -60", |m| m.level == 0),
    ];
    for (field, holds) in fields {
        let text =
            format!(r#"des.monster({{ id = "jackal", x = 10, y = 5, group = 0, {field} }})"#);
        let w = load(&text, &[("rn2", 2, 0), ("rn2", 3, 0)]).unwrap();
        assert!(holds(monster(&w).1), "{field}");
    }
}

/// C's macro reads `noncoalignment(..)` up to three times, and each is a draw.
#[test]
fn an_alignment_of_the_file_makes_a_roamer() {
    let sex = ("rn2", 2, 0);
    let made = |align: &str, rolls: Rolls| {
        let text =
            format!(r#"des.monster({{ id = "Woodland-elf", x = 10, y = 5, align = "{align}" }})"#);
        let w = load(&text, &[&[sex][..], rolls].concat()).unwrap();
        species(&w)
    };
    for align in ["noalign", "law", "neutral", "chaos", "coaligned"] {
        assert_eq!(made(align, &[]), "woodland-elf");
    }
    // a hero that is neutral: 0 is lawful at the second draw
    assert_eq!(
        made("noncoaligned", &[("rn2", 2, 1), ("rn2", 2, 0)]),
        "woodland-elf"
    );
    let thrice = [("rn2", 2, 0), ("rn2", 2, 1), ("rn2", 2, 1)];
    assert_eq!(made("noncoaligned", &thrice), "woodland-elf");
}

/// The third draw of a non-coaligned mask can make it 3, which C reads as lawful.
#[test]
fn a_noncoaligned_altar_of_the_mask_3_is_lawful() {
    let thrice = [("rn2", 2, 0), ("rn2", 2, 1), ("rn2", 2, 0)];
    let text = r#"des.altar({ x = 10, y = 5, align = "noncoaligned", type = "altar" })"#;
    let w = load(text, &thrice).unwrap();
    let altar = w.level.get_tile(SPOT);
    assert!(
        matches!(altar, Tile::Altar { align, .. } if *align == Alignment::Lawful),
        "{altar:?}"
    );
}

#[test]
fn a_mimic_and_a_shapeshifter_take_the_look_of_the_file() {
    let made = |id: &str, look: &str| {
        let text =
            format!(r#"des.monster({{ id = "{id}", x = 10, y = 5, appear_as = "{look}" }})"#);
        load(&text, &[("rn2", 2, 0), ("rn2", 3, 0)]).unwrap()
    };
    let look = |w: &SimulationWorld| {
        let m = &monster(w).1.mon;
        (format!("{:?}", m.m_ap_type), m.mappearance)
    };
    let boulder = K::BOULDER.obj_index().c_otyp().into();
    assert_eq!(
        look(&made("giant mimic", "obj:boulder")),
        ("Object".into(), boulder)
    );
    assert_eq!(look(&made("giant mimic", "ter:fountain")).0, "Furniture");
    let w = made("giant mimic", "mon:newt");
    let newt = w
        .ruleset
        .monsters
        .iter()
        .position(|d| d.name.eq_ignore_ascii_case("newt"));
    assert_eq!(look(&w), ("Monster".into(), newt.unwrap() as u32));
    // the chameleon is a newt now, and can be a chameleon again
    let w = made("chameleon", "mon:newt");
    assert_eq!(species(&w), "newt");
    assert!(monster(&w).1.mon.cham.is_some());
    let bad = r#"des.monster({ id = "giant mimic", x = 10, y = 5, appear_as = "boulder" })"#;
    assert!(error(bad).contains("Unknown appear_as type"));
}

#[test]
fn an_inventory_of_the_file_takes_the_place_of_the_own_one() {
    let made = |keep: &str| {
        let text = format!(
            r#"des.monster({{ id = "soldier", x = 10, y = 5, {keep}
                inventory = function() des.object("dagger") des.object("helmet") end }})"#
        );
        load(&text, &[("rn2", 2, 0), ("rn2", 3, 0)]).unwrap()
    };
    let w = made("");
    let carried = w.minvent(monster(&w).0);
    let mut kinds: Vec<_> = carried.iter().map(|&o| w.otyp(o)).collect();
    kinds.sort();
    let mut asked = vec![Some(K::DAGGER), Some(K::HELMET)];
    asked.sort();
    assert_eq!(kinds, asked);
    // m_dowear at the end of the inventory: the helmet is on
    let worn = |o: &&ItemId| w.arena.items[**o].obj.owornmask != 0;
    assert!(carried
        .iter()
        .any(|o| worn(&o) && w.otyp(*o) == Some(K::HELMET)));
    assert!(on_floor(&w).is_empty());
    let w = made("keep_default_invent = true,");
    assert!(w.minvent(monster(&w).0).len() > 2);
}

/// A level file's player monster: C's `special` is false, so it has no name of a player.
#[test]
fn a_role_is_a_player_monster() {
    let w = load(r#"des.monster("valkyrie", 10, 5)"#, &[("rn2", 3, 0)]).unwrap();
    let (id, m) = monster(&w);
    assert!((1..=16).contains(&m.level) && m.hp > 30 && !m.is_peaceful);
    assert_eq!((m.hp, m.mon.mgivenname.as_deref()), (m.max_hp, None));
    assert!(!w.minvent(id).is_empty());
}

#[test]
fn every_form_of_an_object_with_a_place_makes_the_same() {
    for form in [
        r#"des.object("boulder", 10, 5)"#,
        r#"des.object("boulder", {10, 5})"#,
        r#"des.object({ id = "boulder", coord = {10, 5} })"#,
        r#"des.object({ id = "boulder", x = 10, y = 5 })"#,
    ] {
        let w = load(form, &[("rnd", 2, 1)]).unwrap();
        let (id, o) = object(&w);
        assert_eq!(
            (w.otyp(id), o.location.clone()),
            (Some(K::BOULDER), ItemLocation::Floor(SPOT)),
            "{form}"
        );
    }
    let w = load(r#"des.object("boulder")"#, &ANYWHERE).unwrap();
    assert_eq!(object(&w).1.location, ItemLocation::Floor(SPOT));
    load(
        "des.object()",
        &[&ANYWHERE[..], &[("rnd", 100, 1)]].concat(),
    )
    .unwrap();
    let w = load(r#"des.object("%", 10, 5)"#, &[]).unwrap();
    assert_eq!(object(&w).1.class.symbol(), '%');
    let w = load(
        r#"des.object({ class = "[", id = "helmet", x = 10, y = 5 })"#,
        &[],
    )
    .unwrap();
    assert_eq!(w.otyp(object(&w).0), Some(K::HELMET));
    assert!(error(r#"des.object("no such thing")"#).contains("Unknown object id"));
}

#[test]
fn an_object_has_each_field_of_its_table() {
    type Check = fn(&ItemRecord) -> bool;
    let fields: [(&str, &str, Check); 24] = [
        ("dagger", "spe = 5", |o| o.enchantment == 5),
        ("dagger", r#"spe = "random""#, |o| o.enchantment.abs() < 5),
        ("dagger", r#"buc = "blessed""#, |o| o.buc == Buc::Blessed),
        ("dagger", r#"buc = "cursed""#, |o| o.buc == Buc::Cursed),
        ("dagger", r#"buc = "uncursed""#, |o| o.buc == Buc::Uncursed),
        ("dagger", r#"buc = "not-cursed""#, |o| o.buc != Buc::Cursed),
        ("dagger", r#"buc = "not-uncursed""#, |o| {
            o.buc != Buc::Uncursed
        }),
        ("dagger", r#"buc = "not-blessed""#, |o| {
            o.buc != Buc::Blessed
        }),
        ("dagger", "eroded = 6", |o| {
            (o.erosion, o.obj.oeroded2) == (2, 1)
        }),
        ("dagger", "eroded = -1", |o| o.proofed && o.erosion == 0),
        ("dagger", "greased = 1", |o| o.obj.greased),
        ("dagger", "quantity = 7", |o| {
            o.quantity == 7 && o.weight == 70
        }),
        ("chest", "locked = 1", |o| o.locked),
        ("chest", "locked = 0", |o| !o.locked),
        ("chest", "broken = 1", |o| o.obj.obroken && !o.locked),
        ("chest", "trapped = 0", |o| !o.trapped),
        ("chest", "trapped = 1, trap_known = 1", |o| {
            o.trapped && o.trap_known
        }),
        ("wand of digging", "recharged = 3", |o| o.recharged == 3),
        ("oil lamp", "lit = 1", |o| o.obj.lamplit),
        ("tin", r#"montype = "spinach""#, |o| o.enchantment == 1),
        ("tin", r#"montype = "empty""#, |o| {
            o.corpse_species.is_none()
        }),
        ("egg", r#"montype = "chickatrice", laid_by_you = 1"#, |o| {
            o.enchantment == 1
        }),
        (
            "statue",
            r#"montype = "newt", historic = 1, male = 1"#,
            |o| o.enchantment == 6,
        ),
        ("corpse", r#"montype = "gnome king", female = 1"#, |o| {
            o.enchantment == 1
        }),
    ];
    for (id, field, holds) in fields {
        let text = format!(r#"des.object({{ id = "{id}", x = 10, y = 5, {field} }})"#);
        let w = load(&text, &[]).unwrap();
        assert!(holds(object(&w).1), "{id} {field}: {:?}", object(&w).1);
    }
    for (field, why) in [
        (r#"montype = "no such""#, "Unknown montype"),
        (
            r#"spe = "many""#,
            r#"Expected integer or "random" for "spe""#,
        ),
    ] {
        let text = format!(r#"des.object({{ id = "statue", x = 10, y = 5, {field} }})"#);
        assert!(error(&text).contains(why), "{field}");
    }
}

/// `quantity` is a stack, or several objects of a kind that makes none.
#[test]
fn several_objects_that_do_not_stack_are_made_one_by_one() {
    let w = load(
        r#"des.object({ id = "boulder", x = 10, y = 5, quantity = 3 })"#,
        &[],
    )
    .unwrap();
    assert_eq!(on_floor(&w).len(), 3);
}

#[test]
fn an_object_has_the_name_and_a_named_artifact_is_one() {
    let w = load(
        r#"des.object({ id = "dagger", x = 10, y = 5, name = "Fang" })"#,
        &[],
    )
    .unwrap();
    assert_eq!(object(&w).1.artifact_id, None);
    assert_eq!(object(&w).1.obj.oname.as_deref(), Some("Fang"));
    let text = r#"des.object({ id = "luckstone", x = 10, y = 5, buc = "blessed", spe = 0,
                               name = "The Heart of Ahriman" })"#;
    let w = load(text, &[]).unwrap();
    assert!(object(&w).1.artifact_id.is_some());
    assert_eq!(object(&w).1.buc, Buc::Blessed);
}

#[test]
fn the_contents_of_the_file_fill_a_box_and_a_box_in_it() {
    let text = r#"des.object({ id = "chest", x = 10, y = 5, contents = function()
            des.object("sack")
            des.object({ id = "sack", contents = function() des.object("dagger") end })
            des.object("helmet")
        end })
        des.object("boulder", 12, 5)"#;
    let w = load(text, &[]).unwrap();
    assert_eq!(on_floor(&w).len(), 2, "the boulder is in no box");
    let find = |k| {
        w.arena
            .items
            .iter()
            .find(|(id, _)| w.otyp(*id) == Some(k))
            .unwrap()
    };
    let inside = |id, o: &ItemRecord| o.location == ItemLocation::InContainer(id);
    let chest = find(K::CHEST).0;
    assert_eq!(
        w.arena.items.values().filter(|o| inside(chest, o)).count(),
        3
    );
    let ItemLocation::InContainer(sack) = find(K::DAGGER).1.location else {
        panic!("the dagger lies outside");
    };
    assert_eq!(w.otyp(sack), Some(K::SACK));
    // `contents` that is no function is an empty box
    let w = load(
        r#"des.object({ id = "chest", x = 10, y = 5, contents = 0 })"#,
        &[],
    )
    .unwrap();
    assert_eq!(w.arena.items.len(), 1);
}

#[test]
fn a_buried_object_is_not_on_the_floor() {
    let text = r#"des.object({ id = "dagger", x = 10, y = 5, buried = true })"#;
    let w = load(text, &[]).unwrap();
    assert!(on_floor(&w).is_empty());
    assert_eq!(w.arena.items.len(), 1);
}

#[test]
fn gold_has_the_amount_and_the_place_of_each_form() {
    for (form, rolls, amount) in [
        ("des.gold(500, 10, 5)", &[][..], 500),
        ("des.gold(500, {10, 5})", &[], 500),
        ("des.gold({ amount = 500, x = 10, y = 5 })", &[], 500),
        ("des.gold({ amount = 500, coord = {10, 5} })", &[], 500),
        (
            "des.gold()",
            &[ANYWHERE[0], ANYWHERE[1], ("rnd", 200, 42)],
            42,
        ),
    ] {
        let w = load(form, rolls).unwrap();
        let (id, gold) = object(&w);
        assert_eq!(
            (w.otyp(id), gold.quantity),
            (Some(K::GOLD_PIECE), amount),
            "{form}"
        );
        assert_eq!(gold.location, ItemLocation::Floor(SPOT), "{form}");
        assert_eq!(*w.level.get_tile(SPOT), Tile::Room);
    }
    assert!(error("des.gold(1, 2)").contains("Wrong parameters"));
}

/// Where the draws of a file part for a gap that is no stub: the file (empty: any), C's place
/// and what the engine has not.
const OWED: [(&str, &str, &str); 8] = [
    (
        "",
        "makemon.c:1666",
        "qt_montype, the quest's own monsters (M7)",
    ),
    (
        "juiblex",
        "makemon.c:1716",
        "temperature_shift by the level's flag",
    ),
    (
        "Sam-strt",
        "sp_lev.c:1233",
        "a Samurai's lacquered armor (M8)",
    ),
    ("Arc-filb", "trap.c:450", "the hole of a quest level"),
    (
        "Wiz-loca",
        "sp_lev.c:1786",
        "a room of flood_fill_rm has no walls yet",
    ),
    (
        "medusa-2",
        "flip_level_rnd sp_lev.c:977",
        "a room of flood_fill_rm has no squares yet (card M2)",
    ),
    ("medusa-4", "flip_level_rnd sp_lev.c:977", "the same"),
    (
        "earth",
        "mkobj.c:521",
        "a minotaur's wand on the Plane of Earth (M6c)",
    ),
];

/// What differs in a file whose draws agree, and is no stub's: the file and the difference.
const LEFT: [(&str, &str, &str); 2] = [
    (
        "bigrm-3",
        "sq 17,9 pile[0].spe",
        "a wand of nothing: C's game drew its oc_dir",
    ),
    (
        "minend-1",
        "",
        "the flip before the walls are made moves everything",
    ),
];

/// Whether the difference is what an entered stub leaves out: the walls' kinds, the squares
/// and doors of an irregular room, or what is set after the file.
fn of_a_stub(diff: &str, stubs: &[(&'static str, usize)]) -> bool {
    let entered = |name| stubs.iter().any(|s| s.0 == name);
    let (what, sides) = diff.split_once(": ").unwrap_or((diff, ""));
    let Some(square) = what.strip_prefix("sq ") else {
        let of_room = what.starts_with("room ") || what == "doors";
        let after = [
            "flags.graveyard",
            "flags.has_town",
            "updest",
            "dndest",
            "stairs",
        ];
        return (of_room && entered("flood_fill_rm"))
            || (after.contains(&what) && entered("fixup_special"));
    };
    let fields = square.split_once(' ').map_or("", |s| s.1);
    let only = |of: &[&str]| fields.split(',').all(|f| of.contains(&f));
    let typs = sides.split("typ=").skip(1);
    let typs = typs.map(|t| t.split(' ').next().and_then(|t| t.parse::<u8>().ok()));
    let typs: Vec<u8> = typs.flatten().collect();
    let walls = typs.iter().all(|t| *t <= 12);
    let made = typs.first() == typs.last() || walls;
    let portal = ["trap", "trap.dnum", "trap.dlevel", "trap.launch"];
    (only(&["typ"]) && walls && entered("wallification"))
        || (only(&["typ"]) && typs == [25, 26] && entered("fixup_special"))
        || (only(&portal) && entered("fixup_special"))
        || (made
            && only(&["typ", "roomno", "edge", "lit", "nondiggable"])
            && entered("flood_fill_rm"))
}

/// Every level of `splev-<name>` draws as C for `least` draws, and up to a stub or a gap that
/// has an owner. Where no more than the last region of the file is missing, the level is C's
/// too, but for what the stubs leave out: every monster, object, trap and engraving agrees.
#[track_caller]
pub(super) fn assert_agrees(name: &str, least: usize) {
    for made in replay(&format!("splev-{name}"), LevelMode::Load) {
        let (n, all) = (made.compared, made.c_draws);
        assert!(
            made.panic.is_none() && n >= least,
            "{name}: {n}: {:?}",
            made.parted
        );
        let of = |file: &str| file.is_empty() || file == name;
        if n + 2 >= all {
            let left = |d: &&String| {
                let known = |l: &(&str, &str, &str)| of(l.0) && d.contains(l.1);
                !of_a_stub(d, &made.stubs) && !LEFT.iter().any(known)
            };
            let left: Vec<_> = made.diffs.iter().filter(left).collect();
            assert!(left.is_empty(), "{name}: {left:#?}");
        }
        if let (Some(at), Err(why)) = (&made.parted, made.verdict()) {
            let owed = |o: &(&str, &str, &str)| of(o.0) && at.contains(o.1);
            assert!(OWED.iter().any(owed), "{name}: {why}");
        }
    }
}

/// The files that are not in the lists of L2 and L3.
#[test]
fn the_other_files_draw_as_c() {
    for (name, least) in [
        ("astral", 2223),
        ("oracle", 1985),
        ("bigrm-2", 3542),
        ("bigrm-3", 3289),
        ("bigrm-4", 3438),
        ("bigrm-5", 3479),
        ("bigrm-6", 3624),
        ("bigrm-7", 3728),
        ("bigrm-7-flip1", 3856),
        ("bigrm-8", 3310),
        ("bigrm-9", 2805),
        ("bigrm-12", 3520),
        ("bigrm-13", 3483),
        ("soko1-2", 157),
        ("air", 1852),
        ("water", 661),
        ("earth", 1469),
        ("medusa-1", 4343),
        ("medusa-1-flip3", 7982),
        ("medusa-2", 5558),
        ("medusa-3", 2831),
        ("medusa-4", 3468),
    ] {
        assert_agrees(name, least);
    }
}

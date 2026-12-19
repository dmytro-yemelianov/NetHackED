//! M5b D1: the handlers of fire, cold, shock, acid, rust, corrosion, decay,
//! disenchantment and energy drain (uhitm.c), and what they do to armor and
//! the pack: `erode_obj`, `erode_armor`, `destroy_items` (trap.c, zap.c).

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{CharacterConfig, ItemKindId as K, RaceId, RoleId};
use nethacked_sim::elements::ErodeType;
use nethacked_sim::mhitm_ad::MhitmData;
use nethacked_sim::oracle::{
    self, load_mhitm_table, replay_calls, replay_mhitm, CallArgs, CallOutcome, CallRet, Draw,
};
use nethacked_sim::{Buc, GameEvent, Gender, SimulationWorld, WornMask, ALL_WORN};
use nethacked_types::{Attack, AttackType, DamageType, Locale};

/// C's `adtyp` of a handler of D1.
fn d1_type(handler: &str) -> Option<DamageType> {
    Some(match handler {
        "fire" => DamageType::Fire,
        "cold" => DamageType::Cold,
        "elec" => DamageType::Elec,
        "acid" => DamageType::Acid,
        "rust" => DamageType::Rust,
        "corr" => DamageType::Corrode,
        "dcay" => DamageType::Decay,
        "ench" => DamageType::Disenchant,
        "dren" => DamageType::DrainEnergy,
        _ => return None,
    })
}

/// Replays every row of `handlers` through `mhitm_adtyping`; the rows that differ, with why.
pub(crate) fn replay_rows(handlers: fn(&str) -> Option<DamageType>) -> (usize, Vec<String>) {
    let rows = load_mhitm_table();
    let (mut n, mut bad) = (0, Vec::new());
    for row in rows.iter() {
        let Some(ad) = handlers(&row.handler) else {
            continue;
        };
        n += 1;
        let report = replay_mhitm(row, |w, r| {
            let (magr, mdef) = (r.magr_in(w), r.mdef_in(w));
            let mut mhm = r.mhm_before();
            let mut events = Vec::new();
            w.mhitm_adtyping(magr, &r.attack(ad), mdef, &mut mhm, &mut events);
            (mhm, events)
        });
        if report.agreed != 1 {
            let why = report.summary();
            bad.push(format!(
                "case {} {} {} mc={} resist={}: {why}",
                row.case, row.handler, row.branch, row.mc as u8, row.resist as u8
            ));
        }
    }
    (n, bad)
}

#[test]
fn the_mhitm_rows_of_the_nine_handlers_agree_with_c() {
    let (n, bad) = replay_rows(d1_type);
    assert_eq!(n, 9 * 12);
    assert!(
        bad.is_empty(),
        "{} of {n} rows differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

/// A Valkyrie alone, with nothing worn or wielded.
pub(crate) fn naked() -> SimulationWorld {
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
    w.find_ac();
    w
}

pub(crate) fn carry(w: &mut SimulationWorld, kind: K, quan: u32) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = w
        .ruleset
        .create_item_record_by_id(kind, at, Buc::Uncursed)
        .unwrap();
    item.quantity = quan;
    w.arena.spawn_item(item)
}

pub(crate) fn draw(func: &str, args: &[i64], result: i64) -> Draw {
    let (func, args, site) = (func.to_string(), args.to_vec(), String::new());
    Draw {
        func,
        args,
        result,
        site,
    }
}

pub(crate) fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

fn hp(w: &SimulationWorld) -> u32 {
    w.arena.actors[w.player_id].hp
}

/// C zap.c destroy_items with 10 points of fire: two stacks; each potion and
/// scroll goes on `!rn2(3)`; the boiled potions hurt `rnd(6)`, the burnt
/// scrolls 1, and each hurt exercises Str down (`rn2(2)`).
#[test]
fn fire_burns_scrolls_and_boils_potions_as_c_counts() {
    let mut w = naked();
    let potions = carry(&mut w, K::POT_FRUIT_JUICE, 3);
    let scrolls = carry(&mut w, K::SCR_LIGHT, 2);
    let before = hp(&w);
    // zap.c:5999: 10 % 5 > rn2(5) is false, the limit is 10 / 5 = 2 stacks
    let mut tape = vec![draw("rn2", &[5], 4)];
    for id in w.invent() {
        if id == potions {
            tape.push(draw("rnd", &[6], 5));
            tape.extend([0, 1, 0].map(|r| draw("rn2", &[3], r)));
            tape.push(draw("rn2", &[2], 1));
        } else if id == scrolls {
            tape.extend([0, 0].map(|r| draw("rn2", &[3], r)));
            tape.push(draw("rn2", &[2], 0));
        }
    }
    w.attach_tape(tape);
    let mut events = Vec::new();
    let pid = w.player_id;
    let dmg = w.destroy_items(pid, DamageType::Fire, 10, &mut events);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(dmg, 6);
    assert_eq!(w.arena.items[potions].quantity, 1);
    assert!(!w.invent().contains(&scrolls));
    assert_eq!(hp(&w), before - 6);
    let said = lines(&events);
    let potion_line = said
        .iter()
        .find(|l| l.ends_with(" boil and explode!"))
        .unwrap();
    assert!(potion_line.starts_with("Some of your "), "{said:?}");
    let scroll_line = said
        .iter()
        .find(|l| l.ends_with(" catch fire and burn!"))
        .unwrap();
    assert!(scroll_line.starts_with("Both of your "), "{said:?}");
}

/// C trap.c erode_obj and grease_protect: grease stops the rust each time,
/// and dissolves on `!rn2(2)`.
#[test]
fn greased_armor_does_not_rust() {
    let mut w = naked();
    let mail = carry(&mut w, K::PLATE_MAIL, 1);
    w.arena.items[mail].obj.greased = true;
    w.setworn(Some(mail), WornMask::W_ARM);
    let pid = w.player_id;
    let here = w.hero_coord();
    let rustie = w.spawn_monster_by_name("rust monster", here).unwrap();
    let touch = Attack {
        at: AttackType::Touch,
        ad: DamageType::Rust,
        n: 0,
        d: 0,
    };
    // uhitm.c:137 rn2(5) picks the body; trap.c:377 rn2(2) keeps the grease, then not
    for keeps in [1, 0] {
        w.attach_tape(vec![draw("rn2", &[5], 1), draw("rn2", &[2], keeps)]);
        let mut mhm = MhitmData::default();
        let mut events = Vec::new();
        w.mhitm_adtyping(rustie, &touch, pid, &mut mhm, &mut events);
        assert_eq!(w.tape_left(), 0);
        let said = lines(&events);
        assert!(
            said.contains(&"Your plate mail is protected by the layer of grease!".into()),
            "{said:?}"
        );
        assert_eq!(
            said.contains(&"The grease dissolves.".into()),
            keeps == 0,
            "{said:?}"
        );
        assert_eq!(w.arena.items[mail].erosion, 0);
        assert_eq!(w.arena.items[mail].obj.greased, keeps == 1);
    }
}

/// C uhitm.c mhitm_ad_dcay on the hero: the leather armor rots one step
/// (`oeroded2`).
#[test]
fn a_brown_pudding_rots_leather() {
    let mut w = naked();
    let armor = carry(&mut w, K::LEATHER_ARMOR, 1);
    w.setworn(Some(armor), WornMask::W_ARM);
    let pid = w.player_id;
    let here = w.hero_coord();
    let pudding = w.spawn_monster_by_name("brown pudding", here).unwrap();
    let bite = Attack {
        at: AttackType::Bite,
        ad: DamageType::Decay,
        n: 0,
        d: 0,
    };
    // uhitm.c:137 rn2(5): 0 finds no helmet, 1 the body
    w.attach_tape(vec![draw("rn2", &[5], 0), draw("rn2", &[5], 1)]);
    let mut mhm = MhitmData::default();
    let mut events = Vec::new();
    w.mhitm_adtyping(pudding, &bite, pid, &mut mhm, &mut events);
    assert_eq!(w.tape_left(), 0);
    let said = lines(&events);
    assert!(
        said.contains(&"Your leather armor rots!".into()),
        "{said:?}"
    );
    assert_eq!(w.arena.items[armor].obj.oeroded2, 1);
    assert_eq!(w.arena.items[armor].erosion, 0);
}

/// C zap.c drain_item (zap.c:1430-1433, :1450): a worn ring of protection
/// that loses a point leaves `u.uac` to the move loop's `find_ac`.
#[test]
fn a_drained_ring_of_protection_changes_the_armor_class_on_the_next_turn() {
    let mut w = naked();
    let ring = carry(&mut w, K::RIN_PROTECTION, 1);
    w.arena.items[ring].enchantment = 1;
    w.setworn(Some(ring), WornMask::W_RINGL);
    w.find_ac();
    let (pid, ac) = (w.player_id, w.arena.actors[w.player_id].ac);
    let here = w.hero_coord();
    let disenchanter = w.spawn_monster_by_name("disenchanter", here).unwrap();
    let claw = Attack {
        at: AttackType::Claw,
        ad: DamageType::Disenchant,
        n: 4,
        d: 4,
    };
    // the cancellation roll, rn2(5) 2 for the left ring, obj_resists
    let tape = [("rn2", 10, 9), ("rn2", 5, 2), ("rn2", 100, 99)];
    w.attach_tape(tape.iter().map(|(f, a, r)| draw(f, &[*a], *r)).collect());
    let mut events = Vec::new();
    let mut mhm = MhitmData::default();
    w.mhitm_adtyping(disenchanter, &claw, pid, &mut mhm, &mut events);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.arena.items[ring].enchantment, 0);
    assert_eq!(w.arena.actors[pid].ac, ac, "{:?}", lines(&events));
    w.find_ac();
    assert_eq!(w.arena.actors[pid].ac, ac + 1);
}

/// The attack scenes, whose `@calls` will hold `erode_obj` and `destroy_items`.
const SCENES: [&str; 25] = [
    "hit-corr",
    "hit-dcay",
    "hit-drli",
    "hit-drst",
    "hit-ench",
    "hit-fire",
    "hit-heal",
    "hit-legs",
    "hit-phys",
    "hit-plys",
    "hit-rust",
    "hit-sgld",
    "hit-slee",
    "hit-slim",
    "hit-stck",
    "hit-ston",
    "hit-were",
    "ray-acid",
    "ray-cold",
    "ray-elec",
    "ray-fire",
    "ray-poison",
    "ray-sleep",
    "boom-sphere",
    "boom-gas",
];

/// Replays `function` in every scene; the calls, and the summaries of those that differ.
fn replay_scenes(
    function: &str,
    f: fn(&mut SimulationWorld, &CallArgs) -> CallOutcome,
) -> (usize, Vec<String>) {
    let (mut calls, mut bad) = (0, Vec::new());
    for name in SCENES {
        let r = replay_calls(&oracle::load(name), function, f);
        calls += r.calls;
        if r.agreed != r.calls {
            bad.push(format!("{name}: {}", r.summary()));
        }
    }
    (calls, bad)
}

#[test]
fn the_calls_of_erode_obj_in_the_attack_scenes_agree_with_c() {
    let (calls, bad) = replay_scenes("erode_obj", |w, a| {
        let o_id = a.int("obj") as u32;
        let mut events = Vec::new();
        // C erode_obj: `if (!otmp) return ER_NOTHING;` (burnarmor's empty slots)
        let Some((item, _)) = w.arena.items.iter().find(|(_, i)| i.obj.o_id == o_id) else {
            assert_eq!(o_id, 0, "the object");
            return CallOutcome::new(CallRet::Int(0), events);
        };
        let kind = match a.int("type") {
            0 => ErodeType::Burn,
            1 => ErodeType::Rust,
            2 => ErodeType::Rot,
            _ => ErodeType::Corrode,
        };
        // C's `ostr` is not in the call. erode_armor and acid_damage give
        // `xname`, which `None` gives too; burnarmor (trap.c) calls a
        // shield "wooden shield", the only slot it burns in these scenes.
        let shield = w.worn_in(ArmorSlot::Shield) == Some(item);
        let ostr = (kind == ErodeType::Burn && shield).then_some("wooden shield");
        let r = w.erode_obj(item, ostr, kind, a.int("ef_flags") as u32, &mut events);
        CallOutcome::new(CallRet::Int(r as i64), events)
    });
    assert!(calls > 0, "no scene calls erode_obj");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_calls_of_destroy_items_in_the_attack_scenes_agree_with_c() {
    let (calls, bad) = replay_scenes("destroy_items", |w, a| {
        let victim = a.mon.unwrap_or(w.player_id);
        let dmgtyp = match a.int("dmgtyp") {
            0 => DamageType::Phys,
            2 => DamageType::Fire,
            3 => DamageType::Cold,
            6 => DamageType::Elec,
            n => panic!("destroy_items of AD {n}"),
        };
        let mut events = Vec::new();
        let r = w.destroy_items(victim, dmgtyp, a.int("dmg_in") as i32, &mut events);
        CallOutcome::new(CallRet::Int(i64::from(r)), events)
    });
    assert!(calls > 0, "no scene calls destroy_items");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

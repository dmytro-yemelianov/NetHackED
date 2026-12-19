//! M2 closeout K1, checked against C: the exercise sites of monster hits
//! (uhitm.c mhitm_ad_acid, mhitm_ad_plys, mhitm_ad_famn, mhitm_ad_heal;
//! mhitu.c u_slow_down), done_in_by's killer forms (end.c done_in_by,
//! priest.c priestname) and the occupation interrupts of breath (zap.c
//! dobuzz), gaze (mhitu.c gazemu), theft (steal.c steal) and spells
//! (mcastu.c castmu). The draws are C's, from a tape.

use nethacked_arena::{ActorId, ActorSex, ItemLocation};
use nethacked_data::{create_monster_record, ItemKindId, MonsterSpeciesId, RoleId};
use nethacked_dungeon::room::{Rect, Room, RoomType};
use nethacked_types::{
    Alignment, Attack, AttackType, BranchId, Buc, Coord, DamageType, Locale, Tile,
};

use crate::actions::stairs::SANCTUM_DEPTH;
use crate::mhitm_ad::MhitmData;

/// The damage and the done flag a handler left, as `hero_ad_effect` gave them.
struct HeroAttackEffect {
    damage: u32,
    attacker_done: bool,
}
use crate::attributes::Attr;
use crate::end::EndHow;
use crate::occupation::Occupation;
use crate::oracle;
use crate::world::SimulationWorld;
use crate::GameEvent;

fn tape(text: &str) -> Vec<oracle::Draw> {
    oracle::draws(&oracle::parse(text).expect("tape"))
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// A Valkyrie alone on lit floor, no armour, no weapon.
fn world() -> SimulationWorld {
    let mut w = SimulationWorld::new_with_seed(7);
    w.locale = Locale::En;
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, crate::ALL_WORN);
    w.set_dressing(None);
    w.set_uwep(None);
    w.hero.polymorph = None;
    w.role_id = Some(RoleId::Valkyrie);
    let at = w.arena.actors[pid].coord;
    for dx in 0..6 {
        w.level
            .set_tile(Coord::new_unchecked(at.x + dx, at.y), Tile::Room);
    }
    let p = &mut w.arena.actors[pid];
    (p.hp, p.max_hp) = (500, 500);
    w
}

fn spawn(w: &mut SimulationWorld, id: MonsterSpeciesId, dx: usize) -> ActorId {
    let at = w.arena.actors[w.player_id].coord;
    let at = Coord::new_unchecked(at.x + dx, at.y);
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    w.arena.spawn_actor(create_monster_record(id, at, &mut rng))
}

fn hit(w: &mut SimulationWorld, mon: ActorId, ad: DamageType) -> (Vec<String>, HeroAttackEffect) {
    let attack = Attack {
        at: AttackType::Touch,
        ad,
        n: 1,
        d: 6,
    };
    let mut events = Vec::new();
    let mut mhm = MhitmData {
        damage: 4,
        ..Default::default()
    };
    let hero = w.player_id;
    w.mhitm_adtyping(mon, &attack, hero, &mut mhm, &mut events);
    let effect = HeroAttackEffect {
        damage: mhm.damage.max(0) as u32,
        attacker_done: mhm.done,
    };
    (lines(&events), effect)
}

fn exe(w: &SimulationWorld, a: Attr) -> i8 {
    w.progress.attr_exercise[a.index()]
}

#[test]
fn acid_burns_and_abuses_strength() {
    let mut w = world();
    let m = spawn(&mut w, MonsterSpeciesId::JACKAL, 1);
    w.attach_tape(tape(
        "rng rn2(3)=0 @mhitm_ad_acid uhitm.c:2753\nrng rn2(2)=1 @exercise attrib.c:509",
    ));
    let (log, effect) = hit(&mut w, m, DamageType::Acid);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(
        log,
        [
            "The jackal touches you!",
            "You're covered in acid!  It burns!"
        ]
    );
    assert_eq!((effect.damage, exe(&w, Attr::Str)), (4, -1));

    // A cancelled monster's acid does nothing and draws nothing.
    w.arena.actors[m].is_cancelled = true;
    w.attach_tape(Vec::new());
    let (log, effect) = hit(&mut w, m, DamageType::Acid);
    assert!(log == ["The jackal touches you!"] && effect.damage == 0);
}

#[test]
fn paralysis_freezes_abuses_dex_and_says_you_can_move_again() {
    let mut w = world();
    let m = spawn(&mut w, MonsterSpeciesId::JACKAL, 1);
    w.attach_tape(tape(
        "rng rn2(3)=0 @mhitm_ad_plys uhitm.c:3446\n\
         rng rn2(10)=9 @mhitm_mgc_atk_negated uhitm.c:87\n\
         rng rnd(10)=2 @mhitm_ad_plys uhitm.c:3456\n\
         rng rn2(2)=1 @exercise attrib.c:509",
    ));
    let (log, _) = hit(&mut w, m, DamageType::Paralyze);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(
        log,
        ["The jackal touches you!", "You are frozen by the jackal!"]
    );
    assert_eq!(w.hero.afflictions.transient.helpless, 2);
    assert_eq!(exe(&w, Attr::Dex), -1);
    // C `gm.multi >= 0`: a helpless hero is not frozen again, no draw.
    w.attach_tape(Vec::new());
    assert_eq!(
        hit(&mut w, m, DamageType::Paralyze).0,
        ["The jackal touches you!"]
    );
    let mut events = Vec::new();
    w.advance_multi(&mut events);
    w.advance_multi(&mut events);
    assert_eq!(lines(&events), ["You can move again."]);
}

#[test]
fn slowing_takes_intrinsic_speed_and_abuses_dex() {
    let mut w = world();
    let m = spawn(&mut w, MonsterSpeciesId::JACKAL, 1);
    w.set_intrinsic(
        nethacked_data::Prop::Fast,
        nethacked_data::props::intrinsic::FROMOUTSIDE,
    );
    w.attach_tape(tape(
        "rng rn2(10)=9 @mhitm_mgc_atk_negated uhitm.c:87\n\
         rng rn2(4)=0 @mhitm_ad_slow uhitm.c:3690\n\
         rng rn2(2)=1 @exercise attrib.c:509",
    ));
    let (log, _) = hit(&mut w, m, DamageType::Slow);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(log, ["The jackal touches you!", "You slow down."]);
    assert!(!w.fast());
    assert_eq!(exe(&w, Attr::Dex), -1);
}

#[test]
fn famine_shrivels_abuses_con_and_starves_unless_fainted() {
    let mut w = world();
    let m = spawn(&mut w, MonsterSpeciesId::FAMINE, 1);
    w.player_nutrition = 900;
    // No negation draw (C has none): exercise, then morehungry(rn1(40, 40)).
    w.attach_tape(tape(
        "rng rn2(2)=1 @exercise attrib.c:509\nrng rn2(40)=7 @mhitm_ad_famn uhitm.c:3795",
    ));
    let (log, effect) = hit(&mut w, m, DamageType::Famine);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(log, ["Famine reaches out, and your body shrivels."]);
    assert_eq!((effect.damage, exe(&w, Attr::Con)), (4, -1));
    assert_eq!(w.player_nutrition, 900 - 47);
    // Fainted: no more hunger.
    w.moveloop.fainted = true;
    w.attach_tape(tape("rng rn2(2)=0 @exercise attrib.c:509"));
    hit(&mut w, m, DamageType::Famine);
    assert_eq!((w.tape_left(), w.player_nutrition), (0, 853));
}

#[test]
fn a_nurse_heals_a_bare_hero_and_exercises_str_and_con() {
    let mut w = world();
    let nurse = spawn(&mut w, MonsterSpeciesId::NURSE, 1);
    w.progress.attr_base[Attr::Str.index()] = 10; // rn2(19) = 18 > Str
    let p = &mut w.arena.actors[w.player_id];
    (p.hp, p.max_hp, p.level) = (10, 20, 1);
    (w.hero.base_hp, w.hero.base_max_hp) = (10, 20);
    w.attach_tape(tape(
        "rng rnd(7)=5 @mhitm_ad_heal uhitm.c:4334\n\
         rng rn2(7)=0 @mhitm_ad_heal uhitm.c:4335\n\
         rng d(2,10)=17 @mhitm_ad_heal uhitm.c:4337\n\
         rng rn2(13)=4 @mhitm_ad_heal uhitm.c:4342\n\
         rng rn2(3)=0 @mhitm_ad_heal uhitm.c:4348\n\
         rng rn2(19)=18 @exercise attrib.c:509\n\
         rng rn2(3)=1 @mhitm_ad_heal uhitm.c:4350\n\
         rng rn2(33)=5 @mhitm_ad_heal uhitm.c:4361",
    ));
    let (log, effect) = hit(&mut w, nurse, DamageType::Heal);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(log, ["The nurse hits!  (I hope you don't mind.)"]);
    let p = &w.arena.actors[w.player_id];
    // 20 < 5 * 1 + 17: the maximum grows.
    assert_eq!((p.hp, p.max_hp), (15, 21));
    assert_eq!((w.hero.base_hp, w.hero.base_max_hp), (15, 21));
    assert_eq!((effect.damage, effect.attacker_done), (0, false));
    assert_eq!((exe(&w, Attr::Str), exe(&w, Attr::Con)), (1, 0));
}

/// C uhitm.c mhitm_ad_heal: a wielded weapon-tool (obj.h `is_weptool`, a
/// tool with an `oc_skill`) arms the hero, so the nurse hits as any
/// monster (`hitmsg`); a tool without a skill does not.
#[test]
fn a_nurse_hits_a_hero_wielding_a_weapon_tool() {
    for kind in [
        ItemKindId::PICK_AXE,
        ItemKindId::UNICORN_HORN,
        ItemKindId::GRAPPLING_HOOK,
    ] {
        let mut w = world();
        let nurse = spawn(&mut w, MonsterSpeciesId::NURSE, 1);
        let at = ItemLocation::CarriedBy(w.player_id);
        let tool = w.ruleset.create_item_record_by_id(kind, at, Buc::Uncursed);
        let worn_id = w.arena.spawn_item(tool.expect("tool"));
        w.set_uwep(Some(worn_id));
        w.attach_tape(Vec::new());
        let (log, effect) = hit(&mut w, nurse, DamageType::Heal);
        assert_eq!(log, ["The nurse touches you!"], "{kind:?}");
        assert_eq!(
            (effect.damage, effect.attacker_done),
            (4, false),
            "{kind:?}"
        );
    }
    let mut w = world();
    let nurse = spawn(&mut w, MonsterSpeciesId::NURSE, 1);
    let at = ItemLocation::CarriedBy(w.player_id);
    let towel = w
        .ruleset
        .create_item_record_by_id(ItemKindId::TOWEL, at, Buc::Uncursed);
    let worn_id = w.arena.spawn_item(towel.expect("towel"));
    w.set_uwep(Some(worn_id));
    w.attach_tape(tape(
        "rng rnd(7)=1 @mhitm_ad_heal uhitm.c:4334\n\
         rng rn2(7)=1 @mhitm_ad_heal uhitm.c:4335\n\
         rng rn2(3)=1 @mhitm_ad_heal uhitm.c:4348\n\
         rng rn2(3)=1 @mhitm_ad_heal uhitm.c:4350\n\
         rng rn2(33)=5 @mhitm_ad_heal uhitm.c:4361",
    ));
    let (log, _) = hit(&mut w, nurse, DamageType::Heal);
    assert_eq!(w.tape_left(), 0);
    assert_eq!(log, ["The nurse hits!  (I hope you don't mind.)"]);
}

#[test]
fn a_nurse_goes_away_on_rn2_13() {
    let mut w = world();
    let nurse = spawn(&mut w, MonsterSpeciesId::NURSE, 1);
    w.attach_tape(tape(
        "rng rnd(7)=1 @mhitm_ad_heal uhitm.c:4334\n\
         rng rn2(7)=0 @mhitm_ad_heal uhitm.c:4335\n\
         rng d(2,10)=2 @mhitm_ad_heal uhitm.c:4337\n\
         rng rn2(13)=0 @mhitm_ad_heal uhitm.c:4342\n\
         rng rn2(3)=1 @mhitm_ad_heal uhitm.c:4348\n\
         rng rn2(3)=1 @mhitm_ad_heal uhitm.c:4350",
    ));
    let (_, effect) = hit(&mut w, nurse, DamageType::Heal);
    assert_eq!(w.tape_left(), 0);
    // C mongone: DEADMONSTER, hp 0
    assert!(effect.attacker_done && w.arena.actors[nurse].hp == 0);
}

fn killer(w: &mut SimulationWorld, mon: ActorId) -> String {
    let mon = w.arena.actors[mon].clone();
    w.done_in_by(&mon, EndHow::Died, &mut Vec::new());
    w.killer_text().expect("dead")
}

#[test]
fn done_in_by_names_ghosts_priests_and_uniques_as_c() {
    let mut w = world();
    let ghost = spawn(&mut w, MonsterSpeciesId::GHOST, 1);
    w.arena.actors[ghost].name = "ghost of Ann".into();
    assert_eq!(killer(&mut w, ghost), "killed by the ghost of Ann");

    let temple = Room::new(
        Rect::new(1, 1, 30, 15),
        RoomType::Temple {
            alignment: Alignment::Lawful,
        },
    );
    for (sex, sanctum, text) in [
        (ActorSex::Male, false, "killed by a priest of Tyr"),
        (ActorSex::Female, false, "killed by a priestess of Tyr"),
        (ActorSex::Male, true, "killed by a priest of Moloch"),
    ] {
        let mut w = world();
        w.level.rooms = vec![temple];
        if sanctum {
            (w.current_branch, w.depth) = (BranchId::Gehennom, SANCTUM_DEPTH);
        }
        let priest = spawn(&mut w, MonsterSpeciesId::ALIGNED_CLERIC, 1);
        w.arena.actors[priest].sex = Some(sex);
        assert_eq!(killer(&mut w, priest), text);
    }

    for (id, text) in [
        (MonsterSpeciesId::MEDUSA, "killed by Medusa"),
        (MonsterSpeciesId::ORACLE, "killed by the Oracle"),
        (MonsterSpeciesId::JACKAL, "killed by a jackal"),
    ] {
        let mut w = world();
        let mon = spawn(&mut w, id, 1);
        assert_eq!(killer(&mut w, mon), text);
    }
}

fn searching(w: &mut SimulationWorld) {
    w.moveloop.occupation = Some(Occupation::Searching);
}

#[test]
fn a_theft_stops_the_occupation_first() {
    let mut w = world();
    let thief = spawn(&mut w, MonsterSpeciesId::JACKAL, 1);
    searching(&mut w);
    let mut events = Vec::new();
    w.steal(thief, None, &mut events);
    assert_eq!(
        lines(&events).first().map(String::as_str),
        Some("You stop searching.")
    );
    assert!(w.moveloop.occupation.is_none());
}

#[test]
fn a_confusing_gaze_stops_the_occupation() {
    let mut w = world();
    let gazer = spawn(&mut w, MonsterSpeciesId::UMBER_HULK, 1);
    let gaze = Attack {
        at: AttackType::Gaze,
        ad: DamageType::Confuse,
        n: 0,
        d: 0,
    };
    // C gazemu: one gaze in five does nothing (rn2(5))
    let mut events = Vec::new();
    for _ in 0..20 {
        if w.hero.afflictions.transient.confused > 0 {
            break;
        }
        searching(&mut w);
        w.arena.actors[gazer].mspec_used = 0;
        events.clear();
        w.gazemu(gazer, &gaze, &mut events);
    }
    assert!(
        lines(&events).iter().any(|l| l == "You stop searching."),
        "{events:?}"
    );
    assert!(w.moveloop.occupation.is_none());
}

/// C nomul(-n) (hack.c): the freeze overwrites a count, so the hit's
/// stop_occupation (whose nomul(0) returns for a helpless hero) is the
/// only "You stop searching.".
#[test]
fn a_freeze_ends_a_counted_search_once() {
    let mut w = world();
    let ghoul = spawn(&mut w, MonsterSpeciesId::GHOUL, 1);
    searching(&mut w);
    w.moveloop.multi = 39;
    w.attach_tape(tape(
        "rng rn2(3)=0 @mhitm_ad_plys uhitm.c:3446\n\
         rng rn2(10)=9 @mhitm_mgc_atk_negated uhitm.c:87\n\
         rng rnd(10)=2 @mhitm_ad_plys uhitm.c:3456\n\
         rng rn2(2)=1 @exercise attrib.c:509",
    ));
    let (mut log, _) = hit(&mut w, ghoul, DamageType::Paralyze);
    let mut events = Vec::new();
    w.attacked_hero(w.player_id, &mut events); // C hitmu's stop_occupation
    assert_eq!(w.tape_left(), 0);
    assert_eq!((w.moveloop.multi, w.interrupted()), (0, true));
    // Frozen, the next hit neither freezes nor stops anything.
    w.attach_tape(Vec::new());
    log.extend(hit(&mut w, ghoul, DamageType::Paralyze).0);
    w.attacked_hero(w.player_id, &mut events);
    log.extend(lines(&events));
    let stops = log.iter().filter(|l| *l == "You stop searching.").count();
    assert_eq!(stops, 1, "{log:?}");
}

// C: mcastu.c:208 castmu calls nomul(0) once the caster can cast, before
// its fumble roll.
#[test]
fn a_spell_cast_at_her_ends_a_count() {
    let mut w = world();
    let caster = spawn(&mut w, MonsterSpeciesId::KOBOLD_SHAMAN, 1);
    let magc = w.mdat(caster).expect("a kobold shaman").attacks[0];
    assert_eq!(magc.at, AttackType::Magic);
    w.arena.actors[caster].mspec_used = 0;
    w.moveloop.multi = 5;
    w.castmu(caster, &magc, true, true, &mut Vec::new());
    assert_eq!(w.moveloop.multi, 0);
}

#[test]
fn a_breath_that_reaches_her_stops_the_occupation() {
    for seed in 0..64 {
        let mut w = world();
        w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(seed);
        let dragon = spawn(&mut w, MonsterSpeciesId::RED_DRAGON, 4);
        let pc = w.arena.actors[w.player_id].coord;
        // C breamm aims at mux, muy, which set_apparxy left on her
        (
            w.arena.actors[dragon].mon.mux,
            w.arena.actors[dragon].mon.muy,
        ) = (pc.x as i16, pc.y as i16);
        w.vision_recalc();
        let breath = rec_breath(&w, dragon);
        searching(&mut w);
        let mut events = Vec::new();
        w.breamu(dragon, &breath, &mut events);
        if !events.is_empty() {
            assert!(
                lines(&events).iter().any(|l| l == "You stop searching."),
                "{events:?}"
            );
            assert!(w.moveloop.occupation.is_none());
            return;
        }
    }
    panic!("the dragon never breathed");
}

fn rec_breath(w: &SimulationWorld, id: ActorId) -> Attack {
    let def = w
        .ruleset
        .monster_for_actor(&w.arena.actors[id])
        .expect("species");
    *def.attacks
        .iter()
        .find(|a| a.at == AttackType::Breath)
        .expect("breath")
}

/// C mondata.h touch_petrifies: the polymorphed hero is a cockatrice by
/// species, whatever the pack calls it.
#[test]
fn a_cockatrice_formed_hero_is_petrifying_by_species_not_by_name() {
    use nethacked_types::PolymorphForm;
    let mut w = world();
    let form = |id: MonsterSpeciesId| PolymorphForm {
        monster_id: usize::from(id.0),
        hp: 30,
        max_hp: 30,
        duration: 100,
    };
    w.hero.polymorph = Some(form(MonsterSpeciesId::COCKATRICE));
    for d in &mut std::sync::Arc::make_mut(&mut w.ruleset).monsters {
        if d.id == Some(MonsterSpeciesId::COCKATRICE) {
            d.name = "basilisk".into();
        }
    }
    assert!(w.hero_touch_petrifies());
    w.hero.polymorph = Some(form(MonsterSpeciesId::GOBLIN));
    for d in &mut std::sync::Arc::make_mut(&mut w.ruleset).monsters {
        if d.id == Some(MonsterSpeciesId::GOBLIN) {
            d.name = "cockatrice".into();
        }
    }
    assert!(!w.hero_touch_petrifies());
    w.hero.polymorph = None;
    assert!(!w.hero_touch_petrifies());
}

/// C potion.c strange_feeling: a Wizard is a beginner until 1000 points
/// (Role_if(PM_WIZARD)), by the id of the role, not its name.
#[test]
fn a_wizard_is_a_beginner_by_role_id_not_by_name() {
    let say_it = |role: RoleId, name: &str| {
        let mut w = world();
        w.role_id = Some(role);
        w.role_name = name.into();
        w.progress.urexp = 1500;
        let item = w
            .ruleset
            .create_item_record_by_id(ItemKindId::SCR_LIGHT, ItemLocation::Limbo, Buc::Uncursed)
            .unwrap();
        let mut events = Vec::new();
        w.strange_feeling(&item, "it says this", &mut events);
        lines(&events)
    };
    assert_eq!(say_it(RoleId::Wizard, "someone"), ["it says this"]);
    assert_ne!(say_it(RoleId::Valkyrie, "Wizard"), ["it says this"]);
}

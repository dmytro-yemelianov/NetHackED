//! Card Y3 of M7a: what the final review found in the hero's steps, blows,
//! levels and spells (GR29-1 to GR29-8).

use std::collections::BTreeSet;

use nethacked_core::inventory::EncumbranceTier;
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_sim::spell::{Spell, KEEN};
use nethacked_sim::{ActionAst, Buc, GameEvent, SimulationWorld, Tile};
use nethacked_types::{Alignment, Coord, Direction, Skill, SkillLevel, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/walk.rs"]
mod walk;

use crate::y1_form_tests::in_form;
use crate::y1_form_tests::pack_hero::{act, carry_spe, hero, index, lines};
use walk::{at, grant, set_trap, spawn};

const EAST: Coord = Coord::new_unchecked(11, 5);

/// The squares her blows and kicks of `events` went to.
fn swings(events: &[GameEvent]) -> Vec<(usize, usize)> {
    let swing = |e: &GameEvent| match e {
        GameEvent::BlowSwung { at, .. } | GameEvent::KickSwung { at } => Some((at.x, at.y)),
        _ => None,
    };
    events.iter().filter_map(swing).collect()
}

/// She carries just enough to be `tier`, with `hp` hit points.
fn loaded(w: &mut SimulationWorld, tier: EncumbranceTier, hp: (u32, u32)) {
    let ball = carry_spe(w, K::HEAVY_IRON_BALL, Buc::Uncursed, 0);
    while w.hero_encumbrance() < tier {
        w.arena.items[ball].weight += 10;
    }
    assert_eq!(w.hero_encumbrance(), tier);
    let you = &mut w.arena.actors[w.player_id];
    (you.hp, you.max_hp) = hp;
}

// C: hack.c carrying_too_much, wtcap > SLT_ENCUMBER
#[test]
fn a_wounded_hero_who_is_stressed_has_no_stamina() {
    use EncumbranceTier::{Burdened, Stressed};
    let (own, troll) = (hero(), in_form(M::TROLL, (40, 40)));
    for (base, tier, hp, stops) in [
        (&own, Stressed, (9, 20), true),
        (&own, Stressed, (10, 20), false),
        (&own, Stressed, (9, 9), false),
        (&own, Burdened, (9, 20), false),
        (&troll, Stressed, (4, 40), true),
        (&troll, Stressed, (5, 40), false),
    ] {
        for action in [
            ActionAst::Move(Direction::East),
            ActionAst::MeleeAttack(EAST),
        ] {
            let mut w = base.clone();
            loaded(&mut w, tier, hp);
            let events = w.step_player_action(action);
            let said = lines(&events);
            let tired = said
                .iter()
                .any(|l| l == "You don't have enough stamina to move.");
            assert_eq!(tired, stops, "{tier:?} {hp:?} {said:?}");
            let moved = w.hero_coord() == EAST || !swings(&events).is_empty();
            assert_eq!(moved, !stops, "{tier:?} {hp:?} {said:?}");
        }
    }
}

// C: hack.c impaired_movement, cmd.c getdir: Stunned is FROMFORM too
#[test]
fn a_bat_goes_strikes_and_kicks_a_random_way() {
    let base = in_form(M::VAMPIRE_BAT, (30, 30));
    for action in [
        ActionAst::Move(Direction::East),
        ActionAst::MeleeAttack(EAST),
        ActionAst::Kick(EAST),
    ] {
        let mut ways = BTreeSet::new();
        for seed in 0..40 {
            let mut w = base.clone();
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            let events = w.step_player_action(action.clone());
            let u = w.hero_coord();
            ways.extend(swings(&events));
            if matches!(action, ActionAst::Move(_)) {
                ways.insert((u.x, u.y));
            }
        }
        assert!(ways.len() > 4, "{action:?} {ways:?}");
    }
}

// C: uhitm.c attack_checks, display.h is_safemon
#[test]
fn a_stalker_is_not_asked_about_the_peaceful() {
    for action in [
        ActionAst::Move(Direction::East),
        ActionAst::MeleeAttack(EAST),
        ActionAst::Kick(EAST),
    ] {
        let mut w = in_form(M::STALKER, (30, 30));
        let u = w.hero_coord();
        let mut ring = Vec::new();
        for (x, y) in (9..=11).flat_map(|x| (4..=6).map(move |y| (x, y))) {
            if (x, y) != (u.x, u.y) {
                let mon = spawn(&mut w, M::WATCHMAN, at(x, y));
                w.arena.actors[mon].is_peaceful = true;
                ring.push(mon);
            }
        }
        let said = act(&mut w, action.clone());
        assert!(w.pending.is_none(), "{action:?} {said:?}");
        let angry = ring.iter().any(|&m| !w.arena.actors[m].is_peaceful);
        assert!(angry, "{action:?} {said:?}");
    }
}

// C: pray.c dosacrifice, Confusion || Stunned
#[test]
fn a_stalker_is_too_impaired_for_the_rite() {
    let mut w = in_form(M::STALKER, (30, 30));
    let altar = Tile::Altar {
        align: Alignment::Neutral,
        shrine: false,
        sanctum: false,
    };
    w.level.set_tile(at(10, 5), altar);
    let said = act(&mut w, ActionAst::OfferHere);
    assert_eq!(said, ["You are too impaired to perform the rite."]);
}

// C: cmd.c rhack, dokick keeps gk.kickedloc; monmove.c m_avoid_kicked_loc
#[test]
fn an_agreed_kick_keeps_its_square_in_mind() {
    for saved in [false, true] {
        let mut w = hero();
        let gnome = spawn(&mut w, M::GNOME, EAST);
        w.arena.actors[gnome].is_peaceful = true;
        let dog = spawn(&mut w, M::LITTLE_DOG, at(11, 6));
        w.tamedog(dog, None, false, &mut Vec::new());
        act(&mut w, ActionAst::Kick(EAST));
        assert!(w.pending.is_some());
        if saved {
            let json = serde_json::to_string(&w).unwrap();
            w = serde_json::from_str(&json).unwrap();
        }
        let turn = w.scheduler.turn;
        act(&mut w, ActionAst::Answer(Reply::Yes));
        assert!(w.scheduler.turn > turn, "the monsters have moved");
        assert_eq!(w.kickedloc, Some(EAST), "saved: {saved}");
        act(&mut w, ActionAst::Wait);
        assert_eq!(w.kickedloc, None);
    }
}

// C: hack.c move_out_of_bounds, domove_fight_empty: off_edge and AT_EXPL
#[test]
fn a_flaming_sphere_explodes_at_the_edge_of_the_map() {
    let mut w = in_form(M::FLAMING_SPHERE, (9, 9));
    let edge = at(1, 5);
    w.level.set_tile(edge, Tile::Room);
    walk::put_hero(&mut w, edge);
    let said = act(&mut w, ActionAst::MeleeAttack(at(0, 5)));
    assert_eq!(said[0], "You futilely explode at an unknown obstacle.");
    assert!(!w.hero.upolyd(), "{said:?}");
}

// C: exper.c pluslvl, makemon.c monhp_per_lvl
#[test]
fn a_level_gained_in_a_form_heals_the_form_first() {
    for hp in [(3, 12), (11, 12)] {
        let mut w = in_form(M::KITTEN, hp);
        let you = w.player_id;
        // the same hero in her own form, after the draws of the form
        let mut own = w.clone();
        let gain = own.monhp_per_lvl(you);
        assert!((1..=4).contains(&gain));
        own.hero.end_form();
        let own_hp = (own.hero.base_hp as u32, own.hero.base_max_hp as u32);
        let actor = &mut own.arena.actors[you];
        (actor.hp, actor.max_hp) = own_hp;
        w.wiz_level_change(2);
        own.wiz_level_change(2);
        let form = &w.arena.actors[you];
        assert_eq!((form.hp, form.max_hp), ((hp.0 + gain).min(12), 12));
        assert_eq!(w.hero.base_max_hp, own.hero.base_max_hp);
        assert_eq!(w.rng, own.rng);
    }
}

fn knows(w: &mut SimulationWorld, sp_id: K, sp_lev: u32) {
    w.spells.spl_book = vec![Spell {
        sp_id,
        sp_lev,
        sp_know: KEEN,
    }];
}

fn cast(w: &mut SimulationWorld, dir: Direction) -> Vec<String> {
    act(
        w,
        ActionAst::Cast {
            spell_index: 0,
            dir,
        },
    )
}

// C: spell.c spelleffects_check, u.uenpeak
#[test]
fn who_once_had_the_energy_has_it_not_anymore() {
    let mut w = hero();
    knows(&mut w, K::SPE_FORCE_BOLT, 1);
    assert!(w.player_pw == w.player_max_pw && w.player_max_pw < 5);
    let yet = "You don't have enough energy to cast that spell yet.";
    assert!(cast(&mut w, Direction::East).iter().any(|l| l == yet));
    w.wiz_level_change(14);
    assert!(w.player_max_pw >= 5);
    w.wiz_level_change(1);
    w.player_pw = w.player_max_pw;
    assert!(w.player_max_pw < 5);
    let anymore = "You don't have enough energy to cast that spell anymore.";
    let said = cast(&mut w, Direction::East);
    assert!(said.iter().any(|l| l == anymore), "{said:?}");
}

// C: trap.c trapeffect_magic_trap, u.uenpeak
#[test]
fn a_magic_trap_raises_the_peak_of_her_energy() {
    let mut base = hero();
    set_trap(&mut base, EAST, TrapType::Magic);
    let peak = (0..300).find_map(|seed| {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let max = w.player_max_pw;
        let said = act(&mut w, ActionAst::Move(Direction::East));
        let blast = said.iter().any(|l| l.contains("magical explosion"));
        blast.then_some((w.plight.uenpeak, max as i32 + 2))
    });
    let (peak, max) = peak.expect("an explosion");
    assert_eq!(peak, max);
}

/// What a cone of cold at herself costs a hero of `skill`, with the Orb of
/// Fate in her pack or not; an engulfer holds the skilled one.
fn cone_at_herself(skill: SkillLevel, orb: bool) -> u32 {
    let mut w = hero();
    w.wiz_level_change(14);
    w.progress.attr_base = [18; 6];
    // a Valkyrie does not feel the cold
    w.hero_props.get_mut(Prop::ColdRes).intrinsic = 0;
    let you = &mut w.arena.actors[w.player_id];
    (you.hp, you.max_hp) = (900, 900);
    (w.player_pw, w.player_max_pw) = (100, 100);
    let skills = &mut w.hero.skills.skills;
    skills.insert(Skill::AttackSpell, skill);
    knows(&mut w, K::SPE_CONE_OF_COLD, 4);
    if orb {
        let orb = carry_spe(&mut w, K::ART_ORB_OF_FATE, Buc::Uncursed, 0);
        w.addinv(orb, &mut Vec::new());
        assert!(w.half_physical_damage());
    }
    let skilled = skill == SkillLevel::Skilled;
    if skilled {
        let u = w.hero_coord();
        let holder = spawn(&mut w, M::OCHRE_JELLY, u);
        (w.plight.ustuck, w.plight.uswallow, w.plight.uswldtim) = (Some(holder), true, 50);
        let holder = &mut w.arena.actors[holder].mon;
        (holder.mcanmove, holder.mfrozen) = (false, 100);
    }
    let base = w;
    (0..200)
        .find_map(|seed| {
            let mut w = base.clone();
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            let said = if skilled {
                let at = w.hero_coord();
                act(&mut w, ActionAst::CastAt { spell_index: 0, at })
            } else {
                cast(&mut w, Direction::None)
            };
            let hit = said.iter().any(|l| l.contains("popsicle"));
            hit.then(|| 900 - w.arena.actors[w.player_id].hp)
        })
        .expect("a cast that does not fail")
}

// C: spell.c spelleffects: the unskilled cone falls through to force bolt
#[test]
fn an_unskilled_cone_at_herself_is_physical() {
    let whole = cone_at_herself(SkillLevel::Basic, false);
    assert!((12..=72).contains(&whole));
    assert_eq!(cone_at_herself(SkillLevel::Basic, true), whole.div_ceil(2));
    // the ball of a skilled one, cut short, takes the whole
    let ball = cone_at_herself(SkillLevel::Skilled, false);
    assert_eq!(cone_at_herself(SkillLevel::Skilled, true), ball);
}

// C: zap.c zapyourself, WAN_TELEPORTATION, from apply.c do_break_wand: stunned,
// she cannot aim at herself (cmd.c getdir)
#[test]
fn a_stunned_hero_does_not_learn_the_wand_that_leaves_her_there() {
    let wand = K::WAN_TELEPORTATION;
    let knows_after = |mut w: SimulationWorld, stunned| {
        grant(&mut w, Prop::TeleportControl);
        w.level.no_teleport = true;
        w.hero.afflictions.transient.stunned = stunned;
        let id = carry_spe(&mut w, wand, Buc::Uncursed, 5);
        let at = index(&w, id);
        let said = act(&mut w, ActionAst::BreakWand(at));
        assert!(w.pending.is_some(), "{said:?}");
        act(&mut w, ActionAst::Answer(Reply::Yes));
        assert!(!w.arena.items.contains_key(id));
        w.oc_name_known(wand)
    };
    assert!(knows_after(hero(), 0));
    assert!(!knows_after(hero(), 50));
    // a form's stun, which no timer counts
    assert!(!knows_after(in_form(M::STALKER, (30, 30)), 0));
}

// C: display.h is_safemon, Hallucination: resisted, she still knows her dog.
// The dog stays in the way one time in seven (hack.c domove_swap_with_pet).
#[test]
fn a_resisted_hallucination_leaves_the_dog_safe() {
    let mut w = hero();
    let dog = spawn(&mut w, M::LITTLE_DOG, EAST);
    w.arena.actors[dog].tameness = 10;
    w.arena.actors[dog].is_peaceful = true;
    w.hero.afflictions.transient.hallucinating = 50;
    w.set_intrinsic(Prop::HallucRes, FROMOUTSIDE);
    let swaps = |seed: u64| {
        let mut w = w.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let said = act(&mut w, ActionAst::Move(Direction::East));
        assert!(w.pending.is_none(), "{said:?}");
        w.hero_coord() == EAST
    };
    assert!((0..12).filter(|&seed| swaps(seed)).count() > 6);
}

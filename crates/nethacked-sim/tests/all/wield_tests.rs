//! Wielding as C's `wield.c`: `w`, `w -` and a count, `x`, `X`, `Q` and
//! `Q -`, welding, the cockatrice corpse, and the two-handed and
//! two-weapon Str scaling of `hmon_hitmon_dmg_recalc`, through
//! `step_player_action`. Replays `wield-cursed` and `swap-and-twoweapon`.

use nethacked_arena::{ActorId, ItemId, ItemLocation};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::{
    create_item_record, create_monster_record, CharacterConfig, ItemKindId as K, MonsterSpeciesId,
    RoleId, WornMask,
};
use nethacked_sim::oracle::{self, Trace};
use nethacked_sim::{ActionAst, EndHow, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Locale, Tile};

#[path = "support/aim.rs"]
mod aim;
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const HERE: Coord = Coord::new_unchecked(10, 5);
const EAST: Coord = Coord::new_unchecked(11, 5);

/// A new hero of `role` at (10,5) on lit floor, alone, with nothing
/// carried, St and Dx 10 and 5000 HP.
fn hero(role: RoleId) -> SimulationWorld {
    let config = CharacterConfig {
        role,
        ..CharacterConfig::default()
    };
    let mut w = one_hero::with(3, config);
    w.set_locale(Locale::En);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.setworn(None, nethacked_sim::ALL_WORN);
    // Freed last-first, so new items take the slots (and letters) in order.
    let mut gone: Vec<_> = w.arena.items.iter().map(|(id, _)| id).collect();
    gone.reverse();
    for id in gone {
        w.arena.destroy_item(id);
    }
    w.lastinvnr = 3; // a kit of four
    w.level.set_tile(HERE, Tile::Room);
    w.level.set_tile(EAST, Tile::Room);
    w.arena.actors[pid].coord = HERE;
    (w.progress.attr_base[0], w.progress.attr_max[0]) = (10, 10);
    (w.progress.attr_base[3], w.progress.attr_max[3]) = (10, 10);
    let p = &mut w.arena.actors[pid];
    (p.hp, p.max_hp) = (5000, 5000);
    w.hero.base_hp = 5000;
    w.hero.base_max_hp = 5000;
    w
}

/// Carries a new `kind` with `buc`, `spe` and `quan`.
fn carry(w: &mut SimulationWorld, kind: K, buc: Buc, spe: i8, quan: u32) -> ItemId {
    let at = ItemLocation::CarriedBy(w.player_id);
    let mut item = create_item_record(kind, at, buc);
    item.enchantment = spe;
    item.weight = item.weight / item.quantity.max(1) * quan;
    item.quantity = quan;
    w.arena.spawn_item(item)
}

fn index(w: &SimulationWorld, id: ItemId) -> usize {
    w.invent().iter().position(|c| *c == id).unwrap()
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// Runs `action`: its lines, and whether it took time.
fn act(w: &mut SimulationWorld, action: ActionAst) -> (Vec<String>, bool) {
    let turn = (w.scheduler.turn, w.scheduler.hero_energy);
    let events = w.step_player_action(action);
    let took = (w.scheduler.turn, w.scheduler.hero_energy) != turn;
    (lines(&events), took)
}

/// `w` of the carried `id`.
fn wield(w: &mut SimulationWorld, id: ItemId) -> (Vec<String>, bool) {
    let idx = index(w, id);
    act(w, ActionAst::Wield(idx))
}

/// A `species` east of the hero that never moves, with `ac` and `hp`.
fn target(w: &mut SimulationWorld, species: MonsterSpeciesId, ac: i32, hp: u32) -> ActorId {
    let mut rng = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(0);
    let mut mon = create_monster_record(species, EAST, &mut rng);
    (mon.speed, mon.hp, mon.max_hp) = (0, hp, hp);
    let id = w.arena.spawn_actor(mon);
    aim::aim_at(w, id, ac);
    id
}

/// One swing east where every C draw is `v % x` (`rnd(x)` is `v % x + 1`):
/// the damage of each landed hit.
fn swing(w: &mut SimulationWorld, v: u64) -> Vec<u32> {
    w.attach_raw(vec![v; 4096]);
    let events = w.step_player_action(ActionAst::MeleeAttack(EAST));
    w.attach_raw(Vec::new());
    let landed = |e: &GameEvent| match e {
        GameEvent::AttackLanded { damage, .. } => Some(*damage),
        _ => None,
    };
    events.iter().filter_map(landed).collect()
}

fn set_str(w: &mut SimulationWorld, st: i32) {
    (w.progress.attr_base[0], w.progress.attr_max[0]) = (st, st);
}

#[test]
fn cursed_two_hander_welds() {
    let mut w = hero(RoleId::Valkyrie);
    let sword = carry(&mut w, K::TWO_HANDED_SWORD, Buc::Cursed, 0, 1);
    let (said, took) = wield(&mut w, sword);
    assert_eq!(said, ["The two-handed sword welds itself to your hands!"]);
    assert!(took);
    assert_eq!(w.uwep(), Some(sword));
    let welded = "Your two-handed sword is welded to your hands!";
    // Review Focus 2: x and w - refuse with weldmsg's text, no time.
    for action in [ActionAst::Swap, ActionAst::WieldHands] {
        let (said, took) = act(&mut w, action);
        assert_eq!(said, [welded]);
        assert!(!took);
    }
    // X refuses with can_twoweapon's: no secondary weapon, then one.
    let (said, took) = act(&mut w, ActionAst::TwoWeapon);
    assert_eq!(
        (said, took),
        (vec!["Your left hand is empty.".to_string()], false)
    );
    let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    w.set_uswapwep(Some(dagger));
    let (said, took) = act(&mut w, ActionAst::TwoWeapon);
    let one = "Your two-handed sword isn't one-handed.".to_string();
    assert_eq!((said, took), (vec![one], false));
    assert_eq!(w.uwep(), Some(sword));
}

#[test]
fn swap_takes_a_turn_and_swaps() {
    let mut w = hero(RoleId::Valkyrie);
    let spear = carry(&mut w, K::SPEAR, Buc::Uncursed, 1, 1);
    let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    w.set_uwep(Some(spear));
    w.set_uswapwep(Some(dagger));
    let (said, took) = act(&mut w, ActionAst::Swap);
    let want = [
        "b - a +0 dagger (weapon in right hand).",
        "a - a +1 spear (alternate weapon; not wielded).",
    ];
    assert_eq!(said, want);
    assert!(took);
    assert_eq!((w.uwep(), w.uswapwep()), (Some(dagger), Some(spear)));
    // With no alternate weapon, x empties the hands; with neither, the
    // empty-handed `ready_weapon` "fails" (uwep == oldwep) and says only
    // its own line.
    w.set_uswapwep(None);
    let (said, took) = act(&mut w, ActionAst::Swap);
    let want = [
        "You are bare handed.",
        "b - a +0 dagger (alternate weapon; not wielded).",
    ];
    assert_eq!((said, took), (want.map(String::from).to_vec(), true));
    assert_eq!((w.uwep(), w.uswapwep()), (None, Some(dagger)));
    w.set_uswapwep(None);
    let (said, took) = act(&mut w, ActionAst::Swap);
    let want = "You are already bare handed.".to_string();
    assert_eq!((said, took), (vec![want], false));
}

#[test]
fn two_hander_with_shield_refused() {
    let mut w = hero(RoleId::Valkyrie);
    let shield = carry(&mut w, K::SMALL_SHIELD, Buc::Uncursed, 0, 1);
    w.setworn(Some(shield), WornMask::W_ARMS);
    let sword = carry(&mut w, K::TWO_HANDED_SWORD, Buc::Uncursed, 0, 1);
    let axe = carry(&mut w, K::BATTLE_AXE, Buc::Uncursed, 0, 1);
    let (said, took) = wield(&mut w, sword);
    let want = "You cannot wield a two-handed sword while wearing a shield.";
    assert_eq!((said, took), (vec![want.to_string()], false));
    let (said, _) = wield(&mut w, axe);
    assert_eq!(
        said,
        ["You cannot wield a two-handed axe while wearing a shield."]
    );
    // A worn item is refused too.
    let (said, took) = wield(&mut w, shield);
    assert_eq!(
        (said, took),
        (vec!["You cannot wield that!".to_string()], false)
    );
    assert_eq!(w.uwep(), None);
}

#[test]
fn twoweapon_needs_a_two_weapon_form_and_two_one_handers() {
    let refusal = |w: &mut SimulationWorld| {
        let (said, took) = act(w, ActionAst::TwoWeapon);
        assert!(!took, "{said:?}");
        assert!(!w.worn().twoweap());
        said.join(" ")
    };
    let mut w = hero(RoleId::Wizard);
    let a = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    let b = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    w.set_uwep(Some(a));
    w.set_uswapwep(Some(b));
    let form = "Wizards aren't able to use two weapons at once.";
    assert_eq!(refusal(&mut w), form);

    let mut w = hero(RoleId::Valkyrie);
    assert_eq!(refusal(&mut w), "Your hands are empty.");
    let a = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    w.set_uwep(Some(a));
    assert_eq!(refusal(&mut w), "Your left hand is empty.");
    let bow = carry(&mut w, K::BOW, Buc::Uncursed, 0, 1);
    w.set_uswapwep(Some(bow));
    assert_eq!(
        refusal(&mut w),
        "Your bow isn't a suitable secondary weapon."
    );
    let sword = carry(&mut w, K::TWO_HANDED_SWORD, Buc::Uncursed, 0, 1);
    w.set_uswapwep(Some(sword));
    assert_eq!(refusal(&mut w), "Your two-handed sword isn't one-handed.");
    let b = carry(&mut w, K::SHORT_SWORD, Buc::Uncursed, 0, 1);
    w.set_uswapwep(Some(b));
    let shield = carry(&mut w, K::SMALL_SHIELD, Buc::Uncursed, 0, 1);
    w.setworn(Some(shield), WornMask::W_ARMS);
    let shield_line = "You can't use two weapons while wearing a shield.";
    assert_eq!(refusal(&mut w), shield_line);
    w.setworn(None, WornMask::W_ARMS);
    // A cursed secondary weapon slips away.
    w.arena.items[b].buc = Buc::Cursed;
    let slip = "Your short sword evades your grasp and drops from your left hand!";
    assert_eq!(refusal(&mut w), slip);
    assert_eq!(w.uswapwep(), None);
    assert_eq!(w.arena.items[b].location, ItemLocation::Floor(HERE));
    // Two one-handers: two-weapon combat on, then off with no time.
    let c = carry(&mut w, K::SHORT_SWORD, Buc::Uncursed, 0, 1);
    w.set_uswapwep(Some(c));
    w.attach_raw(vec![19; 64]);
    let (said, took) = act(&mut w, ActionAst::TwoWeapon);
    assert_eq!(said, ["You begin two-weapon combat."]);
    assert!(took, "rnd(20) = 20 > Dex 10");
    assert!(w.worn().twoweap());
    let (said, took) = act(&mut w, ActionAst::TwoWeapon);
    assert_eq!(
        (said, took),
        (vec!["You switch to your primary weapon.".into()], false)
    );
}

#[test]
fn cockatrice_corpse_bare_handed_stones() {
    let mut w = hero(RoleId::Valkyrie);
    let gloves = carry(&mut w, K::LEATHER_GLOVES, Buc::Uncursed, 0, 1);
    w.setworn(Some(gloves), WornMask::W_ARMG);
    let at = ItemLocation::CarriedBy(w.player_id);
    let corpse = w.ruleset.create_corpse_record("cockatrice", at).unwrap();
    let corpse = w.arena.spawn_item(corpse);
    let (said, took) = wield(&mut w, corpse);
    assert_eq!(said, ["b - an uncursed cockatrice corpse (wielded)."]);
    assert!(took);
    assert!(w.ending.game.is_none(), "gloved hands are safe");
    w.setworn(None, WornMask::W_WEP);
    w.setworn(None, WornMask::W_ARMG);
    let (said, _) = wield(&mut w, corpse);
    let want = [
        "You wield the cockatrice corpse in your bare hands.",
        "You turn to stone...",
    ];
    assert_eq!(said[..2], want);
    let end = w.ending.game.as_ref().expect("stoned");
    assert_eq!(end.how, EndHow::Stoning);
    assert_eq!(end.killer.name, "wielding a cockatrice corpse bare-handed");
}

#[test]
fn wield_hands_and_empty_quiver() {
    let mut w = hero(RoleId::Valkyrie);
    let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
    w.set_uwep(Some(dagger));
    let (said, took) = act(&mut w, ActionAst::WieldHands);
    assert_eq!(
        (said, took),
        (vec!["You are bare handed.".to_string()], true)
    );
    let (said, took) = act(&mut w, ActionAst::WieldHands);
    let already = "You are already bare handed.".to_string();
    assert_eq!((said, took), (vec![already], false));
    w.set_uquiver(Some(dagger));
    let (said, took) = act(&mut w, ActionAst::QuiverEmpty);
    let none = "You now have no ammunition readied.".to_string();
    assert_eq!((said, took), (vec![none], false));
    assert_eq!(w.uquiver(), None);
    let (said, took) = act(&mut w, ActionAst::QuiverEmpty);
    let none = "You already have no ammunition readied!".to_string();
    assert_eq!((said, took), (vec![none], false));
    // Q takes no time; Q of the wielded weapon empties the hands and does.
    let (said, took) = act(&mut w, ActionAst::Quiver(dagger));
    let line = "a - a +0 dagger (at the ready).".to_string();
    assert_eq!((said, took), (vec![line], false));
    w.set_uquiver(None);
    w.set_uwep(Some(dagger));
    let (said, took) = act(&mut w, ActionAst::Quiver(dagger));
    let want = [
        "a - a +0 dagger (at the ready).",
        "You are now bare handed.",
    ];
    assert_eq!((said, took), (want.map(String::from).to_vec(), true));
    assert_eq!((w.uwep(), w.uquiver()), (None, Some(dagger)));
}

#[test]
fn wield_one_of_a_quivered_stack() {
    let mut w = hero(RoleId::Valkyrie);
    let daggers = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 5);
    let weight = w.arena.items[daggers].weight;
    w.set_uquiver(Some(daggers));
    let item = index(&w, daggers);
    let (said, took) = act(&mut w, ActionAst::WieldCount { item, count: 1 });
    assert!(took);
    let one = w.uwep().expect("one dagger wielded");
    assert_ne!(one, daggers);
    // the letter after the kit's four (C finish_splitting)
    assert_eq!(said, ["e - a +0 dagger (weapon in right hand)."]);
    assert_eq!(w.arena.items[one].quantity, 1);
    assert_eq!(w.arena.items[daggers].quantity, 4);
    assert_eq!(w.uquiver(), Some(daggers), "the rest stays readied");
    let total = w.arena.items[one].weight + w.arena.items[daggers].weight;
    assert_eq!(total, weight, "nothing is duplicated or lost");
    // Wielding the whole quivered stack (C's yes to "Wield all of them
    // instead?") empties the quiver.
    let (_, took) = wield(&mut w, daggers);
    assert!(took);
    assert_eq!((w.uwep(), w.uquiver()), (Some(daggers), None));
}

/// The damage of one hit east with `kind` wielded (and a second
/// `kind` while two-weaponing) at Str `st`, every draw `v`.
fn hits(role: RoleId, kind: K, twoweap: bool, st: i32, v: u64) -> Vec<u32> {
    let mut w = hero(role);
    set_str(&mut w, st);
    let a = carry(&mut w, kind, Buc::Uncursed, 0, 1);
    w.set_uwep(Some(a));
    if twoweap {
        let b = carry(&mut w, kind, Buc::Uncursed, 0, 1);
        w.set_uswapwep(Some(b));
        w.set_twoweap(true);
    }
    target(&mut w, MonsterSpeciesId::JACKAL, 30, 100_000);
    swing(&mut w, v)
}

#[test]
fn two_hander_str_bonus_is_three_halves() {
    // dbon +1 (St 16) -> (3*1+1)/2 = 2; +3 (18/50) -> 5; -1 (St 4) -> -2.
    for (st, two, one) in [(16, 2, 1), (68, 5, 3), (4, -2, -1)] {
        let base = hits(RoleId::Valkyrie, K::TWO_HANDED_SWORD, false, 10, 5)[0] as i32;
        let got = hits(RoleId::Valkyrie, K::TWO_HANDED_SWORD, false, st, 5)[0] as i32;
        assert_eq!(got - base, two, "two-hander at St {st}");
        let base = hits(RoleId::Valkyrie, K::LONG_SWORD, false, 10, 5)[0] as i32;
        let got = hits(RoleId::Valkyrie, K::LONG_SWORD, false, st, 5)[0] as i32;
        assert_eq!(got - base, one, "one-hander at St {st}");
    }
}

#[test]
fn twoweapon_str_bonus_is_three_quarters() {
    // dbon +6 (St 25) -> (3*6+2)/4 = 5 on each hit; +3 -> 2; -1 -> -1.
    for (st, each, single) in [(125, 5, 6), (68, 2, 3), (4, -1, -1)] {
        let base = hits(RoleId::Valkyrie, K::SHORT_SWORD, true, 10, 5);
        let got = hits(RoleId::Valkyrie, K::SHORT_SWORD, true, st, 5);
        assert_eq!(base.len(), 2, "two hits");
        for (g, b) in got.iter().zip(&base) {
            assert_eq!(*g as i32 - *b as i32, each, "two-weapon hit at St {st}");
        }
        let base = hits(RoleId::Valkyrie, K::SHORT_SWORD, false, 10, 5);
        let got = hits(RoleId::Valkyrie, K::SHORT_SWORD, false, st, 5);
        assert_eq!(
            got[0] as i32 - base[0] as i32,
            single,
            "one weapon at St {st}"
        );
    }
}

#[test]
fn wield_cursed_trace_replays() {
    let t = oracle::load("wield-cursed");
    let mut w = hero(RoleId::Knight);
    oracle::hero_from_header(&mut w, &t);
    // Her kit is a-h; the sword is i.
    for _ in 0..8 {
        carry(&mut w, K::APPLE, Buc::Uncursed, 0, 1);
    }
    let sword = carry(&mut w, K::LONG_SWORD, Buc::Cursed, 0, 1);
    assert_eq!(index(&w, sword), 8);
    let msgs = oracle::messages(&t);
    w.attach_tape(oracle::draws(&t));
    let (said, took) = act(&mut w, ActionAst::Wield(8));
    assert_eq!((said.as_slice(), took), (&msgs[..1], true));
    let (said, took) = act(&mut w, ActionAst::WieldHands);
    assert_eq!((said.as_slice(), took), (&msgs[1..], false));
    assert_eq!(w.tape_left(), 0);
    assert_eq!(w.scheduler.turn, t.end["moves"].parse::<u64>().unwrap());
}

/// The trace's draws at the sites the engine models in `x`, `X` and one
/// `F` attack: the golem's movement (`mcalcmove`), but not its turn (it is
/// held still here: its attacks are M5b's), `known_hitum`'s flight roll and
/// the golem's `passive`.
fn engine_draws(t: &Trace) -> Vec<oracle::Draw> {
    let kept = [
        "mcalcmove",
        "dotwoweapon",
        "exercise",
        "hitum",
        "dmgval",
        "known_hitum",
        "passive",
        "maybe_generate_rnd_mon",
        "moveloop_core",
    ];
    let site = |d: &oracle::Draw| d.site.split(' ').next().unwrap_or("").to_string();
    oracle::draws(t)
        .into_iter()
        .filter(|d| kept.contains(&site(d).as_str()))
        .collect()
}

#[test]
fn swap_and_twoweapon_trace_replays() {
    for i in 1..=3 {
        let name = format!("swap-and-twoweapon-{i:02}");
        let t = oracle::load(&name);
        let mut w = hero(RoleId::Valkyrie);
        oracle::hero_from_header(&mut w, &t);
        let spear = carry(&mut w, K::SPEAR, Buc::Uncursed, 1, 1);
        let dagger = carry(&mut w, K::DAGGER, Buc::Uncursed, 0, 1);
        w.set_uwep(Some(spear));
        w.set_uswapwep(Some(dagger));
        let golem = target(&mut w, MonsterSpeciesId::STRAW_GOLEM, 10, 20);
        w.arena.actors[golem].ac = w
            .ruleset
            .monster_by_id(MonsterSpeciesId::STRAW_GOLEM)
            .unwrap()
            .ac;
        let held = &mut w.arena.actors[golem].mon;
        (held.mcanmove, held.mfrozen) = (false, 100);
        // C's golem was not held (it hits her in the trace): the +4 of
        // find_roll_to_hit against a helpless target is taken back
        w.progress.uhitinc -= 4;
        let msgs = oracle::messages(&t);
        w.attach_tape(engine_draws(&t));
        let (said, took) = act(&mut w, ActionAst::Swap);
        assert_eq!((said.as_slice(), took), (&msgs[..2], true), "{name}");
        let (said, took) = act(&mut w, ActionAst::TwoWeapon);
        assert_eq!((said.as_slice(), took), (&msgs[2..3], true), "{name}");
        let hp = w.arena.actors[golem].hp;
        let events = w.step_player_action(ActionAst::MeleeAttack(EAST));
        assert_eq!(w.tape_left(), 0, "{name}: C draws Rust did not make");
        // C's hits: the dagger's, then the spear's.
        let c_hits = msgs.iter().filter(|m| m.starts_with("You hit")).count();
        let landed: Vec<u32> = events
            .iter()
            .filter_map(|e| match e {
                GameEvent::AttackLanded { damage, .. } => Some(*damage),
                _ => None,
            })
            .collect();
        assert_eq!(landed.len(), c_hits, "{name}");
        assert_eq!(w.arena.actors[golem].hp, hp - landed.iter().sum::<u32>());
        assert!(w.worn().twoweap());
        let _ = ArmorSlot::Shield;
    }
}

// F134: `w -` of trace pet-abuse; C's setworn (worn.c) clears the old
// weapon's W_WEP, which the hero's line of the trace then leaves out
#[test]
fn the_weapon_put_away_is_no_longer_worn_in_the_hero_line() {
    let mut w = oracle::world_from_trace(&oracle::load("pet-abuse"));
    let (said, _) = act(&mut w, ActionAst::WieldHands);
    assert_eq!(said, vec!["You are bare handed.".to_string()]);
    let f = oracle::hero_fields(&w);
    let pack = f["pack"].as_array().unwrap();
    assert_eq!(pack[0]["o_id"], 57);
    assert!(pack[0].get("owornmask").is_none(), "{}", pack[0]);
    assert_eq!(pack[1]["owornmask"], 1024, "the alternate weapon stays");
}

// GR8-1: setworn (worn.c `oobj->owornmask &= ~wp->w_mask`) leaves the spear
// put away by `w -` no mask, so C's floor line of it has none
#[test]
fn the_weapon_put_away_and_dropped_is_not_worn_on_the_floor() {
    let mut w = oracle::world_from_trace(&oracle::load("pet-abuse"));
    let spear = w.arena.items_carried_by(w.player_id)[0];
    act(&mut w, ActionAst::WieldHands);
    let (said, _) = act(&mut w, ActionAst::Drop(0));
    assert_eq!(said, vec!["You drop a +1 spear.".to_string()]);
    let pile = oracle::sq_fields(&w, w.hero_coord())["pile"].clone();
    let line = pile.as_array().unwrap().iter().find(|o| o["o_id"] == 57);
    assert!(line.unwrap().get("owornmask").is_none(), "{pile}");
    assert_eq!(w.arena.items[spear].obj.owornmask, 0);
}

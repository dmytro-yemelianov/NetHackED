//! Frozen fingerprints of vanilla play. Arena runs and bestiary combat were
//! rebaselined on 2026-10-06 for the user-approved C-correct sampled-HP migration.
//! Arena runs were rebaselined again for approved item initialization/RNG draws.
//! All three families were rebaselined on 2026-10-07 for user-approved P04-P10 gameplay.
//! Arena runs and bestiary combat were rebaselined on 2026-12-10 for M2 S1a,
//! the C end of the game (end.c done/done_in_by). All three families were
//! rebaselined on 2026-12-10 for M2 S1c: C starting HP and Pw (u_init.c), the
//! kill message before the level-up (mon.c xkilled) and C level changes.
//! All three families were rebaselined on 2026-12-10 for M2 S2a, C's turn
//! loop (allmain.c moveloop_core): the new game's seer turn draw, random
//! monsters, hunger, regeneration, exercise and engraving wipe draws.
//! Event logs were rebaselined on 2026-12-11 for M2 S2b: C's dosearch0 has
//! no "You search the area but find nothing." line.
//! All three families were rebaselined on 2026-12-11 for M2 repair R-sim: C's
//! do_attack exercises Str (rn2(19)) on every swing, rubs the engraving under
//! the hero, and hitum exercises Dex (rn2(19)) on a hit.
//! Bestiary combat was rebaselined again for R-sim: a death by the stoning
//! timer ends with C's "You are a statue.", not "You turn to stone...".
//! Arena runs and bestiary combat were rebaselined on 2026-12-11 for M2 K1.
//! Runs: 3 of 144 games (seed 2 Healer x2, seed 3 Archaeologist) change by
//! C gethungry's rn2(10) while asleep or fainted (Unaware); reverting that
//! draw alone restores all four run fingerprints. Combat: 17 of 1149 fights:
//! mhitm_ad_plys 9 ("You are frozen by the X!" and the Dex exercise draw),
//! the nurse's mhitm_ad_heal 3, mhitm_ad_famn 3 (no negation roll, Con
//! exercise, rn1(40, 40) hunger) and the Unaware draw during a homunculus's
//! sleep 2. Event logs are unchanged.
//! All three families were rebaselined on 2026-12-11 for M3 X1: C's starting
//! kits (u_init.c ini_inv, u_init_role, u_init_race) and gold. Every game
//! changes: the kit's draws come first, and the pack, the wielded weapon, the
//! worn armor, AC, spells and gold follow C; reverting X1 restores all 16.
//! All three families were rebaselined on 2026-12-11 for M3 S1: the level-1
//! abilities of C u_init_misc's adjabil(0, 1). Runs: 15 of 144 games, every
//! one a Monk's (Fast from XL1: u_calc_moveamt's rn2(3)); logs: the Monk;
//! combat: 6 of 1149 fights, the Valkyrie's cold resistance against the four
//! liches, the ice troll and the ice devil. Reverting that call alone
//! restores all 16.
//! Bestiary combat was rebaselined on 2026-12-11 for M3 B1: peace_minded's
//! Erinys and minion steps (makemon.c:2280-2281, 2298-2299) take no draw.
//! Bestiary combat was rebaselined on 2026-12-11 for M3 S2: 28 of 1149
//! fights. 25: uhitm.c:3155's s_suffix(Monnam(magr)) ("The snake's bite was
//! poisoned!"); 3: Death's touch as C's mhitm_ad_deth (no negation roll,
//! rn2(20), "Death reaches out with its deadly touch.") and the Wizard's worn
//! cloak giving EAntimagic through setworn. Reverting those three restores
//! all three combat fingerprints; runs and logs are unchanged.
//! All three families were rebaselined on 2026-12-11 for M3 K1, C's weapon
//! skills and hitval/dmgval (weapon.c). Runs: 34 of 144 games; bare hands'
//! C table (weapon.c:1603, 1698: Unskilled +0 damage, not -2; martial arts
//! x2 to hit, x3 damage) 22 (every Monk and Tourist game that changed),
//! blessed weapons against undead and demons (hitval +2, dmgval rnd(4)) 7,
//! the two-handed sword's extra d(2,6) against large monsters 5 (Barbarian).
//! Logs: the Monk (bare hands) and the Barbarian (extra dice). Combat: 94 of
//! 1149 fights, 92 blessed weapons against undead and demons and 2 the
//! Valkyrie's spear against kebabable titan and Chromatic Dragon (+2 to
//! hit). Reverting each cause alone restores exactly its games; reverting
//! all of them restores all 16.
//! Bestiary combat at the S2 and K1 merge is both slices' causes together;
//! runs and logs are K1's (S2 moved neither).
//! Arena runs were rebaselined on 2026-12-11 for M3 S3: C moveloop_preamble's
//! set_wear(NULL) runs the starting gear's Helmet_on, and the Archaeologist's
//! fedora gives change_luck(1) (do_wear.c:437). Runs: 3 of 144 games (seed 2
//! Archaeologist SurvivalHeuristic and PetTesterTactical, seed 3
//! Archaeologist RandomBaseline); reverting the set_wear call alone restores
//! all four run fingerprints. Logs and combat are unchanged.
//! Gate 1: the values are S3+S4 (Archaeologist set_wear luck, runs), K2+K3 (oc_hitbon, shade, dofire) and S5+S6 together.
//! All three families were rebaselined on 2026-12-12 for M4 G3: the kit and
//! room loot come from C's mksobj and mkobj (mkobj.c), with their id, class,
//! type and erosion draws. Runs: 128 of 144 games; the kit alone moves 127,
//! room loot alone 79. Logs: 8 of 9 roles (not the Rogue) and combat: 1147 of
//! 1149 fights, all by the kit: they stay on level 1, which has no room loot.
//! Reverting u_init.rs and stairs.rs to G2 restores all 16.
//! Arena runs were rebaselined on 2026-12-12 for the gate 1 repairs GR1-15 and
//! GR1-16: 69 of 144 games (none of seed 1). GR1-15 alone moves 67, all by the
//! Amulet of Dungeons level 5, which `mongets` makes with `init` true (the
//! draws of mkobj.c:1060-1068); GR1-16 alone moves 16, all the
//! speedrunner's, by level_difficulty with the Amulet (dungeon.c:2034, the
//! deepest level reached). Switching both off restores all four values; logs
//! and combat are unchanged.
//! Runs 1, 3 and 4 were rebaselined on 2026-12-12 for M4 K1: what is picked up
//! gets the letter after the last one given (invent.c assigninvlet) and the
//! pack is in letter order, so it no longer takes the place of something used
//! up. Reverting the order alone (arena `sort_invent`) restores all three.
//! Bestiary combat was rebaselined on 2026-12-12 for the repair of review GR1
//! (no line shows the true name of an unknown object): 15 of 1149 fights, each
//! in one line and in no result. 13 are thefts, now C steal's "She stole a +1
//! spear." and "The monkey stole ..." (Valkyrie 5, Wizard 4, Rogue 4); 2 are
//! the Valkyrie's liches that curse the pack, now sit.c rndcurse's two lines.
//! Runs and logs are unchanged.
//! All three families were rebaselined on 2026-12-12 for GR3-7: a kill says C
//! xkilled's "You kill the jackal!" (mon.c:3506). Logs (Rogue and Monk) and
//! combat move by the text of that line alone: the old text restores all 12.
//! Runs 2, 3 and 4 move by `monsters_slain`, which counted a spell's kill
//! twice, by its event and by a line C does not have ("is slain by magic!");
//! that line and its count restore all four.
//! Arena runs were rebaselined on 2026-12-13 for M5a S1, the hero's sight as
//! in C (vision.c): 45 of 144 games, all with seeds 2 to 4. The policies act
//! on `compute_perception`, which ended 8 squares from the hero and now shows
//! a lit room whole; the old field of view alone restores all four.
//! Event logs and bestiary combat were rebaselined on 2026-12-13 for M5a N1, a
//! monster's name as do_name.c x_monnam forms it: "The fox hits", "It hits",
//! "the gnome lady", "the woman-at-arms" (a Valkyrie's rank). The events are
//! the same 25908 before and after, 7043 of them differ, all in the text of a
//! line (7 of 9 logs, 1062 of 1149 fights). Runs are unchanged.
//! All three families were rebaselined on 2026-12-14 at M5a gate 2, where
//! the lanes of wave 2 meet (the file held D1's values): death (D1: a kill's
//! gift on rn2(6), corpse_chance, the pack that falls), the monsters' turn
//! (T2: dochug, m_move, distfleeck, mcalcmove), travel (V1 rloc in C's order,
//! combat; V2 hiders on return, runs[1..3], and setmangry, combat), pets (P1:
//! a new game has its pet; P2: it moves through dog_move), each proven on its
//! lane, and the gate's own: movemon's dmonsfree (fb39f02f) moves runs[1..3],
//! logs 0, 2-6, 8 and combat (proven: without the call exactly those
//! differ), and a pet that drops through relobj's droppables (f1ae3b4c)
//! moves all 16 (proven: with relobj's old pet stub all 16 differ).
//! newcham's mon_moving block (b4346f09) moves none (taken out, all 16 are
//! the same). Five runs in five processes give the same values.
//! Event logs were rebaselined on 2026-12-23 where M6b meets the view's
//! `FlightDrawn` event: the Tourist's step 240 has it for the thing thrown
//! there, and the other 299 steps and 8 roles are the same line by line.
//! Event logs were rebaselined on 2026-12-24 for the view's `BlowSwung`
//! event, one before each of the hero's blows.
//! Combat was rebaselined the same day for `BlowSwung` and because `F` now
//! goes as C's `domove_core` does: an engulfed hero's blows reach the
//! engulfer, and a confused or stunned hero strikes a random way.
//! Both met M7a on 2026-12-25: with the two taken out of the merge, the
//! values of M7a pass.
//! Combat was rebaselined on 2026-12-25 for the view's `HeroHurt` event, and
//! `RayDrawn` now goes before what the ray did: with the one taken out and
//! the other put back, all 3 old values pass.
//! Runs and logs were rebaselined the same day for the rn2(100) that C's
//! `role_init` draws for the gender of an Archaeologist's and a Wizard's
//! nemesis, and the rn2(13) of a Priest's gods: without them all old values pass.
//! All values were rebaselined the same day for the rn2(10) that C's
//! `u_init_misc` draws for the hand she uses: without it all values of the
//! step before pass.
//! And once more for the draws of C's `vary_init_attr`, two for each attribute,
//! between `init_attr` and `u_init_carry_attr_boost`: without them all values
//! of the step before pass, whatever else that step changed.
//! The roles met the rest of M7b on 2026-12-25: with these three groups of draws
//! taken out of the merge, all 16 values of the rest pass.
//! Unintended changes fail.
use nethacked_agent::arena::run_seed_games;
use nethacked_data::monsters::{MonsterArchetype, BESTIARY};
use nethacked_data::roles::{get_role, Gender, RaceId, RoleId};
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Direction};

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

const ROLES: [RoleId; 9] = [
    RoleId::Valkyrie,
    RoleId::Wizard,
    RoleId::Barbarian,
    RoleId::Rogue,
    RoleId::Knight,
    RoleId::Monk,
    RoleId::Healer,
    RoleId::Tourist,
    RoleId::Archaeologist,
];

const DIRS: [Direction; 8] = [
    Direction::North,
    Direction::NorthEast,
    Direction::East,
    Direction::SouthEast,
    Direction::South,
    Direction::SouthWest,
    Direction::West,
    Direction::NorthWest,
];

// M3 K2: seeds 2-4 moved with `oc_hitbon` in `hitval` (weapon.c:159).
// M4 X4: seeds 2 and 3 move with the order of a pile. `,` takes the top
// object of equal rank, and the top one is the newest (mkobj.c place_object):
// of two corpses it took the one in the higher arena slot, which a reused
// slot made the older one (first case: turn 150, (48,8), seed 2).
// M5b G1: seed 3 moves with the thieves' handlers (steal.c, uhitm.c
// mhitm_ad_sgld, _sedu, _samu, _ssex); one game of the seed.
// M5b Y1: seed 3 moves with `cuss` (wizard.c): its `!rn2(5)` in dochug
// (monmove.c:984), its run after MMOVE_DONE and its own draws; putting the
// three back restores the old value.
// M5b L1: all four move with known_hitum's `rn2(25)` flight of a target
// that lives (uhitm.c:625); taking the draw out restores the old values.
// M5b S9: seed 2 moves with the passive freeze's multi_reason (uhitm.c:104
// dynamic_multi_reason): a frozen hero is unresponsive to a thief (steal.c:133,
// :517); `unresponsive` blind to "frozen" restores the old value.
// M5c C1: all four move with dosounds (sounds.c:202): a level with a vault or another
// special room, as L2 makes them, draws `rn2(200)` each turn. M5c R1: seeds 1 and 3 move with the `rnd(5)` of
// maybe_smudge_engr (hack.c) too. Without the two, the old values pass.
// M6a L1: seed 1 moves with the pit of doopen_indir (lock.c:816): from a pit she reaches no door.
// Taking that test out restores the old value.
// M6a D2: all four move with moverock (hack.c), the commit 2486ca0c alone: the hero pushes a
// boulder as C does, which twelve push traces replay whole. The commit before it, af8edae3, has
// the old values.
// M6a Q1: runs, logs and combat all move with F63: a new game makes the hero's hit points, power
// and first abilities before her first level (allmain.c newgame); the commit before 4ee46054 has the
// old values. Then the fountains and sinks of dosounds (sounds.c:211, `rn2(400)` and `rn2(300)`)
// move all four runs, logs 1, 3, 4, 8 and 9 and combat[1]: without `water_sounds` the logs,
// combat and runs 3 and 4 of 4ee46054 are back. Runs 1 and 2 move once more with a headstone, whose text does not
// wear and is no Elbereth (hack.c maybe_smudge_engr, monmove.c onscary).
// M6a Z1: all 16 (runs, logs, combat) move with F205: a new game no longer places three items on
// the first level; the commit before 65b12458 has the old values.
// M6b S1: all four runs move with the bots' route (arena/route.rs), which no longer repeats a step
// refused without taking time (a boulder, a hole); with that file of 64a6a86f the old values pass.
// M6b R1: runs 1 and 2 move with the zoos and swamps (mkroom.c mkzoo, mkswamp); with these two calls
// taken out of `do_mkroom` the old values pass.
// M6b M1: all four move with the order of rooms of one left edge, as C's `qsort` leaves them
// (mklev.c sort_rooms); with a stable sort there the old values pass.
// M6b M2: all four runs, logs 2, 5, 6 and 7, combat[0] and [2] move with wipeout_text (engrave.c:120): a
// text wears by characters, each with its draws; the commit before, 294cdbbd, has the old values.
// M6b C2: all 16 (runs, logs, combat) move with the dungeon of a new game (allmain.c:789 init_dungeons):
// its draws come before the first level, whose rooms have C's themes. The commit before, 6e86602e, with that
// one call put into `newgame_level` gives all nine new logs, combat[1] and combat[2]; combat[0] has a
// further cause in the rest of the commit, not found, and the runs were not tried there.
// M6c W1: all four runs and logs 5 and 7 (the Monk's and the Tourist's) move with the `rnd(100)` of
// hmon_hitmon_stagger (uhitm.c:1576), which a blow of bare hands draws; with that one draw taken out
// the old values pass.
// M7 kick: all four runs move with C's kick_door (dokick.c): the bots kick locked doors, which used to
// break for sure and now hold unless `rnl(35)` is low; with the old `handle_kick` the old values pass.
// M7a G1: all four move with C's doengrave and engrave (engrave.c): the hurt bot's Elbereth in the
// dust is an occupation whose letters go wrong by `rn2(25)`, where it was one sure step; with the
// old writing in the arm of `ActionAst::Engrave` alone the old values pass.
// M7a S1: seeds 2 to 4 move with `spelleffects` (spell.c), by which the bots' force bolt can fail,
// has C's range and damage and rolls to hit. With the old `handle_cast` alone back, all pass.
// M7a Y3: seeds 1 to 3 move with GR29-1, a wounded hero who is Stressed and cannot step or strike
// (hack.c:2620 carrying_too_much). With the old test of `too_much_to_move` alone back, all pass.
// M7a Y4: seeds 1 and 2 move with the second Elbereth (GR29-9): a bot says no to C's "add to the
// current engraving?" (engrave.c doengrave), and the tactical bot does not write on a square that
// reads Elbereth. The two repairs together give these values; with Y3's test back, Y4's own pass
// (2_010_981_335_699_134_668, 18_006_429_631_658_331_365 and the old seeds 3 and 4).
// M7b L1: seed 2 moves with the `exercise(A_WIS, FALSE)` of peffect_oil (potion.c:1293), which a
// quaffed potion of oil draws; with that one call taken out the old value passes.
// M7b D2: all four move with C's peffects (potion.c), above all healing. Game by game against the
// commit before: 21 of the 144 differ, each after a potion of D2's was drunk (first healing 8,
// extra healing 9, sickness 2, oil 1, blindness 1); none differs of the 115 which drank none and
// read no scroll.
// M7b D1: seeds 3 and 4 move with C's detection (detect.c). Against D2's commit 2 of the 144 games
// differ, one after a potion of monster detection, one after one of object detection; none differs
// of the 142 that detected nothing.
// Both together (light and scrolls): seeds 1, 3 and 4 have the values of D1; seed 2 has L1's draw on
// top of D2's potions, and with that one call taken out D2's 2_772_385_965_861_657_807 passes.
// M7b E2: seeds 1 and 2 move with `hatch_egg` (timeout.c): an egg whose timer runs out hatches.
// With that function returning at once the old values pass.
const EXPECTED_RUNS: [u64; 4] = [
    508_972_920_829_744_929,
    14_339_749_232_467_737_944,
    13_167_661_826_974_223_126,
    2_112_468_904_488_551_272,
];
// M3 K2: the Barbarian moved with the two-handed 3/2 Str bonus
// (uhitm.c:1468). M3 K3: all nine move with the scripted `f` as C's
// dofire: an empty quiver says "You have no ammunition readied."
// (dothrow.c:524) instead of "You have nothing quivered."; the Knight's
// alternate lance is fire-assist's swap plan (no line, no time); the
// Tourist's quivered darts fly as throw_obj/throwit. Reverting `fire` to
// the old handle_fire alone restores all nine.
// M5b L1: logs 6 and 7 move with known_hitum's `rn2(25)` flight (uhitm.c:625);
// taking the draw out restores the old values.
// M5c C1: all nine move with dosounds (sounds.c:202): a level with a vault or another
// special room, as L2 makes them, draws `rn2(200)` each turn. M5c R1: and all nine with test_move's silent refusal
// at a wall (hack.c, no `mention_walls`). Without the two, the old values pass.
// M6a gate 1: runs, logs and combat all move with M1: a new level draws C's traps, victims, furniture
// and ore (mklev.c mktrap); with the old `mklev` the old values pass (proven
// in lane trap). W1 moves the logs alone by dodown's "You can't go down here." (do.c). R1 moved all
// three combat values on the old levels, by the clouds monsters leave; on M1's levels the merge moved
// two, and combat[0] kept its value.
// The runs moved a second time in the merge, over lane trap's values with M1. T2 and T3 did it, with
// E1: with `mk_trap_statue` and `mkroll_launch` (levels) and the pit, hole, web, statue, mine,
// boulder, square and teleport arms of `trapeffect_selector` returning at once, runs 1 and 4 give
// lane trap's values again. Runs 2 and 3 do not, and what else moves them is not found. R1's clouds
// move none.
// M6a Y2: seeds 1 and 2 move with the iron bars a monster may not pass (mon.c:2225 mfndpos): ordinary
// levels have them (mklev.c:784). Taking the test out restores the old values.
// M7b A1: six move with the place of `AttackLanded` in the step: it is pushed where C deals the damage
// (`hmon_hitmon`, uhitm.c), before the pet's yelp. With the events of a step sorted, all are the old.
// M7c T2: log 9 moves with dofire (dothrow.c), which applies the wielded bullwhip or polearm when
// nothing is quivered; with that one branch of `fire` taken out the old value passes.
const EXPECTED_LOGS: [u64; 9] = [
    17_366_065_504_817_511_739,
    927_220_254_532_349_711,
    15_003_084_052_294_243_724,
    11_586_492_850_141_718_931,
    13_019_126_273_657_662_386,
    13_326_466_896_514_377_009,
    11_472_632_018_158_575_457,
    13_023_278_245_593_762_634,
    18_396_463_494_258_439_607,
];

#[test]
fn golden_vanilla_runs_are_unchanged() {
    let mut fingerprints = Vec::new();
    for seed in 1..=4u64 {
        let results = run_seed_games(seed, &ROLES, 400);
        let json = serde_json::to_vec(&results).expect("RunResult serializes");
        fingerprints.push(fnv1a(&json));
    }
    assert_eq!(fingerprints, EXPECTED_RUNS);
}

/// Neighbouring coordinate of `c` in direction `d` (saturating at 0).
fn neighbour(c: Coord, d: Direction) -> Coord {
    let (dx, dy): (isize, isize) = match d {
        Direction::North => (0, -1),
        Direction::NorthEast => (1, -1),
        Direction::East => (1, 0),
        Direction::SouthEast => (1, 1),
        Direction::South => (0, 1),
        Direction::SouthWest => (-1, 1),
        Direction::West => (-1, 0),
        Direction::NorthWest => (-1, -1),
        _ => (0, 0),
    };
    Coord {
        x: c.x.saturating_add_signed(dx),
        y: c.y.saturating_add_signed(dy),
    }
}

/// Scripted action for step `i`: movement (8 dirs x5), search x10, rest x20,
/// then melee into each neighbour, a fire, a pick-up and a descend attempt.
fn scripted_action(i: usize, player: Coord) -> ActionAst {
    // One cycle = 40 moves + 10 searches + 20 waits + 8 melee + fire + pickup + descend = 81.
    let k = i % 81;
    match k {
        0..=39 => ActionAst::Move(DIRS[k / 5]),
        40..=49 => ActionAst::Search,
        50..=69 => ActionAst::Wait,
        70..=77 => ActionAst::MeleeAttack(neighbour(player, DIRS[k - 70])),
        78 => ActionAst::Fire(Direction::East),
        79 => ActionAst::PickUp,
        _ => ActionAst::Descend,
    }
}

/// Hero inventory as "name:enchantment" in arena order.
fn inventory_fingerprint(world: &SimulationWorld) -> String {
    world
        .arena
        .items_carried_by(world.player_id)
        .iter()
        .filter_map(|id| world.arena.items.get(*id))
        .map(|it| format!("{}:{};", it.name, it.enchantment))
        .collect()
}

fn character(role: RoleId) -> nethacked_data::CharacterConfig {
    nethacked_data::CharacterConfig {
        name: format!("{role:?}"),
        role,
        race: RaceId::Human,
        gender: Gender::Female,
        alignment: get_role(role).default_alignment,
        pettype: Default::default(),
    }
}

fn play_role(role: RoleId) -> u64 {
    let mut world = SimulationWorld::new_with_character(7, character(role));
    let mut step_events = Vec::new();
    for i in 0..300 {
        let player = world.arena.actors.get(world.player_id).map(|a| a.coord);
        let Some(player) = player else { break };
        let events = world.step_player_action(scripted_action(i, player));
        step_events.push(events);
    }
    let p = world.arena.actors.get(world.player_id).expect("player");
    let summary = (
        p.hp,
        p.max_hp,
        p.ac,
        world.depth,
        world.scheduler.turn,
        p.coord,
    );
    let mut bytes = format!("{role:?}").into_bytes();
    bytes.extend(inventory_fingerprint(&world).into_bytes());
    bytes.extend(serde_json::to_vec(&world.event_log).expect("event_log serializes"));
    bytes.extend(serde_json::to_vec(&step_events).expect("step events serialize"));
    bytes.extend(serde_json::to_vec(&summary).expect("summary serializes"));
    fnv1a(&bytes)
}

#[test]
fn golden_vanilla_event_logs_are_unchanged() {
    let logs: Vec<u64> = ROLES.iter().map(|&r| play_role(r)).collect();
    assert_eq!(logs, EXPECTED_LOGS);
}

const COMBAT_ROLES: [RoleId; 3] = [RoleId::Valkyrie, RoleId::Wizard, RoleId::Rogue];
// M3 K2: a shade takes no damage from a non-silver weapon (weapon.c:307).
// M5b G1: the thieves (leprechaun, monkey, incubus, the Wizard...) reach
// their handlers. M5b G2: the touches (gremlin, nurse, mind flayers, xan,
// quantum mechanic, genetic engineer, Pestilence, Demogorgon, Scorpius);
// reverting G2's routing in hero_ad_effect restores G1's values.
// M5b Y1: `cuss` (as for seed 3 of the runs) and the covetous monsters'
// `strategy` and `tactics` (wizard.c), which a stub returning 0 was before;
// putting both back restores the old values.
// M5b L1: all three move with known_hitum's `rn2(25)` flight (uhitm.c:625),
// the Valkyrie's also with make_corpse's drops (mon.c:582-731: dragon
// scales, unicorn horn, worm tooth, a golem's remains, a pudding's glob)
// and its oname and stackobj; taking out the draw and the drops restores
// the old values.
// M5c C1: all three move with dosounds (sounds.c:202): a level with a vault or another
// special room, as L2 makes them, draws `rn2(200)` each turn. Without it, the old values pass.
// M7a C1: the Valkyrie's and the Rogue's move with the genetic engineer, whose touch goes on
// into `polyself` (mhitm.c:1136); the Rogue's also with the werejackal and the wererat, whose
// lycanthropy draws `rn2(80)` each turn (allmain.c:328). Without the two, the old values pass.
// M7b A1: all three move with the place of `AttackLanded` in the step: it is pushed where C deals the damage
// (`hmon_hitmon`, uhitm.c), before the pet's yelp. With the events of a step sorted, all are the old.
// M7c X1: the Rogue's moves with do_attack's "You begin bashing monsters with your bare hands."
// (uhitm.c:539, gu.unweapon) after her weapon is taken. Without the line, the old value passes.
// M7c S1: the Wizard's moves with the steam vortex alone: it kills her inside, and C's `done` does
// not come back to expel her (mhitu.c gulpmu). Without the guard in `gulp_let_out`, the old value passes.
// M7c H1: the Valkyrie's and the Rogue's move where the genetic engineer has given her a form: she
// fights with its attacks (`hmonas`, uhitm.c) and hits at its level (`find_roll_to_hit`; `abon`,
// weapon.c); the Valkyrie's also with the shade her spear passes through (`shade_miss`, uhitm.c).
// Without the form's blows and level and the shade's line, the old values pass.
// M7c Y3: all three move with what a nemesis says who comes to the hero (quest.c nemesis_speaks: the
// Dark One, Thoth Amon, Ashikaga Takauji, Scorpius). With `nemesis_speaks` left out of `quest_talk`,
// the old values pass.
const EXPECTED_COMBAT: [u64; 3] = [
    1_617_833_127_869_490_031,
    9_702_590_495_705_280_785,
    18_184_113_824_736_476_904,
];

/// Every bestiary entry (all 383 C species) fights the hero for up to 20
/// alternating melee/wait steps.
fn bestiary_combat(role: RoleId) -> u64 {
    assert_eq!(BESTIARY.len(), 383, "NetHack 5.0 has 383 species");
    combat_over(role, BESTIARY)
}

fn combat_over(role: RoleId, species: &[MonsterArchetype]) -> u64 {
    let mut all = Vec::new();
    for arch in species {
        let mut world = SimulationWorld::new_with_character(11, character(role));
        let hero = world.arena.actors.get(world.player_id).expect("hero").coord;
        let mut bytes = format!("{:?}|{}|", arch.id, arch.name).into_bytes();
        let Some(mid) = world.spawn_monster_near(arch.id, hero) else {
            bytes.extend(b"nospawn");
            all.push(fnv1a(&bytes));
            continue;
        };
        let mut events = Vec::new();
        for step in 0..20 {
            let (Some(h), Some(m)) = (
                world.arena.actors.get(world.player_id),
                world.arena.actors.get(mid),
            ) else {
                break;
            };
            if h.is_dead || m.is_dead {
                break;
            }
            let action = if step % 2 == 0 {
                ActionAst::MeleeAttack(m.coord)
            } else {
                ActionAst::Wait
            };
            events.push(world.step_player_action(action));
        }
        let h = world
            .arena
            .actors
            .get(world.player_id)
            .map(|h| (h.hp, h.ac));
        let m = world
            .arena
            .actors
            .get(mid)
            .map(|m| (m.hp, m.is_peaceful, m.is_dead));
        bytes.extend(serde_json::to_vec(&(&events, &world.event_log, h, m)).expect("serialize"));
        all.push(fnv1a(&bytes));
    }
    let bytes = serde_json::to_vec(&all).expect("serialize");
    fnv1a(&bytes)
}

#[test]
fn golden_vanilla_bestiary_combat_is_unchanged() {
    let got: Vec<u64> = COMBAT_ROLES.iter().map(|&r| bestiary_combat(r)).collect();
    assert_eq!(got, EXPECTED_COMBAT);
}

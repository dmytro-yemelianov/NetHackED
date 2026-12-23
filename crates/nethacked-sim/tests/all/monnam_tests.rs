//! M5a N1: how a monster is named (do_name.c), against the table C wrote
//! (`tests/oracle/names`) and on staged monsters.

use nethacked_arena::{ActorId, ActorSex, MApType};
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{create_monster_record, MonsterSpeciesId as Pm, Prop, WornMask};
use nethacked_i18n::monnam::{
    self, x_monnam, Article, MonsterView, AUGMENT_IT, EXACT_NAME, SUPPRESS_IT, SUPPRESS_NAME,
};
use nethacked_sim::oracle::{load_table, StateLine};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{BranchId, Coord, Direction, Locale, Tile, COLNO, ROWNO};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const EN: Locale = Locale::En;

fn number(row: &StateLine, key: &str) -> u32 {
    let text = row.fields[key].to_string();
    let text = text.trim_matches('"');
    match text.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).unwrap(),
        None => text.parse().unwrap(),
    }
}

fn article(row: &StateLine) -> Article {
    let all = [Article::None, Article::The, Article::A, Article::Your];
    all[number(row, "article") as usize]
}

/// The name the row asks for.
fn named(row: &StateLine, view: &MonsterView) -> String {
    let Some(wrapper) = row.fields.get("wrapper") else {
        assert_eq!(row.words[1], "x_monnam");
        let adjective = row.fields["adjective"].as_str().filter(|a| !a.is_empty());
        let (suppress, called) = (number(row, "suppress"), number(row, "called") != 0);
        return x_monnam(view, article(row), adjective, suppress, called, EN);
    };
    match wrapper.as_str().unwrap() {
        "l_monnam" => monnam::l_monnam(view, EN),
        "mon_nam" => monnam::mon_nam(view, EN),
        "noit_mon_nam" => monnam::noit_mon_nam(view, EN),
        "some_mon_nam" => monnam::some_mon_nam(view, EN),
        "Monnam" => monnam::monnam_cap(view, EN),
        "noit_Monnam" => monnam::noit_monnam_cap(view, EN),
        "Some_Monnam" => monnam::some_monnam_cap(view, EN),
        "noname_monnam" => monnam::noname_monnam(view, article(row), EN),
        "m_monnam" => monnam::m_monnam(view, EN),
        "y_monnam" => monnam::y_monnam(view, EN),
        "YMonnam" => monnam::y_monnam_cap(view, EN),
        "Adjmonnam" => {
            let adjective = row.fields["adjective"].as_str().unwrap();
            monnam::adjmonnam_cap(view, adjective, EN)
        }
        "a_monnam" => monnam::a_monnam(view, EN),
        "Amonnam" => monnam::a_monnam_cap(view, EN),
        "distant_monnam" => monnam::distant_monnam(view, article(row), EN),
        other => panic!("{other} has no function here"),
    }
}

#[test]
fn every_name_of_the_table_is_as_in_c() {
    let table = load_table("names");
    assert!(!table.groups.is_empty());
    let mut wrong = Vec::new();
    for group in &table.groups {
        let world = table.world_for(group);
        let m_id = number_of(&group.fields["mon"]);
        let found = world.arena.actors.iter().find(|(_, a)| a.mon.m_id == m_id);
        let view = world.monster_view(found.expect("the group's monster").0);
        assert!(!group.rows.is_empty(), "{}", group.label);
        for row in &group.rows {
            let (want, got) = (row.fields["text"].as_str().unwrap(), named(row, &view));
            if want != got {
                let asked = (&row.words, &row.fields);
                wrong.push(format!("{} {asked:?}\n C {want}\n R {got}", group.label));
            }
        }
    }
    let some = wrong[..wrong.len().min(8)].join("\n");
    assert!(wrong.is_empty(), "{} differ\n{some}", wrong.len());
}

fn number_of(value: &serde_json::Value) -> u32 {
    value.as_u64().unwrap() as u32
}

fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// A lit level of floor with the hero alone at (5, 5).
fn hall() -> SimulationWorld {
    // no pet: its draws at the start would change the fights' rolls
    let mut w = one_hero::with(
        12,
        nethacked_data::CharacterConfig {
            pettype: nethacked_data::PetType::None,
            ..Default::default()
        },
    );
    w.level = nethacked_dungeon::DungeonLevel::new_solid(Tile::Room);
    w.level.lit = Some(vec![vec![true; ROWNO]; COLNO]);
    let pid = w.player_id;
    w.arena.actors.retain(|id, _| id == pid);
    w.arena.items.retain(|_, _| false);
    w.arena.actors[pid].coord = at(5, 5);
    w
}

fn spawn(w: &mut SimulationWorld, species: Pm, c: Coord) -> ActorId {
    let rec = create_monster_record(species, c, &mut w.rng.clone());
    w.arena.spawn_actor(rec)
}

fn hide(w: &mut SimulationWorld, mon: ActorId) {
    w.arena.actors[mon].mon.minvis = true;
}

fn the(w: &SimulationWorld, mon: ActorId) -> String {
    monnam::mon_nam(&w.monster_view(mon), EN)
}

#[test]
fn an_unseen_monster_is_it() {
    let mut w = hall();
    let mon = spawn(&mut w, Pm::ORC, at(8, 5));
    assert_eq!(the(&w, mon), "the orc");
    hide(&mut w, mon);
    let view = w.monster_view(mon);
    assert_eq!(monnam::monnam_cap(&view, EN), "It");
    assert_eq!(monnam::monnam_cap(&view, Locale::Uk), "Щось");
    assert_eq!(monnam::some_mon_nam(&view, EN), "someone");
    assert_eq!(monnam::some_mon_nam(&view, Locale::Uk), "хтось");
    assert_eq!(monnam::noit_mon_nam(&view, EN), "the invisible orc");
    let jackal = spawn(&mut w, Pm::JACKAL, at(9, 5));
    hide(&mut w, jackal);
    let some = monnam::some_monnam_cap(&w.monster_view(jackal), EN);
    assert_eq!(some, "Something");
    // what she senses she names
    w.set_intrinsic(Prop::DetectMonsters, FROMOUTSIDE);
    assert_eq!(the(&w, mon), "the invisible orc");
}

#[test]
fn a_named_dog_has_no_article() {
    let mut w = hall();
    let dog = spawn(&mut w, Pm::LITTLE_DOG, at(8, 5));
    w.christen_monst(dog, "Fido");
    assert_eq!(the(&w, dog), "Fido");
    w.arena.actors[dog].is_tame = true;
    let view = w.monster_view(dog);
    assert_eq!(monnam::y_monnam(&view, EN), "Fido");
    assert_eq!(monnam::adjmonnam_cap(&view, "poor", EN), "The poor Fido");
    assert_eq!(monnam::l_monnam(&view, EN), "little dog called Fido");
    assert_eq!(monnam::noname_monnam(&view, Article::A, EN), "a little dog");
    // do_name.c:141: a long name is cut to what PL_PSIZ holds
    w.christen_monst(dog, &"x".repeat(80));
    let name = w.arena.actors[dog].mon.mgivenname.clone();
    assert_eq!(name.unwrap().len(), 62);
    // do_name.c:56: an empty one takes the name away
    w.christen_monst(dog, "");
    assert_eq!(the(&w, dog), "the little dog");
}

#[test]
fn the_saddled_pony_and_the_poor_kitten() {
    let mut w = hall();
    let pony = spawn(&mut w, Pm::PONY, at(8, 5));
    w.arena.actors[pony].mon.misc_worn_check = WornMask::W_SADDLE.bits();
    assert_eq!(the(&w, pony), "the saddled pony");
    // "saddled" is left out beside a name, and by a blind hero
    w.christen_monst(pony, "Star");
    assert_eq!(the(&w, pony), "Star");
    w.christen_monst(pony, "");
    w.set_intrinsic(Prop::DetectMonsters, FROMOUTSIDE);
    w.set_intrinsic(Prop::Blinded, FROMOUTSIDE);
    assert_eq!(the(&w, pony), "the pony");
    let kitten = spawn(&mut w, Pm::KITTEN, at(7, 5));
    w.arena.actors[kitten].is_tame = true;
    let view = w.monster_view(kitten);
    let poor = x_monnam(&view, Article::Your, Some("poor"), 0, false, EN);
    assert_eq!(poor, "your poor kitten");
    let uk = x_monnam(&view, Article::Your, Some("poor"), 0, false, Locale::Uk);
    assert_eq!(uk, "бідолаха кошеня");
}

#[test]
fn the_oracle_takes_the_and_medusa_does_not() {
    let mut w = hall();
    let mut name = |species, article, adjective| {
        let mon = spawn(&mut w, species, at(8, 5));
        let text = x_monnam(&w.monster_view(mon), article, adjective, 0, false, EN);
        w.arena.actors.remove(mon);
        text
    };
    assert_eq!(name(Pm::ORACLE, Article::A, None), "the Oracle");
    assert_eq!(name(Pm::ORACLE, Article::The, None), "the Oracle");
    assert_eq!(name(Pm::MEDUSA, Article::The, None), "Medusa");
    assert_eq!(
        name(Pm::MEDUSA, Article::A, Some("angry")),
        "the angry Medusa"
    );
    assert_eq!(name(Pm::ORCUS, Article::A, None), "Orcus");
    let wizard = Pm::WIZARD_OF_YENDOR;
    assert_eq!(name(wizard, Article::A, None), "the Wizard of Yendor");
    assert_eq!(name(wizard, Article::None, None), "Wizard of Yendor");
    // do_name.c:1002: he refuses a name, but if he had one
    let mon = spawn(&mut w, wizard, at(8, 5));
    w.christen_monst(mon, "Rodney");
    assert_eq!(
        monnam::l_monnam(&w.monster_view(mon), EN),
        "Wizard of Yendor called Rodney"
    );
    assert_eq!(the(&w, mon), "the Rodney");
}

#[test]
fn an_unseen_pet_is_your_kitten() {
    let mut w = hall();
    let mon = spawn(&mut w, Pm::KITTEN, at(8, 5));
    hide(&mut w, mon);
    let pet = |w: &SimulationWorld| monnam::y_monnam_cap(&w.monster_view(mon), EN);
    w.arena.actors[mon].is_tame = false;
    assert_eq!(pet(&w), "It");
    w.arena.actors[mon].is_tame = true;
    assert_eq!(pet(&w), "Your invisible kitten");
    assert_eq!(the(&w, mon), "it");
}

/// The steed, the engulfer and, once the game is over, every monster have
/// their names (do_name.c:847-869).
#[test]
fn some_monsters_are_never_it() {
    let mut w = hall();
    let mon = spawn(&mut w, Pm::ICE_VORTEX, at(5, 5));
    hide(&mut w, mon);
    assert_eq!(the(&w, mon), "it");
    w.hero.mount = Some(nethacked_types::MountState {
        steed_id: mon,
        saddle_equipped: true,
    });
    assert_eq!(the(&w, mon), "the invisible ice vortex");
    w.hero.mount = None;
    w.plight.ustuck = Some(mon);
    assert_eq!(the(&w, mon), "it", "it only holds her");
    w.plight.uswallow = true;
    let a = monnam::a_monnam(&w.monster_view(mon), EN);
    assert_eq!(a, "the ice vortex");
    w.plight = Default::default();
    w.end_game(
        nethacked_sim::EndHow::Quit,
        nethacked_sim::end::Killer::bare(""),
    );
    assert_eq!(the(&w, mon), "the invisible ice vortex");
    // do_name.c:844
    assert_eq!(the(&w, w.player_id), "you");
}

/// do_name.c:971-980, and a player monster without a name (do_name.c:986).
#[test]
fn a_player_monster_has_a_rank() {
    let mut w = hall();
    let mon = spawn(&mut w, Pm::CAVE_DWELLER, at(8, 5));
    w.arena.actors[mon].level = 11;
    w.arena.actors[mon].sex = Some(ActorSex::Female);
    assert_eq!(the(&w, mon), "the vagrant");
    let cleric = spawn(&mut w, Pm::CLERIC, at(9, 5));
    w.arena.actors[cleric].level = 30;
    w.arena.actors[cleric].sex = Some(ActorSex::Female);
    assert_eq!(the(&w, cleric), "the high priestess");
    w.christen_monst(mon, "Uma the Wanderer");
    hide(&mut w, mon);
    w.set_intrinsic(Prop::SeeInvis, FROMOUTSIDE);
    let view = w.monster_view(mon);
    let angry = x_monnam(&view, Article::The, Some("angry"), 0, false, EN);
    assert_eq!(angry, "Uma the angry invisible Wanderer");
    assert_eq!(
        monnam::l_monnam(&view, EN),
        "invisible cavewoman called Uma the Wanderer"
    );
    // in the endgame the role is named
    w.christen_monst(mon, "");
    w.current_branch = BranchId::ElementalPlanes;
    assert_eq!(the(&w, mon), "the invisible cavewoman");
}

/// do_name.c:952-955 and :1180: a ghost's name and a high cleric from afar.
#[test]
fn a_ghost_and_a_high_cleric() {
    let mut w = hall();
    let ghost = spawn(&mut w, Pm::GHOST, at(8, 5));
    w.christen_monst(ghost, "Agnes");
    assert_eq!(the(&w, ghost), "Agnes' ghost");
    let cleric = spawn(&mut w, Pm::HIGH_CLERIC, at(9, 5));
    w.arena.actors[cleric].sex = Some(ActorSex::Female);
    w.arena.actors[cleric].mon.ispriest = true;
    let far =
        |w: &SimulationWorld, article| monnam::distant_monnam(&w.monster_view(cleric), article, EN);
    hide(&mut w, cleric);
    assert_eq!(far(&w, Article::The), "it");
    w.current_branch = BranchId::ElementalPlanes;
    assert_eq!(far(&w, Article::The), "the high priestess");
    assert_eq!(far(&w, Article::None), "high priestess");
    w.arena.actors[cleric].coord = at(6, 5);
    assert_eq!(far(&w, Article::The), "it");
}

/// What it poses as counts, but for `EXACT_NAME`; its sex and its being a
/// humanoid stay its own.
#[test]
fn a_disguised_monster_is_what_it_poses_as() {
    let mut w = hall();
    let mon = spawn(&mut w, Pm::GIANT_MIMIC, at(8, 5));
    w.arena.actors[mon].mon.m_ap_type = MApType::Monster;
    w.arena.actors[mon].mon.mappearance = u32::from(Pm::JACKAL.0);
    let view = w.monster_view(mon);
    assert_eq!(monnam::a_monnam(&view, EN), "a jackal");
    assert_eq!(monnam::m_monnam(&view, EN), "giant mimic");
    let exact = x_monnam(&view, Article::A, None, EXACT_NAME, false, EN);
    assert_eq!(exact, "a giant mimic");
}

#[test]
fn pronouns_follow_the_species() {
    let mut w = hall();
    let mut it = |species, sex, hidden: bool| {
        let mon = spawn(&mut w, species, at(8, 5));
        w.arena.actors[mon].sex = Some(sex);
        w.arena.actors[mon].mon.minvis = hidden;
        let view = w.monster_view(mon);
        w.arena.actors.remove(mon);
        let sex = monnam::pronoun_gender(&view, false);
        let seen = monnam::pronoun_gender(&view, true);
        (sex.he(EN), seen.his(EN), monnam::gender(&view).him(EN))
    };
    let (male, female) = (ActorSex::Male, ActorSex::Female);
    assert_eq!(it(Pm::HILL_ORC, male, false), ("he", "his", "him"));
    assert_eq!(it(Pm::HILL_ORC, female, false), ("she", "her", "her"));
    // unseen, and an animal
    assert_eq!(it(Pm::HILL_ORC, female, true), ("it", "her", "her"));
    assert_eq!(it(Pm::JACKAL, male, false), ("it", "its", "him"));
    // a unique one and a neuter species
    assert_eq!(it(Pm::SCORPIUS, male, false), ("he", "his", "him"));
    assert_eq!(it(Pm::GRAY_OOZE, male, false), ("it", "its", "it"));
}

/// do_name.c:1250-1285.
#[test]
fn the_minimal_name_is_for_debugging() {
    let mut w = hall();
    let mon = spawn(&mut w, Pm::WOLF, at(8, 5));
    hide(&mut w, mon);
    assert_eq!(w.minimal_monnam(mon, false), "wolf <8,5>");
    w.arena.actors[mon].is_peaceful = true;
    assert_eq!(w.minimal_monnam(mon, false), "peaceful wolf <8,5>");
    w.arena.actors[mon].is_tame = true;
    w.arena.actors[mon].sex = Some(ActorSex::Female);
    w.arena.actors[mon].mon.cham = Some(nethacked_arena::ActorSpecies::Vanilla("VAMPIRE".into()));
    assert_eq!(w.minimal_monnam(mon, true), "tame wolf <8,5>{vampire}");
    // the worm alone on a square: it is the monster found there, so its head is named
    let worm = spawn(&mut w, Pm::LONG_WORM, at(12, 5));
    assert_eq!(w.actor_at(at(12, 5)), Some(worm));
    assert_eq!(w.minimal_monnam(worm, true), "long worm <12,5>");
    assert_eq!(w.minimal_monnam(worm, false), "long worm <12,5>");
    // the worm's head shares a square with a wolf and the finder of the
    // monster on a square (C's `m_at`, which minimal_monnam asks) finds the wolf: the worm is named by its tail
    let _wolf = spawn(&mut w, Pm::WOLF, at(8, 5));
    // the place of a monster that is gone may put a worm before the wolf: that one goes away
    let worm = (20..40).find_map(|x| {
        let worm = spawn(&mut w, Pm::LONG_WORM, at(8, 5));
        if w.actor_at(at(8, 5)) != Some(worm) {
            return Some(worm);
        }
        w.arena.actors[worm].coord = at(x, 5);
        None
    });
    let worm = worm.expect("the wolf is found before one of them");
    assert_ne!(
        w.actor_at(at(8, 5)),
        Some(worm),
        "the setup makes the tail case"
    );
    assert_eq!(w.minimal_monnam(worm, true), "long worm tail <8,5>");
    assert_eq!(w.minimal_monnam(worm, false), "long worm <8,5>");
    w.arena.actors.remove(worm);
    assert_eq!(w.minimal_monnam(worm, true), "[Null monster]");
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let text = |event: &GameEvent| match event {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(text).collect()
}

/// The hero calls the monster at `c` `name`: what C says.
fn call(w: &mut SimulationWorld, c: Coord, name: &str) -> Vec<String> {
    let mut events = Vec::new();
    w.do_mgivenname(c, name, &mut events);
    lines(&events)
}

/// do_name.c:200-282.
#[test]
fn the_hero_names_a_monster() {
    let mut w = hall();
    let mon = spawn(&mut w, Pm::HILL_ORC, at(8, 5));
    let name = |w: &SimulationWorld| w.arena.actors[mon].mon.mgivenname.clone();
    let here = at(8, 5);
    let question = "What do you want to call the hill orc?";
    assert_eq!(w.mgivenname_prompt(here).as_deref(), Some(question));
    assert!(call(&mut w, here, "  Old   Bill ").is_empty());
    assert_eq!(name(&w).as_deref(), Some("Old Bill"));
    let question = "What do you want to call the hill orc called Old Bill?";
    assert_eq!(w.mgivenname_prompt(here).as_deref(), Some(question));
    // no answer changes nothing, blanks take the name away
    assert!(call(&mut w, here, "").is_empty() && name(&w).is_some());
    assert!(call(&mut w, here, " ").is_empty() && name(&w).is_none());
    // nobody there, or nobody she can make out
    let none = ["I see no monster there."];
    assert_eq!(call(&mut w, at(9, 5), "Bill"), none);
    w.arena.actors[mon].mon.m_ap_type = MApType::Object;
    assert_eq!(call(&mut w, here, "Bill"), none);
    w.arena.actors[mon].mon.m_ap_type = MApType::Nothing;
    w.arena.actors[mon].mon.mundetected = true;
    assert_eq!(call(&mut w, here, "Bill"), none);
    assert_eq!(w.mgivenname_prompt(here), None);
    w.hero.afflictions.transient.hallucinating = 10;
    let hallu = ["You would never recognize it anyway."];
    assert_eq!(call(&mut w, here, "Bill"), hallu);
}

/// do_name.c:217-236: herself, her steed and who has engulfed her.
#[test]
fn naming_at_the_heros_own_square() {
    let mut w = hall();
    let hero = w.player_id;
    w.arena.actors[hero].name = "Ann".into();
    w.progress.attr_base[nethacked_sim::attributes::Attr::Cha.index()] = 10;
    let own = ["This plain creature is called Ann and cannot be renamed."];
    assert_eq!(call(&mut w, at(5, 5), "Bea"), own);
    let pony = spawn(&mut w, Pm::PONY, at(5, 5));
    w.hero.mount = Some(nethacked_types::MountState {
        steed_id: pony,
        saddle_equipped: true,
    });
    assert!(call(&mut w, at(5, 5), "Star").is_empty());
    assert_eq!(w.arena.actors[pony].mon.mgivenname.as_deref(), Some("Star"));
    let vortex = spawn(&mut w, Pm::ICE_VORTEX, at(5, 5));
    w.plight.ustuck = Some(vortex);
    w.plight.uswallow = true;
    assert!(call(&mut w, at(6, 6), "Boreas").is_empty());
    let name = w.arena.actors[vortex].mon.mgivenname.clone();
    assert_eq!(name.as_deref(), Some("Boreas"));
    assert_eq!(call(&mut w, at(8, 5), "X"), ["I see no monster there."]);
}

/// do_name.c:159-195, 265-279.
#[test]
fn some_monsters_keep_their_names() {
    let mut w = hall();
    let mut refusal = |species, name: &str| {
        let mon = spawn(&mut w, species, at(8, 5));
        w.arena.actors[mon].sex = Some(ActorSex::Female);
        if species == Pm::ALIGNED_CLERIC {
            w.arena.actors[mon].mon.ispriest = true;
        }
        let said = call(&mut w, at(8, 5), name);
        assert_eq!(w.arena.actors[mon].mon.mgivenname, None);
        w.arena.actors.remove(mon);
        said.join("|")
    };
    let names = "Medusa doesn't like being called names!";
    assert_eq!(refusal(Pm::MEDUSA, "Snakes"), names);
    let keeps = "Medusa would rather keep her existing name.";
    assert_eq!(refusal(Pm::MEDUSA, " "), keeps);
    assert_eq!(
        refusal(Pm::MEDUSA, "me-du sa"),
        "She is already called Medusa."
    );
    let title = "The Oracle would rather keep her existing title.";
    assert_eq!(refusal(Pm::ORACLE, " "), title);
    let oracle = "She is already called the Oracle.";
    assert_eq!(refusal(Pm::ORACLE, "oracle"), oracle);
    // a Rider has no gender here
    assert_eq!(refusal(Pm::DEATH, "death"), "Death is already called that.");
    let rider = "Death would rather keep its existing name.";
    assert_eq!(refusal(Pm::DEATH, " "), rider);
    let jubilex = "Juiblex doesn't like being called jubilex.";
    assert_eq!(refusal(Pm::JUIBLEX, "jubilex"), jubilex);
    let ghost = "The ghost will not accept the name Boo.";
    assert_eq!(refusal(Pm::GHOST, "Boo"), ghost);
    let priest = "The priestess of Odin will not accept the name Eve.";
    assert_eq!(refusal(Pm::ALIGNED_CLERIC, "Eve"), priest);
}

#[test]
fn the_flags_of_c_are_kept_apart() {
    assert_eq!(EXACT_NAME & (SUPPRESS_NAME | AUGMENT_IT), 0);
    assert_eq!(EXACT_NAME & SUPPRESS_IT, SUPPRESS_IT);
}

/// The hero strikes `mon` until it is dead or twenty turns are over.
fn fight(w: &mut SimulationWorld, mon: ActorId) -> Vec<String> {
    let mut said = Vec::new();
    for _ in 0..20 {
        let Some(m) = w.arena.actors.get(mon).filter(|m| !m.is_dead) else {
            break;
        };
        let to = m.coord;
        said.extend(lines(&w.step_player_action(ActionAst::MeleeAttack(to))));
    }
    said
}

/// Finding F78: no line of a fight gives away a monster she cannot see
/// (mon.c:3509, do_name.c:876).
#[test]
fn a_fight_with_an_unseen_monster_names_it_it() {
    for (hidden, kill, blow) in [
        (false, "You kill the jackal!", "The jackal "),
        (true, "You kill it!", "It "),
    ] {
        let mut w = hall();
        let pid = w.player_id;
        (w.arena.actors[pid].hp, w.arena.actors[pid].max_hp) = (500, 500);
        w.hero.base_hp = 500;
        w.hero.base_max_hp = 500;
        let mon = spawn(&mut w, Pm::JACKAL, at(6, 5));
        (w.arena.actors[mon].hp, w.arena.actors[mon].ac) = (12, 30);
        w.arena.actors[mon].mon.minvis = hidden;
        let said = fight(&mut w, mon);
        assert!(said.iter().any(|l| l == kill), "{said:?}");
        assert!(said.iter().any(|l| l.starts_with(blow)), "{said:?}");
        // a random monster that comes in sight (makemon.c "suddenly
        // appears") is not the one fought
        let fought = |l: &&String| !l.ends_with("suddenly appears!");
        let told = said.iter().filter(fought).any(|l| l.contains("jackal"));
        assert_eq!(told, !hidden, "{said:?}");
    }
}

/// hack.c:2169: "You swap places with your kitten", "... with Fido".
#[test]
fn the_hero_swaps_places_with_her_pet_by_name() {
    for (name, want) in [
        (None, "You swap places with your kitten."),
        (Some("Tom"), "You swap places with Tom."),
    ] {
        let mut w = hall();
        let pet = spawn(&mut w, Pm::KITTEN, at(6, 5));
        assert!(w.arena.actors[pet].is_tame);
        w.arena.actors[pet].mon.mgivenname = name.map(str::to_string);
        let said = (0..20).find_map(|_| {
            let (me, it) = (w.hero_coord(), w.arena.actors[pet].coord);
            if me.chebyshev_distance(it) != 1 {
                w.arena.actors[pet].coord = at(6, 5);
                w.arena.actors[w.player_id].coord = at(5, 5);
            }
            let said = lines(&w.step_player_action(ActionAst::Move(Direction::East)));
            said.into_iter().find(|l| l.starts_with("You swap"))
        });
        assert_eq!(said.as_deref(), Some(want));
    }
}

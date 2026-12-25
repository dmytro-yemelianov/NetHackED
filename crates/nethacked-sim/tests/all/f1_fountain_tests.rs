//! Fountains and sinks (fountain.c; `dodip` of potion.c, `polymorph_sink` of
//! do.c, `dosinkfall` of hack.c): the traces of C, and what no trace reaches.

#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/turn.rs"]
mod turn;
#[path = "support/walk.rs"]
mod walk;

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_data::props::intrinsic::FROMOUTSIDE;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop, WornMask};
use nethacked_sim::oracle::{self, replay_turns};
use nethacked_sim::question::PendingQuestion;
use nethacked_sim::sight::UTrapType;
use nethacked_sim::{ActionAst, Attr, GameEvent, SimulationWorld};
use nethacked_types::{Alignment, Buc, Direction, Tile, TrapType};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use walk::{at, drop_at, give, grant, room, set_trap, spawn, HERO};

/// The traces that agree to their end; "dig-fountain" is in `dig_tests`.
const AGREE: [&str; 12] = [
    "fountain-kick",
    "sink-kick",
    "fountain-dip",
    "fountain-dip-potion",
    "fountain-drink-1",
    "fountain-drink-2",
    "fountain-drink-4",
    "fountain-drink-5",
    "fountain-levitate",
    "sink-dip",
    "sink-wash",
    "sink-drink-3",
];

/// A trace that stops: the commands that agree, a word of the difference, its owner.
type Stop = (&'static str, usize, &'static str, &'static str);

const STOPS: [Stop; 3] = [
    ("sink-drink-1", 0, "C made 2 draws", "M7: vomit"),
    ("sink-drink-2", 2, "C made 1 draws", "M8: can_make_bones"),
    ("sink-ring", 0, "dosinkring do.c:649", "M7: dosinkring"),
];

#[test]
fn the_traces_of_fountains_and_sinks() {
    let mut bad = Vec::new();
    let all = AGREE.iter().map(|n| (*n, None));
    for (name, stop) in all.chain(STOPS.iter().map(|s| (s.0, Some(s)))) {
        let r = replay_turns(&oracle::load(name));
        let end = (r.difference.as_ref().map(|d| d.text.clone())).or(r.stopped.clone());
        let good = match (stop, &end) {
            (None, None) => r.agreed == r.played,
            (Some(s), Some(text)) => r.agreed == s.1 && text.contains(s.2),
            _ => false,
        };
        if !good {
            let owner = stop.map_or("whole", |s| s.3);
            bad.push(format!("{name} ({owner}): {} agreed, {end:?}", r.agreed));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// What stands under the hero of [`on`].
const FOUNTAIN: Tile = Tile::Fountain {
    looted: false,
    warned: false,
    blessed: false,
};
const BLESSED: Tile = Tile::Fountain {
    looted: false,
    warned: false,
    blessed: true,
};
const LOOTED: Tile = Tile::Fountain {
    looted: true,
    warned: false,
    blessed: false,
};
const SINK: Tile = Tile::Sink {
    pudding: false,
    dishwasher: false,
    ring: false,
};
const NO_RING: Tile = Tile::Sink {
    pudding: false,
    dishwasher: false,
    ring: true,
};

/// `walk::room` with `tile` under a hero of 200 hit points.
fn on(tile: Tile) -> SimulationWorld {
    let mut w = room();
    turn::quiet(&mut w);
    w.moveloop.debug_mongen = false; // else makemon makes nobody
    w.level.set_tile(at(HERO.0, HERO.1), tile);
    let hero = w.player_id;
    let hero = &mut w.arena.actors[hero];
    (hero.hp, hero.max_hp) = (200, 200);
    w
}

fn with(mut w: SimulationWorld, change: impl FnOnce(&mut SimulationWorld)) -> SimulationWorld {
    change(&mut w);
    w
}

fn blind(w: &mut SimulationWorld) {
    grant(w, Prop::Blinded);
}

fn lines(events: &[GameEvent]) -> Vec<String> {
    let line = |e: &GameEvent| match e {
        GameEvent::LogMessage { text } => Some(text.clone()),
        _ => None,
    };
    events.iter().filter_map(line).collect()
}

/// She answers yes to the question that `action` asks.
fn act(w: &mut SimulationWorld, action: ActionAst) -> Vec<String> {
    let mut said = lines(&w.step_player_action(action));
    if matches!(w.pending, Some(PendingQuestion::Feature(_))) {
        said.extend(lines(&w.step_player_action(ActionAst::Answer(Reply::Yes))));
    }
    said
}

/// The first of the seeds with which `action` in the world `base` says `text`.
fn sought(base: &SimulationWorld, action: ActionAst, text: &str) -> (SimulationWorld, Vec<String>) {
    for seed in 0..4000 {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let said = act(&mut w, action.clone());
        if said.iter().any(|l| l.contains(text)) {
            return (w, said);
        }
    }
    panic!("nobody says {text:?}");
}

fn drink(base: &SimulationWorld, text: &str) -> (SimulationWorld, Vec<String>) {
    sought(base, ActionAst::Quaff(None), text)
}

const DIP: ActionAst = ActionAst::Dip {
    item_index: Some(0),
    potion: None,
};

/// `tile` under a hero with one `kind` in her pack.
fn holds(tile: Tile, kind: K) -> (SimulationWorld, ItemId) {
    let mut w = on(tile);
    let hero = w.player_id;
    let item = give(&mut w, hero, kind);
    (w, item)
}

fn tile(w: &SimulationWorld) -> Tile {
    w.level.get_tile(w.hero_coord()).clone()
}

fn count(w: &SimulationWorld, name: &str) -> usize {
    let named = |a: &&nethacked_arena::ActorRecord| a.name.eq_ignore_ascii_case(name);
    w.arena.actors.values().filter(named).count()
}

fn floor(w: &SimulationWorld) -> usize {
    w.arena.items_at_floor(w.hero_coord()).len()
}

// C: fountain.c drinkfountain, dowatersnakes, dowaterdemon, dowaternymph, dofindgem
#[test]
fn each_fate_of_a_drink_from_a_fountain() {
    let base = on(FOUNTAIN);
    let (w, _) = drink(&base, "An endless stream of snakes pours forth!");
    assert!((2..=6).contains(&count(&w, "water moccasin")));
    let (w, _) = drink(&base, "You unleash a water demon!");
    assert_eq!(count(&w, "water demon"), 1);
    let (w, _) = drink(&base, "You attract a water nymph!");
    assert_eq!(count(&w, "water nymph"), 1);
    let (w, _) = drink(&base, "You spot a gem in the sparkling waters!");
    assert_eq!(floor(&w), 1);
    assert!(matches!(
        tile(&w),
        Tile::Fountain { looted: true, .. } | Tile::Room
    ));
    let (_, said) = drink(&base, "You feel self-knowledgeable...");
    assert_eq!(said[1], "The feeling subsides.");
    let (w, _) = drink(&base, "The water is foul!  You gag and vomit.");
    assert!(base.player_nutrition - w.player_nutrition >= 11);
    let (w, said) = drink(&base, "You see an image of someone stalking you.");
    assert_eq!(said[1], "But it disappears.");
    assert_ne!(w.hero_props.get(Prop::SeeInvis).intrinsic, 0);
    let (w, _) = drink(&base, "The water is contaminated!");
    assert!(w.acurr(Attr::Str) < base.acurr(Attr::Str));
    let immune = with(on(FOUNTAIN), |w| grant(w, Prop::PoisonRes));
    drink(
        &immune,
        "Perhaps it is runoff from the nearby slime mold farm.",
    );
}

// C: fountain.c dowaterdemon, dipfountain, dryup; potion.c mongrantswish
#[test]
fn a_grateful_demon_grants_one_wish_and_the_fountain_may_dry_up_after_it() {
    let dips = holds(FOUNTAIN, K::DAGGER).0;
    let mut dry = 0;
    for (base, action) in [(on(FOUNTAIN), ActionAst::Quaff(None)), (dips, DIP)] {
        for seed in 0..12_000 {
            let mut w = base.clone();
            w.rng = ChaCha8Rng::seed_from_u64(seed);
            if !act(&mut w, action.clone())
                .iter()
                .any(|l| l.contains("Grateful for "))
            {
                continue;
            }
            assert!(matches!(w.pending, Some(PendingQuestion::Wish(_))));
            let lives = |a: &&nethacked_arena::ActorRecord| !a.is_dead && a.hp > 0;
            let alive = w.arena.actors.values().filter(lives);
            assert_eq!(
                alive.count(),
                1,
                "the hero alone: the demon goes before the wish"
            );
            assert_eq!(tile(&w), FOUNTAIN, "it does not dry up before the wish");
            let before = w.scheduler;
            w.step_player_action(ActionAst::Answer(Reply::Text("blessed ruby".into())));
            assert_eq!(w.invent().len(), base.invent().len() + 1);
            assert!(w.pending.is_none());
            assert_ne!(
                format!("{:?}", w.scheduler),
                format!("{before:?}"),
                "it took her move"
            );
            dry += usize::from(tile(&w) == Tile::Room);
        }
    }
    assert!(dry > 0);
}

// C: fountain.c drinkfountain, case 24
#[test]
fn bad_water_curses_what_she_carries() {
    let mut base = on(FOUNTAIN);
    let hero = base.player_id;
    let ids: Vec<_> = (0..20).map(|_| give(&mut base, hero, K::DAGGER)).collect();
    let (w, _) = drink(&base, "This water's no good!");
    let cursed = ids.iter().filter(|i| w.arena.items[**i].buc == Buc::Cursed);
    assert!((1..20).contains(&cursed.count()), "one in five");
}

// C: fountain.c dowatersnakes, dowaterdemon, dowaternymph, dofindgem, drinkfountain
#[test]
fn a_blind_hero_hears_and_feels_what_comes() {
    let base = with(on(FOUNTAIN), blind);
    for text in [
        "You hear something hissing!",
        "You feel the presence of evil.",
        "You hear a seductive voice.",
        "You feel a gem here!",
    ] {
        drink(&base, text);
    }
    let (_, said) = drink(&base, "You feel very self-conscious.");
    assert_eq!(said[1], "Then it passes.");
    let unseen = with(base, |w| grant(w, Prop::Invis));
    drink(&unseen, "You feel transparent.");
}

// C: fountain.c, `mvflags & G_GONE`
#[test]
fn the_species_that_are_gone_do_not_come() {
    let gone = |w: &mut SimulationWorld| {
        let all = [M::WATER_MOCCASIN, M::WATER_DEMON, M::WATER_NYMPH];
        for m in all.into_iter().chain([M::SEWER_RAT, M::WATER_ELEMENTAL]) {
            w.add_mvflags(m, nethacked_sim::mvitals::G_EXTINCT);
        }
    };
    let base = with(on(FOUNTAIN), gone);
    let calm = "The fountain bubbles furiously for a moment, then calms.";
    let (w, _) = drink(&base, calm);
    assert_eq!(w.arena.actors.len(), 1);
    drink(&base, "A large bubble rises to the surface and pops.");
    drink(&with(base, blind), "You hear a loud pop.");
    let sink = with(on(SINK), gone);
    drink(&sink, "The sink seems quite dirty.");
    let (_, said) = drink(&sink, "The water moves as though of its own will!");
    assert_eq!(said[1], "But it quiets down.");
}

// C: fountain.c drinkfountain, `mgkftn`
#[test]
fn a_blessed_fountain_restores_and_raises() {
    let mut base = on(BLESSED);
    base.progress.attr_base = [9; 6];
    base.progress.attr_max = [12; 6];
    let raised = |w: &SimulationWorld| w.progress.attr_base.iter().filter(|a| **a > 12).count();
    let (w, said) = drink(&base, "Wow!  This makes you feel great!");
    assert_eq!(
        said.last().unwrap(),
        "A wisp of vapor escapes the fountain..."
    );
    assert_eq!((raised(&w), tile(&w)), (1, FOUNTAIN));
    base.player_luck = 4;
    assert_eq!(raised(&drink(&base, "Wow!").0), 6);
    assert_eq!(
        tile(&drink(&base, "The cool draught refreshes you.").0),
        BLESSED
    );
    base.player_luck = -1;
    drink(&base, "This tepid water is tasteless.");
}

// C: fountain.c dogushforth, gush
#[test]
fn water_gushes_where_it_can() {
    let mut base = on(FOUNTAIN);
    let pools = |w: &SimulationWorld| {
        let all = (0..80).flat_map(|x| (0..21).map(move |y| at(x, y)));
        all.filter(|c| *w.level.get_tile(*c) == Tile::Pool)
            .collect::<Vec<_>>()
    };
    set_trap(&mut base, at(HERO.0 + 1, HERO.1 + 1), TrapType::BearTrap);
    set_trap(&mut base, at(HERO.0 - 1, HERO.1 + 1), TrapType::MagicPortal);
    drop_at(&mut base, at(HERO.0 + 1, HERO.1 - 1), K::BOULDER);
    let gushes = "Water gushes forth from the overflowing fountain!";
    let (w, said) = drink(&base, gushes);
    assert_eq!(said.iter().filter(|l| *l == gushes).count(), 1);
    let wet = pools(&w);
    assert!(!wet.is_empty() && wet.iter().all(|c| (c.x + c.y) % 2 == 0));
    assert!(!wet.contains(&at(HERO.0 - 1, HERO.1 + 1)), "a portal stays");
    assert!(!wet.contains(&at(HERO.0 + 1, HERO.1 - 1)), "a boulder too");
    let mut narrow = holds(FOUNTAIN, K::DAGGER).0;
    for (x, y) in (0..80).flat_map(|x| (0..21).map(move |y| (x, y))) {
        if (x, y) != HERO {
            narrow.level.set_tile(at(x, y), Tile::Stone);
        }
    }
    drink(&narrow, "Your thirst is quenched.");
    sought(&narrow, DIP, "Water sprays all over you.");
}

/// A town whose watchman sees the hero.
fn town(peaceful: bool) -> (SimulationWorld, ActorId) {
    let mut w = on(FOUNTAIN);
    w.level.flags.has_town = true;
    let guard = spawn(&mut w, M::WATCHMAN, at(HERO.0 + 3, HERO.1));
    w.arena.actors[guard].is_peaceful = peaceful;
    (w, guard)
}

// C: fountain.c dryup, watchman_warn_fountain
#[test]
fn the_watch_warns_once_and_then_is_angry() {
    let (base, guard) = town(true);
    let (w, said) = drink(&base, "A watchman yells:");
    assert!(
        said.contains(&"\"Hey, stop using that fountain!\"".into()),
        "{said:?}"
    );
    assert!(matches!(tile(&w), Tile::Fountain { warned: true, .. }));
    let (w, _) = drink(&w, "The fountain dries up!");
    assert_eq!(tile(&w), Tile::Room);
    assert!(!w.arena.actors[guard].is_peaceful);
    let deaf = with(base, |w| grant(w, Prop::Deaf));
    drink(&deaf, "A watchman earnestly waves his arms!");
    drink(&town(false).0, "The flow reduces to a trickle.");
}

fn aligned(w: &mut SimulationWorld, to: Alignment) {
    let hero = w.player_id;
    w.arena.actors[hero].alignment = to;
}

// C: fountain.c dipfountain
#[test]
fn the_lady_of_the_lake_and_the_long_sword() {
    let (mut base, sword) = holds(FOUNTAIN, K::LONG_SWORD);
    let hero = base.player_id;
    base.arena.actors[hero].level = 5;
    base.arena.items[sword].enchantment = 1;
    let lawful = with(base.clone(), |w| aligned(w, Alignment::Lawful));
    let (w, said) = sought(&lawful, DIP, "a hand reaches up to bless the sword.");
    assert_eq!(said[1], "As the hand retreats, the fountain disappears!");
    let o = &w.arena.items[sword];
    assert_eq!(o.artifact_id.as_deref(), Some("ART_EXCALIBUR"));
    assert!(o.buc == Buc::Blessed && o.proofed && tile(&w) == Tile::Room);
    // C: do_name.c oname, artifact.c set_artifact_intrinsic: only in her hand
    let gives = |w: &SimulationWorld, mask: WornMask| {
        let drain = w.uprop(Prop::DrainRes).extrinsic & mask.bits();
        drain != 0 && drain == w.uprop(Prop::Searching).extrinsic
    };
    assert!(!gives(&w, WornMask::W_WEP));
    let wielded = with(lawful, |w| w.set_uwep(Some(sword)));
    let (mut w, _) = sought(&wielded, DIP, "a hand reaches up to bless the sword.");
    assert!(gives(&w, WornMask::W_WEP));
    w.set_uwep(None);
    assert!(!gives(&w, WornMask::W_WEP));
    w.set_uwep(Some(sword));
    assert!(gives(&w, WornMask::W_WEP));
    let chaotic = with(base, |w| aligned(w, Alignment::Chaotic));
    let mist = "A freezing mist rises from the water and envelopes the sword.";
    let (w, said) = sought(&chaotic, DIP, mist);
    assert_eq!(said[1], "The fountain disappears!");
    let o = &w.arena.items[sword];
    assert!(o.buc == Buc::Cursed && !o.proofed && o.artifact_id.is_none());
    assert!((0..=1).contains(&o.enchantment) && tile(&w) == Tile::Room);
}

// C: fountain.c dipfountain, its switch
#[test]
fn each_fate_of_a_dip_into_a_fountain() {
    let (mut base, item) = holds(FOUNTAIN, K::TIN_WHISTLE);
    base.player_gold = 1000;
    for text in [
        "A feeling of loss comes over you.",
        "A strange tingling runs up your arm.",
        "You feel a sudden chill.",
        "You unleash a water demon!",
        "You attract a water nymph!",
        "An endless stream of snakes pours forth!",
        "You spot a gem in the sparkling waters!",
        "Water gushes forth from the overflowing fountain!",
    ] {
        sought(&base, DIP, text);
    }
    let (w, said) = sought(&base, DIP, "An urge to take a bath overwhelms you.");
    assert_eq!(said[1], "You lost some of your gold in the fountain!");
    assert!(
        (900..1000).contains(&w.player_gold),
        "a tenth of a part of it"
    );
    let coins = "Far below you, you see coins glistening in the water.";
    let (w, _) = sought(&base, DIP, coins);
    assert_eq!(floor(&w), 1);
    base.level.set_tile(at(HERO.0, HERO.1), LOOTED);
    for seed in 0..300 {
        let mut w = base.clone();
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let said = act(&mut w, DIP);
        assert!(!said.iter().any(|l| l == coins || l.contains("a gem")));
    }
    base.arena.items[item].buc = Buc::Cursed;
    let (w, _) = sought(&base, DIP, "The water glows for a moment.");
    assert_eq!(w.arena.items[item].buc, Buc::Uncursed);
}

/// The hero wears the leather gloves of index 0.
fn gloved(tile: Tile) -> SimulationWorld {
    let (mut w, gloves) = holds(tile, K::LEATHER_GLOVES);
    w.setworn(Some(gloves), WornMask::W_ARMG);
    w.set_itimeout(Prop::Glib, 50);
    w
}

// C: fountain.c wash_hands, dipsink; do_wear.c fingers_or_gloves
#[test]
fn worn_gloves_are_washed() {
    let slippery = "Your gloves are no longer slippery.";
    for (tile, what) in [(FOUNTAIN, "fountain"), (SINK, "sink"), (Tile::Pool, "pool")] {
        let base = with(gloved(tile), |w| grant(w, Prop::Wwalking));
        let (w, said) = sought(&base, DIP, slippery);
        assert_eq!(
            said[0], "You wash your gloved hands in the water.",
            "{what}"
        );
        assert_eq!(w.hero_props.get(Prop::Glib).intrinsic, 0);
    }
    let (w, said) = sought(&gloved(SINK), DIP, "Your gloves are still slippery.");
    assert_eq!(said[0], "The pipes break!  Water spurts out!");
    assert_eq!(tile(&w), LOOTED);
}

// C: fountain.c drinksink
#[test]
fn each_fate_of_a_drink_from_a_sink() {
    let base = on(SINK);
    for text in [
        "You take a sip of very cold water.",
        "You take a sip of very warm water.",
        "You take a sip of cold water.",
        "You take a sip of warm water.",
        "You take a sip of hot water.",
        "The water moves as though of its own will!",
        "Gaggg... this tastes like sewage!  You vomit.",
        "You undergo a freakish metamorphosis!",
        "You hear clanking from the pipes...",
        "You hear snatches of song from among the sewers...",
        "Ew, what a stench!",
        " liquid flows from the faucet.",
    ] {
        drink(&base, text);
    }
    let (w, _) = drink(&base, "You take a sip of scalding hot water.");
    let hp = w.arena.actors[w.player_id].hp;
    assert!((194..200).contains(&hp), "{hp}");
    let (w, _) = drink(&base, "Eek!  There's a sewer rat in the sink!");
    assert_eq!(count(&w, "sewer rat"), 1);
    let (w, _) = drink(&base, "You find a ring in the sink!");
    assert_eq!((floor(&w), tile(&w)), (1, NO_RING));
    drink(&w, "Some dirty water backs up in the drain.");
    let (w, _) = drink(&base, "The pipes break!  Water spurts out!");
    assert_eq!(tile(&w), LOOTED);
    let (w, _) = drink(&base, "Yuk, this water tastes awful.");
    assert_eq!(w.progress.exp, base.progress.exp + 1);
    drink(
        &with(on(SINK), |w| grant(w, Prop::FireRes)),
        "It seems quite tasty.",
    );
    let unchanging = with(on(SINK), |w| grant(w, Prop::Unchanging));
    let (_, said) = drink(&unchanging, "This water contains toxic wastes!");
    assert!(!said.iter().any(|l| l.contains("metamorphosis")));
    let blind = with(base, blind);
    drink(&blind, "Eek!  There's something squirmy in the sink!");
    drink(&blind, "Some odd liquid flows from the faucet.");
    let dizzy = with(on(SINK), |w| {
        w.hero.afflictions.transient.hallucinating = 90
    });
    drink(
        &dizzy,
        "From the murky drain, a hand reaches up... --oops--",
    );
}

// C: fountain.c dipsink, sink_backs_up
#[test]
fn what_a_potion_does_to_a_sink() {
    let nothing = "Nothing seems to happen.";
    let ring = "You sense a ring lost down the drain.";
    for (kind, tile, seen, unseen) in [
        (
            K::POT_OIL,
            SINK,
            "It leaves an oily film on the basin.",
            nothing,
        ),
        (
            K::POT_ACID,
            SINK,
            "The drain seems less clogged.",
            "You hear a sucking sound.",
        ),
        (K::POT_OBJECT_DETECTION, SINK, ring, ring),
        (K::POT_OBJECT_DETECTION, NO_RING, nothing, nothing),
        (K::POT_WATER, SINK, nothing, nothing),
        (
            K::POT_LEVITATION,
            NO_RING,
            "Flupp!  Muddy waste pops up from the drain.",
            "Flupp!  You hear a sloshing sound.",
        ),
    ] {
        let (base, potion) = holds(tile, kind);
        let (w, said) = sought(&base, DIP, seen);
        assert!(said[0].starts_with("You pour "), "{said:?}");
        assert!(!w.arena.items.contains_key(potion));
        sought(&with(base, blind), DIP, unseen);
    }
    let (base, _) = holds(SINK, K::POT_LEVITATION);
    let (w, _) = sought(&base, DIP, "You see a ring shining in its midst.");
    assert_eq!((floor(&w), tile(&w)), (1, NO_RING));
    let numb = |w: &mut SimulationWorld| {
        blind(w);
        grant(w, Prop::Deaf);
    };
    sought(
        &with(base, numb),
        DIP,
        "Something splashes you in the face.",
    );
    let (acid, _) = holds(SINK, K::POT_ACID);
    sought(&with(acid, numb), DIP, nothing);
    let (scroll, _) = holds(SINK, K::DAGGER);
    let (_, said) = sought(&scroll, DIP, " under the tap.");
    assert!(said[0].starts_with("You hold the "), "{said:?}");
}

// C: do.c polymorph_sink
#[test]
fn a_potion_of_polymorph_changes_the_sink() {
    let (base, _) = holds(NO_RING, K::POT_POLYMORPH);
    let into = |what: &str| tile(&sought(&base, DIP, what).0);
    assert_eq!(into("The sink transforms into a fountain!"), LOOTED);
    let throne = into("The sink transforms into an opulent throne!");
    assert_eq!(throne, Tile::Throne { looted: true });
    assert!(matches!(
        into("The sink transforms into an altar!"),
        Tile::Altar { .. }
    ));
    assert!(matches!(
        into("The sink transforms into a grave!"),
        Tile::Grave { .. }
    ));
}

/// The hero east of a sink, afloat.
fn beside_a_sink(afloat: impl FnOnce(&mut SimulationWorld)) -> SimulationWorld {
    let mut w = on(Tile::Room);
    w.level.set_tile(at(HERO.0 - 1, HERO.1), SINK);
    afloat(&mut w);
    w
}

fn ring(w: &mut SimulationWorld) {
    let hero = w.player_id;
    let ring = give(w, hero, K::RIN_LEVITATION);
    w.setworn(Some(ring), WornMask::W_RINGL);
}

const WEST: ActionAst = ActionAst::Move(Direction::West);

// C: hack.c dosinkfall
#[test]
fn a_levitating_hero_falls_onto_a_sink() {
    let mut w = beside_a_sink(ring);
    drop_at(&mut w, at(HERO.0 - 1, HERO.1), K::DAGGER);
    let con = w.acurr(Attr::Con);
    let said = act(&mut w, WEST);
    assert_eq!(said[0], "You crash to the floor!");
    assert_eq!(said[1], "You fell on a +0 dagger.");
    assert!(said[2].starts_with("You were wearing "), "{said:?}");
    let lost = 200 - w.arena.actors[w.player_id].hp as i32;
    // rn1(8, 25 - Con), and rnd(3) for the dagger
    assert!((25 - con + 1..=25 - con + 7 + 3).contains(&lost), "{lost}");
    assert_eq!(w.hero_props.get(Prop::Levitation).extrinsic, 0);
    let mut w = beside_a_sink(|w| {
        let hero = w.player_id;
        let boots = give(w, hero, K::LEVITATION_BOOTS);
        w.setworn(Some(boots), WornMask::W_ARMF);
    });
    assert_eq!(act(&mut w, WEST)[0], "You crash to the floor!");
    assert_eq!(w.hero_props.get(Prop::Levitation).extrinsic, 0);
}

// C: hack.c dosinkfall
#[test]
fn who_floats_or_flies_by_herself_does_not_fall() {
    let mut w = beside_a_sink(|w| {
        ring(w);
        w.hero_props.get_mut(Prop::Levitation).intrinsic = FROMOUTSIDE;
    });
    assert_eq!(act(&mut w, WEST)[0], "You wobble unsteadily for a moment.");
    assert_eq!(w.hero_props.get(Prop::Levitation).intrinsic, FROMOUTSIDE);
    let mut w = beside_a_sink(|w| {
        ring(w);
        grant(w, Prop::Flying);
    });
    assert_eq!(act(&mut w, WEST)[0], "You gain control of your flight.");
    assert_eq!(w.arena.actors[w.player_id].hp, 200);
}

// C: hack.c dosinkfall
#[test]
fn the_fall_onto_a_sink_kills() {
    let mut w = beside_a_sink(ring);
    let hero = w.player_id;
    w.arena.actors[hero].hp = 1;
    drop_at(&mut w, at(HERO.0 - 1, HERO.1), K::DAGGER);
    let said = act(&mut w, WEST);
    assert!(!said.iter().any(|l| l.contains("dagger")), "{said:?}");
    let killer = &w.ending.game;
    assert!(
        format!("{killer:?}").contains("fell onto a sink"),
        "{killer:?}"
    );
}

// C: potion.c dodrink, dodip; fountain.c floating_above
#[test]
fn the_questions_and_who_is_not_asked() {
    let (mut w, _) = holds(FOUNTAIN, K::DAGGER);
    w.step_player_action(DIP);
    let asked = w.pending_question().unwrap().text;
    assert_eq!(asked, "Dip a +0 dagger into the fountain?");
    let said = lines(&w.step_player_action(ActionAst::Answer(Reply::No)));
    assert_eq!(
        said,
        ["You don't have anything else to dip a +0 dagger into."]
    );
    let said = lines(&w.step_menu_requested(ActionAst::Quaff(None)));
    assert_eq!(said, ["You don't have anything to drink."]);
    w.set_itimeout(Prop::Strangled, 6);
    let said = act(&mut w, ActionAst::Quaff(None));
    assert_eq!(
        said,
        ["If you can't breathe air, how can you drink liquid?"]
    );
    let mut w = with(on(Tile::Lava), |w| grant(w, Prop::Levitation));
    (w.plight.utrap, w.plight.utraptype) = (5, UTrapType::Lava);
    assert_eq!(
        act(&mut w, ActionAst::Descend),
        ["You are trapped in the lava."]
    );
}

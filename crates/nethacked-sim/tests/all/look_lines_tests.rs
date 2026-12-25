//! The lines of C that name an object the hero dips, rubs, applies, stows or
//! loses: by its look, word for word.

use nethacked_arena::ItemId;
use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, Buc, Coord, Direction, SimulationWorld};
use nethacked_types::Locale;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

#[path = "support/pack_hero.rs"]
mod pack_hero;
#[path = "support/made.rs"]
mod support_made;
use pack_hero::{act, carry_spe, hero, index, lines};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    carry_spe(w, kind, buc, 0)
}

/// The look of `kind`: "milky" of a potion.
fn look(w: &SimulationWorld, kind: K) -> &'static str {
    w.oc_descr(kind).unwrap()
}

fn apply(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Apply(item))
}

fn dip(w: &mut SimulationWorld, id: ItemId, buc: Buc) -> Vec<String> {
    let source = water_potion(w, buc);
    w.arena.items[source].obj.bknown = false;
    let (item_index, potion) = (index(w, id), index(w, source));
    let said = act(
        w,
        ActionAst::Dip {
            item_index: Some(item_index),
            potion: Some(potion),
        },
    );
    assert!(
        !w.arena.items.contains_key(source) || said == ["Interesting..."] || said == ["Цікаво..."]
    );
    said
}

#[test]
fn a_dipped_object_glows_by_its_blessing() {
    // C H2Opotion_dip: the glow, and the hero who sees it knows the blessing
    let dagger = "Your runed dagger glows";
    for (old, water, line) in [
        (Buc::Uncursed, Buc::Blessed, " with a light blue aura."),
        (Buc::Uncursed, Buc::Cursed, " with a black aura."),
        (Buc::Cursed, Buc::Blessed, " amber."),
        (Buc::Blessed, Buc::Cursed, " brown."),
    ] {
        let mut w = hero();
        let id = carry(&mut w, K::ELVEN_DAGGER, old);
        assert_eq!(dip(&mut w, id, water), [format!("{dagger}{line}")]);
        assert!(w.arena.items[id].obj.bknown);
    }
}

#[test]
fn a_blind_hero_sees_no_glow() {
    // C H2Opotion_dip without useeit: no line, and the blessing is forgotten
    let mut w = hero();
    let id = carry(&mut w, K::ELVEN_DAGGER, Buc::Uncursed);
    w.arena.items[id].obj.bknown = true;
    w.hero.afflictions.transient.blinded = 10;
    assert!(dip(&mut w, id, Buc::Blessed).is_empty());
    assert!(!w.arena.items[id].obj.bknown);
    assert_eq!(w.arena.items[id].buc, Buc::Blessed);
}

#[test]
fn a_dip_without_an_effect_is_interesting() {
    // C potion_dip's last line
    let mut w = hero();
    let id = carry(&mut w, K::ELVEN_DAGGER, Buc::Uncursed);
    assert_eq!(dip(&mut w, id, Buc::Uncursed), ["Interesting..."]);
}

#[test]
fn a_potion_dilutes_by_its_look() {
    // C water_damage: cxname and vtense
    let mut w = hero();
    let id = carry(&mut w, K::POT_SLEEPING, Buc::Uncursed);
    let want = format!("Your {} potion dilutes.", look(&w, K::POT_SLEEPING));
    assert_eq!(dip(&mut w, id, Buc::Uncursed), [want]);
}

#[test]
fn potions_that_mix_show_the_look_of_the_mixture() {
    // C potion_dip: simpleonames, thesimpleoname, OBJ_DESCR
    let mut w = hero();
    let healing = carry(&mut w, K::POT_HEALING, Buc::Uncursed);
    let speed = carry(&mut w, K::POT_SPEED, Buc::Uncursed);
    let (item_index, potion) = (Some(index(&w, healing)), Some(index(&w, speed)));
    let got = act(&mut w, ActionAst::Dip { item_index, potion });
    let [obj, other, mixture] =
        [K::POT_HEALING, K::POT_SPEED, K::POT_EXTRA_HEALING].map(|kind| look(&w, kind));
    let mix = format!("The {obj} potion mixes with the {other} potion...");
    let looks = format!("The mixture looks {mixture}.");
    let held = format!("e - a diluted {mixture} potion."); // hold_potion's prinv
    assert_eq!(got, [mix, looks, held]);
}

#[test]
fn rubbing_tells_nothing() {
    // C dorub
    let electric = [
        "Rubbing the electric lamp is not particularly rewarding.",
        "Anyway, nothing exciting happens.",
    ];
    for (kind, want) in [
        (K::WAN_SLEEP, &["Nothing happens."][..]),
        (K::RUBY, &["Sorry, I don't know how to use that."]),
        (K::OIL_LAMP, &["Nothing happens."]),
        (K::BRASS_LANTERN, &electric),
    ] {
        let mut w = hero();
        let id = carry(&mut w, kind, Buc::Uncursed);
        let item = index(&w, id);
        let (turn, stone) = (w.scheduler.turn, kind == K::RUBY);
        let mut said = act(&mut w, ActionAst::Rub(item));
        if !stone {
            // C wields what it rubs, a turn of its own, and then rubs
            assert!(said.remove(0).starts_with("You now wield "));
            assert_eq!(w.uwep(), Some(id));
        }
        assert_eq!(said, want);
        assert_eq!(w.scheduler.turn, turn + if stone { 0 } else { 2 });
    }
}

#[test]
fn a_container_is_named_by_its_look() {
    // C in_container: doname, the(xname); out_container: prinv
    let mut w = hero();
    let letter = char::from(b'a' + w.lastinvnr as u8 + 1);
    let bag = carry(&mut w, K::BAG_OF_HOLDING, Buc::Uncursed);
    let ring = carry(&mut w, K::RIN_CONFLICT, Buc::Uncursed);
    let stone = look(&w, K::RIN_CONFLICT);
    let (item_index, container_index) = (index(&w, ring), index(&w, bag));
    let put = act(
        &mut w,
        ActionAst::PutInContainer {
            item_index,
            container_index,
        },
    );
    let name = nethacked_i18n::grammar::an(&format!("{stone} ring"));
    assert_eq!(put, [format!("You put {name} into the bag.")]);
    let take = act(
        &mut w,
        ActionAst::TakeFromContainer {
            container_index,
            item_index: 0,
        },
    );
    // the first letter after the kit (C assigninvlet)
    assert_eq!(take, [format!("{letter} - {name}.")]);
}

/// A light as C makes it: with fuel, or with its djinni.
fn fuel(w: &mut SimulationWorld, id: ItemId) {
    let item = &mut w.arena.items[id];
    (item.enchantment, item.obj.age) = (1, 400);
}

#[test]
fn a_lamp_does_not_tell_magic_from_oil() {
    // C use_lamp
    for (kind, on, off) in [
        (
            K::MAGIC_LAMP,
            "Your lamp is now on.",
            "Your lamp is now off.",
        ),
        (K::OIL_LAMP, "Your lamp is now on.", "Your lamp is now off."),
        (
            K::BRASS_LANTERN,
            "Your lantern is now on.",
            "Your lantern is now off.",
        ),
        (
            K::WAX_CANDLE,
            "Your candle's flame burns brightly!",
            "You snuff out your candle.",
        ),
    ] {
        let mut w = hero();
        let id = carry(&mut w, kind, Buc::Uncursed);
        fuel(&mut w, id);
        assert_eq!(apply(&mut w, id), [on]);
        assert_eq!(apply(&mut w, id), [off]);
    }
}

#[test]
fn the_candelabrum_takes_candles_by_its_look() {
    // C use_candelabrum, use_candle
    let mut w = hero();
    let holder = carry(&mut w, K::CANDELABRUM_OF_INVOCATION, Buc::Uncursed);
    assert_eq!(apply(&mut w, holder), ["This candelabrum has no candles."]);
    let candles: Vec<_> = (0..7)
        .map(|_| carry(&mut w, K::WAX_CANDLE, Buc::Uncursed))
        .collect();
    let tip = "To attach candles, apply them instead of the candelabrum.";
    assert_eq!(
        apply(&mut w, holder),
        ["This candelabrum has no candles.", tip]
    );
    let attach = |w: &mut SimulationWorld, id| {
        assert_eq!(apply(w, id), [""; 0]); // she is asked
        act(w, ActionAst::Answer(nethacked_core::Reply::Yes))
    };
    for &id in &candles {
        fuel(&mut w, id);
    }
    assert_eq!(
        attach(&mut w, candles[0]),
        ["You attach 1 candle to the candelabrum."]
    );
    assert_eq!(
        apply(&mut w, holder),
        [
            "There is only 1 candle in the candelabrum.",
            "It is lit.  The candelabrum shines dimly.",
            "The candle is being rapidly consumed!",
        ]
    );
    assert_eq!(apply(&mut w, holder), ["You snuff the candle."]);
    for candle in &candles[1..6] {
        let more = "You attach 1 more candle to the candelabrum.";
        assert_eq!(attach(&mut w, *candle), [more]);
    }
    assert_eq!(
        attach(&mut w, candles[6]),
        [
            "You attach 1 more candle to the candelabrum.",
            "The candelabrum now has seven candles attached.",
        ]
    );
    assert_eq!(
        apply(&mut w, holder),
        [
            "The candelabrum's candles burn brightly!",
            "The candles are being rapidly consumed!",
        ]
    );
}

#[test]
fn the_bell_shows_itself_only_where_it_works() {
    // C use_bell: learno at the invocation position
    let mut w = hero();
    let bell = carry(&mut w, K::BELL_OF_OPENING, Buc::Uncursed);
    w.arena.items[bell].enchantment = 3; // its charges
    let quiet = [
        "You ring the silver bell.",
        "You don't find anything.",
        "Nothing happens.",
    ];
    assert_eq!(apply(&mut w, bell), quiet);
    assert!(!w.oc_name_known(K::BELL_OF_OPENING));
    // C invocation_pos: only on Invocation_lev, the last but one of Gehennom
    support_made::stand_at_invocation(&mut w);
    w.vibrating_square = Some(w.hero_coord());
    assert_eq!(
        apply(&mut w, bell),
        [
            "You ring the silver bell.",
            "The silver bell issues an unsettling shrill sound...",
        ]
    );
    assert!(w.oc_name_known(K::BELL_OF_OPENING));
}

#[test]
fn a_curse_on_the_pack_names_no_object() {
    // C mcastu.c MCAST_CURSE_ITEMS, sit.c rndcurse
    let mut w = hero();
    // a stream where the titan curses the pack: C's
    // rndencode draw (allmain.c:72) moved the old one
    w.rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(15);
    let ring = carry(&mut w, K::RIN_CONFLICT, Buc::Uncursed);
    let at = Coord::new_unchecked(12, 5);
    let titan = w.spawn_monster_by_name("titan", at).unwrap();
    w.arena.actors[titan].is_peaceful = false;
    // a stream where the titan curses before its summons kill her
    w.rng = ChaCha8Rng::seed_from_u64(2);
    let mut got = Vec::new();
    while w.arena.items[ring].buc != Buc::Cursed {
        let pid = w.player_id;
        w.arena.actors[pid].hp = 1000;
        // the `m` prefix: a rest by a hostile monster is not refused (do.c donull)
        got.extend(lines(&w.step_menu_requested(ActionAst::Wait)));
        assert!(w.scheduler.turn < 1000 && w.game_end().is_none(), "{got:?}");
    }
    let at = got
        .iter()
        .position(|l| l == "You feel as if you need some help.");
    let at = at.unwrap_or_else(|| panic!("{got:?}"));
    assert_eq!(got[at + 1], "You feel a malignant aura surround you.");
    let stone = look(&w, K::RIN_CONFLICT);
    assert!(!got.iter().any(|l| l.contains(stone)), "{got:?}");
}

#[test]
fn a_wand_that_does_nothing_to_a_monster_says_nothing() {
    // C zap_dig has no line for a monster; the engine does not teleport it
    for kind in [K::WAN_DIGGING, K::WAN_TELEPORTATION] {
        let mut w = hero();
        let wand = carry_spe(&mut w, kind, Buc::Uncursed, 3);
        let at = Coord::new_unchecked(12, 5);
        w.spawn_monster_by_name("newt", at).unwrap();
        let item_index = index(&w, wand) as u32;
        let got = act(
            &mut w,
            ActionAst::ZapSelectedWand {
                item_index,
                expected_item: None,
                dir: Direction::East,
                energy: 0,
            },
        );
        assert!(!got.iter().any(|l| l.contains("no effect")), "{got:?}");
    }
}

#[test]
fn a_wand_that_breaks_is_named_by_its_look() {
    // C dozap: Tobjnam(obj, "turn"); backfire: The(xname(otmp)), one in 100
    let zap = |w: &mut SimulationWorld, spe, seed| {
        let wand = carry_spe(w, K::WAN_SLEEP, Buc::Cursed, spe);
        w.rng = ChaCha8Rng::seed_from_u64(seed);
        let item_index = index(w, wand) as u32;
        let got = act(
            w,
            ActionAst::ZapSelectedWand {
                item_index,
                expected_item: None,
                dir: Direction::East,
                energy: 0,
            },
        );
        (got, w.arena.items.contains_key(wand))
    };
    let mut w = hero();
    let look = look(&w, K::WAN_SLEEP);
    let dust = format!("The {look} wand turns to dust.");
    let spent = (vec!["Nothing happens.".to_owned(), dust], false);
    assert_eq!(zap(&mut w, -1, 1), spent);
    let blast = format!("The {look} wand suddenly explodes!");
    let exploded = (0..2000).any(|seed| zap(&mut hero(), 2, seed).0.contains(&blast));
    assert!(exploded);
}

#[test]
fn the_lines_are_ukrainian_too() {
    let mut w = hero();
    let lamp = carry(&mut w, K::MAGIC_LAMP, Buc::Uncursed);
    fuel(&mut w, lamp);
    w.set_locale(Locale::Uk);
    assert_eq!(apply(&mut w, lamp), ["Лампа тепер горить."]);
    assert_eq!(dip(&mut w, lamp, Buc::Uncursed), ["Цікаво..."]);
    let ring = carry(&mut w, K::RIN_CONFLICT, Buc::Uncursed);
    let (item_index, container_index) = (index(&w, ring), index(&w, lamp));
    let put = ActionAst::PutInContainer {
        item_index,
        container_index,
    };
    let who = w.tobjnam_observe(lamp, None);
    assert_eq!(act(&mut w, put), [format!("{who}: це не контейнер.")]);
}

/// A carried potion of water, `buc`, to dip into.
fn water_potion(w: &mut SimulationWorld, buc: nethacked_types::Buc) -> ItemId {
    w.arena.spawn_item(nethacked_data::create_item_record(
        nethacked_data::ItemKindId::POT_WATER,
        nethacked_arena::ItemLocation::CarriedBy(w.player_id),
        buc,
    ))
}

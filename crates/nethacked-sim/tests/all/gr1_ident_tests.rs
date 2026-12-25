//! The repairs of the first M4 gate review, part "ident" (GR1-5 to GR1-12):
//! what reading, drinking, tripping and recharging say of an object whose
//! type the hero does not know, and what they teach.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_core::Reply;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_sim::{ActionAst, Attr, Buc, Coord, Direction, SimulationWorld, WornMask};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, call_nothing, carry_spe, hero, index, new_object};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

const DISAPPEARS: &str = "As you read the scroll, it disappears.";

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    carry_spe(w, kind, buc, 0)
}

fn read(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    let said = act(w, ActionAst::Read(item));
    call_nothing(w);
    said
}

fn quaff(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Quaff(Some(item)))
}

fn gone(w: &SimulationWorld, id: ItemId) -> bool {
    w.arena.items.get(id).is_none()
}

// ---- a scroll that burns does not "disappear" ----

// C: read.c doread, seffect_fire
#[test]
fn a_scroll_of_fire_burns_and_makes_itself_known() {
    let mut w = hero();
    let fire = carry(&mut w, K::SCR_FIRE, Buc::Uncursed);
    let lines = read(&mut w, fire);
    let start = [
        "You read the scroll.",
        "The scroll erupts in a tower of flame!",
    ];
    assert_eq!(lines[..2], start);
    assert!(gone(&w, fire) && w.oc_name_known(K::SCR_FIRE));
}

#[test]
fn a_blank_scroll_is_seen_to_be_blank() {
    let mut w = hero();
    let scroll = carry(&mut w, K::SCR_BLANK_PAPER, Buc::Uncursed);
    assert_eq!(read(&mut w, scroll), ["This scroll seems to be blank."]);
    assert!(!gone(&w, scroll) && w.oc_name_known(K::SCR_BLANK_PAPER));
    assert!(w.conducts.illiterate(), "nothing was read");

    let mut w = hero();
    let scroll = carry(&mut w, K::SCR_BLANK_PAPER, Buc::Uncursed);
    w.hero.afflictions.transient.blinded = 50;
    let blind = "You don't remember there being any magic words on this scroll.";
    assert_eq!(read(&mut w, scroll), [blind]);
}

#[test]
fn a_confused_reader_gets_the_words_wrong() {
    let confused = "Being confused, you mispronounce the magic words...";
    let strange = "You have a strange feeling for a moment, then it passes.";
    let mut w = hero();
    let scroll = carry(&mut w, K::SCR_FOOD_DETECTION, Buc::Uncursed);
    w.hero.afflictions.transient.confused = 50;
    assert_eq!(read(&mut w, scroll), [DISAPPEARS, confused, strange]);

    let mut w = hero();
    let scroll = carry(&mut w, K::SCR_FOOD_DETECTION, Buc::Uncursed);
    w.hero.afflictions.transient.confused = 50;
    w.hero.afflictions.transient.hallucinating = 50;
    let normal = "You have a normal feeling for a moment, then it passes.";
    let trippy = "Being so trippy, you screw up...";
    assert_eq!(read(&mut w, scroll), [DISAPPEARS, trippy, normal]);
}

#[test]
fn a_potion_says_what_c_says_and_is_known_by_it() {
    let lacking = "You have a strange feeling for a moment, then it passes.";
    let (un, cursed) = (Buc::Uncursed, Buc::Cursed);
    // (type, its curse, the line, whether the line gives the type away)
    let cases = [
        (
            K::POT_INVISIBILITY,
            un,
            "Gee!  All of a sudden, you can't see yourself.",
            true,
        ),
        (K::POT_MONSTER_DETECTION, un, lacking, false),
        (K::POT_OBJECT_DETECTION, un, lacking, false),
        (K::POT_WATER, un, "This tastes like water.", true),
        (K::POT_OIL, un, "That was smooth!", true),
        (K::POT_OIL, cursed, "This tastes like castor oil.", true),
        (
            K::POT_SEE_INVISIBLE,
            un,
            "This tastes like slime mold juice.",
            false,
        ),
        (
            K::POT_FRUIT_JUICE,
            cursed,
            "Yecch!  This tastes rotten.",
            false,
        ),
        (
            K::POT_ENLIGHTENMENT,
            cursed,
            "You have an uneasy feeling...",
            false,
        ),
        (K::POT_ACID, un, "This burns like acid!", false),
        (K::POT_ACID, cursed, "This burns a lot!", false),
    ];
    for (kind, buc, line, known) in cases {
        let mut w = hero();
        let potion = carry(&mut w, kind, buc);
        assert_eq!(quaff(&mut w, potion), [line], "{kind:?}");
        assert!(gone(&w, potion), "{kind:?}");
        assert_eq!(w.oc_name_known(kind), known, "{kind:?}");
    }
}

#[test]
fn a_potion_that_detects_nothing_is_plainer_to_an_old_hand() {
    // C flags.beginner: under 2000 points every strange_feeling is the same
    for (kind, line) in [
        (K::POT_MONSTER_DETECTION, "You feel threatened."),
        (K::POT_OBJECT_DETECTION, "You feel a lack of something."),
    ] {
        let mut w = hero();
        w.progress.urexp = 2000;
        let potion = carry(&mut w, kind, Buc::Uncursed);
        assert_eq!(quaff(&mut w, potion), [line]);
        assert!(!w.oc_name_known(kind));
    }
}

// ---- GR1-6: a blind hero reads only a scroll she has seen ----

#[test]
fn a_blind_hero_cannot_read_what_she_never_saw() {
    for kind in [K::SCR_TELEPORTATION, K::SCR_GENOCIDE, K::SCR_CHARGING] {
        let mut w = hero();
        let scroll = carry(&mut w, kind, Buc::Uncursed);
        w.arena.items[scroll].obj.dknown = false;
        w.hero.afflictions.transient.blinded = 50;
        let turn = w.scheduler.turn;
        let refusal = "Being blind, you cannot read the formula on the scroll.";
        assert_eq!(read(&mut w, scroll), [refusal], "{kind:?}");
        assert!(!gone(&w, scroll) && w.scheduler.turn == turn);
        assert!(!w.oc_name_known(kind) && !w.oc_encountered(kind));
        assert!(w.conducts.illiterate());
    }
    // even a book she has seen
    let mut w = hero();
    let book = carry(&mut w, K::SPE_FORCE_BOLT, Buc::Uncursed);
    w.hero.afflictions.transient.blinded = 50;
    let refusal = "Being blind, you cannot read the mystic runes.";
    assert_eq!(read(&mut w, book), [refusal]);
    assert!(w.spells.spl_book.is_empty());
}

#[test]
fn a_blind_hero_pronounces_the_formula_of_a_scroll_she_saw() {
    let blind_read = |kind| {
        let mut w = hero();
        let scroll = carry(&mut w, kind, Buc::Uncursed);
        w.hero.afflictions.transient.blinded = 50;
        let lines = read(&mut w, scroll);
        assert!(gone(&w, scroll));
        lines
    };
    let gone = "As you pronounce the formula on it, the scroll disappears.";
    let strange = "You have a strange feeling for a moment, then it passes.";
    assert_eq!(blind_read(K::SCR_FOOD_DETECTION), [gone, strange]);
    let fire = "You pronounce the formula on the scroll.";
    assert_eq!(blind_read(K::SCR_FIRE)[0], fire);
}

// ---- GR1-7: the end of timed blindness shows the pack ----

#[test]
fn sight_that_comes_back_by_itself_shows_the_pack() {
    let mut w = hero();
    let potion = carry(&mut w, K::POT_SLEEPING, Buc::Uncursed);
    w.arena.items[potion].obj.dknown = false;
    w.hero.afflictions.transient.blinded = 2;
    act(&mut w, ActionAst::Wait);
    assert!(w.blind() && !w.arena.items[potion].obj.dknown);
    let lines = act(&mut w, ActionAst::Wait);
    assert_eq!(lines, ["You can see again."]);
    assert!(w.arena.items[potion].obj.dknown && w.oc_encountered(K::POT_SLEEPING));
}

#[test]
fn sight_that_stays_covered_shows_nothing() {
    let mut w = hero();
    let blindfold = carry(&mut w, K::BLINDFOLD, Buc::Uncursed);
    w.setworn(Some(blindfold), WornMask::W_TOOL);
    let potion = carry(&mut w, K::POT_SLEEPING, Buc::Uncursed);
    w.arena.items[potion].obj.dknown = false;
    w.hero.afflictions.transient.blinded = 1;
    act(&mut w, ActionAst::Wait);
    assert!(w.blind() && !w.arena.items[potion].obj.dknown);
}

// ---- GR1-8: enchant weapon needs a weapon ----

#[test]
fn enchant_weapon_on_no_weapon_teaches_nothing() {
    let strange = "You have a strange feeling for a moment, then it passes.";
    let cases = [
        (0, Buc::Uncursed, strange),
        (2000, Buc::Uncursed, "Your hands twitch."),
        (2000, Buc::Cursed, "Your hands itch."),
    ];
    for wielded in [Some(K::POT_SLEEPING), Some(K::SACK), None] {
        for (urexp, buc, line) in cases {
            let mut w = hero();
            w.progress.urexp = urexp;
            let held = wielded.map(|kind| carry(&mut w, kind, Buc::Uncursed));
            if let Some(held) = held {
                w.arena.items[held].obj.known = true;
                w.setworn(Some(held), WornMask::W_WEP);
            }
            let scroll = carry(&mut w, K::SCR_ENCHANT_WEAPON, buc);
            assert_eq!(read(&mut w, scroll), [DISAPPEARS, line], "{wielded:?}");
            assert!(!w.oc_name_known(K::SCR_ENCHANT_WEAPON));
            assert!(held.is_none_or(|held| w.arena.items[held].enchantment == 0));
        }
    }
}

#[test]
fn enchant_weapon_frees_a_cursed_tin_opener() {
    let mut w = hero();
    w.progress.urexp = 2000;
    let opener = carry(&mut w, K::TIN_OPENER, Buc::Cursed);
    w.setworn(Some(opener), WornMask::W_WEP);
    let scroll = carry(&mut w, K::SCR_ENCHANT_WEAPON, Buc::Uncursed);
    let glow = "Your tin opener glows with an amber aura.";
    assert_eq!(read(&mut w, scroll), [DISAPPEARS, glow]);
    let item = &w.arena.items[opener];
    assert!(item.buc == Buc::Uncursed && item.obj.bknown);
    assert!(!w.oc_name_known(K::SCR_ENCHANT_WEAPON));
}

#[test]
fn enchant_weapon_and_armor_glow_by_the_look() {
    let mut w = hero();
    let dagger = carry(&mut w, K::ELVEN_DAGGER, Buc::Uncursed);
    w.setworn(Some(dagger), WornMask::W_WEP);
    let scroll = carry(&mut w, K::SCR_ENCHANT_WEAPON, Buc::Uncursed);
    let glow = "Your runed dagger glows blue for a moment.";
    assert_eq!(read(&mut w, scroll), [DISAPPEARS, glow]);
    assert_eq!(w.arena.items[dagger].enchantment, 1);
    let scroll = carry(&mut w, K::SCR_ENCHANT_WEAPON, Buc::Cursed);
    let glow = "Your runed dagger glows black for a moment.";
    assert_eq!(read(&mut w, scroll), [DISAPPEARS, glow]);

    let mut w = hero();
    let helmet = carry(&mut w, K::DWARVISH_IRON_HELM, Buc::Uncursed);
    w.setworn(Some(helmet), WornMask::W_ARMH);
    let scroll = carry(&mut w, K::SCR_ENCHANT_ARMOR, Buc::Uncursed);
    let lines = read(&mut w, scroll);
    let gain = w.arena.items[helmet].enchantment;
    let time = if gain > 1 { "while" } else { "moment" };
    let glow = format!("Your hard hat glows silver for a {time}.");
    assert_eq!(lines, [DISAPPEARS.to_string(), glow]);
}

// ---- GR1-9: an uncursed remove curse touches what is in use ----

#[test]
fn an_uncursed_remove_curse_reaches_only_what_is_in_use() {
    let helped = "You feel like someone is helping you.";
    let setup = |kind, buc| {
        let mut w = hero();
        let object = carry(&mut w, kind, Buc::Cursed);
        w.arena.items[object].obj.bknown = true;
        let scroll = carry(&mut w, K::SCR_REMOVE_CURSE, buc);
        (w, object, scroll)
    };
    let cases = [
        (K::DAGGER, None, false, Buc::Uncursed),
        (K::DAGGER, Some(WornMask::W_WEP), true, Buc::Uncursed),
        // the alternate weapon counts only in two-weapon combat
        (K::DAGGER, Some(WornMask::W_SWAPWEP), false, Buc::Uncursed),
        // the quiver: weapons that merge, and gems with a sling in hand
        (K::DAGGER, Some(WornMask::W_QUIVER), true, Buc::Uncursed),
        (
            K::LONG_SWORD,
            Some(WornMask::W_QUIVER),
            false,
            Buc::Uncursed,
        ),
        (K::FLINT, Some(WornMask::W_QUIVER), false, Buc::Uncursed),
        (K::LOADSTONE, None, true, Buc::Uncursed),
        (K::DAGGER, None, true, Buc::Blessed),
        (K::DAGGER, Some(WornMask::W_SWAPWEP), true, Buc::Blessed),
    ];
    for (kind, slot, lifted, buc) in cases {
        let (mut w, object, scroll) = setup(kind, buc);
        if let Some(slot) = slot {
            w.setworn(Some(object), slot);
        }
        assert_eq!(read(&mut w, scroll), [DISAPPEARS, helped]);
        let uncursed = w.arena.items[object].buc == Buc::Uncursed;
        assert_eq!(uncursed, lifted, "{kind:?} {slot:?} {buc:?}");
        // an object known to be cursed gives the scroll away
        assert_eq!(w.oc_name_known(K::SCR_REMOVE_CURSE), lifted, "{kind:?}");
    }

    let (mut w, object, scroll) = setup(K::FLINT, Buc::Uncursed);
    let sling = carry(&mut w, K::SLING, Buc::Uncursed);
    w.setworn(Some(sling), WornMask::W_WEP);
    w.setworn(Some(object), WornMask::W_QUIVER);
    read(&mut w, scroll);
    assert_eq!(w.arena.items[object].buc, Buc::Uncursed);
}

#[test]
fn a_cursed_or_confused_remove_curse_lifts_nothing() {
    let mut w = hero();
    let sword = carry(&mut w, K::LONG_SWORD, Buc::Cursed);
    w.arena.items[sword].obj.bknown = true;
    w.setworn(Some(sword), WornMask::W_WEP);
    let scroll = carry(&mut w, K::SCR_REMOVE_CURSE, Buc::Cursed);
    let lines = read(&mut w, scroll);
    let helped = "You feel like someone is helping you.";
    let dust = "The scroll disintegrates.";
    assert_eq!(lines, ["You read the scroll.", helped, dust]);
    assert_eq!(w.arena.items[sword].buc, Buc::Cursed);
    assert!(gone(&w, scroll) && !w.oc_name_known(K::SCR_REMOVE_CURSE));

    // confused, she loses track of what is in use
    w.hero.afflictions.transient.confused = 50;
    let scroll = carry(&mut w, K::SCR_REMOVE_CURSE, Buc::Uncursed);
    let lines = read(&mut w, scroll);
    let mispronounced = "Being confused, you mispronounce the magic words...";
    let helpless = "You feel like you need some help.";
    assert_eq!(lines, [DISAPPEARS, mispronounced, helpless]);
    let item = &w.arena.items[sword];
    assert!(item.buc == Buc::Cursed && !item.obj.bknown);
    assert!(!w.oc_name_known(K::SCR_REMOVE_CURSE));
}

// ---- GR1-10: tripping over an object shows it ----

#[test]
fn tripping_over_an_object_names_its_look() {
    let mut w = hero();
    let at = ItemLocation::Floor(Coord::new_unchecked(11, 5));
    let first = new_object(&mut w, K::POT_SLEEPING, at.clone(), Buc::Uncursed, 0);
    let second = new_object(&mut w, K::POT_SLEEPING, at, Buc::Uncursed, 0);
    for id in [first, second] {
        w.arena.items[id].obj.dknown = false;
    }
    w.set_itimeout(Prop::Fumbling, 1);
    let lines = act(&mut w, ActionAst::Move(Direction::East));
    let trip = lines.iter().find(|l| l.starts_with("You trip over "));
    let trip = trip.unwrap_or_else(|| panic!("{lines:?}"));
    assert!(!trip.contains("sleeping"), "{trip}");
    let over = [first, second].map(|id| format!("You trip over {}.", w.doname(id)));
    assert!(over.contains(trip), "{trip}");
    assert!([first, second]
        .iter()
        .any(|id| w.arena.items[*id].obj.dknown));
    assert!(w.oc_encountered(K::POT_SLEEPING) && !w.oc_name_known(K::POT_SLEEPING));
}

// ---- GR1-11: a charged wand glows by its look ----

/// The letter of `obj` for the question of a scroll of charging.
fn charge_it(w: &mut SimulationWorld, obj: ItemId) -> Vec<String> {
    let letter = w.inv_letter(obj).to_string();
    let answer = nethacked_core::Reply::Text(letter);
    act(w, ActionAst::Answer(answer))
}

#[test]
fn a_charged_wand_glows_by_its_look() {
    let charge = |kind, spe, buc, blind: bool| {
        let mut w = hero();
        let wand = carry_spe(&mut w, kind, Buc::Uncursed, spe);
        let name = w.cxname_observe(wand);
        let scroll = carry(&mut w, K::SCR_CHARGING, buc);
        if blind {
            w.hero.afflictions.transient.blinded = 50;
        }
        let mut lines = read(&mut w, scroll);
        lines.extend(charge_it(&mut w, wand));
        let item = &w.arena.items[wand];
        assert!(!item.obj.known && !w.oc_name_known(kind));
        let last = lines.last().unwrap();
        assert!(lines.contains(&"This is a charging scroll.".to_string()));
        (last.replace(&name, "X wand"), item.enchantment)
    };
    let (line, spe) = charge(K::WAN_LIGHT, 1, Buc::Uncursed, false);
    assert!(spe < 15, "{spe}");
    assert_eq!(line, "Your X wand glows briefly.");
    let (line, spe) = charge(K::WAN_SLEEP, 8, Buc::Uncursed, false);
    assert_eq!(
        (line, spe),
        ("Your X wand glows blue for a moment.".into(), 9)
    );
    let (line, _) = charge(K::WAN_WISHING, 0, Buc::Uncursed, false);
    assert_eq!(line, "Your X wand glows feebly blue for a moment.");
    let (line, _) = charge(K::WAN_SLEEP, 8, Buc::Uncursed, true);
    assert_eq!(line, "Your X wand vibrates for a moment.");
    let (line, spe) = charge(K::WAN_SLEEP, 4, Buc::Cursed, false);
    assert_eq!((line, spe), ("Your X wand vibrates briefly.".into(), 0));
    let (line, spe) = charge(K::WAN_SLEEP, 0, Buc::Cursed, false);
    assert_eq!((line, spe), ("Nothing happens.".into(), 0));
}

#[test]
fn an_overcharged_wand_explodes_by_its_look() {
    let mut w = hero();
    w.arena.actors.get_mut(w.player_id).unwrap().hp = 500;
    let wand = carry_spe(&mut w, K::WAN_SLEEP, Buc::Uncursed, 1);
    w.arena.items[wand].recharged = 7; // n^3 is above every rn2(343)
    let name = w.cxname_observe(wand);
    let scroll = carry(&mut w, K::SCR_CHARGING, Buc::Uncursed);
    read(&mut w, scroll);
    let lines = charge_it(&mut w, wand);
    let boom = format!("Your {name} vibrates violently and explodes!");
    assert!(lines.contains(&boom), "{lines:?}");
    assert!(gone(&w, wand) && !w.oc_name_known(K::WAN_SLEEP));
}

// ---- GR1-12: studying a spellbook teaches its type ----

#[test]
fn studying_a_spellbook_discovers_it() {
    let mut w = hero();
    w.moveloop.debug_mongen = true; // nobody comes to stop her
    let begin = "You begin to memorize the runes.";
    // a blessed book is never too hard (hard_book_tests.rs)
    let book = carry(&mut w, K::SPE_FORCE_BOLT, Buc::Blessed);
    let lines = read(&mut w, book);
    assert_eq!(lines, [begin, "You learn the \"force bolt\" spell."]);
    assert!(w.oc_name_known(K::SPE_FORCE_BOLT) && w.spells.spl_book.len() == 1);
    assert_eq!(w.doname(book), "a spellbook of force bolt");

    let healing = carry(&mut w, K::SPE_HEALING, Buc::Blessed);
    let lines = read(&mut w, healing);
    let added = "You add the \"healing\" spell to your repertoire, as 'b'.";
    assert_eq!(lines, [begin, added]);
    assert!(w.oc_name_known(K::SPE_HEALING));

    // she knows it, and is told so; the type is known now
    let known = "You know \"force bolt\" quite well already.";
    let keener = "Your knowledge of \"force bolt\" is keener.";
    assert_eq!(read(&mut w, book), [known]);
    assert_eq!(act(&mut w, ActionAst::Answer(Reply::Yes)), [begin, keener]);
    w.spells.spl_book[0].sp_know = 0; // long forgotten
    let restored = "Your knowledge of \"force bolt\" is restored.";
    assert_eq!(read(&mut w, book), [begin, restored]);
    assert!(w.spells.spl_book[0].sp_know > 0);
}

#[test]
fn studying_a_spellbook_exercises_wisdom() {
    // C learn: "you're studying", and the credit of the discovery
    for (known, exercised) in [(true, 1), (false, 2)] {
        let mut w = hero();
        if known {
            w.makeknown(K::SPE_FORCE_BOLT);
        }
        let book = carry(&mut w, K::SPE_FORCE_BOLT, Buc::Blessed);
        w.attach_raw(vec![18; 200]); // every rn2(19) is above her Wisdom
        let before = w.progress.attr_exercise[Attr::Wis.index()];
        read(&mut w, book);
        let after = w.progress.attr_exercise[Attr::Wis.index()];
        assert_eq!(after - before, exercised, "{known}");
    }
}

#[test]
fn a_blank_spellbook_teaches_no_spell() {
    let mut w = hero();
    let book = carry(&mut w, K::SPE_BLANK_PAPER, Buc::Uncursed);
    assert_eq!(read(&mut w, book), ["This spellbook is all blank."]);
    assert!(w.spells.spl_book.is_empty() && w.oc_name_known(K::SPE_BLANK_PAPER));
    assert!(w.conducts.illiterate());
}

// ---- what is written on a garment ----

// C: read.c doread, erode_obj_text, hawaiian_design; objnam.c xname_flags
#[test]
fn a_garment_is_read_with_the_letters_it_has_left() {
    let mut w = hero();
    let smock = carry(&mut w, K::ALCHEMY_SMOCK, Buc::Uncursed);
    w.arena.items[smock].obj.o_id = 10;
    let whole = read(&mut w, smock);
    assert_eq!(whole, ["It reads:", "\"Kiss the cook\"."]);
    assert!(!w.conducts.illiterate());
    // C's wipeout_text by o_id and the game: the same letters each time
    w.arena.items[smock].erosion = 2;
    let worn = read(&mut w, smock);
    assert_ne!(worn, whole);
    assert_eq!(read(&mut w, smock), worn);
    w.end_game(
        nethacked_sim::EndHow::Quit,
        nethacked_sim::Killer::default(),
    );
    let text = worn[1].trim_end_matches('.');
    assert!(w.xname_observe(smock).ends_with(text), "{text}");

    let mut w = hero();
    let shirt = carry(&mut w, K::HAWAIIAN_SHIRT, Buc::Uncursed);
    let design = read(&mut w, shirt);
    assert!(design[0].starts_with("The design features ") && design[0].ends_with(" background."));
    assert!(w.conducts.illiterate());
    let suit = carry(&mut w, K::LEATHER_ARMOR, Buc::Uncursed);
    w.setworn(Some(suit), nethacked_sim::WornMask::W_ARM);
    w.setworn(Some(shirt), nethacked_sim::WornMask::W_ARMU);
    let turn = w.scheduler.turn;
    let covered = "Your shirt is obscured by your suit.";
    assert_eq!(read(&mut w, shirt), [covered]);
    w.hero.afflictions.transient.blinded = 50;
    assert_eq!(read(&mut w, shirt), ["You can't feel any Braille writing."]);
    assert_eq!(w.scheduler.turn, turn);
}

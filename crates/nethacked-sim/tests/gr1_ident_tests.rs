//! The repairs of the first M4 gate review, part "ident" (GR1-5 to GR1-12):
//! what reading, drinking, tripping and recharging say of an object whose
//! type the hero does not know, and what they teach.

use nethacked_arena::{ItemId, ItemLocation};
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_sim::{ActionAst, Attr, Buc, Coord, SimulationWorld, WornMask};

#[path = "support/pack_hero.rs"]
mod pack_hero;
use pack_hero::{act, carry_spe, hero, index, new_object, EAST};

const DISAPPEARS: &str = "As you read the scroll, it disappears.";

fn carry(w: &mut SimulationWorld, kind: K, buc: Buc) -> ItemId {
    carry_spe(w, kind, buc, 0)
}

fn read(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Read(item))
}

fn quaff(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let item = index(w, id);
    act(w, ActionAst::Quaff(item))
}

fn gone(w: &SimulationWorld, id: ItemId) -> bool {
    w.arena.items.get(id).is_none()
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
    let lines = act(&mut w, EAST);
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
        let lines = read(&mut w, scroll);
        let item = &w.arena.items[wand];
        assert!(!item.obj.known && !w.oc_name_known(kind));
        let last = lines.last().unwrap();
        assert!(lines.contains(&"This is a charging scroll.".to_string()));
        (last.replace(&name, "X wand"), item.enchantment)
    };
    let (line, spe) = charge(K::WAN_SLEEP, 1, Buc::Uncursed, false);
    assert!(spe < 8, "{spe}");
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
    let lines = read(&mut w, scroll);
    let boom = format!("Your {name} vibrates violently and explodes!");
    assert!(lines.contains(&boom), "{lines:?}");
    assert!(gone(&w, wand) && !w.oc_name_known(K::WAN_SLEEP));
}

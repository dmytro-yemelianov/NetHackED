//! Card Y4: where the engine calls the bill and the keeper's anger, and where
//! C does not (review GR15). Each scene has an unpaid object and says what
//! C's caller does with it, and what it leaves alone.

use nethacked_arena::{ActorId, DLevel, ItemId, ItemLocation, MCoord};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, WornMask};
use nethacked_dungeon::room::ROOMOFFSET;
use nethacked_sim::elements::{ErodeType, EF_GREASE, EF_PAY};
use nethacked_sim::{ActionAst, GameEvent, SimulationWorld};
use nethacked_types::{Buc, Coord, Direction, Tile};

#[path = "support/bill.rs"]
mod bill;
#[path = "support/pack_hero.rs"]
mod pack_hero;
use bill::{in_shop, on_bill, shopkeeper};
use pack_hero::{act, carry_spe, hero, index, lines, new_object};
#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;

pub(crate) fn at(x: usize, y: usize) -> Coord {
    Coord::new_unchecked(x, y)
}

/// The hero at (10, 5) in the shop of Asidonhopo, whose walls are the squares
/// x 8 to 12 and y 3 to 7; he stands in its corner, off his post.
fn shop() -> (SimulationWorld, ActorId) {
    let mut w = hero();
    for (x, y) in (8..=12).flat_map(|x| (3..=7).map(move |y| (x, y))) {
        if x == 8 || x == 12 || y == 3 || y == 7 {
            w.level.set_tile(at(x, y), Tile::HWALL);
        }
    }
    let shk = shopkeeper(&mut w, at(9, 4));
    in_shop(&mut w, shk);
    w.level.flags.has_shop = true;
    let (dnum, dlevel) = (w.current_branch as i16, w.depth as i16);
    let m = &mut w.arena.actors[shk];
    (m.speed, m.movement, m.hp, m.max_hp) = (0, 0, 500, 500);
    let eshk = m.mon.eshk.as_mut().unwrap();
    eshk.shoplevel = DLevel { dnum, dlevel };
    eshk.shknam = "Asidonhopo".into();
    (eshk.shk, eshk.shd) = (MCoord { x: 9, y: 5 }, MCoord { x: 8, y: 5 });
    w.arena.actors[w.player_id].hp = 500;
    w.arena.actors[w.player_id].max_hp = 500;
    (w, shk)
}

/// An object of the shop's in the hero's pack, 10 zorkmids on the bill.
fn unpaid(w: &mut SimulationWorld, shk: ActorId, kind: K, buc: Buc, spe: i8) -> ItemId {
    let obj = carry_spe(w, kind, buc, spe);
    w.arena.items[obj].obj.o_id = w.next_ident();
    on_bill(w, shk, obj, 10);
    obj
}

/// The bill, an entry a line: its number of units, and whether they are used up.
fn entries(w: &SimulationWorld, shk: ActorId) -> Vec<(i64, bool)> {
    let bill = bill::bill(w, shk);
    bill.iter().map(|b| (b.bquan, b.useup)).collect()
}

/// `(following, surcharge, robbed, debit)` of `shk`'s record.
fn anger(w: &SimulationWorld, shk: ActorId) -> (bool, bool, i64, i64) {
    let e = w.arena.actors[shk].mon.eshk.as_ref().unwrap();
    (e.following, e.surcharge, e.robbed, e.debit)
}

const CALM: (bool, bool, i64, i64) = (false, false, 0, 0);

fn paid_for(said: &[String]) -> Vec<&String> {
    said.iter().filter(|l| l.contains("you pay for")).collect()
}

fn throw_east(w: &mut SimulationWorld, id: ItemId) -> Vec<String> {
    let throw = ActionAst::Throw {
        item: index(w, id),
        count: None,
        shotlimit: None,
        dir: Some(Direction::East),
    };
    act(w, throw)
}

/// A gap in the shop's east wall and floor beyond it, out to x 25.
fn street(w: &mut SimulationWorld) {
    (12..=25).for_each(|x| w.level.set_tile(at(x, 5), Tile::Room));
}

// GR15-1. C: mon.c wakeup
#[test]
fn a_keeper_pursues_only_when_he_is_attacked_from_outside_his_shop() {
    // noise and light wake him: C calls nothing
    let (mut w, shk) = shop();
    w.hero_rooms.ushops = [0; 5];
    w.wakeup(shk, false, &mut Vec::new());
    assert_eq!(anger(&w, shk), CALM);
    // an attack inside the shop angers him, no more
    let (mut w, shk) = shop();
    let mut ev = Vec::new();
    w.wakeup(shk, true, &mut ev);
    assert!(lines(&ev).iter().any(|l| l.ends_with("gets angry!")));
    assert!(!w.arena.actors[shk].is_peaceful);
    assert_eq!(anger(&w, shk), CALM);
    // from the street he pursues
    let (mut w, shk) = shop();
    w.hero_rooms.ushops = [0; 5];
    w.wakeup(shk, true, &mut Vec::new());
    assert!(anger(&w, shk).0, "following");
}

// GR15-2. C: dothrow.c throwit, shk.c check_shop_obj
#[test]
fn an_unpaid_missile_is_judged_where_it_lands() {
    // out of the shop: stolen from a peaceful keeper, a debt
    let (mut w, shk) = shop();
    street(&mut w);
    let dart = unpaid(&mut w, shk, K::DART, Buc::Uncursed, 0);
    let said = throw_east(&mut w, dart);
    let ItemLocation::Floor(c) = w.arena.items[dart].location else {
        panic!("{said:?}")
    };
    assert!(c.x > 12, "{c:?}");
    assert!(anger(&w, shk).3 > 0, "{said:?}");
    assert!(entries(&w, shk).is_empty() && !w.is_unpaid(dart));
    // inside it: back in the shop's stock, for nothing
    let (mut w, shk) = shop();
    let dart = unpaid(&mut w, shk, K::DART, Buc::Uncursed, 0);
    throw_east(&mut w, dart);
    assert_eq!(anger(&w, shk), CALM);
    assert!(entries(&w, shk).is_empty() && !w.is_unpaid(dart));
}

// GR15-2. C: dothrow.c breaktest, breakobj; shk.c check_shop_obj(,,,TRUE)
#[test]
fn an_unpaid_potion_that_breaks_in_the_shop_is_owed() {
    let (mut w, shk) = shop();
    let potion = unpaid(&mut w, shk, K::POT_FRUIT_JUICE, Buc::Uncursed, 0);
    let said = throw_east(&mut w, potion);
    assert!(!w.arena.items.contains_key(potion), "{said:?}");
    assert!(anger(&w, shk).3 > 0, "{said:?}");
    assert!(entries(&w, shk).is_empty());
}

// GR15-3. C: dothrow.c throwit_mon_hit
#[test]
fn a_missile_at_the_keeper_makes_him_pursue_only_outside_his_shop() {
    for (in_street, following) in [(false, false), (true, true)] {
        let (mut w, shk) = shop();
        w.arena.actors[shk].coord = at(11, 5);
        if in_street {
            w.arena.actors[shk].coord = at(14, 5);
            w.arena.actors[w.player_id].coord = at(13, 5);
            street(&mut w);
            w.move_update(false);
            assert_eq!(w.hero_rooms.ushops[0], 0);
        }
        let rock = carry_spe(&mut w, K::ROCK, Buc::Uncursed, 0);
        throw_east(&mut w, rock);
        assert_eq!(anger(&w, shk).0, following, "street {in_street}");
    }
}

// GR15-4. C: trap.c erode_obj, its three costly_alteration calls under EF_PAY
#[test]
fn erosion_is_billed_only_when_it_happens_and_is_to_be_paid() {
    let sword = |proofed: bool, flags: u32| {
        let (mut w, shk) = shop();
        let sword = unpaid(&mut w, shk, K::LONG_SWORD, Buc::Uncursed, 0);
        w.arena.items[sword].proofed = proofed;
        let mut ev = Vec::new();
        w.erode_obj(sword, None, ErodeType::Rust, flags, &mut ev);
        (entries(&w, shk), lines(&ev))
    };
    let (bill, said) = sword(false, EF_PAY);
    assert_eq!(bill, [(1, true)]);
    let paid = paid_for(&said);
    assert!(paid.len() == 1 && paid[0].contains("You rust"), "{said:?}");
    for (proofed, flags) in [(false, EF_GREASE), (true, EF_PAY)] {
        let (bill, said) = sword(proofed, flags);
        assert_eq!(bill, [(1, false)], "{said:?}");
        assert!(paid_for(&said).is_empty(), "{said:?}");
    }
}

/// The hero in the shop reads a scroll of `kind`; what she hears.
fn read(w: &mut SimulationWorld, kind: K, buc: Buc) -> Vec<String> {
    let scroll = carry_spe(w, kind, buc, 0);
    let read = ActionAst::Read(index(w, scroll));
    act(w, read)
}

// GR15-5. C: read.c seffect_remove_curse
#[test]
fn remove_curse_bills_only_the_unholy_water_it_lifts() {
    use Buc::{Blessed, Cursed, Uncursed};
    // (the object, its curse, wielded, the scroll) -> billed
    for (kind, buc, wielded, scroll, billed) in [
        (K::POT_WATER, Cursed, true, Uncursed, true),
        (K::POT_WATER, Cursed, false, Uncursed, false),
        (K::POT_WATER, Cursed, false, Blessed, true),
        (K::POT_WATER, Uncursed, true, Uncursed, false),
        (K::POT_WATER, Cursed, true, Cursed, false),
        (K::AXE, Cursed, true, Uncursed, false),
    ] {
        let (mut w, shk) = shop();
        let obj = unpaid(&mut w, shk, kind, buc, 0);
        if wielded {
            w.setworn(Some(obj), WornMask::W_WEP);
        }
        let said = read(&mut w, K::SCR_REMOVE_CURSE, scroll);
        assert_eq!(
            entries(&w, shk),
            [(1, billed)],
            "{buc:?} {scroll:?} {said:?}"
        );
        assert_eq!(paid_for(&said).len(), usize::from(billed), "{said:?}");
    }
}

// GR15-6 and 7. C: wield.c chwepon, read.c seffect_enchant_armor
#[test]
fn a_scroll_that_enchants_is_free_and_one_that_disenchants_is_not() {
    for (kind, gear) in [
        (K::SCR_ENCHANT_WEAPON, K::LONG_SWORD),
        (K::SCR_ENCHANT_ARMOR, K::SMALL_SHIELD),
    ] {
        for (scroll, billed) in [(Buc::Uncursed, false), (Buc::Cursed, true)] {
            let (mut w, shk) = shop();
            let obj = unpaid(&mut w, shk, gear, Buc::Uncursed, 1);
            let mask = match gear {
                K::LONG_SWORD => WornMask::W_WEP,
                _ => WornMask::W_ARMS,
            };
            w.setworn(Some(obj), mask);
            let said = read(&mut w, kind, scroll);
            assert_eq!(entries(&w, shk), [(1, billed)], "{kind:?} {said:?}");
            let paid = paid_for(&said);
            assert_eq!(paid.len(), usize::from(billed), "{said:?}");
            assert!(paid.iter().all(|l| l.contains("disenchant")), "{said:?}");
        }
    }
}

// GR15-8. C: read.c recharge, stripspe
#[test]
fn a_charging_scroll_bills_only_the_charges_it_strips() {
    for (scroll, spe, billed) in [
        (Buc::Cursed, 4, true),
        (Buc::Cursed, 0, false),
        (Buc::Uncursed, 4, false),
        (Buc::Blessed, 4, false),
    ] {
        let (mut w, shk) = shop();
        let wand = unpaid(&mut w, shk, K::WAN_SLEEP, Buc::Uncursed, spe);
        read(&mut w, K::SCR_CHARGING, scroll);
        let letter = nethacked_core::Reply::Text(w.inv_letter(wand).to_string());
        let said = act(&mut w, ActionAst::Answer(letter));
        assert_eq!(entries(&w, shk), [(1, billed)], "{scroll:?} {said:?}");
        assert_eq!(paid_for(&said).len(), usize::from(billed), "{said:?}");
        if billed {
            // the bill keeps the wand as it was charged (bill_dummy_object)
            let kept = *w.level.billobjs.last().unwrap();
            assert_eq!(w.arena.items[kept].enchantment, spe);
            assert_eq!(w.arena.items[wand].enchantment, 0);
        }
    }
}

// GR15-9. C: eat.c touchfood
#[test]
fn a_bite_buys_one_ration_of_a_stack_and_a_bitten_one_is_paid() {
    let (mut w, shk) = shop();
    let food = unpaid(&mut w, shk, K::FOOD_RATION, Buc::Uncursed, 0);
    w.arena.items[food].quantity = 5;
    let eshk = w.arena.actors[shk].mon.eshk.as_mut().unwrap();
    eshk.bill[0].bquan = 5;
    w.player_nutrition = 400;
    let eat = ActionAst::Eat(index(&w, food));
    let said = act(&mut w, eat);
    let mut bill = entries(&w, shk);
    bill.sort_unstable();
    assert_eq!(bill, [(1, true), (4, false)], "{said:?}");
    assert_eq!(paid_for(&said).len(), 1, "{said:?}");
    // one already bitten into: C's oeaten is not 0, no word
    let (mut w, shk) = shop();
    let food = unpaid(&mut w, shk, K::FOOD_RATION, Buc::Uncursed, 0);
    w.arena.items[food].obj.oeaten = 400;
    w.player_nutrition = 400;
    let eat = ActionAst::Eat(index(&w, food));
    let said = act(&mut w, eat);
    assert!(paid_for(&said).is_empty(), "{said:?}");
}

// GR15-10. C: spell.c study_book, learn: check_unpaid only when a spell is learned
#[test]
fn a_spellbook_is_charged_once_and_a_blank_one_not_at_all() {
    let read = |kind| {
        let (mut w, shk) = shop();
        let book = unpaid(&mut w, shk, kind, Buc::Blessed, 0);
        let read = ActionAst::Read(index(&w, book));
        let said = act(&mut w, read);
        let fees = said.iter().filter(|l| l.contains("You owe")).count();
        (anger(&w, shk).3, fees)
    };
    assert_eq!(read(K::SPE_BLANK_PAPER), (0, 0));
    let (debit, fees) = read(K::SPE_FORCE_BOLT);
    assert_eq!(fees, 1, "{debit}");
    // shk.c cost_per_charge: a spellbook's price less a fifth
    assert!([80, 107, 120, 160].contains(&debit), "{debit}");
}

// GR15-14. C: do.c dropz
#[test]
fn an_engulfer_robs_the_shop_only_of_what_is_unpaid() {
    for (owed, price) in [(false, 0), (true, 10)] {
        let (mut w, shk) = shop();
        let fog = w.spawn_monster_by_name("fog cloud", at(11, 6)).unwrap();
        w.arena.actors[fog].coord = w.hero_coord();
        w.arena.actors[fog].speed = 0;
        (w.plight.ustuck, w.plight.uswallow, w.plight.uswldtim) = (Some(fog), true, 20);
        let axe = carry_spe(&mut w, K::AXE, Buc::Uncursed, 0);
        if owed {
            on_bill(&mut w, shk, axe, price);
        }
        let drop = ActionAst::Drop(index(&w, axe));
        let said = act(&mut w, drop);
        assert_eq!(w.arena.items[axe].location, ItemLocation::CarriedBy(fog));
        assert!(w.arena.actors[shk].is_peaceful, "{said:?}");
        assert_eq!(anger(&w, shk), (false, false, 0, price), "{said:?}");
        assert!(entries(&w, shk).is_empty());
    }
}

// GR15-15. C: dothrow.c thitmonst, dogmove.c dog_eat
#[test]
fn food_thrown_to_a_pet_is_owed_when_it_is_eaten() {
    let (mut w, shk) = shop();
    let dog = w.spawn_monster_by_name("little dog", at(11, 5)).unwrap();
    let m = &mut w.arena.actors[dog];
    (m.is_tame, m.tameness, m.is_peaceful, m.speed) = (true, 10, true, 0);
    m.mon.edog = Some(Default::default());
    let treat = unpaid(&mut w, shk, K::TRIPE_RATION, Buc::Uncursed, 0);
    let said = throw_east(&mut w, treat);
    assert_eq!(w.level.billobjs, [treat], "{said:?}");
    let price = "That tripe ration will cost you 10 zorkmids.".to_string();
    assert!(said.contains(&price), "{said:?}");
    assert_eq!(entries(&w, shk), [(1, true)]);
}

// GR15-16. C: dothrow.c gem_accept
#[test]
fn a_shops_gem_is_owed_when_the_unicorn_keeps_it() {
    for kept in [true, false] {
        let (mut w, shk) = shop();
        w.level.no_teleport = true;
        let uni = w.spawn_monster_by_name("gray unicorn", at(11, 5)).unwrap();
        (w.arena.actors[uni].speed, w.arena.actors[uni].is_peaceful) = (0, false);
        let kind = if kept {
            K::RUBY
        } else {
            K::WORTHLESS_RED_GLASS
        };
        let gem = unpaid(&mut w, shk, kind, Buc::Uncursed, 0);
        if !kept {
            w.makeknown(kind); // known glass is refused, "not interested in your junk"
            w.arena.items[gem].obj.dknown = true;
        }
        let said = throw_east(&mut w, gem);
        assert_eq!(anger(&w, shk).3 > 0, kept, "{said:?}");
        assert!(!w.is_unpaid(gem), "{said:?}");
    }
}

// GR15-17. C: zap.c drain_item
#[test]
fn draining_is_billed_for_a_charge_that_goes_and_by_the_hero_only() {
    for (spe, by_you, billed) in [(3, true, true), (0, true, false), (3, false, false)] {
        let (mut w, shk) = shop();
        let sword = unpaid(&mut w, shk, K::LONG_SWORD, Buc::Uncursed, spe);
        w.attach_open_tape(Vec::new());
        let mut ev = Vec::new();
        while !w.drain_item(Some(sword), by_you, &mut ev) && spe > 0 {}
        let said = lines(&ev);
        assert_eq!(entries(&w, shk), [(1, billed)], "{said:?}");
        assert_eq!(paid_for(&said).len(), usize::from(billed), "{said:?}");
    }
}

// GR15-18. C: zap.c bhitm, its end
#[test]
fn a_wand_in_an_engulfing_keeper_follows_c_s_condition() {
    for (outside, kind, following) in [
        (false, K::WAN_STRIKING, false),
        (true, K::WAN_STRIKING, true),
        (true, K::WAN_OPENING, false),
    ] {
        let (mut w, shk) = shop();
        w.arena.actors[shk].coord = w.hero_coord();
        (w.plight.ustuck, w.plight.uswallow, w.plight.uswldtim) = (Some(shk), true, 20);
        if outside {
            w.hero_rooms.ushops = [0; 5];
        }
        let wand = carry_spe(&mut w, kind, Buc::Uncursed, 4);
        let zap = ActionAst::ZapSelectedWand {
            item_index: index(&w, wand) as u32,
            expected_item: Some(wand),
            dir: Direction::East,
            energy: 6,
        };
        let said = act(&mut w, zap);
        assert_eq!(anger(&w, shk).0, following, "{kind:?} {outside} {said:?}");
    }
}

// GR15-19. C: shk.c hot_pursuit, clear_no_charge((struct monst *) 0, fobj)
#[test]
fn a_pursuit_clears_no_charge_of_every_shops_goods() {
    let (mut w, shk) = shop();
    let far = new_object(
        &mut w,
        K::AXE,
        ItemLocation::Floor(at(40, 10)),
        Buc::Uncursed,
        0,
    );
    w.arena.items[far].obj.no_charge = true;
    w.hot_pursuit(shk, &mut Vec::new());
    assert!(!w.arena.items[far].obj.no_charge);
}

// GR15-20. C: do.c obj_no_longer_held
#[test]
fn a_dropped_crysknife_is_billed_aloud() {
    let (mut w, shk) = shop();
    let knife = unpaid(&mut w, shk, K::CRYSKNIFE, Buc::Uncursed, 0);
    let mut ev: Vec<GameEvent> = Vec::new();
    w.obj_no_longer_held(knife, &mut ev);
    assert_eq!(w.otyp(knife), Some(K::WORM_TOOTH));
    let said = lines(&ev);
    assert!(paid_for(&said).len() == 1, "{said:?}");
    assert_eq!(entries(&w, shk), [(1, true)]);
}

// GR15-29. C: dig.c rot_corpse, shk.c obfree
#[test]
fn an_unpaid_corpse_that_rots_away_stays_on_the_bill() {
    let (mut w, shk) = shop();
    let c = carry_spe(&mut w, K::CORPSE, Buc::Uncursed, 0);
    w.arena.items[c].corpse_species = Some(nethacked_arena::CorpseSpecies::Vanilla(
        M::JACKAL.c_name().into(),
    ));
    on_bill(&mut w, shk, c, 10);
    let owed = w.addupbill(shk);
    let timer = nethacked_sim::ObjectTimerTarget::Active(c);
    w.start_object_timer(timer, nethacked_sim::ObjectTimerKind::RotCorpse, 0)
        .unwrap();
    w.step_player_action(ActionAst::Wait);
    assert_eq!(entries(&w, shk), [(1, true)]);
    assert_eq!(w.level.billobjs, [c]);
    assert_eq!(w.addupbill(shk), owed);
}

// GR15-34. C: shk.c pick_pick
#[test]
fn two_picks_out_of_a_sack_in_one_move_are_noticed_once() {
    let (mut w, _) = shop();
    let picks = [0, 0].map(|_| carry_spe(&mut w, K::PICK_AXE, Buc::Uncursed, 0));
    let mut ev = Vec::new();
    picks.iter().for_each(|p| w.pick_pick(*p, &mut ev));
    assert_eq!(lines(&ev).len(), 1);
    w.scheduler.turn += 1;
    w.pick_pick(picks[0], &mut ev);
    assert_eq!(lines(&ev).len(), 2);
}

#[test]
fn the_shop_is_the_shop_of_the_keeper() {
    let (w, shk) = shop();
    assert_eq!(w.hero_rooms.ushops[0], ROOMOFFSET);
    assert_eq!(anger(&w, shk), CALM);
}

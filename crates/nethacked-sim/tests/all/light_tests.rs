//! M7b L1: the camera's flash and the lights that one act kindles or puts
//! out (C apply.c, light.c, uhitm.c `flash_hits_mon`). The traces `lt-*`
//! hold the branches that draw.

#[allow(dead_code)]
#[path = "support/one_hero.rs"]
mod one_hero;
#[path = "support/stacks.rs"]
mod stacks;

use nethacked_arena::{ActorId, ItemId};
use nethacked_core::Reply;
use nethacked_data::ItemKindId as K;
use nethacked_sim::{ActionAst, SimulationWorld};
use nethacked_types::{Coord, Locale};
use stacks::{act, carry, hero, index, HERE};

/// A hostile monster that does not act, `n` squares east of the hero.
fn east(w: &mut SimulationWorld, name: &str, n: usize) -> ActorId {
    let at = Coord::new_unchecked(HERE.x + n, HERE.y);
    let id = w.spawn_monster_by_name(name, at).unwrap();
    let a = &mut w.arena.actors[id];
    (a.hp, a.max_hp, a.speed, a.movement, a.is_peaceful) = (500, 500, 0, 0, false);
    id
}

fn flash(w: &mut SimulationWorld, camera: ItemId, key: &str) -> Vec<String> {
    let slot = index(w, camera);
    assert!(act(w, ActionAst::Apply(slot)).is_empty());
    act(w, ActionAst::Answer(Reply::Text(key.into())))
}

// C: apply.c use_camera, do_blinding_ray; uhitm.c flash_hits_mon
#[test]
fn the_flash_blinds_the_first_monster_in_its_way() {
    let mut w = hero();
    let camera = carry(&mut w, K::EXPENSIVE_CAMERA, 1);
    w.arena.items[camera].enchantment = 2;
    let near = east(&mut w, "hill orc", 3);
    let far = east(&mut w, "hill orc", 5);
    flash(&mut w, camera, "l");
    assert!(!w.arena.actors[near].mon.mcansee, "the near one is blind");
    assert!(w.arena.actors[far].mon.mcansee, "the flash stopped before");
    assert_eq!(w.arena.items[camera].enchantment, 1);
    flash(&mut w, camera, "h");
    w.set_locale(Locale::Uk);
    let said = flash(&mut w, camera, "l");
    assert_eq!(said, ["Нічого не відбувається."], "no charge is left");
}

// C: apply.c light_cocktail
#[test]
fn one_potion_of_a_stack_is_lit() {
    let mut w = hero();
    let oil = carry(&mut w, K::POT_OIL, 3);
    w.arena.items[oil].obj.age = 400;
    let slot = index(&w, oil);
    act(&mut w, ActionAst::Apply(slot));
    let mut stacks: Vec<(u32, bool)> = (w.invent().into_iter())
        .map(|id| (w.arena.items[id].quantity, w.arena.items[id].obj.lamplit))
        .collect();
    stacks.sort_unstable();
    assert_eq!(stacks, [(1, true), (2, false)]);
}

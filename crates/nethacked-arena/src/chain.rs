//! The objects of a place in C's order, and what they weigh.

use nethacked_types::Buc;

use crate::{is_boulder, ActorId, ItemId, ItemLocation, ItemStorage};

/// The objects at one place, newest first; equal numbers (old or hand-made
/// records) keep the later slot first.
pub fn chain(items: &ItemStorage, place: &ItemLocation) -> Vec<ItemId> {
    let mut ids: Vec<ItemId> = items
        .iter()
        .filter_map(|(id, item)| (item.location == *place).then_some(id))
        .collect();
    ids.reverse();
    ids.sort_by_key(|id| std::cmp::Reverse(items[*id].link));
    ids
}

/// Give `id`, which has just come to its location, the next chain number.
/// On the floor C's `place_object` (mkobj.c) puts what is not a boulder
/// under the boulders on top of the pile: those get numbers after it.
// C: mkobj.c place_object
pub fn relink(items: &mut ItemStorage, next_link: &mut u64, id: ItemId) {
    *next_link += 1;
    let Some(item) = items.get_mut(id) else {
        return;
    };
    item.link = *next_link;
    let ItemLocation::Floor(at) = item.location else {
        return;
    };
    if is_boulder(item) {
        return;
    }
    let mut pile = chain(items, &ItemLocation::Floor(at));
    pile.retain(|other| *other != id);
    let boulders = pile.into_iter().take_while(|o| is_boulder(&items[*o]));
    // lowest boulder first, so that their order stays
    for boulder in boulders.collect::<Vec<_>>().into_iter().rev() {
        *next_link += 1;
        items[boulder].link = *next_link;
    }
}

/// The same recursive weight law for an owned ItemStorage without an arena.
pub fn calculate_total_weight(items: &ItemStorage, id: ItemId) -> u32 {
    let Some(item) = items.get(id) else {
        return 0;
    };

    if !item.is_container {
        return item.weight;
    }

    let inner_weight: u32 = items
        .iter()
        .filter_map(|(child, record)| {
            (record.location == ItemLocation::InContainer(id)).then_some(child)
        })
        .fold(0u32, |weight, child| {
            weight.saturating_add(calculate_total_weight(items, child))
        });

    let effective_inner = if item.is_bag_of_holding {
        // NetHack 5.0 rounding up: (cwt + 1) / 2 for uncursed default
        match item.buc {
            Buc::Blessed => inner_weight.div_ceil(4),
            Buc::Uncursed => inner_weight.div_ceil(2),
            Buc::Cursed => inner_weight.saturating_mul(2),
        }
    } else {
        inner_weight
    };

    item.weight.saturating_add(effective_inner)
}

/// C `inv_rank(o)` (invent.c:739): the letter's code with bit 040 flipped, so
/// that `$` comes first and lowercase before uppercase.
pub fn inv_rank(invlet: char) -> u8 {
    (invlet as u32 as u8) ^ 0o40
}

/// Sort `ids` into C's inventory order (`reorder_invent`, invent.c:742): a
/// stable sort by [`inv_rank`]. Every object C carries has a letter; a record
/// a test or a tool puts in a pack by hand has none (`'\0'`) and goes last, so
/// that it stays behind the kit, as in the order given.
/// Equal letters (the overflow `#`) go newest first: `addinv_core0` puts a
/// new object at the head and `reorder_invent` keeps equal letters in order.
pub fn sort_invent(items: &ItemStorage, ids: &mut [ItemId]) {
    ids.sort_by_key(|id| {
        let item = items.get(*id);
        let invlet = item.map_or('\0', |item| item.obj.invlet);
        let link = item.map_or(0, |item| item.link);
        let newest = if invlet == '\0' { 0 } else { u64::MAX - link };
        (invlet == '\0', inv_rank(invlet), newest)
    });
}

/// Sum every directly carried root using the recursive item weight law.
pub fn carried_weight(items: &ItemStorage, actor: ActorId) -> u32 {
    items
        .iter()
        .filter_map(|(id, item)| (item.location == ItemLocation::CarriedBy(actor)).then_some(id))
        .fold(0u32, |sum, id| {
            sum.saturating_add(calculate_total_weight(items, id))
        })
}

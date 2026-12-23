//! The state of an object in a scene: the engine's `SeenState` in the contract's words.

use nethacked_dungeon::{SeenLock, SeenShop, SeenState, SeenWear};
use nethacked_scene::{Buc, ItemState, Lock, Shop, Wear, WearKind};

pub(crate) fn state_of(s: &SeenState) -> ItemState {
    let wear = |&(how, level): &(SeenWear, u8)| Wear {
        how: match how {
            SeenWear::Rusty => WearKind::Rusty,
            SeenWear::Burnt => WearKind::Burnt,
            SeenWear::Cracked => WearKind::Cracked,
            SeenWear::Corroded => WearKind::Corroded,
            SeenWear::Rotted => WearKind::Rotted,
        },
        level,
    };
    ItemState {
        lit: s.lit,
        used: s.partly_used,
        candles: s.candles,
        wear: s.wear.iter().map(wear).collect(),
        proof: s.proof,
        greased: s.greased,
        poisoned: s.poisoned,
        diluted: s.diluted,
        eaten: s.eaten,
        buc: s.buc.map(|b| match b {
            nethacked_types::Buc::Blessed => Buc::Blessed,
            nethacked_types::Buc::Uncursed => Buc::Uncursed,
            nethacked_types::Buc::Cursed => Buc::Cursed,
        }),
        lock: s.lock.map(|l| match l {
            SeenLock::Locked => Lock::Locked,
            SeenLock::Unlocked => Lock::Unlocked,
            SeenLock::Broken => Lock::Broken,
        }),
        // not modelled: the lid of the box she looks into, which C keeps as
        // `gc.current_container` (M8)
        open: false,
        trapped: s.trapped,
        empty: s.empty,
        count: (s.count > 1).then_some(s.count),
        shop: s.shop.map(|p| match p {
            SeenShop::ForSale => Shop::ForSale,
            SeenShop::Unpaid => Shop::Unpaid,
            SeenShop::NoCharge => Shop::NoCharge,
        }),
    }
}

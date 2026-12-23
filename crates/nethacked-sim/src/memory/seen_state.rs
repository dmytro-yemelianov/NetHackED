//! The state of an object as the hero sees it (`SeenState`), by the rules of `doname`.

use nethacked_arena::ItemId;
use nethacked_dungeon::{SeenLock, SeenShop, SeenState, SeenWear};
use nethacked_i18n::objnam::{erosion_matters, is_empty, shown_buc, ObjKind, ObjView};
use nethacked_types::ItemClass;

use crate::SimulationWorld;

impl SimulationWorld {
    /// What `doname` would tell of `id` with the knowledge the hero has of it now. Nothing of
    /// an object she has not seen up close but that it burns; nothing while she hallucinates.
    // C: objnam.c doname_base
    pub(super) fn seen_state(&self, id: ItemId) -> SeenState {
        if self.hallucination() {
            return SeenState::default();
        }
        let item = &self.arena.items[id];
        let o = ObjView {
            contents: self.arena.items_in_container(id).len() as u32,
            ..self.record_view(item)
        };
        if !o.is_dknown() {
            return SeenState {
                lit: o.lit,
                ..SeenState::default()
            };
        }
        let kind = o.typ.kind;
        let boxed = kind == ObjKind::Box;
        SeenState {
            lit: o.lit,
            partly_used: kind == ObjKind::Candle && o.partly_used,
            candles: match kind {
                ObjKind::Candelabrum => o.spe.clamp(0, 7) as u8,
                _ => 0,
            },
            wear: wear(&o),
            proof: erosion_matters(&o)
                && o.rknown
                && o.erodeproof
                && (o.damageable.any() || kind == ObjKind::Crysknife),
            greased: o.greased,
            poisoned: o.poisoned,
            diluted: o.typ.class == ItemClass::Potion && o.diluted,
            eaten: o.typ.class == ItemClass::Food && o.eaten,
            buc: shown_buc(&o),
            lock: match () {
                _ if !boxed || !o.lknown => None,
                _ if o.broken => Some(SeenLock::Broken),
                _ if o.locked => Some(SeenLock::Locked),
                _ => Some(SeenLock::Unlocked),
            },
            trapped: boxed && o.tknown && o.trapped,
            empty: is_empty(&o),
            count: if o.quan > 1 { o.quan } else { 0 },
            shop: self.seen_shop(id),
        }
    }

    /// "(unpaid, ..)", "(for sale, ..)" or "(no charge)".
    // C: objnam.c doname_base, doname_with_price
    fn seen_shop(&self, id: ItemId) -> Option<SeenShop> {
        if self.arena.items[id].obj.unpaid {
            return Some(SeenShop::Unpaid);
        }
        let mut nochrg = 0;
        let price = self.get_cost_of_shop_item(id, &mut nochrg);
        match nochrg {
            0 if price > 0 => Some(SeenShop::ForSale),
            1 if price == 0 => Some(SeenShop::NoCharge),
            _ => None,
        }
    }
}

/// The words before "rustproof", each with how far it went.
// C: objnam.c add_erosion_words
fn wear(o: &ObjView) -> Vec<(SeenWear, u8)> {
    let d = o.damageable;
    if !erosion_matters(o) || !d.any() || o.typ.kind == ObjKind::Crysknife {
        return Vec::new();
    }
    let first = match () {
        _ if d.rustprone => SeenWear::Rusty,
        _ if d.crackable => SeenWear::Cracked,
        _ => SeenWear::Burnt,
    };
    let second = if d.corrodeable {
        SeenWear::Corroded
    } else {
        SeenWear::Rotted
    };
    let words = [(first, o.oeroded), (second, o.oeroded2)];
    let worn = words.into_iter().filter(|(_, level)| *level > 0);
    worn.map(|(how, level)| (how, level.min(3))).collect()
}

//! What a mimic plays, for the zaps that mind it.

use nethacked_arena::{MApType, MonState};
use nethacked_data::symbols::cmap::*;
use nethacked_data::ItemKindId as K;

fn plays(m: &MonState, kinds: &[K]) -> bool {
    let of = |k: &K| m.mappearance == u32::from(k.obj_index().c_otyp());
    m.m_ap_type == MApType::Object && kinds.iter().any(of)
}

/// `bhitm`'s `box_or_door`: mimic appearances that have locks.
// C: part of zap.c bhitm; rm.h is_cmap_door
pub(super) fn is_box_or_door(m: &MonState) -> bool {
    let sym = m.mappearance as usize;
    let door = (S_vodoor..=S_hcdoor).contains(&sym);
    plays(m, &[K::CHEST, K::LARGE_BOX]) || (m.m_ap_type == MApType::Furniture && door)
}

/// C `stone_furniture_type` or `stone_object_type`, by what the mimic plays.
// C: mkobj.c stone_furniture_type, stone_object_type
#[allow(non_upper_case_globals)] // C names the symbols so
pub(super) fn is_stone_shape(m: &MonState) -> bool {
    let furniture = matches!(
        m.mappearance as usize,
        S_upstair | S_dnstair | S_brupstair | S_brdnstair | S_altar | S_throne | S_sink | S_vwall
            ..=S_trwall
    );
    plays(m, &[K::BOULDER, K::STATUE, K::FIGURINE])
        || (m.m_ap_type == MApType::Furniture && furniture)
}

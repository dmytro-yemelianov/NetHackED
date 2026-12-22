//! What a region covers and whom it holds (region.c).

use nethacked_dungeon::region::{NhRect, NhRegion, REG_HERO_INSIDE, REG_NOT_HEROS};
use nethacked_types::{Coord, COLNO, ROWNO};

/// C `NO_CALLBACK`.
pub(super) const NO_CALLBACK: i16 = -1;

// C: region.c inside_rect
fn inside_rect(r: &NhRect, c: Coord) -> bool {
    let (x, y) = (c.x as i16, c.y as i16);
    x >= r.lx && x <= r.hx && y >= r.ly && y <= r.hy
}

/// Whether the square is in the region.
// C: region.c inside_region
pub(super) fn inside_region(reg: &NhRegion, c: Coord) -> bool {
    inside_rect(&reg.bounding_box, c) && reg.rects.iter().any(|r| inside_rect(r, c))
}

/// A region of the rectangles, not on the level yet.
// C: region.c create_region
pub(super) fn create_region(rects: &[NhRect]) -> NhRegion {
    let empty = NhRect {
        lx: COLNO as i16,
        ly: ROWNO as i16,
        hx: 0,
        hy: 0,
    };
    let mut reg = NhRegion {
        bounding_box: rects.first().copied().unwrap_or(empty),
        rects: Vec::new(),
        attach_2_u: false,
        attach_2_m: 0,
        enter_msg: None,
        leave_msg: None,
        ttl: -1,
        expire_f: NO_CALLBACK,
        can_enter_f: NO_CALLBACK,
        enter_f: NO_CALLBACK,
        can_leave_f: NO_CALLBACK,
        leave_f: NO_CALLBACK,
        inside_f: NO_CALLBACK,
        player_flags: REG_NOT_HEROS, // clear_heros_fault
        monsters: Vec::new(),
        visible: false,
        glyph: 0,
        arg: 0,
    };
    rects.iter().for_each(|r| add_rect_to_reg(&mut reg, *r));
    reg
}

// C: region.c add_rect_to_reg
pub(super) fn add_rect_to_reg(reg: &mut NhRegion, rect: NhRect) {
    reg.rects.push(rect);
    let b = &mut reg.bounding_box;
    (b.lx, b.ly) = (b.lx.min(rect.lx), b.ly.min(rect.ly));
    (b.hx, b.hy) = (b.hx.max(rect.hx), b.hy.max(rect.hy));
}

/// Adds a monster, once: a long worm may have several squares inside (C's
/// impossible() names any other that is in twice).
// C: region.c add_mon_to_reg
// C: do_name.c m_monnam
pub(super) fn add_mon_to_reg(reg: &mut NhRegion, m_id: u32) {
    if !mon_in_region(reg, m_id) {
        reg.monsters.push(m_id);
    }
}

// C: region.c remove_mon_from_reg
pub(super) fn remove_mon_from_reg(reg: &mut NhRegion, m_id: u32) {
    if let Some(i) = reg.monsters.iter().position(|m| *m == m_id) {
        reg.monsters.swap_remove(i);
    }
}

// C: region.c mon_in_region
pub(super) fn mon_in_region(reg: &NhRegion, m_id: u32) -> bool {
    reg.monsters.contains(&m_id)
}

/// The squares of the region that are on the map, column by column.
pub(crate) fn squares(reg: &NhRegion) -> impl Iterator<Item = Coord> + '_ {
    let b = reg.bounding_box;
    let (lx, ly) = (b.lx.max(1) as usize, b.ly.max(0) as usize);
    let columns = (lx..COLNO).take_while(move |x| *x as i16 <= b.hx);
    let on_map = columns.flat_map(move |x| {
        let rows = (ly..ROWNO).take_while(move |y| *y as i16 <= b.hy);
        rows.map(move |y| Coord::new_unchecked(x, y))
    });
    on_map.filter(|c| inside_region(reg, *c))
}

// C: region.h hero_inside
pub(super) fn hero_inside(reg: &NhRegion) -> bool {
    reg.player_flags & REG_HERO_INSIDE != 0
}

// C: region.h set_hero_inside, clear_hero_inside
pub(super) fn set_hero_inside(reg: &mut NhRegion, inside: bool) {
    match inside {
        true => reg.player_flags |= REG_HERO_INSIDE,
        false => reg.player_flags &= !REG_HERO_INSIDE,
    }
}

// C: region.h heros_fault
pub(super) fn heros_fault(reg: &NhRegion) -> bool {
    reg.player_flags & REG_NOT_HEROS == 0
}

//! `level room` lines: the rooms of a level (C `svr.rooms[]`), as the
//! engine's `Room`: the rectangle, the light and the kind (normal, shop,
//! temple).

use nethacked_dungeon::room::{Rect, Room, RoomType};
use nethacked_types::{Alignment, Coord, Tile};

use super::loader::{int, mon_by_id, Loader};
use super::state::{Fields, StateLine};
use crate::world::SimulationWorld;

/// C `SHOPBASE` and `TEMPLE` (include/mkroom.h:62-66): the engine's coarse [`RoomType`] is
/// a shop from `SHOPBASE` up; `Room::rtype` holds C's number.
const SHOPBASE: i64 = 14;
const TEMPLE: i64 = 10;

/// The alignment of the altar in `r`, neutral when there is none.
fn altar_in(w: &SimulationWorld, r: Rect) -> Alignment {
    let tiles = (r.x1..=r.x2).flat_map(|x| (r.y1..=r.y2).map(move |y| (x, y)));
    let altar = tiles.map(|(x, y)| w.level.get_tile(Coord::new_unchecked(x, y)).clone());
    altar
        .into_iter()
        .find_map(|t| match t {
            Tile::Altar { align, .. } => Some(align),
            _ => None,
        })
        .unwrap_or(Alignment::Neutral)
}

impl Loader {
    /// A `level room <i> rtype= lx= hx= ly= hy= rlit= irregular= doorct= nsubrooms=` line.
    pub(super) fn level_room(&mut self, line: &StateLine) {
        let f = &line.fields;
        // C's room is the floor, the engine's has its walls too
        let rect = Rect {
            x1: int(f, "lx") as usize - 1,
            y1: int(f, "ly") as usize - 1,
            x2: int(f, "hx") as usize + 1,
            y2: int(f, "hy") as usize + 1,
        };
        let rtype = int(f, "rtype");
        let kind = match rtype {
            TEMPLE => RoomType::Temple {
                alignment: altar_in(&self.world, rect),
            },
            t if t >= SHOPBASE => RoomType::Shop,
            _ => RoomType::Normal,
        };
        let mut room = Room::new(rect, kind).with_dark(int(f, "rlit") == 0);
        // C: mkroom.h struct mkroom: every rtype is held as C's number
        room.rtype = rtype as i8;
        room.orig_rtype = f.get("orig_rtype").map_or(rtype, |_| int(f, "orig_rtype")) as i8;
        room.irregular = int(f, "irregular") != 0;
        room.doorct = int(f, "doorct") as i8;
        room.nsubrooms = int(f, "nsubrooms") as i8;
        room.fdoor = int(f, "fdoor") as i32;
        self.residents.push(int(f, "resident") as u32);
        self.world.level.rooms.push(room);
    }

    /// The `resident` of each room, once the monsters of the block are made.
    pub(super) fn set_residents(&mut self) {
        let ids: Vec<_> = (self.residents.iter())
            .map(|m| (*m != 0).then(|| mon_by_id(&self.world, *m)).flatten())
            .collect();
        for (room, id) in self.world.level.rooms.iter_mut().zip(ids) {
            room.resident = id;
        }
    }
}

impl Loader {
    /// Whether the difference of `part` of the level is one of what the lines tell: those of an
    /// older trace leave out the doors, the `dest` areas and three fields of a room.
    pub(super) fn tells(&self, part: &str, got: &SimulationWorld) -> bool {
        let told = |w: &SimulationWorld| -> Vec<String> {
            let lines = room_lines(w).into_iter();
            let old = lines.map(|l| l.split(" fdoor=").next().unwrap_or_default().to_string());
            old.collect()
        };
        match part {
            _ if !self.half_told => true,
            "rooms" => told(got) != told(&self.world),
            _ => !matches!(part, "doors" | "dest"),
        }
    }
}

/// The `level room` lines of the world's rooms.
pub(super) fn room_lines(w: &SimulationWorld) -> Vec<String> {
    let mut out = Vec::new();
    for (i, r) in w.level.rooms.iter().enumerate() {
        let resident = r
            .resident
            .and_then(|id| w.arena.actors.get(id))
            .map_or(0, |a| i64::from(a.mon.m_id));
        let mut f = Fields::new();
        for (k, v) in [
            ("rtype", i64::from(r.rtype)),
            ("lx", r.rect.x1 as i64 + 1),
            ("hx", r.rect.x2 as i64 - 1),
            ("ly", r.rect.y1 as i64 + 1),
            ("hy", r.rect.y2 as i64 - 1),
            ("rlit", i64::from(!r.is_dark)),
            ("irregular", i64::from(r.irregular)),
            ("doorct", i64::from(r.doorct)),
            ("nsubrooms", i64::from(r.nsubrooms)),
            ("fdoor", i64::from(r.fdoor)),
            ("orig_rtype", i64::from(r.orig_rtype)),
            ("resident", resident),
        ] {
            f.insert(k.into(), v.into());
        }
        out.push(super::block::line_text(
            "level",
            &["room".into(), i.to_string()],
            &f,
        ));
    }
    out
}

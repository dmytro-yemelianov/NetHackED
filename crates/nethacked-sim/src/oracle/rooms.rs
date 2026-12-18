//! `level room` lines: the rooms of a level (C `svr.rooms[]`), as the
//! engine's `Room`: the rectangle, the light and the kind (normal, shop,
//! temple).

use nethacked_dungeon::room::{Rect, Room, RoomType};
use nethacked_types::{Alignment, Coord, Tile};

use super::loader::{int, Loader};
use super::state::{Fields, StateLine};
use crate::world::SimulationWorld;

/// C `SHOPBASE` and `TEMPLE` (include/mkroom.h:62-66). `SHOPBASE` is the
/// general store itself (mkroom.c:203 `SHOPBASE + i`, `shtypes[0]`), the
/// engine's one kind of shop.
const SHOPBASE: i64 = 14;
const TEMPLE: i64 = 10;

/// The alignment of the altar in `r`, neutral when there is none.
fn altar_in(w: &SimulationWorld, r: Rect) -> Alignment {
    let tiles = (r.x1..=r.x2).flat_map(|x| (r.y1..=r.y2).map(move |y| (x, y)));
    let altar = tiles.map(|(x, y)| w.level.get_tile(Coord::new_unchecked(x, y)).clone());
    altar
        .into_iter()
        .find_map(|t| match t {
            Tile::Altar { align } | Tile::HighAltar { align } => Some(align),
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
            0 => RoomType::Normal,
            TEMPLE => RoomType::Temple {
                alignment: altar_in(&self.world, rect),
            },
            t if t >= SHOPBASE => RoomType::Shop,
            _ => {
                self.skip(
                    "level",
                    "room.rtype (the engine has normal, shop and temple)",
                );
                RoomType::Normal
            }
        };
        let room = Room::new(rect, kind).with_dark(int(f, "rlit") == 0);
        self.world.level.rooms.push(room);
        for k in ["irregular", "doorct", "nsubrooms"] {
            self.skip("level", &format!("room.{k}"));
        }
    }
}

/// The `level room` lines of the world's rooms.
pub(super) fn room_lines(w: &SimulationWorld) -> Vec<String> {
    let mut out = Vec::new();
    for (i, r) in w.level.rooms.iter().enumerate() {
        let rtype = match r.room_type {
            RoomType::Normal => 0,
            RoomType::Temple { .. } => TEMPLE,
            RoomType::Shop => SHOPBASE,
        };
        let mut f = Fields::new();
        for (k, v) in [
            ("rtype", rtype),
            ("lx", r.rect.x1 as i64 + 1),
            ("hx", r.rect.x2 as i64 - 1),
            ("ly", r.rect.y1 as i64 + 1),
            ("hy", r.rect.y2 as i64 - 1),
            ("rlit", i64::from(!r.is_dark)),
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

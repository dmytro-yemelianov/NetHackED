//! Compact canonical wire codec for [`DungeonLevel`] inside bounded kernel
//! payloads.
//!
//! The owner transports read the full level as a `GeographyFacts`
//! observation whose JSON is bounded by the 16 KiB kernel payload limit.
//! The natural JSON encoding of the 80x21 tile grid alone reaches 17 KiB on
//! some fresh levels, so over-bound worlds refused every geography-reading
//! action. This codec keeps the exact same facts but encodes the tile grid
//! as two bytes per cell (the tile's code, then its flags) inside a hex
//! string, with a small side table for `BranchStairs` levels. Rooms,
//! stairs, engravings, traps and flags keep their natural (already compact
//! and deterministic) encodings; the traps keep their order.
//!
//! The encoding is lossless and canonical: deserializing and re-serializing
//! reproduces the exact same bytes, which the owner `decode` path requires.

use crate::compact_tile::{branch_from, decode_tile, encode_tile, BRANCH_STAIRS};
use crate::level::DungeonLevel;
use crate::room::Room;
use nethacked_core::engraving::Engraving;
use nethacked_types::{Coord, Tile, Traps};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serializer};

/// serde `with` module for `DungeonLevel` fields:
/// `#[serde(with = "nethacked_dungeon::compact_level")]`.
pub mod compact_level {
    use super::*;
    use serde::de::Error as _;
    use serde::ser::Error as _;

    /// Owned wire form; field order is fixed so re-encoding is canonical.
    #[derive(Deserialize)]
    struct Wire {
        v: u8,
        w: u16,
        h: u16,
        tiles: String,
        branch_levels: String,
        rooms: Vec<Room>,
        stairs_up: Coord,
        stairs_down: Coord,
        engravings: Vec<(Coord, Engraving)>,
        traps: Traps,
        is_dark: bool,
        no_teleport: bool,
    }

    pub fn serialize<S>(level: &DungeonLevel, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let width = level.tiles.len();
        let height = level.tiles.first().map_or(0, Vec::len);
        for col in &level.tiles {
            if col.len() != height {
                return Err(S::Error::custom("ragged tile grid"));
            }
        }
        if width
            .checked_mul(height)
            .is_none_or(|cells| cells > u16::MAX as usize)
        {
            return Err(S::Error::custom("tile grid too large"));
        }
        let mut tiles = Vec::with_capacity(width * height * 2);
        let mut branch_levels: Vec<(u16, u16, u8)> = Vec::new();
        for (x, col) in level.tiles.iter().enumerate() {
            for (y, tile) in col.iter().enumerate() {
                tiles.extend(encode_tile(tile));
                if let Tile::BranchStairs { level: lvl, up, .. } = tile {
                    let lvl = u16::try_from(*lvl)
                        .map_err(|_| S::Error::custom("branch level too large"))?;
                    branch_levels.push(((x * height + y) as u16, lvl, *up as u8));
                }
            }
        }
        if branch_levels.len() > u16::MAX as usize {
            return Err(S::Error::custom("too many branch stairs"));
        }
        let mut branch_bytes = Vec::with_capacity(2 + branch_levels.len() * 5);
        branch_bytes.extend_from_slice(&(branch_levels.len() as u16).to_le_bytes());
        for (cell, lvl, flags) in &branch_levels {
            branch_bytes.extend_from_slice(&cell.to_le_bytes());
            branch_bytes.extend_from_slice(&lvl.to_le_bytes());
            branch_bytes.push(*flags);
        }
        let mut engravings: Vec<(&Coord, &Engraving)> = level.engravings.iter().collect();
        engravings.sort_by_key(|(c, _)| **c);
        let mut map = serializer.serialize_map(Some(11))?;
        map.serialize_entry("v", &2u8)?;
        map.serialize_entry("w", &(width as u16))?;
        map.serialize_entry("h", &(height as u16))?;
        map.serialize_entry("tiles", &hex_encode(&tiles))?;
        map.serialize_entry("branch_levels", &hex_encode(&branch_bytes))?;
        map.serialize_entry("rooms", &level.rooms)?;
        map.serialize_entry("stairs_up", &level.stairs_up)?;
        map.serialize_entry("stairs_down", &level.stairs_down)?;
        map.serialize_entry("engravings", &engravings)?;
        map.serialize_entry("traps", &level.traps)?;
        map.serialize_entry("is_dark", &level.is_dark)?;
        map.serialize_entry("no_teleport", &level.no_teleport)?;
        map.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<DungeonLevel, D::Error>
    where
        D: Deserializer<'de>,
    {
        let wire = Wire::deserialize(deserializer)?;
        if wire.v != 2 {
            return Err(D::Error::custom("unsupported compact level version"));
        }
        let (w, h) = (wire.w as usize, wire.h as usize);
        let cells = w
            .checked_mul(h)
            .ok_or_else(|| D::Error::custom("tile grid too large"))?;
        let tile_bytes = hex_decode(&wire.tiles).map_err(D::Error::custom)?;
        if tile_bytes.len() != cells * 2 {
            return Err(D::Error::custom("tile payload length mismatch"));
        }
        let branch_bytes = hex_decode(&wire.branch_levels).map_err(D::Error::custom)?;
        let tiles = decode_grid((w, h), &tile_bytes, &branch_bytes).map_err(D::Error::custom)?;
        Ok(DungeonLevel {
            tiles,
            rooms: wire.rooms,
            stairs_up: wire.stairs_up,
            stairs_down: wire.stairs_down,
            engravings: wire.engravings.into_iter().collect(),
            traps: wire.traps,
            is_dark: wire.is_dark,
            no_teleport: wire.no_teleport,
            ..DungeonLevel::default()
        })
    }
}

/// The grid of `w` columns by `h` of the two-byte cells, with the branch
/// stairs' side table.
fn decode_grid(
    (w, h): (usize, usize),
    tile_bytes: &[u8],
    branch_bytes: &[u8],
) -> Result<Vec<Vec<Tile>>, String> {
    if branch_bytes.len() < 2 || (branch_bytes.len() - 2) % 5 != 0 {
        return Err("malformed branch level table".into());
    }
    let branch_count = u16::from_le_bytes([branch_bytes[0], branch_bytes[1]]) as usize;
    if branch_bytes.len() != 2 + branch_count * 5 {
        return Err("branch level table length mismatch".into());
    }
    let mut branch_iter = branch_bytes[2..].chunks_exact(5);
    let mut tiles = Vec::with_capacity(w);
    for x in 0..w {
        let mut col = Vec::with_capacity(h);
        for y in 0..h {
            let cell = x * h + y;
            let byte = [tile_bytes[cell * 2], tile_bytes[cell * 2 + 1]];
            let tile = if byte[0] == BRANCH_STAIRS {
                let entry = branch_iter.next().ok_or("missing branch level")?;
                if u16::from_le_bytes([entry[0], entry[1]]) as usize != cell {
                    return Err("branch level cell mismatch".into());
                }
                Tile::BranchStairs {
                    branch: branch_from(byte[1])?,
                    level: u16::from_le_bytes([entry[2], entry[3]]) as usize,
                    up: entry[4] & 1 != 0,
                }
            } else {
                decode_tile(byte)?
            };
            col.push(tile);
        }
        tiles.push(col);
    }
    if branch_iter.next().is_some() {
        return Err("unconsumed branch levels".into());
    }
    Ok(tiles)
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    fn value(c: u8) -> Result<u8, String> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            _ => Err("invalid hex digit".into()),
        }
    }
    let bytes = s.as_bytes();
    if bytes.len() % 2 != 0 {
        return Err("odd hex length".into());
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        out.push((value(pair[0])? << 4) | value(pair[1])?);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "compact_tests.rs"]
mod tests;

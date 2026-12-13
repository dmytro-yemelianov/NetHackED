//! The fact traits for a shared reference to their implementor.
use super::*;

impl<T: ObjectFacts> ObjectFacts for &T {
    fn carried(&self, actor: ActorId) -> Vec<ItemId> {
        (*self).carried(actor)
    }
    fn object(&self, id: ItemId) -> Option<SelectedObject> {
        (*self).object(id)
    }
}

impl<T: GeographyFacts> GeographyFacts for &T {
    fn tile(&self, coord: Coord) -> Tile {
        (*self).tile(coord)
    }
    fn trajectory(&self, origin: Coord, direction: Direction, energy: u32) -> Vec<Coord> {
        (*self).trajectory(origin, direction, energy)
    }
    fn engraving(&self, coord: Coord) -> Option<Engraving> {
        (*self).engraving(coord)
    }
}

impl<T: WorldClock> WorldClock for &T {
    fn turn(&self) -> u64 {
        (*self).turn()
    }
}

impl<T: HeroFacts> HeroFacts for &T {
    fn role_name(&self) -> &str {
        (*self).role_name()
    }
    fn alignment_record(&self) -> i32 {
        (*self).alignment_record()
    }
}

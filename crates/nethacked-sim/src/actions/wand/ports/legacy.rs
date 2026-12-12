//! The reverse adapter from a fallible object port to the infallible one.
use super::*;

/// Reverse adapter used only by an infallible clock's borrowed timer API.
pub(super) struct LegacyObjects<'a, T>(pub(super) &'a mut T);
fn infallible<T>(value: Result<T, std::convert::Infallible>) -> T {
    match value {
        Ok(value) => value,
        Err(error) => match error {},
    }
}
impl<T: TryObjects<std::convert::Infallible>> ObjectFacts for LegacyObjects<'_, T> {
    fn carried(&self, actor: ActorId) -> Vec<ItemId> {
        infallible(self.0.carried(actor))
    }
    fn object(&self, id: ItemId) -> Option<SelectedObject> {
        infallible(self.0.object(id))
    }
    fn floor_kind(&self, coord: Coord, kind: ItemKindId, ruleset: &Ruleset) -> bool {
        infallible(self.0.floor_kind(coord, kind, ruleset))
    }
    fn has_amulet(&self, actor: ActorId) -> bool {
        infallible(self.0.has_amulet(actor))
    }
}
impl<T: TryObjects<std::convert::Infallible>> Objects for LegacyObjects<'_, T> {
    fn spend_positive_charge(&mut self, id: ItemId, remaining: i8) {
        infallible(self.0.spend_positive_charge(id, remaining))
    }
    fn insert_generated(&mut self, item: ItemRecord) -> ItemId {
        infallible(self.0.insert_generated(item))
    }
    fn timer_target_exists(&self, target: ObjectTimerTarget) -> bool {
        infallible(self.0.timer_target_exists(target))
    }
    fn frozen(&self, id: ItemId) -> bool {
        infallible(self.0.frozen(id))
    }
}

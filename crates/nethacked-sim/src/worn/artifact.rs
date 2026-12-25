//! What an artifact confers in its slot (`set_artifact_intrinsic` of C).

use nethacked_arena::ItemId;
use nethacked_data::artifacts::artifact_worn_props;
use nethacked_data::{Prop, WornMask};

use super::WornParts;

impl WornParts<'_> {
    /// `set_artifact_intrinsic(obj, on, mask)` of C of a worn or wielded
    /// artifact.
    // not modelled: a carried one (`W_ART`), hallucination resistance
    // (make_hallucinated), `warntype.obj` with `see_monsters`, and X-ray
    // sight, and what get_artifact's other rows in her pack still confer (M7b)
    // C: part of `set_artifact_intrinsic` (artifact.c)
    pub(crate) fn wear_artifact_props(&mut self, obj: ItemId, on: bool, mask: WornMask) {
        let art = self.items.get(obj).and_then(|o| o.artifact_id.as_deref());
        for p in art.map_or(&[][..], artifact_worn_props) {
            let wielded_only = matches!(p, Prop::Reflecting | Prop::BlndRes);
            if wielded_only && !mask.intersects(WornMask::W_WEP) {
                continue;
            }
            let word = &mut self.props.get_mut(*p).extrinsic;
            match on {
                true => *word |= mask.bits(),
                false => *word &= !mask.bits(),
            }
        }
    }
}

//! The scroll of charging shows itself by a glow (C `read.c` `recharge`), and
//! others by a `strange_feeling` (`potion.c`) when there is nothing to do.

use nethacked_arena::{ItemId, ItemRecord};
use nethacked_i18n::{objnam, Messages, RechargeGlow};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `is_plural(obj)`.
    // C: obj.h is_plural
    pub(crate) fn is_plural(&self, id: ItemId) -> bool {
        objnam::is_plural(&self.obj_view_unobserved(id), self.whose(id))
    }

    /// `strange_feeling`: `txt`, unless the hero is still a beginner; then
    /// she may call the object `obj`, which the engine has used up.
    // C: potion.c strange_feeling
    pub(crate) fn strange_feeling(
        &mut self,
        obj: &ItemRecord,
        txt: &str,
        events: &mut Vec<GameEvent>,
    ) {
        self.strange_line(txt, events);
        self.trycall_used(obj);
    }

    /// The line of [`Self::strange_feeling`], all there is without an object.
    // C: part of potion.c strange_feeling
    pub(crate) fn strange_line(&mut self, txt: &str, events: &mut Vec<GameEvent>) {
        // C: exper.c more_experienced, which clears flags.beginner
        let wizard = self.role_is(nethacked_data::RoleId::Wizard);
        let beginner = self.progress.urexp < if wizard { 1000 } else { 2000 };
        if beginner {
            let halluc = self.hallucination();
            say(events, Messages::strange_feeling(halluc, self.locale));
        } else {
            say(events, txt);
        }
    }

    /// The line of `p_glow1`, `p_glow2` or `p_glow3`, by `glow`. It tells
    /// neither the type nor the charges of `obj`.
    // C: read.c p_glow1, p_glow2, p_glow3
    pub(crate) fn recharge_glows(
        &mut self,
        obj: ItemId,
        glow: RechargeGlow,
        events: &mut Vec<GameEvent>,
    ) {
        let who = self.yobjnam2_observe(obj, None);
        let plural = self.is_plural(obj);
        let line = Messages::recharge_glows(&who, plural, glow, self.blind(), self.locale);
        say(events, &line);
    }

    /// "Your wand vibrates briefly.", as `stripspe` and a crystal ball say it.
    // C: read.c stripspe, recharge
    pub(crate) fn vibrates_briefly(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let who = self.yobjnam2_observe(obj, None);
        let line = Messages::vibrates_briefly(&who, self.is_plural(obj), self.locale);
        say(events, &line);
    }

    /// `wand_explode`'s line for a wand charged too often.
    // C: read.c wand_explode
    pub(crate) fn overcharged_explodes(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let who = self.yname2_observe(obj);
        say(
            events,
            &Messages::overcharged_wand_explodes(&who, self.locale),
        );
    }
}

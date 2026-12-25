//! The hero uses a tool (C apply.c `doapply`).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::nohands;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::Messages;
use nethacked_types::{Coord, ItemClass};

use crate::events::GameEvent;
use crate::identify::is_container;
use crate::music::is_instrument;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `doapply` of the object `idx` of the pack.
    // C: apply.c doapply
    pub(crate) fn handle_apply(&mut self, idx: usize, events: &mut Vec<GameEvent>) {
        if self.cannot_apply(events) {
            return;
        }
        let Some(&item_id) = self.invent().get(idx) else {
            events.push(GameEvent::LogMessage {
                text: "You don't have that item in your pack.".into(),
            });
            return;
        };
        let mut objp = Some(item_id);
        // evading your grasp costs a turn; just be grateful that you don't
        // drop it as well
        if self.retouch_object(&mut objp, false, events) == 0 {
            self.scheduler.hero_act(NORMAL_SPEED);
            return;
        }
        if let Some(took) = self.apply_tool(item_id, events) {
            self.applied(item_id, took, events);
        }
    }

    /// `doapply`'s refusals before it asks what to use: a form without
    /// hands, a hero who carries too much.
    // C: part of `doapply` (apply.c)
    pub(crate) fn cannot_apply(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.youmonst_data().is_some_and(nohands) {
            say(events, Messages::cant_apply_tools(self.locale));
            return true;
        }
        self.check_capacity(events)
    }

    /// The end of `doapply`, which a question puts off to its answer: an
    /// artifact that was used and is still there may speak, which takes time.
    // C: part of `doapply` (apply.c)
    pub(crate) fn applied(&mut self, obj: ItemId, took: bool, events: &mut Vec<GameEvent>) {
        if self.pending.is_some() {
            return;
        }
        let artifact = self
            .arena
            .items
            .get(obj)
            .is_some_and(|i| i.artifact_id.is_some());
        let spoke = artifact && self.arti_speak(obj, events) != 0;
        if took || spoke {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// `doapply`'s switch on `obj->otyp`: whether the time is spent now (not
    /// while she is asked: the answer spends it), or `None` where C returns
    /// before its end.
    // not modelled: the spellbook's `flip_through_book`, the cream pie, the
    // royal jelly, the whip, the grapple, the grease, the leash, the saddle,
    // the whistles, the stethoscope, the plain bell, the towel, the figurine,
    // the unicorn horn, the horn of plenty, the land mine and the bear trap,
    // the touchstones and the pole-weapons (M7c): the last line stands for them
    // C: part of `doapply` (apply.c)
    fn apply_tool(&mut self, id: ItemId, events: &mut Vec<GameEvent>) -> Option<bool> {
        let class = self.arena.items.get(id)?.class;
        let here = self.hero_coord();
        // C: On_stairs too, for the bell (apply.c:1209) and the candles (:1361)
        let on_vs = self.invocation_pos(here) && self.stairway_at(here).is_none();
        match self.otyp(id) {
            _ if class == ItemClass::Wand => {
                if self.do_break_wand(id, events) != 0 {
                    self.scheduler.hero_act(NORMAL_SPEED);
                }
                return None;
            }
            Some(K::BLINDFOLD | K::LENSES) => self.apply_eyewear(id, events),
            Some(k) if k != K::BAG_OF_TRICKS && is_container(k) => {
                self.apply_container(id, events);
                return Some(false);
            }
            Some(K::BAG_OF_TRICKS) => {
                self.bagotricks(id, false, events);
            }
            Some(K::SKELETON_KEY | K::LOCK_PICK | K::CREDIT_CARD) => {
                // she is asked for a direction
                let at = Coord::new_unchecked(0, 0);
                return Some(self.pick_lock(id, at, None, events) != 0);
            }
            Some(K::TINNING_KIT) => self.use_tinning_kit(id, events),
            Some(K::MIRROR) => return Some(self.use_mirror(id) != 0),
            Some(K::BELL_OF_OPENING) => self.use_bell(id, on_vs, events),
            Some(K::CANDELABRUM_OF_INVOCATION) => self.use_candelabrum(id, on_vs, events),
            Some(K::TALLOW_CANDLE | K::WAX_CANDLE) => return Some(self.use_candle(id, events)),
            Some(K::OIL_LAMP | K::MAGIC_LAMP | K::BRASS_LANTERN) => self.use_lamp(id, events),
            Some(K::POT_OIL) => self.light_cocktail(id, events),
            Some(K::EXPENSIVE_CAMERA) => return Some(self.use_camera(id, events) != 0),
            Some(K::CRYSTAL_BALL) => self.use_crystal_ball(id, events),
            Some(K::MAGIC_MARKER) => return Some(self.dowrite(id, events)),
            Some(K::TIN_OPENER) => {
                self.use_tin_opener(id, events);
                return Some(false); // it spends its own time
            }
            Some(k) if is_instrument(k) => return Some(self.do_play_instrument(id, events)),
            Some(K::BANANA) if self.hallucination() => {
                say(events, Messages::banana_rings(self.locale));
            }
            _ if self.is_pick(id) || self.is_axe(id) => {
                return Some(self.use_pick_axe(id, events));
            }
            _ => {
                say(events, Messages::dont_know_how_to_use_that(self.locale));
                return None;
            }
        }
        Some(true)
    }

    /// `doapply` of a blindfold or lenses: she puts them on, or takes them
    /// off.
    // C: part of `doapply` (apply.c)
    fn apply_eyewear(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        let Some(worn) = self.worn.ublindf else {
            self.blindf_on(obj, events);
            return;
        };
        if worn != obj {
            let blindfold = match self.otyp(worn) {
                Some(K::TOWEL) => None,
                kind => Some(kind == Some(K::BLINDFOLD)),
            };
            say(
                events,
                Messages::already_on_your_eyes(blindfold, self.locale),
            );
        } else if !self.cursed(obj, events) {
            self.blindf_off(Some(obj), events);
        }
    }
}

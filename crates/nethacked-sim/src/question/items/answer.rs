//! Where the answer of each question of `ItemsAsk` goes: the port card's stub.

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_core::Reply;
use nethacked_i18n::Messages;

use super::{FloorStep, ItemsAsk, ItemsQuestion, DESTROY_ARMOR};
use crate::detect::{TER_MAP, TER_OBJ, TER_TRP};
use crate::eat::FloorFor;
use crate::events::GameEvent;
use crate::question::charge::CHARGE;
use crate::question::{Chosen, Getobj};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `false`: C asks again.
    pub(super) fn give_answer(
        &mut self,
        q: &ItemsQuestion,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        use ItemsAsk as A;
        let (ask, kept) = (&q.ask, q.rows.first().map(|row| row.item));
        match ask {
            A::InvokePortal { obj, dungeons } => {
                let row = match reply {
                    Reply::Picks(picks) => picks.first(),
                    _ => None,
                };
                let dnum = row.and_then(|&(at, _)| dungeons.get(at).copied());
                self.invoke_create_portal(*obj, dnum, events);
            }
            A::InvokeDirection { obj } | A::InvokeUntrap { obj } => {
                self.answer_invoke_direction(ask, *obj, reply, events);
            }
            A::InvokeCharge { obj } => return self.answer_invoke_charge(*obj, reply, events),
            A::GenocideSpecies { how, tries } => {
                self.do_genocide((*how, *tries), text_of(reply), kept, events);
                self.genocide_ends(*how, kept, events);
            }
            A::GenocideClass { tries } => {
                self.do_class_genocide(*tries, text_of(reply), kept, events);
                self.genocide_ends(0, kept, events);
            }
            A::ContinueEating => self.continue_eating(*reply == Reply::Yes),
            A::MealWarning { food } => self.eat_warned(*food, *reply == Reply::Yes, events),
            A::TinEat { tin, way } => self.tin_eaten(*tin, *way, *reply == Reply::Yes, events),
            A::Floor { kit, step } => self.answer_floor(*kit, *step, reply, events),
            A::FloorPick { kit } => {
                return self.answer_floor_pick(*kit, q.spent > 0, reply, events)
            }
            A::DestroyArmor { scroll } => {
                let Some(picked) = self.picked(&DESTROY_ARMOR, reply, events) else {
                    return false;
                };
                self.destroy_chosen_armor(*scroll, picked, kept, events);
            }
            A::ExplodeWhere { dam } => {
                let at = match reply {
                    Reply::Position(at) => Some(*at),
                    _ => None,
                };
                self.fire_explodes(at, *dam, events);
            }
            A::CrystalBall { obj } => {
                let symbol = text_of(reply).and_then(|t| t.chars().next());
                self.crystal_ball_looks(*obj, symbol, events);
                // whatever she looked for; a map that she browses now keeps it
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            A::Terrain => self.reveal_terrain(terrain_of(reply), events),
            _ => return self.give_tool_answer(q, reply, events),
        }
        true
    }

    /// What she eats or opens the kit on, of her pack; `paid`: the question
    /// keeps the move that wielding a tin opener took.
    // C: part of eat.c floorfood
    fn answer_floor_pick(
        &mut self,
        kit: Option<ItemId>,
        paid: bool,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let q = self.floor_getobj(kit);
        match self.getobj_answer(&q, reply, events) {
            Chosen::Again => return false,
            chosen if self.is_tin_opener(kit) => self.tin_to_open_picked(chosen, paid, events),
            chosen => self.floorfood_picked(FloorFor::of_kit(kit), chosen, events),
        }
        self.kit_was_used(kit, events);
        true
    }

    /// What `getobj` came to; `None`: it asks again. No object: nothing, or gold.
    fn picked(
        &mut self,
        q: &Getobj,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> Option<Option<ItemId>> {
        match self.getobj_answer(q, reply, events) {
            Chosen::Again => None,
            Chosen::Object(obj) => Some(Some(obj)),
            Chosen::Hands | Chosen::Gold | Chosen::Nothing => Some(None),
        }
    }

    /// A refused direction: the artifact is charged for (`age` is now), or, for
    /// untrapping, not at all.
    // C: artifact.c arti_invoke
    fn answer_invoke_direction(
        &mut self,
        ask: &ItemsAsk,
        obj: ItemId,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) {
        let untrap = matches!(ask, ItemsAsk::InvokeUntrap { .. });
        match self.getdir_reply(reply.clone(), events) {
            Some(dir) if untrap => self.invoke_untrap(obj, dir, events),
            Some(dir) => self.invoke_toward(obj, dir, events),
            None => {
                let age = if untrap {
                    0
                } else {
                    say(events, Messages::never_mind(self.locale));
                    self.scheduler.turn as i64
                };
                self.set_invoke_age(obj, age); // and ECMD_CANCEL: no time
            }
        }
    }

    /// Nothing to charge costs nothing (`obj->age = 0`).
    // C: artifact.c arti_invoke
    fn answer_invoke_charge(
        &mut self,
        obj: ItemId,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        match self.getobj_answer(&CHARGE, reply, events) {
            Chosen::Again => return false,
            Chosen::Object(otmp) => self.invoke_charge_obj(obj, Some(otmp), events),
            Chosen::Gold => self.invoke_charge_obj(obj, None, events),
            Chosen::Hands | Chosen::Nothing => self.set_invoke_age(obj, 0),
        }
        true
    }

    pub(crate) fn set_invoke_age(&mut self, obj: ItemId, age: i64) {
        if let Some(item) = self.arena.items.get_mut(obj) {
            item.obj.age = age;
        }
    }

    fn answer_floor(
        &mut self,
        kit: Option<ItemId>,
        step: FloorStep,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) {
        // `None`: `q`
        let yes = match reply {
            Reply::Yes => Some(true),
            Reply::No => Some(false),
            _ => None,
        };
        self.floorfood_answered(FloorFor::of_kit(kit), step, yes, events);
        self.kit_was_used(kit, events);
    }

    /// `doapply` of a tinning kit takes its time, whatever she tinned; a tin
    /// opener spends its own.
    // C: part of `doapply` (apply.c)
    fn kit_was_used(&mut self, kit: Option<ItemId>, events: &mut Vec<GameEvent>) {
        if let Some(kit) = kit.filter(|_| !self.is_tin_opener(kit)) {
            self.applied(kit, true, events);
        }
    }
}

fn text_of(reply: &Reply) -> Option<&str> {
    match reply {
        Reply::Text(text) => Some(text),
        _ => None,
    }
}

/// The `ter_typ` of the row picked; `None`: Escape. No pick is the preselected
/// first row.
// C: part of cmd.c doterrain
fn terrain_of(reply: &Reply) -> Option<u32> {
    let Reply::Picks(picks) = reply else {
        return None;
    };
    Some(match picks.first().map_or(0, |&(row, _)| row) {
        0 => TER_MAP,
        1 => TER_MAP | TER_TRP,
        _ => TER_MAP | TER_TRP | TER_OBJ,
    })
}

//! Moving, fighting, the doors, the stairs, and the turns that pass.

use nethacked_core::ActionAst;

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_core::energy::NORMAL_SPEED;

impl SimulationWorld {
    /// The commands of moving about.
    pub(super) fn dispatch_travel(&mut self, action: ActionAst, events: &mut Vec<GameEvent>) {
        match action {
            ActionAst::Move(dir) => events.extend(self.handle_move(dir)),
            ActionAst::OpenDoor(coord) => events.extend(self.handle_open_door(coord)),
            ActionAst::CloseDoor(coord) => events.extend(self.handle_close_door(coord)),
            ActionAst::Kick(coord) => events.extend(self.handle_kick(coord)),
            ActionAst::MeleeAttack(coord) => events.extend(self.handle_melee_attack(coord)),
            ActionAst::Descend => events.extend(self.handle_descend()),
            ActionAst::Ascend => events.extend(self.handle_ascend()),
            ActionAst::Mount(actor_id) => events.extend(self.handle_mount(actor_id)),
            ActionAst::Dismount => events.extend(self.handle_dismount()),
            ActionAst::Search => events.extend(self.handle_search()),
            ActionAst::Untrap(coord) => self.handle_untrap(coord, events),
            ActionAst::Wait => {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            other => debug_assert!(false, "{other:?} is not a travel command"),
        }
    }
}

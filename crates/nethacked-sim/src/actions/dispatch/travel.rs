//! Moving, fighting, the doors, the stairs, and the turns that pass.

use nethacked_core::ActionAst;

use crate::events::GameEvent;
use crate::world::SimulationWorld;
use nethacked_core::energy::NORMAL_SPEED;

impl SimulationWorld {
    /// The commands of moving about.
    // C: cmd.c rhack
    pub(super) fn dispatch_travel(
        &mut self,
        action: ActionAst,
        menu_requested: bool,
        events: &mut Vec<GameEvent>,
    ) {
        match action {
            ActionAst::OpenDoor(coord) => events.extend(self.handle_open_door(coord)),
            ActionAst::CloseDoor(coord) => events.extend(self.handle_close_door(coord)),
            ActionAst::Kick(coord) => {
                let took = self.dokick(coord, events);
                self.command_time(took);
            }
            ActionAst::MeleeAttack(coord) => events.extend(self.handle_melee_attack(coord)),
            ActionAst::Descend => events.extend(self.handle_descend()),
            ActionAst::Ascend => self.doup(events),
            ActionAst::Mount(actor_id) => events.extend(self.handle_mount(actor_id)),
            ActionAst::Dismount => events.extend(self.handle_dismount()),
            ActionAst::Search => events.extend(self.handle_search()),
            ActionAst::Untrap(coord) => {
                let took = self.dountrap(coord, events);
                self.command_time(took);
            }
            ActionAst::Sit => {
                let took = self.dosit(events);
                self.command_time(took);
            }
            ActionAst::Force => {
                let took = self.doforce(events);
                self.command_time(took);
            }
            // the answers spend the time
            ActionAst::Loot => self.doloot(events),
            ActionAst::Tip => self.dotip(menu_requested, events),
            ActionAst::Teleport => {
                let took = self.dotelecmd(events);
                self.command_time(took);
            }
            ActionAst::Wait => {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            other => debug_assert!(false, "{other:?} is not a travel command"),
        }
    }

    /// C `ECMD_TIME`: the turn of a command that says it took one.
    pub(super) fn command_time(&mut self, took: bool) {
        if took {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }
}

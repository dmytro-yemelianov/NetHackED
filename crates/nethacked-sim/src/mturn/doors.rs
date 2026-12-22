//! The door a monster stepped on (T1; C monmove.c `postmov`): it flows
//! under, unlocks, opens or breaks it, and a trapped one explodes.

use nethacked_arena::ActorId;
use nethacked_data::mondata::amorphous;
use nethacked_data::{MonsterSpeciesId as M, RoleId};
use nethacked_i18n::{DoorChange, Messages};
use nethacked_types::{DoorState, Tile};

use crate::events::GameEvent;
use crate::mon_types::DoorTools;
use crate::world::{say, SimulationWorld};

/// C `ART_MASTER_KEY_OF_THIEVERY`, as the record names it.
const MASTER_KEY: &str = "ART_MASTER_KEY_OF_THIEVERY";

impl SimulationWorld {
    /// The door `mon` stands in after its step, in C's order: the Key
    /// disarms its trap; one without a body flows or oozes under; one that
    /// can unlock opens a locked door; one that can open opens a closed one;
    /// a doorbuster breaks it. True when the door's trap killed `mon`.
    /// `canseeit` is whether the hero saw its square before the step.
    // C: monmove.c postmov
    pub(super) fn door_after_step(
        &mut self,
        mon: ActorId,
        can: DoorTools,
        canseeit: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let at = self.arena.actors[mon].coord;
        let Tile::Door { state, trapped } = *self.level.get_tile(at) else {
            return false;
        };
        let mut btrapped = trapped;
        // if mon has MKoT, disarm door trap; no message given
        if btrapped && self.has_magic_key(mon) {
            self.level.set_tile(
                at,
                Tile::Door {
                    state,
                    trapped: false,
                },
            );
            btrapped = false;
        }
        let shut = matches!(state, DoorState::Closed | DoorState::Locked);
        let ptr = self.mdat(mon).cloned();
        if shut && ptr.as_ref().is_some_and(amorphous) {
            if self.canseemon(&self.arena.actors[mon]) {
                let glyph = ptr.as_ref().map_or(' ', |d| d.glyph);
                let flows = ptr.and_then(|d| d.id) == Some(M::FOG_CLOUD) || glyph == 'y'; // S_LIGHT
                let line =
                    Messages::mon_under_the_door(&self.monster_view(mon), flows, self.locale);
                say(events, &line);
            }
            return false;
        }
        let change = if state == DoorState::Locked && can.unlock {
            DoorChange::Unlocks
        } else if state == DoorState::Closed && !btrapped && can.open {
            DoorChange::Opens // C asks for a doormask of D_CLOSED alone
        } else if shut {
            DoorChange::Smashes
        } else {
            return false;
        };
        let new = self.new_doormask(change, state, btrapped);
        let canseeit = self.unblock_door(mon, new, canseeit);
        if btrapped {
            if self.mb_trapped(mon, canseeit, events) {
                return true;
            }
        } else {
            self.door_line(mon, change, canseeit, events);
        }
        // if it's a shop door, schedule repair
        if change == DoorChange::Smashes {
            self.add_shop_damage(self.arena.actors[mon].coord, 0);
        }
        false
    }

    /// What the door becomes: open, or gone when it was trapped; a broken
    /// locked door is gone on `rn2(2)` = 0 (monmove.c:1597).
    // C: monmove.c postmov
    fn new_doormask(&mut self, change: DoorChange, state: DoorState, btrapped: bool) -> DoorState {
        match change {
            _ if btrapped => DoorState::NoDoor,
            DoorChange::Unlocks | DoorChange::Opens => DoorState::Open,
            DoorChange::Smashes => {
                if state == DoorState::Locked && self.rn2(2) == 0 {
                    DoorState::NoDoor
                } else {
                    DoorState::Broken
                }
            }
        }
    }

    /// C's macro `UnblockDoor`: the door takes its new state, the hero's view
    /// follows, and she sees the square if she saw it before or sees it now.
    // C: monmove.c postmov
    fn unblock_door(&mut self, mon: ActorId, state: DoorState, didseeit: bool) -> bool {
        let at = self.arena.actors[mon].coord;
        self.level.set_tile(
            at,
            Tile::Door {
                state,
                trapped: false,
            },
        );
        self.shows_up(mon); // newsym
        self.recalc_block_point(at);
        self.vision_recalc();
        didseeit || self.cansee(at)
    }

    /// The line of a door opened, unlocked or broken: the monster at it if
    /// the hero sees both, the door if she sees only it, else the sound.
    // C: monmove.c postmov
    fn door_line(
        &mut self,
        mon: ActorId,
        change: DoorChange,
        canseeit: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let locale = self.locale;
        if canseeit && self.canspotmon(&self.arena.actors[mon]) {
            let line = Messages::mon_at_door(&self.monster_view(mon), change, locale);
            say(events, &line);
        } else if canseeit {
            say(
                events,
                &Messages::door_changes(self.you_see(), change, locale),
            );
        } else if !self.deaf() {
            if let Some(you) = self.you_hear() {
                say(events, &Messages::door_changes(you, change, locale));
            }
        }
    }

    /// C `has_magic_key(mon)`: it carries the Master Key of Thievery, and
    /// the Key works for it: blessed, or not cursed for a rogue.
    // C: artifact.c has_magic_key
    pub(crate) fn has_magic_key(&self, mon: ActorId) -> bool {
        // C Role_if: the hero's record has no species
        let rogue = match mon == self.player_id {
            true => self.role_is(RoleId::Rogue),
            false => self.mdat(mon).and_then(|d| d.id) == Some(M::ROGUE),
        };
        let mut has = self.minvent(mon).into_iter();
        has.any(|id| self.magic_key_for(rogue, id))
    }

    /// C `is_magic_key(mon, obj)` of a monster or hero who is a rogue or not.
    // C: artifact.c is_magic_key
    pub(crate) fn magic_key_for(&self, rogue: bool, id: nethacked_arena::ItemId) -> bool {
        let o = &self.arena.items[id];
        o.artifact_id.as_deref() == Some(MASTER_KEY)
            && if rogue {
                o.buc != nethacked_types::Buc::Cursed
            } else {
                o.buc == nethacked_types::Buc::Blessed
            }
    }
}

//! C polyself.c `dospinweb`: a spider's web, and what lies under it.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{is_animal, is_whirly};
use nethacked_dungeon::room::rtype::SHOPBASE;
use nethacked_i18n::{Messages, PowerLine};
use nethacked_types::{AttackType, Coord, DamageType, TrapType};

use crate::attributes::Attr;
use crate::engulf::attacktype_fordmg;
use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

/// C `SHOP_WEB_COST` (hack.h): cost of removing a web.
const SHOP_WEB_COST: i64 = 30;

impl SimulationWorld {
    /// C `dospinweb()`; whether it takes time.
    // C: polyself.c dospinweb
    pub(super) fn dospinweb(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let here = self.hero_coord();
        let tile = self.level.get_tile(here);
        // disallow webs on water, lava, air & cloud
        let reject_terrain = self.is_pool_or_lava(here) || tile.is_air();
        if self.levitation() || reject_terrain {
            say(
                events,
                Messages::must_be_on_ground(reject_terrain, self.locale),
            );
            return false;
        }
        if let Some(ustuck) = self.engulfer() {
            self.web_inside(ustuck, events);
            return false;
        }
        if self.plight.utrap != 0 {
            self.power_line(PowerLine::TrapHoldsSpinner, events);
            return false;
        }
        self.exercise(Attr::Dex, true, events);
        if let Some(ttyp) = self.trap_at(here) {
            return self.web_over_trap(here, ttyp, events);
        }
        if self.on_stairs(here) {
            // cop out: don't let them hide the stairs
            let ladder = self.on_ladder(here);
            say(events, Messages::web_fails_on_stairs(ladder, self.locale));
            return true;
        }
        if self.maketrap(here, TrapType::Web, events) {
            self.power_line(PowerLine::SpinAWeb, events);
            if let Some(trap) = self.level.traps.get_mut(&here) {
                trap.madeby_u = true;
            }
            self.feeltrap(here);
            if !self.in_rooms(here, SHOPBASE).is_empty() {
                self.add_damage(here, SHOP_WEB_COST);
            }
        }
        true
    }

    // C: part of polyself.c dospinweb
    fn web_inside(&mut self, ustuck: ActorId, events: &mut Vec<GameEvent>) {
        let view = self.monster_view(ustuck);
        say(events, &Messages::web_fluid_inside(&view, self.locale));
        let Some(ptr) = self.mdat(ustuck) else {
            return;
        };
        if is_animal(ptr) {
            self.expels(ustuck, None, true, events);
        } else if is_whirly(ptr) {
            let engulfs = attacktype_fordmg(ptr, AttackType::Engulf, None);
            let adtyp = engulfs.map_or(DamageType::Phys, |a| a.ad);
            say(events, Messages::web_swept_away(adtyp, self.locale));
        } else {
            // default: a nasty jelly-like creature
            say(events, &Messages::web_dissolves_into(&view, self.locale));
        }
    }

    // C: part of polyself.c dospinweb
    fn web_over_trap(&mut self, here: Coord, ttyp: TrapType, events: &mut Vec<GameEvent>) -> bool {
        use TrapType as T;
        let line = match ttyp {
            T::Pit | T::SpikedPit => PowerLine::PitCovered,
            T::SqueakyBoard => PowerLine::BoardMuffled,
            T::Teleport | T::LevelTeleport | T::MagicPortal | T::VibratingSquare => {
                self.power_line(PowerLine::WebbingVanishes, events);
                return false;
            }
            T::Web => {
                self.power_line(PowerLine::WebThicker, events);
                return true;
            }
            T::Hole => PowerLine::WebOverHole,
            T::TrapDoor => PowerLine::WebOverTrapDoor,
            T::RollingBoulder => PowerLine::TriggerJammed,
            // C impossible("Webbing over trap type %d?"), ECMD_OK
            T::Statue => return false,
            _ => {
                self.power_line(PowerLine::TriggeredTrap, events);
                self.dotrap(here, 0, events); // NO_TRAP_FLAGS
                return true;
            }
        };
        self.power_line(line, events);
        self.deltrap(here, events);
        if matches!(ttyp, T::Pit | T::SpikedPit) {
            self.bury_objs(here, events);
        }
        true
    }
}

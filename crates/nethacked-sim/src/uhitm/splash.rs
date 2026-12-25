//! What bursts on a monster that the hero hits: venom and cream pies (C
//! uhitm.c `hmon_hitmon_misc_obj`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::haseyes;
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{objnam, Messages, Splash};

use super::{HitData, Hmon};
use crate::events::GameEvent;
use crate::trap::parts::{mbodypart, Part};
use crate::weapon::{Target, WeaponObj};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// The venom or the pie `obj` bursts on `mon`; whether it was one. What
    /// left a hand is used up by the throw's end.
    // C: part of uhitm.c hmon_hitmon_misc_obj
    pub(super) fn hmon_hitmon_splash(
        &mut self,
        hmd: &mut HitData,
        obj: &WeaponObj,
        mon: &Target,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let who = self.monster_view(mon.id);
        match obj.otyp {
            Some(K::CREAM_PIE | K::BLINDING_VENOM) => {
                self.splash_in_the_eyes(hmd, obj, mon.id, events);
                hmd.dmg = 0;
            }
            Some(K::ACID_VENOM) => {
                let harmless = self.resists_elem(mon.id, Prop::AcidRes);
                let line = match harmless {
                    true => Splash::Harmless,
                    false => Splash::Burns,
                };
                say(events, &Messages::splash(line, &who, self.locale));
                hmd.dmg = match harmless {
                    true => 0,
                    false => self.dmgval(obj, mon),
                };
            }
            Some(K::EXPENSIVE_CAMERA) => {
                self.hmon_hitmon_camera(obj.id, events);
                hmd.doreturn = Some(true);
                return true;
            }
            _ => return false,
        }
        if hmd.thrown == Hmon::Melee {
            self.useup(obj.id);
        }
        (hmd.hittxt, hmd.get_dmg_bonus) = (true, false);
        true
    }

    // C: part of uhitm.c hmon_hitmon_misc_obj
    fn splash_in_the_eyes(
        &mut self,
        hmd: &HitData,
        obj: &WeaponObj,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        let pie = obj.otyp == Some(K::CREAM_PIE);
        self.arena.actors[mon].mon.msleeping = false;
        let blinds = self.can_blnd_obj(mon, obj.id);
        let what = match blinds && pie && !self.blind() {
            true => self.splashing_pie(hmd, obj),
            false => String::new(),
        };
        let face = (self.mdat(mon))
            .filter(|d| haseyes(d) && d.id != Some(M::FLOATING_EYE))
            .map(|d| mbodypart(d, Part::Face));
        let line = match (blinds && !self.blind(), pie) {
            (false, _) => Splash::Unseen { pie },
            (true, true) => Splash::Pie { what: &what, face },
            (true, false) => Splash::Blinds {
                further: !self.arena.actors[mon].mon.mcansee,
            },
        };
        let who = self.monster_view(mon);
        say(events, &Messages::splash(line, &who, self.locale));
        self.setmangry(mon, true, events);
        if blinds {
            let dmg = self.rn1(25, 21);
            let m = &mut self.arena.actors[mon].mon;
            m.mcansee = false;
            m.mblinded = (i32::from(m.mblinded) + dmg).min(127) as u8;
        }
    }

    /// "The cream pie", or one of those she holds.
    fn splashing_pie(&mut self, hmd: &HitData, obj: &WeaponObj) -> String {
        let one_of = hmd.thrown == Hmon::Melee && self.arena.items[obj.id].quantity > 1;
        let name = match one_of {
            true => self.singular_observe(obj.id, &objnam::cxname),
            false => self.xname_observe(obj.id),
        };
        Messages::splashing(&name, one_of, self.locale)
    }
}

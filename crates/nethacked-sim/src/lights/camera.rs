//! The expensive camera (C apply.c `use_camera`, `do_blinding_ray`,
//! dothrow.c `release_camera_demon`, uhitm.c `hmon_hitmon_misc_obj`).

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::monnam::mon_nam;
use nethacked_i18n::Messages;
use nethacked_types::{Buc, Coord, COLNO};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::monmove::isok;
use crate::question::Aim;
use crate::throw::{closed_door, zap_pos};
use crate::trap::parts::{mbodypart, Part};
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `use_camera(obj)`: she is asked where; [`Self::camera_towards`] goes
    /// on. 0, for no time is spent yet.
    // C: apply.c use_camera
    pub(crate) fn use_camera(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        if self.plight.uinwater {
            say(events, Messages::camera_under_water(self.locale));
            return 0;
        }
        let prompt = Messages::in_what_direction(self.locale).into();
        self.ask_direction(prompt, obj, Aim::Camera);
        0
    }

    /// `use_camera` once she named the direction, `u.dx`, `u.dy` and `u.dz`.
    // C: apply.c use_camera
    pub(crate) fn camera_towards(
        &mut self,
        obj: ItemId,
        (dx, dy, dz): (i32, i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        if self.arena.items[obj].enchantment <= 0 {
            say(events, Messages::nothing_happens(loc));
            return;
        }
        self.consume_obj_charge(obj, true, events);
        if self.is_cursed(obj) && self.rn2(2) == 0 {
            self.zapyourself(obj, true, events);
        } else if let Some(mon) = self.engulfer() {
            let whose = mon_nam(&self.monster_view(mon), loc);
            let stomach = self.mdat(mon).map_or("", |d| mbodypart(d, Part::Stomach));
            say(events, &Messages::picture_of_insides(&whose, stomach, loc));
        } else if dz != 0 {
            let here = self.hero_coord();
            let what = match dz > 0 {
                true => self.surface(here),
                false => self.ceiling(here),
            };
            say(events, &Messages::picture_of_the(what, loc));
        } else if (dx, dy) == (0, 0) {
            self.zapyourself(obj, true, events);
        } else {
            self.do_blinding_ray(obj, events);
        }
    }

    /// C `do_blinding_ray(obj)`: a flash of light goes the way she faces
    /// until it meets a monster.
    // C: apply.c do_blinding_ray
    pub(crate) fn do_blinding_ray(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if let Some(mtmp) = self.bhit_flashed(obj, events) {
            self.flash_hits_mon(mtmp, obj, events);
            if self.otyp(obj) == Some(K::EXPENSIVE_CAMERA) {
                self.see_monster_closeup(mtmp, true);
            }
        }
        // deferred until after flash_hits_mon()
        self.transient_light_cleanup(events);
    }

    /// C `bhit(u.dx, u.dy, COLNO, FLASHED_LIGHT, ...)`: the first monster the
    /// flash meets, which lights its way. It passes over a mimic that plays an
    /// object, and through an invisible monster, which it blinds.
    // C: part of `bhit` (zap.c)
    fn bhit_flashed(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> Option<ActorId> {
        let (dx, dy) = (i32::from(self.plight.udx), i32::from(self.plight.udy));
        let mut at = self.hero_coord();
        self.attack.bhitpos = Some(at);
        for _ in 0..COLNO {
            let next = isok(at.x as i32 + dx, at.y as i32 + dy)?;
            self.attack.bhitpos = Some(next);
            if !self.blind() {
                self.show_transient_light(None, next, events);
            }
            let object = |m: &ActorId| self.arena.actors[*m].mon.m_ap_type == MApType::Object;
            if let Some(mon) = self.mon_at(next).filter(|m| !object(m)) {
                self.attack.notonhead = self.arena.actors[mon].coord != next;
                // it makes no difference whether she can see the monster
                if !self.arena.actors[mon].mon.minvis {
                    return Some(mon);
                }
                self.flash_hits_mon(mon, obj, events);
            }
            let tile = self.level.get_tile(next);
            if !zap_pos(tile) || closed_door(tile) {
                self.attack.bhitpos = Some(at);
                return None;
            }
            if self.cansee(next) {
                self.unmap_invisible(next);
            }
            at = next;
        }
        None
    }

    /// C `release_camera_demon(obj, x, y)`: a broken camera lets out what
    /// painted its pictures, one time in three.
    // not modelled: rndmonnam for a hallucinating hero (M8)
    // C: dothrow.c release_camera_demon
    pub(crate) fn release_camera_demon(
        &mut self,
        obj: ItemId,
        at: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        if self.rn2(3) != 0 {
            return;
        }
        let kind = match self.rn2(3) {
            0 => M::IMP,
            _ => M::HOMUNCULUS,
        };
        let species = self.species_index(kind);
        let Some(mtmp) = self.makemon(species, Some(at), MmFlags::NOMSG, events) else {
            return;
        };
        if self.canspotmon(&self.arena.actors[mtmp]) {
            say(events, Messages::camera_demon_released(self.locale));
        }
        self.arena.actors[mtmp].is_peaceful = self.arena.items[obj].buc != Buc::Cursed;
        self.set_malign(mtmp);
    }

    /// C `hmon_hitmon_misc_obj`'s camera, which breaks as she hits with it.
    /// Whether the blow was one with a camera: it does nothing else.
    // C: part of `hmon_hitmon_misc_obj` (uhitm.c)
    pub(crate) fn hmon_hitmon_camera(
        &mut self,
        weapon: Option<&WeaponObj>,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(obj) = weapon.filter(|w| w.otyp == Some(K::EXPENSIVE_CAMERA)) else {
            return false;
        };
        let name = self.ysimple_name(obj.id);
        say(events, &Messages::camera_destroyed(&name, self.locale));
        self.release_camera_demon(obj.id, self.hero_coord(), events);
        self.useup(obj.id);
        true
    }
}

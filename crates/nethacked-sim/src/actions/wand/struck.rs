//! Whom and what the bolt of a wand of opening, locking or striking hits on
//! its way (zap.c `bhitm`, `bhitpile`, `bhito`).

use nethacked_arena::{ActorId, ItemId, ItemLocation, MApType};
use nethacked_data::{ItemClass, ItemKindId as K};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, TrapType};

use crate::afflict::TELL;
use crate::events::GameEvent;
use crate::identify::is_box;
use crate::ray::{c_oclass, exclam};
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `bhitm(mtmp, otmp)` of the wands of opening, locking and striking.
    // C: part of zap.c bhitm
    pub(super) fn bhitm(&mut self, mtmp: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let at = self.arena.actors[mtmp].coord;
        self.attack.notonhead = self.attack.bhitpos != Some(at);
        if self.otyp(otmp) == Some(K::WAN_STRIKING) {
            self.bhitm_striking(mtmp, otmp, events);
        } else {
            self.zap_opens_or_locks_mon(at, otmp, events);
        }
    }

    /// `bhitm`'s wand of striking.
    // not modelled: the Knight's dbldam (M7); shieldeff (M8)
    // C: part of zap.c bhitm
    fn bhitm_striking(&mut self, mtmp: ActorId, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let sees = |w: &Self| w.attack.bhitpos.filter(|c| w.cansee(*c));
        let mut learn_it = sees(self).is_some();
        let disguised_mimic = self.mdat(mtmp).is_some_and(|d| d.glyph == 'm')
            && self.arena.actors[mtmp].mon.m_ap_type != MApType::Nothing;
        if self.resists_magm(mtmp) {
            let as_mon = self.arena.actors[mtmp].mon.m_ap_type == MApType::Monster;
            if disguised_mimic && !as_mon {
                self.seemimic(mtmp, events);
            }
            say(events, Messages::boing(self.locale));
        } else if (self.rnd(20) as i32) < 10 + self.find_mac(mtmp) {
            if disguised_mimic {
                self.seemimic(mtmp, events);
            }
            let dmg = self.d(2, 12) as i32;
            self.ray_hit("wand", mtmp, exclam(dmg), events);
            let (hp, struck) = (self.arena.actors[mtmp].hp, events.len());
            self.resist(mtmp, c_oclass(ItemClass::Wand), dmg, TELL, events);
            // for who shows the blow, ahead of the lines of its death
            let lethal = self.deadmonster(mtmp);
            let left = if lethal {
                0
            } else {
                self.arena.actors[mtmp].hp
            };
            let (attacker, target) = (self.player_id, mtmp);
            let damage = hp.saturating_sub(left);
            events.insert(
                struck,
                GameEvent::AttackLanded {
                    attacker,
                    target,
                    damage,
                    lethal,
                },
            );
        } else {
            if !disguised_mimic {
                self.ray_miss("wand", mtmp, events);
            }
            learn_it = false;
        }
        if !self.deadmonster(mtmp) && self.ending.game.is_none() {
            self.wakeup(mtmp, true, events);
            self.m_respond(mtmp, events);
            if self.hero_rooms.ushops[0] == 0 {
                self.hot_pursuit(mtmp, events); // only a shopkeeper pursues
            }
        }
        if !self.deadmonster(mtmp) && !self.canspotmon(&self.arena.actors[mtmp]) {
            if let Some(c) = sees(self) {
                self.map_invisible(c);
            }
        }
        if learn_it {
            self.learnwand(otmp);
        }
    }

    /// C `bhitpile(obj, bhito, tx, ty, zz)`: the wand `obj` hits each object
    /// on the square; true if it did something to one.
    // not modelled: the pile a hero hides under, create_polymon and the boulders
    // that a polymorph left under others (M7)
    // C: part of zap.c bhitpile
    pub(super) fn bhitpile(&mut self, obj: ItemId, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        if self.arena.items_at_floor(at).is_empty() {
            return false;
        }
        if self.otyp(obj) == Some(K::WAN_STRIKING)
            && self.trap_at(at) == Some(TrapType::Statue)
            && (self.activate_statue_trap(Some(at), at, true, events)).is_some()
        {
            self.learnwand(obj);
        }
        let mut hitanything = 0;
        for otmp in self.arena.items_at_floor(at) {
            let there = (self.arena.items.get(otmp))
                .is_some_and(|item| item.location == ItemLocation::Floor(at));
            if there {
                hitanything += self.bhito(otmp, obj, events);
            }
        }
        self.fill_pit(at, events);
        hitanything != 0
    }

    /// C `bhito(obj, otmp)`: the wand `otmp` hits the object `obj`, the
    /// hero's or a monster's. How many it did something to.
    // not modelled: break_statue of a wand of striking, uball and uchain, the
    // bypass bit, and the other wands: `corpse_revive_type`, `display_cinventory`
    // of a probed box with its `cinv_doname` and `invdisp_nothing` (M7)
    // C: part of zap.c bhito
    pub fn bhito(&mut self, obj: ItemId, otmp: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let (hit, wand) = (self.otyp(obj), self.otyp(otmp));
        match wand {
            _ if obj == otmp => 0,
            Some(K::WAN_STRIKING) if hit == Some(K::STATUE) => 0,
            Some(K::WAN_STRIKING) => self.bhito_striking(obj, otmp, events),
            Some(K::WAN_OPENING | K::WAN_LOCKING) => {
                let res = hit.is_some_and(is_box) && self.boxlock(obj, otmp, events);
                if res {
                    self.learnwand(otmp);
                }
                i32::from(res)
            }
            _ => {
                self.entered_stub("bhito");
                0
            }
        }
    }

    /// `bhito`'s wand of striking at anything but a statue.
    // C: part of zap.c bhito
    fn bhito_striking(&mut self, obj: ItemId, otmp: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let ItemLocation::Floor(at) = self.arena.items[obj].location else {
            return 0;
        };
        // learn the type if you see or hear something break
        let mut learn_it = self.cansee(at) || !self.deaf();
        let boulder = self.otyp(obj) == Some(K::BOULDER);
        if boulder {
            if self.cansee(at) {
                say(events, Messages::boulder_falls_apart(self.locale));
            } else if let Some(you_hear) = self.you_hear() {
                say(events, &Messages::hears_crumbling(you_hear, self.locale));
            }
            self.fracture_rock(obj);
        } else {
            learn_it &= match self.attack.mon_moving {
                true => self.breaks(obj, at, events),
                false => self.hero_breaks(obj, at, events),
            };
        }
        if learn_it {
            self.learnwand(otmp);
        }
        i32::from(boulder)
    }
}

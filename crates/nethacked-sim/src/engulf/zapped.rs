//! The zap of a hero inside an engulfer (card Q2): zap.c `weffects` with
//! `u.uswallow` strikes the engulfer with an IMMEDIATE wand (`bhitm`),
//! pierces it with the wand of digging (dig.c `zap_dig`) and rips into it
//! with a ray (`ubuzz`, whose branch is [`SimulationWorld::dobuzz`]'s).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{digests, is_whirly, unique_corpstat};
use nethacked_data::{ItemClass, ItemKindId as K};
use nethacked_i18n::Messages;
use nethacked_types::Direction;

use crate::afflict::{NOTELL, TELL};
use crate::events::GameEvent;
use crate::muse::bz_ofs_wan;
use crate::ray::{c_oclass, exclam};
use crate::world::{say, SimulationWorld};

use super::engulfer_stomach;

impl SimulationWorld {
    /// C `weffects` (zap.c:3441-3458) of a swallowed hero, once the wand
    /// `obj` is charged: what it does to the engulfer.
    // C: part of zap.c weffects
    pub(crate) fn zap_engulfer(
        &mut self,
        obj: ItemId,
        dir: Direction,
        events: &mut Vec<GameEvent>,
    ) {
        let (Some(otyp), Some(ustuck)) = (self.otyp(obj), self.engulfer()) else {
            return;
        };
        let c = |k: K| i32::from(k.obj_index().c_otyp());
        if otyp == K::WAN_DIGGING {
            self.zap_dig_engulfed(ustuck, events);
        } else if (c(K::WAN_MAGIC_MISSILE)..=c(K::WAN_LIGHTNING)).contains(&c(otyp)) {
            // C ubuzz(BZ_U_WAND(BZ_OFS_WAN(otyp)), nd)
            let nd = if otyp == K::WAN_MAGIC_MISSILE { 2 } else { 6 };
            let (dx, dy) = dir.delta();
            let at = self.hero_coord();
            self.buzz(bz_ofs_wan(otyp), nd, at, dx as i32, dy as i32, events);
        } else {
            self.bhitm_engulfer(ustuck, obj, otyp, events);
        }
    }

    /// The wand of digging of a swallowed hero: the engulfer's wall
    /// pierced, all but its last hit point (half of a unique one's)
    /// lost, and the hero out.
    // not modelled: zap_dig outside an engulfer, with the shop's add_damage and
    // pay_for_damage and the watch's watch_dig (M7)
    // not modelled: conjoined_pits, dighole, adj_pit_checks, fillholetyp, pit_flow and
    // rnd_treefruit_at of the zap that is not inside an engulfer (M7)
    // C: part of `zap_dig` (dig.c)
    fn zap_dig_engulfed(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        let Some(ptr) = self.mdat(mtmp) else {
            return;
        };
        let (whirly, digest, unique) = (is_whirly(ptr), digests(ptr), unique_corpstat(ptr));
        let inside = engulfer_stomach(ptr);
        if whirly {
            return;
        }
        if digest {
            let view = self.monster_view(mtmp);
            say(
                events,
                &Messages::pierce_engulfer_wall(&view, inside, self.locale),
            );
        }
        let mon = &mut self.arena.actors[mtmp];
        mon.hp = if unique { mon.hp.div_ceil(2) } else { 1 }; // almost dead
        self.expels(mtmp, None, !digest, events);
    }

    /// C `bhitm(u.ustuck, obj)` (zap.c:160): the hero's wand strikes the
    /// engulfer around her.
    // not modelled: bhitm of the other wands (M7); the Knight's dbldam (M7);
    // map_invisible of a revealed engulfer (display, M8)
    // C: part of zap.c bhitm
    fn bhitm_engulfer(&mut self, mon: ActorId, obj: ItemId, otyp: K, events: &mut Vec<GameEvent>) {
        let wand = c_oclass(ItemClass::Wand);
        let (mut wake, mut learn_it) = (true, false);
        self.attack.notonhead = self.attack.bhitpos != Some(self.arena.actors[mon].coord);
        if otyp == K::WAN_STRIKING {
            learn_it = self.attack.bhitpos.is_some_and(|c| self.cansee(c));
            if self.resists_magm(mon) {
                say(events, Messages::boing(self.locale)); // not modelled: shieldeff (M8)
            } else {
                // u.uswallow: a sure hit
                let dmg = self.d(2, 12) as i32;
                self.ray_hit("wand", mon, exclam(dmg), events);
                self.resist(mon, wand, dmg, TELL, events);
            }
        } else if otyp == K::WAN_SLOW_MONSTER {
            if !self.resist(mon, wand, 0, NOTELL, events) {
                self.mon_adjust_speed(mon, -1, Some(obj), events);
                self.check_gear_next_turn(mon); // might want speed boots
                if self.engulfing_u(mon) && self.mdat(mon).is_some_and(is_whirly) {
                    let view = self.monster_view(mon);
                    for line in Messages::disrupt_engulfer(&view, self.locale) {
                        say(events, &line);
                    }
                    self.expels(mon, None, true, events);
                }
            }
        } else if otyp == K::WAN_OPENING {
            wake = false; // don't want immediate counterattack
            self.release_hold(events);
            learn_it = true;
        } else if otyp == K::WAN_LOCKING {
            wake = self.closeholdingtrap(mon, &mut learn_it, events);
        } else if otyp == K::WAN_NOTHING {
            wake = false;
        }
        // C does not come back from the death of a hero it let out
        if wake && !self.deadmonster(mon) && self.ending.game.is_none() {
            self.wakeup(mon, true, events);
            self.m_respond(mon, events);
            if self.hero_rooms.ushops[0] == 0 {
                self.hot_pursuit(mon, events); // only a shopkeeper pursues
            }
        }
        if learn_it {
            self.learnwand(obj);
        }
    }

    /// C `release_hold()` (zap.c:578) of a swallowed hero: the engulfer
    /// lets her out.
    // not modelled: a holder that has not swallowed her, and the hero that
    // sticks, of zapyourself and bhitm out of an engulfer (M7)
    // C: zap.c release_hold
    fn release_hold(&mut self, events: &mut Vec<GameEvent>) {
        let Some(mtmp) = self.engulfer() else {
            return;
        };
        if self.mdat(mtmp).is_some_and(digests) {
            let view = self.monster_view(mtmp);
            let line = Messages::engulfer_opens_mouth(&view, self.blind(), self.locale);
            say(events, &line);
        }
        // gives "you get regurgitated" or "you get expelled from <mon>"
        self.expels(mtmp, None, true, events);
    }
}

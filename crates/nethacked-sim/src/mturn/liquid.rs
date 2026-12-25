//! A monster in water or lava (T2; C mon.c `minliquid`, `minliquid_core`,
//! potion.c `split_mon`).

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    breathless, can_teleport, cant_drown, is_clinger, is_floater, is_flyer, likes_lava,
};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::{InLava, Messages, OnFire};
use nethacked_types::{AttackType, Tile};

use crate::events::GameEvent;
use crate::mdeath::{Dying, XKILL_NOMSG};
use crate::monmove::{RLOC_MSG, RLOC_NOMSG};
use crate::world::{say, SimulationWorld};

/// Where the monster is, as C `minliquid_core` asks.
#[derive(Debug, Clone, Copy)]
struct Liquid {
    inpool: bool,
    inlava: bool,
    infountain: bool,
}

impl SimulationWorld {
    /// C `minliquid(mon)`: what water or lava does to `mon`. True when it
    /// died. `mon_moving` is C's `svc.context.mon_moving`: a death in the
    /// monsters' turn is `mondied`, one of the hero's doing `xkilled`.
    // C: mon.c minliquid
    pub(crate) fn minliquid(
        &mut self,
        mon: ActorId,
        mon_moving: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // set up flag for mondead() and xkilled(); it ends with this call
        let m = &self.arena.actors[mon];
        let sad = m.is_tame && !self.canseemon(m);
        self.minliquid_core(mon, Dying::in_liquid(sad, mon_moving), events)
    }

    /// C `minliquid_core(mon)`: a gremlin divides (`rn2(3)`), an iron golem
    /// rusts (`rn2(5)`), lava burns, water drowns or the monster teleports
    /// away, an eel on land loses points.
    // C: mon.c minliquid_core
    fn minliquid_core(&mut self, mon: ActorId, dying: Dying, events: &mut Vec<GameEvent>) -> bool {
        let Some(ptr) = self.mdat(mon).cloned() else {
            return false;
        };
        let at = self.arena.actors[mon].coord;
        let aloft = is_flyer(&ptr) || is_floater(&ptr);
        let tile = self.level.get_tile(at);
        let waterwall = tile.is_waterwall();
        let here = Liquid {
            // nothing is above the surface on the Plane of Water
            inpool: self.is_pool(at) && (!aloft || self.is_waterlevel()),
            inlava: tile.is_lava() && !aloft,
            infountain: matches!(tile, Tile::Fountain { .. }),
        };
        // flying keeps the hero's steed out of the liquid, but not out of a wall of it
        let aloft_rider = self.flying() || self.levitation();
        if self.usteed() == Some(mon) && aloft_rider && !waterwall {
            return false;
        }
        let wet = here.inpool || here.infountain;
        if ptr.id == Some(M::GREMLIN) && wet && self.rn2(3) != 0 {
            if self
                .split_mon(mon, None, dying.mon_moving, events)
                .is_some()
            {
                self.dryup(at, false, events);
            }
            if here.inpool {
                self.pack_in_water(mon, events);
            }
            return false;
        }
        if ptr.id == Some(M::IRON_GOLEM) && here.inpool && self.rn2(5) == 0 {
            return self.golem_rusts(mon, dying, events);
        }
        if here.inlava {
            if !is_clinger(&ptr) && !likes_lava(&ptr) {
                return self.in_lava(mon, &ptr, dying, events);
            }
        } else if here.inpool || waterwall {
            if (waterwall || !is_clinger(&ptr)) && !cant_drown(&ptr) {
                return self.in_water(mon, &ptr, dying, events);
            }
        } else if ptr.glyph == ';' && !self.is_waterlevel() && !breathless(&ptr) {
            // but eels have a difficult time outside; as mhp gets lower,
            // the rate of further loss slows down
            let hp = self.arena.actors[mon].hp;
            if hp > 1 && self.rn2(hp) > self.rn2(8) {
                self.arena.actors[mon].hp -= 1;
            }
            self.monflee(mon, 2, false, false, events);
        }
        false
    }

    /// An iron golem in water rusts: `d(2, 6)` points, off its maximum too.
    // C: mon.c minliquid_core
    fn golem_rusts(&mut self, mon: ActorId, dying: Dying, events: &mut Vec<GameEvent>) -> bool {
        let dam = self.d(2, 6);
        if self.cansee(self.arena.actors[mon].coord) {
            say(
                events,
                &Messages::mon_rusts(&self.monster_view(mon), self.locale),
            );
        }
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.saturating_sub(dam);
        if m.max_hp > dam {
            m.max_hp -= dam;
        }
        if m.hp == 0 {
            self.mondied_as(mon, dying, events);
            if self.arena.actors.get(mon).is_none_or(|m| m.hp == 0) {
                return true;
            }
        }
        self.pack_in_water(mon, events);
        false
    }

    /// C `water_damage_chain(mtmp->minvent, FALSE)`.
    fn pack_in_water(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let pack = self.minvent(mon);
        self.water_damage_chain(&pack, false, events);
    }

    /// Lava: one that can teleports away; else it burns up, or a fire
    /// resistant one loses a point; a survivor is moved away.
    // C: mon.c minliquid_core
    fn in_lava(
        &mut self,
        mon: ActorId,
        ptr: &MonsterDef,
        dying: Dying,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if can_teleport(ptr) && !self.tele_restrict(mon, events) && self.rloc(mon, RLOC_MSG, events)
        {
            return false;
        }
        let seen = self.cansee(self.arena.actors[mon].coord);
        if !self.resists_elem(mon, Prop::FireRes) {
            if seen {
                let how = in_lava(ptr);
                say(
                    events,
                    &Messages::mon_in_lava(&self.monster_view(mon), how, self.locale),
                );
            }
            if dying.mon_moving {
                self.mondead_as(mon, dying, events); // no corpse
            } else {
                self.xkilled_as(mon, XKILL_NOMSG, dying.be_sad, events);
            }
        } else {
            let m = &mut self.arena.actors[mon];
            m.hp = m.hp.saturating_sub(1);
            let how = if m.hp == 0 {
                InLava::Surrenders
            } else {
                InLava::BurnsSlightly
            };
            if seen {
                say(
                    events,
                    &Messages::mon_in_lava(&self.monster_view(mon), how, self.locale),
                );
            }
            if how == InLava::Surrenders {
                self.mondead_as(mon, dying, events); // no corpse
            }
        }
        self.survivor_moves_away(mon, RLOC_MSG, true, events)
    }

    /// Water: one that can teleports away; else it drowns; a survivor is
    /// moved away.
    // C: mon.c minliquid_core
    fn in_water(
        &mut self,
        mon: ActorId,
        ptr: &MonsterDef,
        dying: Dying,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if can_teleport(ptr) && !self.tele_restrict(mon, events) && self.rloc(mon, RLOC_MSG, events)
        {
            return false;
        }
        if self.cansee(self.arena.actors[mon].coord) {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::mon_drowns(&view, !dying.mon_moving, self.locale),
            );
        }
        if self.engulfing_u(mon) {
            let line = Messages::engulfer_sinks(&self.monster_view(mon), self.locale);
            say(events, &line);
        }
        if dying.mon_moving {
            self.mondied_as(mon, dying, events); // ok to leave corpse despite water
        } else {
            self.xkilled_as(mon, XKILL_NOMSG, dying.be_sad, events);
        }
        self.survivor_moves_away(mon, RLOC_NOMSG, false, events)
    }

    /// A monster that lived (it was saved) leaves the liquid, unless it is in
    /// the air now, or likes the lava it is in. True when it died.
    // C: mon.c minliquid_core
    fn survivor_moves_away(
        &mut self,
        mon: ActorId,
        flags: u32,
        lava: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.arena.actors.get(mon).is_none_or(|m| m.hp == 0) {
            return true;
        }
        let stays = self.m_in_air(mon) || (lava && self.mdat(mon).is_some_and(likes_lava));
        if stays {
            return false;
        }
        if lava {
            let (pack, at) = (self.minvent(mon), self.arena.actors[mon].coord);
            self.fire_damage_chain(&pack, false, false, at, events);
        } else {
            self.pack_in_water(mon, events);
        }
        if !self.rloc(mon, flags, events) {
            self.deal_with_overcrowding(mon, events);
        }
        false
    }

    /// C `split_mon(mon, mtmp)`: a gremlin divides, or a mold that the heat
    /// of `heater` fed; the clone takes half of its hit points and half of
    /// its maximum. The clone, if any. For the hero, [`Self::split_hero`].
    // C: potion.c split_mon
    pub(crate) fn split_mon(
        &mut self,
        mon: ActorId,
        heater: Option<ActorId>,
        mon_moving: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let m = &mut self.arena.actors[mon];
        m.hp = m.hp.min(m.max_hp); // sanity precaution
        if m.hp <= 1 {
            return None;
        }
        let clone = self.clone_mon(mon, None, mon_moving, events)?;
        let half = self.arena.actors[mon].max_hp / 2;
        self.arena.actors[clone].max_hp = half;
        self.arena.actors[mon].max_hp -= half;
        if self.canspotmon(&self.arena.actors[mon]) {
            let by = heater.map(|m| (m != self.player_id).then(|| self.monster_view(m)));
            let heat = by.as_ref().map(Option::as_ref);
            let line = Messages::mon_multiplies(&self.monster_view(mon), heat, self.locale);
            say(events, &line);
        }
        Some(clone)
    }
}

/// What lava does: `on_fire` of the monster's first attack, as
/// `minliquid_core` reads it (mon.c:1025-1031).
// C: mon.c minliquid_core
fn in_lava(ptr: &MonsterDef) -> InLava {
    // the first attack, or C's AT_NONE; only AT_HUGS tells, and "being
    // roasted" burns to a crisp too
    let aatyp = ptr.attacks.first().map_or(AttackType::Passive, |a| a.at);
    match crate::elements::on_fire(Some(ptr), aatyp) {
        OnFire::Boiling => InLava::BoilsAway,
        OnFire::Melting => InLava::MeltsAway,
        _ => InLava::BurnsToACrisp,
    }
}

//! Blows that send their target through the air: a joust and a martial
//! artist's stagger (C uhitm.c `hmon_hitmon_jousting`,
//! `hmon_hitmon_stagger`, `mhurtle_to_doom`).

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::mondata::{bigmonst, thick_skinned};
use nethacked_i18n::Messages;
use nethacked_types::Skill;

use super::HitData;
use crate::events::GameEvent;
use crate::monmove::gait::gait;
use crate::ray::exclam;
use crate::weapon::WeaponObj;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// `mon`, on the level or, just knocked off it, first of those on their
    /// way (C `mon->mx == 0`).
    pub(super) fn struck_record(&mut self, mon: ActorId) -> Option<&mut ActorRecord> {
        match self.arena.actors.get(mon).is_some() {
            true => self.arena.actors.get_mut(mon),
            false => self.migrating.first_mut().map(|m| &mut m.actor),
        }
    }

    /// Does `f` to the monster `m_id`, on its way to another level, as an
    /// actor off the map: C goes on with the struct that `migrating_mons` has.
    // C: part of uhitm.c hmon_hitmon
    pub(super) fn with_migrant(&mut self, m_id: u32, f: impl FnOnce(&mut Self, ActorId)) {
        let place = |w: &Self| w.migrating.iter().position(|m| m.actor.mon.m_id == m_id);
        let Some(i) = place(self) else {
            return;
        };
        let mut actor = self.migrating[i].actor.clone();
        // the count of its segments, not a worm of this level
        let wormno = std::mem::take(&mut actor.mon.wormno);
        let birth = actor.mon.birth;
        let mon = self.arena.spawn_actor(actor);
        f(self, mon);
        if let (Some(mut actor), Some(i)) = (self.arena.destroy_actor(mon), place(self)) {
            (actor.mon.wormno, actor.mon.birth) = (wormno, birth);
            self.migrating[i].actor = actor;
        }
    }

    /// Whether the monster `m_id` has left the level alive.
    pub(super) fn is_on_its_way(&self, m_id: u32) -> bool {
        self.migrating.iter().any(|m| m.actor.mon.m_id == m_id)
    }

    /// C `hmon_hitmon_jousting`: the lance `obj` throws `mon` back, and may
    /// break.
    // not modelled: `first_weapon_hit`, a livelog line (M8)
    // C: uhitm.c hmon_hitmon_jousting
    pub(super) fn hmon_hitmon_jousting(
        &mut self,
        hmd: &mut HitData,
        mon: ActorId,
        obj: &WeaponObj,
        events: &mut Vec<GameEvent>,
    ) {
        let wielded = self.uwep() == Some(obj.id);
        hmd.dmg += self.d(2, if wielded { 10 } else { 2 }) as i32;
        let m = &self.arena.actors[mon];
        let end = match self.canseemon(m) {
            true => exclam(hmd.dmg),
            false => ".",
        };
        let line = Messages::you_joust(&self.mon_nam(m), end, self.locale);
        say(events, &line);
        if hmd.jousting < 0 {
            // (must be either primary or secondary weapon to get here)
            self.set_twoweap(false);
            if wielded {
                self.uwepgone(events); // set unweapon
            }
            let lance = self.yname2_observe(obj.id);
            say(events, &Messages::lance_shatters(&lance, self.locale));
            // minor side-effect: broken lance won't split puddings
            self.useup(obj.id);
        }
        hmd.already_killed = self.mhurtle_to_doom(mon, hmd.dmg, events);
        hmd.hittxt = true;
    }

    /// C `hmon_hitmon_stagger`: a VERY small chance of stunning the opponent
    /// if unarmed.
    // C: uhitm.c hmon_hitmon_stagger
    pub(super) fn hmon_hitmon_stagger(
        &mut self,
        hmd: &mut HitData,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        let skill = self.hero.skills.level(Skill::BareHanded) as u32;
        let weak = self.rnd(100) < skill;
        let light = |d: &&nethacked_data::MonsterDef| !bigmonst(d) && !thick_skinned(d);
        let Some(gait) = self.mdat(mon).filter(light).map(gait) else {
            return;
        };
        if !weak {
            return;
        }
        if self.canspotmon(&self.arena.actors[mon]) {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::staggers_from_strike(&view, gait, self.locale),
            );
        }
        hmd.already_killed = self.mhurtle_to_doom(mon, hmd.dmg, events);
        hmd.hittxt = true;
    }

    /// C `mhurtle_to_doom`: a joust or martial arts punch is knocking the
    /// target back; that might kill it (via trap) before `known_hitum` has a
    /// chance to do so. Whether it did.
    // C: uhitm.c mhurtle_to_doom
    fn mhurtle_to_doom(&mut self, mon: ActorId, tmp: i32, events: &mut Vec<GameEvent>) -> bool {
        // only hurtle if pending physical damage isn't going to kill mon
        if tmp >= self.arena.actors[mon].hp as i32 {
            return false;
        }
        let id = self.arena.actors[mon].mon.m_id;
        let (dx, dy) = self.hero_aim();
        self.mhurtle(mon, dx, dy, 1, events);
        self.deadmonster(mon) && !self.is_on_its_way(id)
    }
}

//! Turning to stone: C uhitm.c `do_stone_u`, `do_stone_mon`; mon.c
//! `monstone`, `mon_to_stone`; trap.c `minstapetrify`.

use nethacked_arena::{ActorId, ActorSex, ItemId};
use nethacked_data::mondata::{is_golem, is_neuter, unique_corpstat, verysmall};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_data::{ItemKindId as K, Prop};
use nethacked_i18n::Messages;
use nethacked_types::{Attack, DamageType as D};

use crate::events::GameEvent;
use crate::mdeath::{NO_NC_FLAGS, XKILL_NOMSG};
use crate::mhitm_ad::MhitmData;
use crate::mkobj::CorpstatFlags;
use crate::mon_types::MAttk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `do_stone_mon(magr, mattk, mdef, mhm)`: a monster's stoning touch
    /// on another.
    // C: uhitm.c do_stone_mon
    pub(super) fn do_stone_mon_port(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        // may die from the acid if it eats a stone-curing corpse
        if !self.munstone(mdef, false, events) {
            if self.poly_when_stoned(mdef) {
                let _ = self.mon_to_stone(mdef, events);
                mhm.damage = 0;
                return;
            }
            if self.mon_resists_elem(mdef, Prop::StoneRes) {
                mhm.damage = i32::from(mattk.ad != D::Stone);
                return;
            }
            if self.attack.vis && self.canseemon(&self.arena.actors[mdef]) {
                let view = self.monster_view(mdef);
                say(events, &Messages::mon_turns_to_stone(&view, self.locale));
            }
            self.monstone_port(mdef, events);
        }
        // C post_stone:
        mhm.done = true;
        if !self.deadmonster(mdef) {
            mhm.hitflags = MAttk::MISS;
            return;
        }
        if self.arena.actors[mdef].tameness > 0 && !self.attack.vis {
            say(events, Messages::peculiarly_sad_feeling(self.locale));
        }
        let grew = self.grow_up(magr, Some(mdef), events).is_some();
        mhm.hitflags = MAttk::DEF_DIED | if grew { MAttk::MISS } else { MAttk::AGR_DIED };
    }

    /// C `minstapetrify(mon, byplayer)`: unless it resists, a monster turns
    /// to stone at once; the hero's doing (`byplayer`) is her kill.
    // C: trap.c minstapetrify
    pub fn minstapetrify(&mut self, mon: ActorId, byplayer: bool, events: &mut Vec<GameEvent>) {
        if self.resists_elem(mon, Prop::StoneRes) {
            return;
        }
        if self.poly_when_stoned(mon) {
            self.mon_to_stone(mon, events);
            return;
        }
        if !self.vamp_stone(mon, events) {
            return;
        }
        // give a "<mon> is slowing down" message and also remove intrinsic
        // speed (comparable to similar effect on the hero)
        self.mon_adjust_speed(mon, -3, None, events);
        if self.cansee(self.arena.actors[mon].coord) {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::mon_turns_to_stone_quietly(&view, self.locale),
            );
        }
        if byplayer {
            self.attack.stoned = true;
            self.xkilled(mon, XKILL_NOMSG, events);
        } else {
            self.monstone(mon, events);
        }
    }

    /// C `mon_to_stone(mtmp)`: a golem other than a stone golem becomes
    /// one. True when `newcham` changed it.
    // C: mon.c mon_to_stone
    pub fn mon_to_stone(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        if !self.mon_data(mtmp).is_some_and(is_golem) {
            return false; // C: impossible("Can't polystone %s!")
        }
        let seen = |w: &Self| w.canseemon(&w.arena.actors[mtmp]);
        if seen(self) {
            let view = self.monster_view(mtmp);
            say(events, &Messages::solidifies(&view, self.locale));
        }
        let mut all = self.ruleset.monsters.iter();
        let to = all.position(|d| d.id == Some(Pm::STONE_GOLEM));
        let changed = self.newcham(mtmp, to, NO_NC_FLAGS, self.attack.mon_moving, events);
        if changed && seen(self) {
            // C an(pmname(mtmp->data, Mgender(mtmp)))
            let name = self
                .mon_data(mtmp)
                .map_or_else(String::new, |d| d.name.clone());
            let text = Messages::now_its(&nethacked_i18n::grammar::an(&name), self.locale);
            say(events, &text);
        } else if !changed && seen(self) {
            say(events, Messages::returns_to_normal(self.locale));
        }
        changed
    }

    /// C `monstone(mdef)`: the monster dies as a statue that holds its pack,
    /// or, a tiny one, half the time as a rock.
    // C: mon.c monstone
    pub(crate) fn monstone_port(&mut self, mdef: ActorId, events: &mut Vec<GameEvent>) {
        // vampshifter reverts to vampire; also used to unshift shape-changed
        // sandestin
        if !self.vamp_stone(mdef, events) {
            return;
        }
        let at = self.arena.actors[mdef].coord;
        self.arena.actors[mdef].hp = 0; // in case caller hasn't done this
        self.lifesaved_monster(mdef, events);
        if !self.deadmonster(mdef) {
            return;
        }
        self.arena.actors[mdef].mon.mtrapped = false; // (see m_detach)
        let Some(pd) = self.mon_data(mdef).cloned() else {
            return;
        };
        let common = u32::from(pd.frequency > 2);
        let otmp = if !verysmall(&pd) || self.rn2(2 + common) == 0 {
            self.stone_statue(mdef, &pd, events)
        } else {
            self.mksobj_at(K::ROCK, at, true, false)
        };
        self.stackobj(otmp, events);
        // not modelled: unmap_object and newsym (display)
        let wasinside = self.engulfing_u(mdef);
        self.mondead(mdef, events);
        if wasinside && nethacked_data::mondata::digests(&pd) {
            let (jump, name) = (self.u_locomotion("jump"), self.obj_name_observe(otmp));
            let line = Messages::through_an_opening(&jump, name.obj(), self.locale);
            say(events, &line);
        }
    }

    /// monstone's statue: the pack goes in it, but a boulder and what
    /// resists falls out.
    // C: mon.c monstone
    fn stone_statue(
        &mut self,
        mdef: ActorId,
        pd: &nethacked_data::MonsterDef,
        events: &mut Vec<GameEvent>,
    ) -> ItemId {
        let at = self.arena.actors[mdef].coord;
        let mut oldminvent = Vec::new();
        // C `while ((obj = mdef->minvent) != 0)`: the head of the chain
        while let Some(obj) = self.minvent(mdef).first().copied() {
            self.extract_from_minvent(mdef, obj, true, true, events);
            if self.otyp(obj) == Some(K::BOULDER) || self.obj_resists(obj, 0, 0) {
                if !self.flooreffects(obj, at, "fall", events) {
                    self.place_object_with(obj, at, events);
                }
            } else {
                if self.arena.items[obj].obj.lamplit {
                    self.end_burn(obj, true);
                }
                oldminvent.push(obj);
            }
        }
        let rec = self.arena.actors[mdef].clone();
        let mut spe = match rec.sex {
            Some(ActorSex::Female) => CorpstatFlags::FEMALE,
            _ if !is_neuter(pd) => CorpstatFlags::MALE,
            _ => 0, // C CORPSTAT_NONE
        };
        if unique_corpstat(pd) {
            spe |= CorpstatFlags::HISTORIC;
        }
        let flags = CorpstatFlags { init: false, spe };
        let otmp = self.mkcorpstat(K::STATUE, Some(&rec), None, Some(at), flags);
        if let Some(name) = rec.mon.mgivenname.clone() {
            self.oname(otmp, &name);
        }
        // C pushes each object on a list, then pops them into the statue
        for obj in oldminvent.into_iter().rev() {
            self.add_to_container(otmp, obj);
        }
        let owt = self.weight(otmp);
        self.arena.items[otmp].weight = owt;
        otmp
    }
}

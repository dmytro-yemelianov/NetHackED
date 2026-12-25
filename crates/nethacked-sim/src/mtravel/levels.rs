//! A monster leaves the level (V1; C dog.c `keepdogs`, `migrate_to_level`,
//! `update_mlstmv`, mon.c `migrate_mon`).

use nethacked_arena::{ActorId, ActorRecord, ActorSex, DLevel, ItemId, ItemLocation, MCoord};
use nethacked_data::attack_tables::MAX_NUM_WORMS;
use nethacked_data::mflags::M2_STALK;
use nethacked_data::mondata::{emits_light, humanoid, is_rider};
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::{monnam::monnam_cap, LeashLine, Messages};
use nethacked_types::{BranchId, Coord};

use super::{migr, MON_MIGRATING};
use crate::dungeon::d_level;
use crate::events::GameEvent;
use crate::makemon::STRAT_WAITFORU;
use crate::mon_types::MonList;
use crate::mtrap::mintrapflags;
use crate::shk::on_level;
use crate::world::{say, SimulationWorld};

/// Column 0: C's `mx == 0`, a monster that is not on the map.
pub(super) fn off_map() -> Coord {
    Coord::new_unchecked(0, 0)
}

/// C `helpless(mon)` (monst.h:251): asleep or unable to move.
pub(crate) fn helpless(m: &ActorRecord) -> bool {
    m.mon.msleeping || !m.mon.mcanmove
}

impl SimulationWorld {
    /// C `keepdogs(pets_only)` (dog.c:789): who comes along when the hero
    /// leaves the level: a pet or a stalker next to her that can move and has
    /// noticed her (`pets_only`: every pet, whatever it does). They leave the
    /// map and wait in the list this gives, C's `gm.mydogs`, the first to
    /// arrive first; those that must stay reachable go to `migrating_mons`.
    // C: dog.c keepdogs
    pub fn keepdogs(&mut self, pets_only: bool, events: &mut Vec<GameEvent>) -> Vec<ActorId> {
        let mut mydogs = Vec::new();
        for mon in self.fmon() {
            if self.arena.actors[mon].hp == 0 {
                continue;
            }
            if pets_only {
                if self.arena.actors[mon].tameness == 0 {
                    continue;
                }
                self.arena.actors[mon].mon.mtrapped = false;
                self.finish_meating(mon);
                let m = &mut self.arena.actors[mon].mon;
                (m.msleeping, m.mfrozen, m.mcanmove) = (false, 0, true);
            }
            let hero = self.hero_coord();
            let near = self.monnear(mon, hero) && self.levl_follower(mon);
            let m = &self.arena.actors[mon];
            let wiz = self.hero_has_amulet() && m.mon.iswiz;
            let able = !helpless(m) || self.is_usteed(mon);
            if (near || wiz) && able && m.mon.mstrategy & STRAT_WAITFORU == 0 {
                if self.keepdog(mon, events) {
                    mydogs.insert(0, mon);
                } else if self.arena.actors[mon].mon.mleashed {
                    let humanoid = self.mdat(mon).is_some_and(humanoid);
                    let female = self.arena.actors[mon].sex == Some(ActorSex::Female);
                    self.leash_says(LeashLine::ComesLoose { humanoid, female }, events);
                    self.m_unleash(mon, false, events);
                }
            } else if self.keep_mon_accessible(mon) {
                let here = (self.current_branch, self.depth);
                self.migrate_to_level(mon, here, (migr::EXACT_XY, None), events);
            } else if self.arena.actors[mon].mon.mleashed {
                // the quest leader ejects her while a leashed pet isn't next to her
                let who = monnam_cap(&self.monster_view(mon), self.locale);
                self.leash_says(LeashLine::MonGoesSlack(&who), events);
                self.m_unleash(mon, false, events);
            }
        }
        mydogs
    }

    /// One follower of `keepdogs`: whether it comes along. One that eats or
    /// is trapped stays with its line, and one that carries the Amulet.
    // C: dog.c keepdogs
    fn keepdog(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        if self.arena.actors[mon].mon.mtrapped {
            self.mintrap(mon, mintrapflags::NO_TRAP_FLAGS, events);
        }
        let m = &self.arena.actors[mon];
        if self.is_usteed(mon) {
            (
                self.arena.actors[mon].mon.mtrapped,
                self.arena.actors[mon].mon.meating,
            ) = (false, 0);
            self.mdrop_special_objs(mon, events);
        } else if m.mon.meating != 0 || m.mon.mtrapped {
            if self.canseemon(m) {
                let line = Messages::still_busy(&self.mon_nam(m), m.mon.meating != 0, self.locale);
                say(events, &line);
            }
            return false;
        } else if self.mon_has_amulet(mon) {
            if self.canseemon(m) {
                let line = Messages::seems_disoriented(&self.mon_nam(m), self.locale);
                say(events, &line);
            }
            return false;
        }
        let num_segs = self.mon_leave(mon);
        self.relmon(mon, Some(MonList::MyDogs));
        let m = &mut self.arena.actors[mon];
        m.coord = off_map();
        m.mon.wormno = num_segs;
        m.mon.mlstmv = self.scheduler.turn as i64;
        true
    }

    /// C `levl_follower(mtmp)` (mondata.c:1211): whether `mon` would follow
    /// the hero to another level: her steed, a pet, the Wizard without the
    /// Amulet, and a stalker that does not flee unless she has the Amulet.
    // C: mondata.c levl_follower
    pub fn levl_follower(&self, mon: ActorId) -> bool {
        if self.is_usteed(mon) {
            return true;
        }
        let m = &self.arena.actors[mon];
        if m.mon.iswiz && self.mon_has_amulet(mon) {
            return false;
        }
        if m.tameness > 0 || m.mon.iswiz || self.is_fshk(mon) {
            return true;
        }
        let stalks = self.mdat(mon).is_some_and(|d| d.flags2 & M2_STALK != 0);
        stalks && (!m.is_fleeing || self.hero_has_amulet())
    }

    /// C `keep_mon_accessible(mon)` (dog.c:768): the Wizard, and a
    /// shopkeeper, priest or guard away from the level of his shop, temple or
    /// vault, stay on `migrating_mons` when the hero leaves the level.
    // C: dog.c keep_mon_accessible
    fn keep_mon_accessible(&self, mon: ActorId) -> bool {
        let (m, here) = (&self.arena.actors[mon].mon, self.u_uz());
        let away = |home: Option<&DLevel>| home.is_some_and(|l| !on_level(&here, l));
        m.iswiz
            || (m.isshk && away(m.eshk.as_ref().map(|e| &e.shoplevel)))
            || (m.ispriest && away(m.epri.as_ref().map(|e| &e.shrlevel)))
            || (m.isgd && away(m.egd.as_ref().map(|e| &e.gdlevel)))
    }

    /// C `mon_leave(mtmp)` (dog.c:729): what is settled before `mon` leaves
    /// the level; the number of its tail's segments, which `wormno` holds
    /// while it is away (so at most `MAX_NUM_WORMS - 1`).
    // C: dog.c mon_leave
    fn mon_leave(&mut self, mon: ActorId) -> u8 {
        for obj in self.arena.items_carried_by(mon) {
            self.picked_container(obj); // dog.c:737
            self.arena.items[obj].obj.no_charge = false;
        }
        self.set_residency(mon, true); // dog.c:744
        if self.arena.actors[mon].mon.wormno == 0 {
            return 0;
        }
        // a long worm's tail goes before it; the head stays on its square
        let cnt = self.count_wsegs(mon);
        self.wormgone(mon);
        cnt.min(MAX_NUM_WORMS - 1) as u8
    }

    /// C `migrate_to_level(mtmp, tolev, xyloc, cc)` (dog.c:887): `mon` and
    /// its pack go to `migrating_mons`, bound for `to`; `xyloc` (a `MIGR_*`
    /// code) and `cc` (else its square) say where it will arrive.
    // C: dog.c migrate_to_level
    pub fn migrate_to_level(
        &mut self,
        mon: ActorId,
        to: (BranchId, usize),
        at: (i16, Option<Coord>),
        events: &mut Vec<GameEvent>,
    ) {
        self.migrate(mon, to, at, false, events);
    }

    /// [`Self::migrate_to_level`]; with `stays` its actor is still in the arena for a caller
    /// that goes on with it, until [`Self::migrants_leave`].
    // C: dog.c migrate_to_level
    pub(crate) fn migrate(
        &mut self,
        mon: ActorId,
        to: (BranchId, usize),
        (xyloc, cc): (i16, Option<Coord>),
        stays: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if self.arena.actors[mon].mon.mleashed {
            self.arena.actors[mon].tameness -= 1;
            self.m_unleash(mon, true, events);
        }
        let at = self.arena.actors[mon].coord;
        let light = self.mdat(mon).is_some_and(|d| emits_light(d) != 0);
        let num_segs = self.mon_leave(mon);
        self.relmon_staying(mon, Some(MonList::Migrating), stays);
        let here = (self.current_branch, self.depth);
        let uz = self.u_uz();
        let up = self.depth(d_level(to)) < self.depth(uz);
        let in_w_tower = self.In_W_tower(at.x as i32, at.y as i32, uz);
        let xyflags = i16::from(up) | (i16::from(in_w_tower) << 1);
        // `relmon` put it at the head of `migrating`
        let Some(mig) = self.migrating.first_mut() else {
            return;
        };
        mig.actor.mon.mstate |= MON_MIGRATING;
        mig.actor.mon.wormno = num_segs;
        mig.actor.mon.mlstmv = self.scheduler.turn as i64;
        mig.mux = to.0;
        mig.muy = to.1;
        mig.mtrack2 = here;
        mig.mtrack1 = MCoord {
            x: cc.unwrap_or(at).x as i16,
            y: cc.unwrap_or(at).y as i16,
        };
        mig.mtrack0 = MCoord {
            x: xyloc,
            y: xyflags,
        };
        if stays {
            mig.stays = Some(mon);
            let answers = &mut self.arena.actors[mon];
            *answers = mig.actor.clone();
            answers.mon.wormno = 0; // C's is the count of its segments by now
            answers.mon.mw = None; // in the pack that went along
        }
        if light {
            self.vision_recalc();
        }
    }

    /// `mon` leaves the arena, its pack is on no level (C: `relmon` takes it
    /// off `fmon`, and its `minvent` goes along).
    pub(crate) fn unlink_mon(&mut self, mon: ActorId) -> Option<(ActorRecord, Vec<ItemId>)> {
        let pack = self.unlink_pack(mon);
        let mut actor = self.arena.destroy_actor(mon)?;
        actor.coord = off_map();
        Some((actor, pack))
    }

    /// What `mon` carries goes away with it, in the order it has it: no box
    /// is emptied, and no timer or lamp stops.
    pub(crate) fn unlink_pack(&mut self, mon: ActorId) -> Vec<ItemId> {
        let pack = self.arena.items_carried_by(mon);
        for &obj in &pack {
            self.arena.items[obj].location = ItemLocation::Migrating;
        }
        pack
    }

    /// The pack of one that is gone from `migrating_mons` is gone too.
    // C: part of mkobj.c discard_minvent
    pub(crate) fn discard_pack(&mut self, pack: Vec<ItemId>) {
        for obj in pack {
            if self.arena.items.contains_key(obj) {
                self.obj_extract_self(obj);
                self.obfree(obj);
            }
        }
    }

    /// C `migrate_mon(mtmp, target_lev, xyloc)` (mon.c:3843): one on the map
    /// lets go of the hero and drops what it may not take along first.
    // C: mon.c migrate_mon
    pub fn migrate_mon(
        &mut self,
        mon: ActorId,
        to: (BranchId, usize),
        xyloc: i16,
        events: &mut Vec<GameEvent>,
    ) {
        self.lets_go_before_it_migrates(mon, events);
        self.migrate_to_level(mon, to, (xyloc, None), events);
    }

    /// The start of `migrate_mon`: one that failed to arrive has done this before.
    // C: mon.c migrate_mon
    pub(super) fn lets_go_before_it_migrates(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.arena.actors[mon].coord.x != 0 {
            self.unstuck(mon, events);
            self.mdrop_special_objs(mon, events);
        }
    }

    /// C `ok_to_obliterate(mtmp)` (mon.c:3864): whether the endgame may wipe
    /// `mon` out to make room: not the Wizard, a Rider, a minion, a priest, a
    /// shopkeeper, the one that holds the hero, or her steed.
    // C: mon.c ok_to_obliterate
    pub fn ok_to_obliterate(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon];
        let mdat = self.mdat(mon);
        !(mdat.is_some_and(|d| d.id == Some(M::WIZARD_OF_YENDOR) || is_rider(d))
            || m.mon.isminion
            || m.mon.ispriest
            || m.mon.isshk
            || self.plight.ustuck == Some(mon)
            || self.is_usteed(mon))
    }

    /// C `discard_migrations()` (dog.c:938): on the way into the endgame, the
    /// monsters bound for the levels left behind are gone, with their packs;
    /// the Wizard and those bound for the endgame stay.
    // the light of one that emits it (`del_light_source`) shines for actors
    // on the map alone
    // C: dog.c discard_migrations
    pub fn discard_migrations(&mut self) {
        let endgame = |b: BranchId| b == BranchId::ElementalPlanes;
        let away = std::mem::take(&mut self.migrating);
        let (keep, gone): (Vec<_>, Vec<_>) = away
            .into_iter()
            .partition(|m| m.actor.mon.iswiz || endgame(m.mux));
        self.migrating = keep;
        for mm in gone {
            self.discard_pack(mm.pack);
        }
        // objects get similar treatment, contents too
        let away = std::mem::take(&mut self.carry.migrating_objs);
        let (keep, gone): (Vec<_>, Vec<_>) = away
            .into_iter()
            .partition(|m| endgame(crate::teleport::goto::branch_of(m.dst.0)));
        self.carry.migrating_objs = keep;
        for entry in gone {
            self.dealloc_obj(entry.item);
        }
    }

    /// C `update_mlstmv()` (dog.c:295): before the level is stored, each of
    /// its monsters remembers this turn, to catch up when the hero comes back.
    // C: dog.c update_mlstmv
    pub fn update_mlstmv(&mut self) {
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            if m.hp > 0 && m.coord.x != 0 {
                self.set_mon_lastmove(mon);
            }
        }
    }

    /// C `set_mon_lastmove(mtmp)` (dog.c:287).
    // C: dog.c set_mon_lastmove
    pub fn set_mon_lastmove(&mut self, mon: ActorId) {
        self.arena.actors[mon].mon.mlstmv = self.scheduler.turn as i64;
    }
}

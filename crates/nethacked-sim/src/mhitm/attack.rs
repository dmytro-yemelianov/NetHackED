//! A monster attacks another (C mhitm.c `mattackm`); its attacks that are
//! not blows by hand are in `special.rs`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::items::Material;
use nethacked_data::mondata::{is_elf, is_orc, touch_petrifies, unique_corpstat, unsolid};
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::monnam::{a_monnam, mon_nam, noname_monnam, Article};
use nethacked_i18n::{makeplural, Messages};
use nethacked_types::{Attack, AttackType as At, DamageType as Ad};

use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::mgear::{NEED_HTH_WEAPON, NEED_WEAPON};
use crate::mhitu::getmattk::NATTK;
use crate::mon_types::MAttk;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::world::{say, SimulationWorld};

/// What one slot of `mattackm`'s loop did: C's `continue`, a `return` from
/// inside the `switch`, or the end of the `switch` with its `strike`, `attk`
/// and `mwep`.
pub(super) enum Slot {
    Skip,
    Return(MAttk),
    Made {
        strike: bool,
        attk: bool,
        mwep: Option<ItemId>,
    },
}

impl Slot {
    /// An attack made in reach, a hit or not (C `attk = 1`).
    fn made(strike: bool, mwep: Option<ItemId>) -> Slot {
        Slot::Made {
            strike,
            attk: true,
            mwep,
        }
    }
}

/// The locals of `mattackm` that live across its slots: the to-hit `tmp`,
/// the results so far and whether any attack hit.
pub(super) struct Round {
    pub(super) tmp: i32,
    pub(super) res: [MAttk; NATTK],
    pub(super) struck: bool,
}

impl SimulationWorld {
    /// C `mattackm(magr, mdef)` (mhitm.c): `magr` makes all its attacks on
    /// `mdef`; the `M_ATTK_*` bits say what happened. The caller sets
    /// `bhitpos` to the square aimed at: a slot after the first is skipped
    /// when `mdef` is no longer there.
    // not modelled: a steed as the defender (u.usteed, M7)
    // C: mhitm.c mattackm
    pub fn mattackm(&mut self, magr: ActorId, mdef: ActorId, events: &mut Vec<GameEvent>) -> MAttk {
        if self.arena.actors.get(magr).is_none() || self.arena.actors.get(mdef).is_none() {
            return MAttk::MISS;
        }
        if self.mon_helpless(magr) {
            return MAttk::MISS;
        }
        let Some(tmp) = self.mattackm_to_hit(magr, mdef, events) else {
            return MAttk::MISS;
        };
        self.attack.vis = self.mattackm_vis(magr, mdef);
        // the monster has moved this turn, even when its attack comes out of
        // sequence
        self.arena.actors[magr].mon.mlstmv = self.scheduler.turn as i64;
        // whether a mind flayer uses all its tentacles on a headless target
        self.attack.skipdrin = false;
        let mut r = Round {
            tmp,
            res: [MAttk::MISS; NATTK],
            struck: false,
        };
        for i in 0..NATTK {
            if let Some(ret) = self.mattackm_slot(magr, mdef, i, &mut r, events) {
                return ret;
            }
        }
        match r.struck {
            true => MAttk::HIT,
            false => MAttk::MISS,
        }
    }

    /// mattackm's `gv.vis`, which `mdamagem` and the handlers read: the
    /// hero sees the attacker or the defender where it is.
    // C: mhitm.c mattackm
    pub fn mattackm_vis(&self, magr: ActorId, mdef: ActorId) -> bool {
        // set up the visibility of action
        let (a, d) = (&self.arena.actors[magr], &self.arena.actors[mdef]);
        (self.cansee(a.coord) && self.canspotmon(a)) || (self.cansee(d.coord) && self.canspotmon(d))
    }

    /// C mattackm: the armour class differential, after the defender is
    /// woken and uncovered; `None` for a grid bug on a diagonal.
    // C: mhitm.c mattackm
    fn mattackm_to_hit(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> Option<i32> {
        let (pa, pd) = (self.mdat(magr), self.mdat(mdef));
        let (a, d) = (self.arena.actors[magr].coord, self.arena.actors[mdef].coord);
        // grid bugs cannot attack at an angle
        if pa.and_then(|p| p.id) == Some(M::GRID_BUG) && a.x != d.x && a.y != d.y {
            return None;
        }
        let elf_on_orc = pa.is_some_and(is_elf) && pd.is_some_and(is_orc);
        // tmp = find_mac(mdef) + magr->m_lev
        let mut tmp = self.find_mac(mdef) + self.arena.actors[magr].level as i32;
        if self.arena.actors[mdef].mon.mconf || self.mon_helpless(mdef) {
            tmp += 4;
            self.arena.actors[mdef].mon.msleeping = false;
        }
        self.mattackm_unhides(mdef, events);
        // elves hate orcs
        if elf_on_orc {
            tmp += 1;
        }
        Some(tmp)
    }

    /// C mattackm: a hidden defender comes out, and the hero who sees it is
    /// told so.
    // not modelled: newsym, the map (display)
    // C: mhitm.c mattackm
    fn mattackm_unhides(&mut self, mdef: ActorId, events: &mut Vec<GameEvent>) {
        if !self.arena.actors[mdef].mon.mundetected {
            return;
        }
        self.arena.actors[mdef].mon.mundetected = false;
        let rec = &self.arena.actors[mdef];
        if !self.canseemon(rec) || self.sensemon(rec) {
            return;
        }
        let m_id = rec.mon.m_id;
        let view = self.monster_view(mdef);
        let line = if self.unaware() {
            let justone = self.mdat(mdef).is_some_and(unique_corpstat);
            let article = if justone { Article::The } else { Article::None };
            let montype = noname_monnam(&view, article, self.locale);
            let montype = if justone {
                montype
            } else {
                makeplural(&montype)
            };
            Messages::you_dream_of(&montype, self.locale)
        } else if self.last_msg(events) == PlnMsg::HideUnder && m_id == self.attack.last_hider {
            Messages::emerges_from_hiding(&view, self.locale)
        } else if m_id == self.attack.last_hider {
            Messages::you_notice(&mon_nam(&view, self.locale), false, self.locale)
        } else {
            Messages::suddenly_notice(&a_monnam(&view, self.locale), self.locale)
        };
        say(events, &line);
    }

    /// C mattackm: slot `i` of the loop, its attack and what follows it;
    /// `Some` when `mattackm` returns.
    // C: mhitm.c mattackm
    fn mattackm_slot(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        i: usize,
        r: &mut Round,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        r.res[i] = MAttk::MISS;
        // target might no longer be there
        let there = self.attack.bhitpos.and_then(|c| self.m_at(c)) == Some(mdef);
        if i > 0 && (!there || self.deadmonster(magr) || self.deadmonster(mdef)) {
            return None;
        }
        let (mattk, _) = self.getmattk(magr, mdef, i, &r.res);
        // less verbose for a mind flayer against a creature without a head
        if self.attack.skipdrin && mattk.at == At::Tentacle && mattk.ad == Ad::DrainInt {
            return None;
        }
        let slot = match mattk.at {
            At::Weapon => match self.mattackm_weapon(magr, mdef, i, r, events) {
                Ok((mwep, hittmp)) => {
                    self.mattackm_melee(magr, mdef, i, &mattk, (mwep, hittmp), r, events)
                }
                Err(slot) => slot,
            },
            At::Claw | At::Kick | At::Bite | At::Sting | At::Touch | At::Butt | At::Tentacle => {
                self.mattackm_melee(magr, mdef, i, &mattk, (None, 0), r, events)
            }
            _ => self.mattackm_special(magr, mdef, i, &mattk, r, events),
        };
        match slot {
            Slot::Skip => None,
            Slot::Return(res) => Some(res),
            Slot::Made { strike, attk, mwep } => {
                self.mattackm_after(magr, mdef, i, (strike, attk, mwep), r, events)
            }
        }
    }

    /// C mattackm: the defender's passive response to an attack made within
    /// reach, then whether the loop goes on.
    // C: mhitm.c mattackm
    fn mattackm_after(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        i: usize,
        (strike, attk, mwep): (bool, bool, Option<ItemId>),
        r: &mut Round,
        events: &mut Vec<GameEvent>,
    ) -> Option<MAttk> {
        if attk && !r.res[i].contains(MAttk::AGR_DIED) && self.distmin_mm(magr, mdef) <= 1 {
            let mdead = (r.res[i].0 & MAttk::DEF_DIED.0) as i32;
            r.res[i] = self.passivemm(magr, mdef, strike, mdead, mwep, events);
        }
        let res = r.res[i];
        if res.contains(MAttk::DEF_DIED) || res.contains(MAttk::AGR_DIED) {
            return Some(res);
        }
        // return if the aggressor can no longer attack
        if res.contains(MAttk::AGR_DONE) || self.mon_helpless(magr) {
            return Some(res);
        }
        // the defender was knocked off the level (C mon_offmap: not MON_FLOOR)
        if self
            .arena
            .actors
            .get(mdef)
            .is_none_or(|d| d.mon.mstate != 0)
        {
            return Some(res);
        }
        if res.contains(MAttk::HIT) {
            r.struck = true; // at least one hit
        }
        None
    }

    /// C `distmin` of two monsters: the larger of the two distances; one
    /// that has left the level (C's `mx` of 0) is out of reach.
    pub(super) fn distmin_mm(&self, a: ActorId, b: ActorId) -> u32 {
        let at = |m| self.arena.actors.get(m).map(|m| m.coord);
        match (at(a), at(b)) {
            (Some(a), Some(b)) => a.chebyshev_distance(b) as u32,
            _ => u32::MAX,
        }
    }

    /// C mattackm, `AT_WEAP`: at range a throw; else the monster wields what
    /// it fights with and swings it. `Ok` with the weapon and its to-hit
    /// bonus, already added to `tmp`, when the blow goes on hand to hand.
    // C: mhitm.c mattackm
    fn mattackm_weapon(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        i: usize,
        r: &mut Round,
        events: &mut Vec<GameEvent>,
    ) -> Result<(Option<ItemId>, i32), Slot> {
        if self.distmin_mm(magr, mdef) > 1 {
            let mm = self.thrwmm(magr, mdef, events);
            let strike = self.mattackm_ranged(magr, mdef, mm, &mut r.res[i]);
            return Err(Slot::Made {
                strike,
                attk: true,
                mwep: None,
            });
        }
        let m = &self.arena.actors[magr].mon;
        if m.weapon_check == NEED_WEAPON || m.mw.is_none() {
            self.arena.actors[magr].mon.weapon_check = NEED_HTH_WEAPON;
            if self.mon_wield_item(magr, events) {
                return Err(Slot::Return(MAttk::MISS));
            }
        }
        self.possibly_unwield(magr, false, events);
        let Some(mwep) = self.arena.actors[magr].mon.mw else {
            return Ok((None, 0));
        };
        if self.attack.vis {
            self.mswingsm(magr, mdef, mwep, events);
        }
        let target = self.weapon_target(&self.arena.actors[mdef]);
        let hittmp = self
            .weapon_obj(mwep)
            .map_or(0, |o| self.hitval(&o, &target));
        r.tmp += hittmp;
        Ok((Some(mwep), hittmp))
    }

    /// C mattackm: what a ranged attack did, as far as the attacker knows;
    /// true when it is taken to have hit.
    // C: mhitm.c mattackm
    pub(super) fn mattackm_ranged(
        &self,
        magr: ActorId,
        mdef: ActorId,
        mm: MAttk,
        res: &mut MAttk,
    ) -> bool {
        let strike = mm != MAttk::MISS;
        if strike {
            // we don't really know if we hit or not; pretend we did
            *res = *res | MAttk::HIT;
        }
        if self.deadmonster(mdef) {
            *res = MAttk::DEF_DIED;
        }
        if self.deadmonster(magr) {
            *res = *res | MAttk::AGR_DIED;
        }
        strike
    }

    /// C mattackm: a blow hand to hand (claw, kick, bite, sting, touch,
    /// butt, tentacle, and the weapon after its swing): `rnd(20 + i)` against
    /// `tmp`, then `hitmm` or `missmm`.
    // C: mhitm.c mattackm
    #[allow(clippy::too_many_arguments)]
    fn mattackm_melee(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        i: usize,
        mattk: &Attack,
        (mwep, hittmp): (Option<ItemId>, i32),
        r: &mut Round,
        events: &mut Vec<GameEvent>,
    ) -> Slot {
        if mattk.at == At::Kick && self.mtrapped_in_pit(magr) {
            return Slot::Skip;
        }
        // a nymph that teleported away on the first attack: the monster may
        // still have a ranged attack
        if self.distmin_mm(magr, mdef) > 1 {
            return Slot::Skip;
        }
        // monsters with a weapon don't touch a cockatrice, unless confused
        // or under conflict
        let mconf = self.arena.actors[magr].mon.mconf;
        let petrifies = self.mdat(mdef).is_some_and(touch_petrifies);
        if !mconf
            && !self.h_or_e(Prop::Conflict)
            && mwep.is_some()
            && mattk.at != At::Weapon
            && petrifies
        {
            return Slot::made(false, mwep);
        }
        let dieroll = self.rnd(20 + i as u32) as i32;
        let strike = r.tmp > dieroll;
        // KMH -- don't accumulate to-hit bonuses
        r.tmp -= hittmp;
        if !strike {
            self.missmm(magr, mdef, mattk, events);
            return Slot::made(strike, mwep);
        }
        // an eel cannot grab an unsolid target
        if self.mdat(mdef).is_some_and(unsolid) && self.failed_grab(magr, mdef, mattk, events) {
            return Slot::made(false, mwep);
        }
        r.res[i] = self.hitmm(magr, mdef, mattk, mwep, dieroll, events);
        self.mattackm_divides(magr, mdef, i, mwep, r, events);
        Slot::made(strike, mwep)
    }

    /// C mattackm: a black or brown pudding hit with iron or metal divides.
    // C: mhitm.c mattackm
    // not modelled: a pudding this blow knocked off the level divides too, there and in
    // the hero's own blow (mhitm.c:463, uhitm.c:1625) (M7)
    fn mattackm_divides(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        i: usize,
        mwep: Option<ItemId>,
        r: &mut Round,
        events: &mut Vec<GameEvent>,
    ) {
        let pudding = matches!(
            self.mdat(mdef).and_then(|d| d.id),
            Some(M::BLACK_PUDDING | M::BROWN_PUDDING)
        );
        let material = mwep.and_then(|w| self.weapon_obj(w)).map(|o| o.material);
        let iron = matches!(material, Some(Material::Iron | Material::Metal));
        let whole = self.arena.actors.get(mdef);
        let whole = whole.is_some_and(|d| d.hp > 1 && !d.is_cancelled);
        if !pudding || !iron || !whole {
            return;
        }
        let mon_moving = self.attack.mon_moving;
        let Some(mclone) = self.clone_mon(mdef, None, mon_moving, events) else {
            return;
        };
        if self.attack.vis && self.canspotmon(&self.arena.actors[mdef]) {
            let whom = mon_nam(&self.monster_view(magr), self.locale);
            let line = Messages::divides_as_hits(&self.monster_view(mdef), &whom, self.locale);
            say(events, &line);
        }
        self.mintrap(mclone, NO_TRAP_FLAGS, events);
        if self.deadmonster(magr) {
            r.res[i] = r.res[i] | MAttk::AGR_DIED;
        }
    }
}

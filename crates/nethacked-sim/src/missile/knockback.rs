//! A blow that knocks its target back (C uhitm.c `mhitm_knockback`,
//! `m_is_steadfast`).
#![allow(clippy::ptr_arg)] // C's `events` vector passes through

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::items::objclass_of;
use nethacked_data::mondata::{is_floater, is_flyer, unsolid};
use nethacked_data::{ItemKindId as K, MonsterDef, Prop};
use nethacked_i18n::monnam::{monnam_cap, y_monnam};
use nethacked_i18n::Messages;
use nethacked_types::{Attack, AttackType, Coord, DamageType, ItemClass, Tile};

use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mgear::species::attacktype;
use crate::mon_types::MAttk;
use crate::throw::{closed_door, isok, zap_pos};
use crate::weapon::is_weptool;
use crate::world::{say, SimulationWorld};

/// C objclass.h `WHACK`: the `oc_dir` bit of a blunt weapon.
const WHACK: u8 = 4;

impl SimulationWorld {
    /// C `m_is_steadfast(mtmp)`: whether `mtmp` (the hero too), on the
    /// ground, cannot be pushed: it wields Giantslayer or carries a
    /// loadstone.
    // C: uhitm.c m_is_steadfast
    pub(crate) fn m_is_steadfast(&self, mtmp: ActorId) -> bool {
        let is_u = mtmp == self.player_id;
        let otmp = if is_u {
            self.uwep()
        } else {
            self.arena.actors[mtmp].mon.mw
        };
        // must be on the ground (or in water)
        let airborne = match is_u {
            true => self.flying() || self.levitation(),
            false => self
                .mdat(mtmp)
                .is_some_and(|d| is_flyer(d) || is_floater(d)),
        };
        // not modelled: the Planes of Air and Water (M7)
        if airborne {
            return false;
        }
        if self.is_art(otmp, "ART_GIANTSLAYER") {
            return true;
        }
        // steadfast if carrying any loadstone (and not floating or flying)
        if self.m_carrying(mtmp, K::LOADSTONE).is_some() {
            return true;
        }
        // when mounted and steed is target of knockback, check the rider for
        // a loadstone too (Giantslayer's protection doesn't extend to steed)
        self.is_usteed(mtmp) && self.m_carrying(self.player_id, K::LOADSTONE).is_some()
    }

    /// C `is_art(obj, art)`.
    fn is_art(&self, obj: Option<ItemId>, art: &str) -> bool {
        obj.is_some_and(|o| self.arena.items[o].artifact_id.as_deref() == Some(art))
    }

    /// The form of `who`: the hero's own (C `youmonst.data`) or a monster's.
    fn knock_data(&self, who: ActorId) -> Option<&MonsterDef> {
        match who == self.player_id {
            true => self.youmonst_data(),
            false => self.mdat(who),
        }
    }

    /// C `mhitm_knockback(magr, mdef, mattk, hitflags, weapon_used)`: the
    /// attacker, much larger, hits `mdef` hard enough to knock it back.
    /// Draws its chances for every attack it is asked about.
    // not modelled: the steed, its cursed saddle and the hero knocked out of
    // it (M7)
    // C: uhitm.c mhitm_knockback
    pub fn mhitm_knockback(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mattk: &Attack,
        hitflags: &mut MAttk,
        weapon_used: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let knockdistance = if self.rn2(3) != 0 { 1 } else { 2 }; // 67%: 1 step, 33%: 2 steps
        let (u_agr, u_def) = (magr == self.player_id, mdef == self.player_id);
        let wep = match (weapon_used, u_agr) {
            (false, _) => None,
            (true, true) => self.uwep(),
            (true, false) => self.arena.actors[magr].mon.mw,
        };
        let chance = if self.is_art(wep, "ART_OGRESMASHER") {
            2
        } else {
            6
        };
        if self.rn2(chance) != 0 {
            return false;
        }
        if !self.knockback_attack(magr, mattk) {
            return false;
        }
        let (def, agr) = (self.arena.actors[mdef].coord, self.arena.actors[magr].coord);
        let (dx, dy) = (
            (def.x as isize - agr.x as isize).signum(),
            (def.y as isize - agr.y as isize).signum(),
        );
        if !self.knockback_can_move((u_agr, u_def), def, agr, (dx, dy)) {
            return false;
        }
        if !self.knockback_qualifies((magr, mdef), wep, *hitflags) {
            return false;
        }
        // steadfast defender cannot be pushed around
        if self.m_is_steadfast(mdef) {
            self.knockback_holds(mdef, u_def, events);
            return false;
        }
        let to = isok(def.x as isize + dx, def.y as isize + dy);
        // subtly vary the message text if monster won't actually move
        let moves = self.will_hurtle(mdef, to);
        self.knockback_message((magr, mdef), moves, events);
        if let Some(ustuck) = self.plight.ustuck.filter(|_| u_def || u_agr) {
            self.unstuck(ustuck, events);
        }
        self.knockback_moves(
            (magr, mdef),
            (dx as i32, dy as i32),
            knockdistance,
            hitflags,
            events,
        );
        true
    }

    /// Whether the attack is one that knocks back: a physical claw, kick,
    /// butt or weapon blow, of an attacker that does not grab or engulf.
    // C: uhitm.c mhitm_knockback
    fn knockback_attack(&self, magr: ActorId, mattk: &Attack) -> bool {
        // only certain attacks qualify for knockback
        let kinds = [
            AttackType::Claw,
            AttackType::Kick,
            AttackType::Butt,
            AttackType::Weapon,
        ];
        if !(mattk.ad == DamageType::Phys && kinds.contains(&mattk.at)) {
            return false;
        }
        // don't knockback if attacker also wants to grab or engulf
        let grabs = |d: &MonsterDef| {
            attacktype(d, AttackType::Engulf) || attacktype(d, AttackType::Hug) || sticks(d)
        };
        !self.knock_data(magr).is_some_and(grabs)
    }

    /// Whether the first step of the knockback is allowed: C `test_move`
    /// for the hero, its subset for a monster. The door test reads C's
    /// `magr->mx, my`, which stay 0 for the hero (uhitm.c:5302-5305), so she
    /// never knocks a monster out of an intact doorway.
    // C: uhitm.c mhitm_knockback
    fn knockback_can_move(
        &self,
        (u_agr, u_def): (bool, bool),
        def: Coord,
        agr: Coord,
        (dx, dy): (isize, isize),
    ) -> bool {
        // can't move most targets into or out of a doorway diagonally
        if u_def {
            return self.test_move_hero(def, dx, dy);
        }
        let Some(_) = isok(def.x as isize + dx, def.y as isize + dy) else {
            return false;
        };
        let door = matches!(self.level.get_tile(def), Tile::Door { .. });
        let doorless = self.doorless_door(def);
        let m_at = if u_agr {
            Coord::new_unchecked(0, 0)
        } else {
            agr
        };
        !(door && def.x != m_at.x && def.y != m_at.y && !doorless)
    }

    /// C `doorless_door(x, y)`: a broken door or an empty doorway.
    // C: hack.c doorless_door
    pub(crate) fn doorless_door(&self, at: Coord) -> bool {
        use nethacked_types::DoorState;
        matches!(
            self.level.get_tile(at),
            Tile::Door {
                state: DoorState::Broken | DoorState::NoDoor,
                ..
            }
        )
    }

    /// C `test_move(ux, uy, dx, dy, TEST_MOVE)`: whether the hero at `u` may
    /// step by `(dx, dy)`; a test that says nothing.
    // not modelled: Underwater (M6), the autodig, travel's traps and pools
    // (`context.run == 8`), the shopkeeper's door (`block_door`,
    // `block_entry`, M5c), a running hero's boulder (`context.run >= 2`)
    // C: hack.c test_move
    fn test_move_hero(&self, u: Coord, dx: isize, dy: isize) -> bool {
        let Some(at) = isok(u.x as isize + dx, u.y as isize + dy) else {
            return false;
        };
        let Some(you) = self.youmonst_data() else {
            return false;
        };
        let pw = self.uprop(Prop::PassesWalls);
        let passes = pw.intrinsic != 0 || pw.extrinsic != 0;
        let chews =
            nethacked_data::mondata::tunnels(you) && !nethacked_data::mondata::needspick(you);
        let tile = self.level.get_tile(at);
        if !zap_pos(tile) {
            if !(chews || (passes && self.may_passwall(at))) {
                return false;
            }
        } else if closed_door(tile) {
            let oozes = self.can_ooze(self.player_id);
            if !passes && !oozes && !chews {
                return false;
            }
        } else if dx != 0
            && dy != 0
            && !passes
            && matches!(tile, Tile::Door { .. })
            && !self.doorless_door(at)
        {
            return false;
        }
        let (c1, c2) = (
            Coord::new_unchecked(u.x, at.y),
            Coord::new_unchecked(at.x, u.y),
        );
        if dx != 0 && dy != 0 && self.bad_rock(you, c1) && self.bad_rock(you, c2) {
            // Move at a diagonal.
            if self.hero_cant_squeeze_thru(you, passes) {
                return false;
            }
        } else if dx != 0 && dy != 0 {
            let (ux, uy) = (u.x as i32, u.y as i32);
            if self.worm_cross(ux, uy, at.x as i32, at.y as i32) {
                return false; // consecutive long worm segments in the way
            }
        }
        let leaves_door = matches!(self.level.get_tile(u), Tile::Door { .. });
        !(dx != 0 && dy != 0 && !passes && leaves_door && !self.doorless_door(u))
    }

    /// C `cant_squeeze_thru(&youmonst)`, nonzero.
    // not modelled: can_fog, the hero as fog (M7)
    // C: hack.c cant_squeeze_thru
    pub(crate) fn hero_cant_squeeze_thru(&self, you: &MonsterDef, passes: bool) -> bool {
        use nethacked_data::mondata::{amorphous, bigmonst, is_whirly, noncorporeal, slithy};
        if passes {
            return false;
        }
        let soft = amorphous(you) || is_whirly(you) || noncorporeal(you) || slithy(you);
        // lugging too much junk? (WT_TOOMUCH_DIAGONAL)
        let amt = self.inv_weight() + i64::from(self.hero_weight_capacity());
        (bigmonst(you) && !soft) || amt > 600 || self.sokoban_rules()
    }

    /// The tests of C `mhitm_knockback` between the step and the steadfast
    /// target: both alive, the attacker two sizes larger, a blunt weapon, a
    /// solid attacker and a hit.
    // C: uhitm.c mhitm_knockback
    fn knockback_qualifies(
        &self,
        (magr, mdef): (ActorId, ActorId),
        wep: Option<ItemId>,
        hitflags: MAttk,
    ) -> bool {
        let (u_agr, u_def) = (magr == self.player_id, mdef == self.player_id);
        // monsters must be alive
        if (!u_agr && self.arena.actors[magr].is_dead)
            || (!u_def && self.arena.actors[mdef].is_dead)
        {
            return false;
        }
        // attacker must be much larger than defender
        let (Some(pa), Some(pd)) = (self.knock_data(magr), self.knock_data(mdef)) else {
            return false;
        };
        if pa.size as u8 <= pd.size as u8 + 1 {
            return false;
        }
        // no knockback with a flimsy or non-blunt weapon
        if wep.is_some_and(|w| self.is_flimsy(w) || !self.is_blunt_weapon(w)) {
            return false;
        }
        // needs a solid physical hit
        if unsolid(pa) {
            return false;
        }
        // the attack must have hit; mon-vs-mon code path doesn't set up hitflags
        !((u_agr || u_def) && !hitflags.contains(MAttk::HIT))
    }

    /// C `is_blunt_weapon(o)`.
    // C: obj.h is_blunt_weapon
    fn is_blunt_weapon(&self, obj: ItemId) -> bool {
        let item = &self.arena.items[obj];
        let weptool = self
            .weapon_obj(obj)
            .is_some_and(|w| is_weptool(w.class, w.skill));
        let weapon = item.class == ItemClass::Weapon || weptool;
        weapon
            && self
                .otyp(obj)
                .is_some_and(|k| objclass_of(k).dir & WHACK != 0)
    }

    /// A steadfast target is not moved (C `mhitm_knockback`).
    // not modelled: the steed (M7), "and %s " of `you_dont_budge`
    // C: uhitm.c mhitm_knockback
    fn knockback_holds(&mut self, mdef: ActorId, u_def: bool, events: &mut Vec<GameEvent>) {
        if u_def {
            say(events, &Messages::you_dont_budge(None, self.locale));
        } else if self.canseemon(&self.arena.actors[mdef]) {
            let view = self.monster_view(mdef);
            say(events, &Messages::mon_doesnt_budge(&view, self.locale));
        }
    }

    /// "The red dragon knocks you back with a forceful blow!" (C
    /// `mhitm_knockback`), or the feel of an unseen foe knocked back.
    // C: uhitm.c mhitm_knockback
    fn knockback_message(
        &mut self,
        (magr, mdef): (ActorId, ActorId),
        moves: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let (u_agr, u_def) = (magr == self.player_id, mdef == self.player_id);
        let how = Messages::knocked_how(false, moves, self.locale);
        if u_def || self.canseemon(&self.arena.actors[mdef]) {
            let agr = (!u_agr).then(|| monnam_cap(&self.monster_view(magr), self.locale));
            let def = (!u_def).then(|| y_monnam(&self.monster_view(mdef), self.locale));
            let forceful = self.rn2(2) != 0;
            let blow = self.rn2(2) != 0;
            let line = Messages::knocks_back(
                agr.as_deref(),
                def.as_deref(),
                how,
                forceful,
                blow,
                self.locale,
            );
            say(events, &line);
        } else if u_agr {
            // hero knocks unseen foe back; noticed by touch
            let view = self.augmented_view(mdef); // some_mon_nam
            say(events, &Messages::feel_knocked(&view, how, self.locale));
        }
    }

    /// The knockback itself (C `mhitm_knockback`): the hero hurtles, maybe
    /// stunned; a monster hurtles, maybe stunned.
    // C: uhitm.c mhitm_knockback
    fn knockback_moves(
        &mut self,
        (magr, mdef): (ActorId, ActorId),
        (dx, dy): (i32, i32),
        knockdistance: i32,
        hitflags: &mut MAttk,
        events: &mut Vec<GameEvent>,
    ) {
        let u_agr = magr == self.player_id;
        if mdef == self.player_id {
            self.hurtle(dx, dy, knockdistance, false, events);
            *hitflags = *hitflags | MAttk::HIT;
            self.set_apparxy(magr); // update magr's idea of where you are
            let stunned = self.hero.afflictions.transient.stunned > 0;
            if !stunned && self.rn2(4) == 0 {
                self.make_stunned((knockdistance + 1) as u32, true, events); // 2 or 3
            }
        } else {
            self.mhurtle(mdef, dx, dy, knockdistance, events);
            if !u_agr {
                *hitflags = *hitflags | MAttk::HIT;
            }
            if self.arena.actors[mdef].is_dead {
                *hitflags = *hitflags | MAttk::DEF_DIED;
            } else if self.rn2(4) == 0 {
                self.arena.actors[mdef].mon.mstun = true;
            }
        }
        if !u_agr && self.arena.actors[magr].is_dead {
            *hitflags = *hitflags | MAttk::AGR_DIED;
        }
    }
}

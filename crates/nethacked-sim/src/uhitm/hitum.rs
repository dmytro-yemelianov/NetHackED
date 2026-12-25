//! The hero's weapon attack (C uhitm.c `hitum`, `known_hitum`): one hit, or
//! two with two weapons or a martial artist's double punch.

use nethacked_arena::{ActorId, ItemId};
use nethacked_i18n::Messages;
use nethacked_types::{Attack, AttackType as At, ItemClass};

use super::{Blow, Hmon};
use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mhitu::getmattk::NO_ATTK;
use crate::monmove::flags::nodiag;
use crate::weapon::is_weptool;
use crate::world::{say, SimulationWorld};
use crate::worm::slice_or_chop;

/// A blow that has been rolled for: C's `tmp`, `armorpenalty`, `uattk` and
/// `dieroll`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Swing {
    pub(super) uattk: Attack,
    /// C `tmp`: what `dieroll` must stay under.
    pub(super) tmp: i32,
    /// C `armorpenalty`: what a Monk's suit has taken off `tmp`.
    pub(super) penalty: i32,
    pub(super) dieroll: i32,
    /// C `gt.twohits`: 1 and 2 of two hits, 0 of a single one.
    pub(super) twohits: u8,
    /// C `go.override_confirmation`: Stormbringer.
    pub(super) bloodthirsty: bool,
}

impl Swing {
    /// The roll itself hits.
    pub(super) fn hits(&self) -> bool {
        self.tmp > self.dieroll
    }
}

impl SimulationWorld {
    /// C `gy.youmonst.data->mattk`, the first attack of the hero's form.
    pub(crate) fn hero_first_attack(&self) -> Attack {
        let first = |d: &nethacked_data::MonsterDef| d.attacks.first().copied();
        self.youmonst_data().and_then(first).unwrap_or(NO_ATTK)
    }

    /// The hero's `uattk` at `mon` with `weapon` is rolled for: `count` is C's
    /// `attknum`, the blows she has begun.
    // C: uhitm.c find_roll_to_hit, mon_maybe_unparalyze
    pub(super) fn swing(
        &mut self,
        mon: ActorId,
        (uattk, weapon): (&Attack, Option<ItemId>),
        count: &mut u32,
        twohits: u8,
        events: &mut Vec<GameEvent>,
    ) -> Swing {
        let at = self.attack.bhitpos;
        let at = at.unwrap_or(self.arena.actors[mon].coord);
        let off = twohits == 2;
        events.push(GameEvent::BlowSwung { at, off });
        let (tmp, penalty) = self.find_roll_to_hit(mon, uattk.at, weapon, count, events);
        self.mon_maybe_unparalyze(mon);
        Swing {
            uattk: *uattk,
            tmp,
            penalty,
            dieroll: self.rnd(20) as i32,
            twohits,
            bloodthirsty: false,
        }
    }

    /// C `mon_maybe_unparalyze`: a blow may free a paralysed monster.
    // C: uhitm.c mon_maybe_unparalyze
    pub(crate) fn mon_maybe_unparalyze(&mut self, mon: ActorId) {
        if !self.arena.actors[mon].mon.mcanmove && self.rn2(10) == 0 {
            let m = &mut self.arena.actors[mon].mon;
            (m.mcanmove, m.mfrozen) = (true, 0);
        }
    }

    /// The hero's weapon attack: one hit, or two with two weapons (or a
    /// martial artist's double punch), each answered by the target's
    /// `passive`. Returns whether `mon` lives.
    // C: uhitm.c hitum
    pub(super) fn hitum(
        &mut self,
        mon: ActorId,
        uattk: &Attack,
        bloodthirsty: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let wepbefore = self.uwep();
        let twoweap = self.worn().twoweap();
        let secondwep = self.uswapwep().filter(|_| twoweap);
        let oldumort = self.ending.umortality;
        // Cleaver attacks three spots, 'mon' and one on either side of 'mon'
        let free = !self.plight.uswallow && self.plight.ustuck.is_none();
        let straight = self.youmonst_data().is_some_and(nodiag);
        if self.u_wield_art("ART_CLEAVER") && !twoweap && free && !straight {
            return self.hitum_cleave(mon, uattk, bloodthirsty, events);
        }
        let twohits = match wepbefore.is_some() {
            true => twoweap,
            false => self.double_punch(),
        };
        let mut attknum = 0;
        let first = u8::from(twohits);
        let mut swing = self.swing(mon, (uattk, wepbefore), &mut attknum, first, events);
        swing.bloodthirsty = bloodthirsty;
        let mut mhit = swing.hits() || self.plight.uswallow;
        if swing.hits() {
            self.exercise(Attr::Dex, true, events);
        }
        let mut malive = self.known_hitum(mon, wepbefore, &mut mhit, swing, events);
        let destroyed = wepbefore.is_some() && self.uwep().is_none();
        let uwep = self.uwep();
        self.passive(mon, uwep, mhit, malive, At::Weapon, destroyed, events);
        // second attack for two-weapon combat or skilled unarmed combat;
        // won't occur if Stormbringer overrode confirmation (assumes
        // Stormbringer is primary weapon), if hero became paralyzed by passive counter-attack, or
        // if hero was killed by passive counter-attack and got life-saved,
        // or if monster was killed or knocked to different location
        let stopped = bloodthirsty || self.hero_helpless() || self.ending.umortality > oldumort;
        if twohits && malive && !stopped && self.still_aimed_at(mon) && self.ending.game.is_none() {
            // C rolls the second to-hit with uswapwep, two weapons or not
            let roll = self.uswapwep();
            let swing = self.swing(mon, (uattk, roll), &mut attknum, 2, events);
            let mut mhit = swing.hits() || self.plight.uswallow;
            malive = self.known_hitum(mon, secondwep, &mut mhit, swing, events);
            // second passive counter-attack only occurs if second attack hits
            if mhit {
                let gone = secondwep.is_some() && self.uswapwep().is_none();
                self.passive(mon, secondwep, mhit, malive, At::Weapon, gone, events);
            }
        }
        malive
    }

    /// C `m_at(u.ux + u.dx, u.uy + u.dy) == mon`.
    // C: part of uhitm.c hitum
    pub(super) fn still_aimed_at(&self, mon: ActorId) -> bool {
        let aim = self.attack.bhitpos;
        self.arena.actors.get(mon).is_some_and(|m| !m.is_dead)
            && aim.is_none_or(|at| self.m_at(at) == Some(mon) || self.engulfing_u(mon))
    }

    /// The outcome of a rolled attack: a miss, or the hit's damage on the
    /// square the hero aims at (`bhitpos`). Returns whether the target lives.
    // C: uhitm.c known_hitum
    pub(super) fn known_hitum(
        &mut self,
        mon: ActorId,
        weapon: Option<ItemId>,
        mhit: &mut bool,
        swing: Swing,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        // C remembers slice_or_chop: hmon may destroy the weapon
        let weapon = weapon.and_then(|id| self.weapon_obj(id));
        let chop = weapon.as_ref().is_some_and(slice_or_chop);
        if swing.bloodthirsty {
            say(events, Messages::bloodthirsty_blade_attacks(self.locale));
        }
        if !*mhit {
            let wouldhavehit = swing.tmp + swing.penalty > swing.dieroll;
            self.missum(mon, &swing.uattk, wouldhavehit, events);
            return true;
        }
        let oldhp = self.arena.actors[mon].hp;
        let oldweaphit = self.conducts.weaphit;
        let counts = |w: &crate::weapon::WeaponObj| {
            w.class == ItemClass::Weapon || is_weptool(w.class, w.skill)
        };
        if weapon.as_ref().is_some_and(counts) {
            self.conducts.weaphit += 1;
        }
        // we hit the monster; be careful: it might die or be knocked into a
        // different location
        let coord = self.arena.actors[mon].coord;
        let at = self.attack.bhitpos.unwrap_or(coord);
        self.attack.notonhead = coord != at;
        let blow = Blow {
            thrown: Hmon::Melee,
            twohits: swing.twohits,
            dieroll: swing.dieroll,
            shot: None,
        };
        let malive = self.hmon(mon, weapon.as_ref(), blow, events);
        if malive {
            self.blow_survived(mon, (at, oldhp), chop, mhit, events);
            if !*mhit {
                // a miss does not break conduct
                self.conducts.weaphit = oldweaphit;
            }
        }
        malive
    }
}

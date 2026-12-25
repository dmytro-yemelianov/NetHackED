//! A monster's attacks on the hero (C mhitu.c `mattacku`): the to-hit,
//! the summoning and the item use before them, then one attack for each
//! slot of the monster's form.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{
    digests, is_demon, is_orc, is_were, is_whirly, perceives, thick_skinned,
};
use nethacked_data::mondata::{touch_petrifies, unsolid};
use nethacked_data::monsters::MonsterSpeciesId as Pm;
use nethacked_i18n::Messages;
use nethacked_types::{Attack, AttackType as At, DamageType as Ad};

use super::getmattk::{UVars, NATTK};
use crate::attack_state::AttackSlot;
use crate::events::GameEvent;
use crate::helpless::NoMoveMsg;
use crate::mgear::{NEED_HTH_WEAPON, NEED_WEAPON};
use crate::mon_types::MAttk;
use crate::props::effects::dist2;
use crate::weapon::is_pole;
use crate::world::{say, SimulationWorld};

/// The locals of C `mattacku` that its attacks share.
struct Round {
    mon: ActorId,
    /// The slot under way.
    i: usize,
    v: UVars,
    /// The to-hit, `AC_VALUE(u.uac) + 10 + m_lev` and the rest.
    tmp: i32,
    /// The last to-hit roll, kept from one attack to the next as in C.
    j: i32,
    sum: [MAttk; NATTK],
    skipnonmagc: bool,
    /// `mdat == &mons[PM_MEDUSA]`, read after a were's change of form.
    medusa: bool,
}

impl SimulationWorld {
    /// C `mattacku(mtmp)`: `mon` attacks the hero, or where it takes her to
    /// be. True when the attacker is gone, or when the hero died and was
    /// not life-saved (C's `done` does not return).
    // C: mhitu.c mattacku
    pub fn mattacku(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let mut v = self.calc_mattacku_vars(mon);
        if !v.ranged {
            self.nomul();
        }
        if self.deadmonster(mon) {
            return true;
        }
        // not modelled: Underwater, a monster that cannot swim (M7)
        if self.plight.uswallow {
            if self.plight.ustuck != Some(mon) {
                return false;
            }
            let hero = self.hero_coord();
            let m = &mut self.arena.actors[mon].mon;
            (m.mux, m.muy) = (hero.x as i16, hero.y as i16);
            if self.gods.uinvulnerable {
                return false; // stomachs can't hurt you!
            }
            v.range2 = false;
            v.foundyou = true;
        } else if let Some(done) = self.mattacku_rider(mon, events) {
            return done;
        }
        // not modelled: u.uundetected and a hero posing as an object or a
        // monster, which the attack finds out: the ceiling hider's fall and
        // its `enexto` (mhitu.c:565, :590), place_monster, killed(),
        // set_ustuck and unmul() (M7, polymorph)
        let tmp = self.mattacku_tohit(mon);
        if self.mattacku_summons(mon, v, events) {
            return false;
        }
        if self.gods.uinvulnerable {
            self.attacks_a_prayer(mon, v, events);
            return false;
        }
        // Unlike defensive stuff, don't let them use item _and_ attack.
        if self.find_offensive(mon) {
            let offended = self.use_offensive(mon, events);
            if offended != 0 {
                return offended == 1;
            }
        }
        self.attack.skipdrin = false; // [see mattackm(mhitm.c)]
        let medusa = self.mdat(mon).is_some_and(|d| d.id == Some(Pm::MEDUSA));
        let mut r = Round {
            mon,
            i: 0,
            v,
            tmp,
            j: 0,
            sum: [MAttk::MISS; NATTK],
            skipnonmagc: false,
            medusa,
        };
        let gone = self.mattacku_slots(&mut r, events);
        self.attack.hitmsg_cur = None;
        gone
    }

    /// C mattacku against a rider: her own steed never strikes her, and
    /// another may strike the steed instead, which strikes back. `Some` when
    /// the attack is over: whether `mon` is gone.
    // C: part of `mattacku` (mhitu.c)
    fn mattacku_rider(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Option<bool> {
        let steed = self.usteed()?;
        if mon == steed {
            return Some(false);
        }
        // Orcs like to steal and eat horses and the like
        let odds = if self.mdat(mon).is_some_and(is_orc) {
            2
        } else {
            4
        };
        if self.rn2(odds) != 0 || !self.m_next2u(mon) {
            return None;
        }
        // attack your steed instead
        self.attack.bhitpos = Some(self.hero_coord());
        let i = self.mattackm(mon, steed, events);
        if i.contains(MAttk::AGR_DIED) {
            return Some(true);
        }
        // make sure steed is still alive and within range
        if i.contains(MAttk::DEF_DIED) || self.usteed() != Some(steed) || !self.m_next2u(mon) {
            return Some(false);
        }
        // let your steed retaliate
        self.attack.bhitpos = Some(self.arena.actors[mon].coord);
        Some(self.mattackm(steed, mon, events).contains(MAttk::DEF_DIED))
    }

    /// C mattacku: in the midst of successful prayer monsters won't attack.
    // C: part of `mattacku` (mhitu.c)
    fn attacks_a_prayer(&self, mon: ActorId, v: UVars, events: &mut Vec<GameEvent>) {
        let seen = v.youseeit || self.sensemon(&self.arena.actors[mon]);
        let view = self.monster_view(mon);
        if self.plight.ustuck == Some(mon) {
            say(events, &Messages::loosens_its_grip(&view, self.locale));
        } else if !v.range2 {
            let who = seen.then_some(&view);
            say(events, &Messages::pulls_back_from_prayer(who, self.locale));
        }
    }

    /// C mattacku: the armor class differential, and an eel unhides.
    fn mattacku_tohit(&mut self, mon: ActorId) -> i32 {
        let uac = self.arena.actors[self.player_id].ac;
        // AC_VALUE(u.uac): a negative AC counts a random part of itself
        let mut tmp = if uac >= 0 {
            uac
        } else {
            -(self.rnd(uac.unsigned_abs()) as i32)
        } + 10;
        let rec = &self.arena.actors[mon];
        let mdat = self.mdat(mon);
        tmp += rec.level as i32;
        if self.hero_helpless() {
            tmp += 4; // multi < 0
        }
        if (self.invis() && !mdat.is_some_and(perceives)) || !rec.mon.mcansee {
            tmp -= 2;
        }
        if rec.mon.mtrapped {
            tmp -= 2;
        }
        tmp = tmp.max(1);
        // make eels visible the moment they hit/miss us
        let eel = mdat.is_some_and(|d| d.glyph == ';'); // S_EEL
        if eel && rec.mon.minvis && self.cansee(rec.coord) {
            self.arena.actors[mon].mon.minvis = false;
            // not modelled: newsym, the map is drawn every step (display)
        }
        tmp
    }

    /// C mattacku: a demon or a were that is itself calls for help; true
    /// when that made it flee, which ends the attack.
    fn mattacku_summons(&mut self, mon: ActorId, v: UVars, events: &mut Vec<GameEvent>) -> bool {
        let rec = &self.arena.actors[mon];
        let kin = self.mdat(mon).is_some_and(|d| is_demon(d) || is_were(d));
        if rec.mon.cham.is_some() || rec.is_cancelled || v.range2 || !kin {
            return false;
        }
        let already_fleeing = rec.is_fleeing;
        self.summonmu(mon, v.youseeit, events);
        self.arena.actors[mon].is_fleeing && !already_fleeing
    }

    /// C mattacku's loop over the slots of the form. True when the
    /// attacker is gone, or the hero died and the game is over.
    fn mattacku_slots(&mut self, r: &mut Round, events: &mut Vec<GameEvent>) -> bool {
        let firstfoundyou = r.v.foundyou;
        for i in 0..NATTK {
            r.i = i;
            r.sum[i] = MAttk::MISS;
            // counterattack against attack [i-1] might have been fatal
            if self.deadmonster(r.mon) {
                return true;
            }
            if i > 0 {
                // recalc in case prior attack moved hero
                r.v = self.calc_mattacku_vars(r.mon);
                // if hero was found but isn't anymore, avoid wildmiss now
                if (firstfoundyou && !r.v.foundyou)
                    || self.attack.bhitpos != Some(self.hero_coord())
                {
                    continue;
                }
            }
            self.attack.mon_currwep = None; // C mhitu.c:785
            let (mattk, copied) = self.getmattk(r.mon, self.player_id, i, &r.sum);
            if (self.plight.uswallow && mattk.at != At::Engulf)
                || (r.skipnonmagc && mattk.at != At::Magic)
                || (self.attack.skipdrin && mattk.at == At::Tentacle && mattk.ad == Ad::DrainInt)
            {
                continue;
            }
            self.attack.hitmsg_cur = match copied {
                true => None,
                false => self.monsndx(r.mon).map(|form| AttackSlot { form, slot: i }),
            };
            r.sum[i] = self.mattacku_one(r, &mattk, events);
            if self.ending.game.is_some() {
                return true; // C mdamageu: done_in_by does not return (end.c done)
            }
            // not modelled: bot(), the status line is drawn every step (display)
            // give player a chance of waking up before dying -kaa
            if r.sum[i] == MAttk::HIT {
                self.mattacku_wakes();
            }
            if r.sum[i].contains(MAttk::AGR_DIED) {
                return true; // attacker dead
            }
            if r.sum[i].contains(MAttk::AGR_DONE) {
                break; // attacker teleported, no more attacks
            }
        }
        false
    }

    /// C mattacku: a hit may wake a hero put to sleep before this turn.
    fn mattacku_wakes(&mut self) {
        let usleep = self.moveloop.usleep;
        if usleep != 0 && usleep < self.scheduler.turn && self.rn2(10) == 0 {
            self.hero.afflictions.transient.helpless = 1; // multi = -1
            self.moveloop.multi = 0;
            self.moveloop.nomovemsg = Some(NoMoveMsg::CombatAwakens);
        }
    }

    /// C mattacku's switch on the attack's type.
    fn mattacku_one(
        &mut self,
        r: &mut Round,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let (mon, range2) = (r.mon, r.v.range2);
        match mattk.at {
            At::Claw | At::Kick | At::Bite | At::Sting | At::Touch | At::Butt | At::Tentacle => {
                self.mattacku_melee(r, mattk, events)
            }
            At::Hug => self.mattacku_hug(r, mattk, events),
            // Medusa gaze already operated through m_respond in dochug()
            At::Gaze if !r.medusa => self.gazemu(mon, mattk, events),
            At::Explode if !range2 => self.explmu(mon, mattk, r.v.foundyou, events),
            At::Engulf => self.mattacku_engulf(r, mattk, events),
            // Note: breamu and spitmu take care of displacement
            At::Breath if range2 => self.breamu(mon, mattk, events),
            At::Spit if range2 => self.spitmu(mon, mattk, events),
            At::Weapon => self.mattacku_weapon(r, mattk, events),
            At::Magic if range2 => self.buzzmu(mon, mattk, events),
            At::Magic => self.castmu(mon, mattk, true, r.v.foundyou, events),
            _ => MAttk::MISS, // no attack
        }
    }

    /// C mattacku's "hand to hand" attacks.
    fn mattacku_melee(
        &mut self,
        r: &mut Round,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let mon = r.mon;
        if mattk.at == At::Kick && self.mtrapped_in_pit(mon) {
            return MAttk::MISS;
        }
        let rec = &self.arena.actors[mon];
        let you = self.youmonst_data();
        let (unsolid_you, thick) = (you.is_some_and(unsolid), you.is_some_and(thick_skinned));
        let free = rec.mon.mw.is_none()
            || rec.mon.mconf
            || self.conflict()
            || !you.is_some_and(touch_petrifies);
        if r.v.range2 || !free {
            return MAttk::MISS;
        }
        if !r.v.foundyou {
            self.wildmiss(mon, mattk, events);
            r.skipnonmagc = true; // skip any remaining non-spell attacks
            return MAttk::MISS;
        }
        r.j = self.rnd(20 + r.i as u32) as i32;
        if r.tmp <= r.j {
            self.missmu(mon, r.tmp == r.j, mattk, events);
            return MAttk::MISS;
        }
        if unsolid_you && self.failed_grab(mon, self.player_id, mattk, events) {
            return MAttk::MISS;
        }
        if mattk.at != At::Kick || !thick {
            return self.hitmu(mon, mattk, events);
        }
        MAttk::MISS
    }

    /// C mattacku's AT_HUGS: automatic if the two attacks before it hit.
    fn mattacku_hug(&mut self, r: &Round, mattk: &Attack, events: &mut Vec<GameEvent>) -> MAttk {
        let i = r.i;
        // Note: if displaced, prev attacks never succeeded
        let after_two =
            !r.v.range2 && i >= 2 && r.sum[i - 1] != MAttk::MISS && r.sum[i - 2] != MAttk::MISS;
        if (after_two || self.plight.ustuck == Some(r.mon))
            && !self.failed_grab(r.mon, self.player_id, mattk, events)
        {
            return self.hitmu(r.mon, mattk, events);
        }
        MAttk::MISS
    }

    /// C mattacku's AT_ENGL.
    fn mattacku_engulf(
        &mut self,
        r: &mut Round,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let mon = r.mon;
        if r.v.range2 {
            return MAttk::MISS;
        }
        if r.v.foundyou {
            let swallows = self.plight.uswallow
                || (self.arena.actors[mon].mspec_used == 0 && {
                    r.j = self.rnd(20 + r.i as u32) as i32;
                    r.tmp > r.j
                });
            if swallows {
                // not modelled: flush_screen, the map is drawn every step (display)
                return self.gulpmu(mon, mattk, events);
            }
            self.missmu(mon, r.tmp == r.j, mattk, events);
            return MAttk::MISS;
        }
        let view = self.monster_view(mon);
        let mdat = self.mdat(mon);
        let (digester, whirly) = (mdat.is_some_and(digests), mdat.is_some_and(is_whirly));
        if digester {
            say(events, &Messages::gulps_some_air(&view, self.locale));
        } else if r.v.youseeit {
            events.push(GameEvent::BlowWide {
                attacker: mon,
                at: self.mux(mon),
            });
            say(events, &Messages::lunges_and_recoils(&view, self.locale));
        } else if let Some(opening) = self.you_hear() {
            // not modelled: Soundeffect(se_rushing_wind_noise) (sound)
            say(
                events,
                &Messages::engulfer_heard(opening, whirly, self.locale),
            );
        }
        MAttk::MISS
    }

    /// C mattacku's AT_WEAP: a throw from afar, else a blow with what the
    /// monster wields.
    fn mattacku_weapon(
        &mut self,
        r: &mut Round,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let mon = r.mon;
        if r.v.range2 {
            // not modelled: Is_rogue_level, where monsters do not throw (no Rogue level)
            self.thrwmu(mon, events);
            return MAttk::MISS;
        }
        let rec = &self.arena.actors[mon];
        if rec.mon.weapon_check == NEED_WEAPON || rec.mon.mw.is_none() {
            self.arena.actors[mon].mon.weapon_check = NEED_HTH_WEAPON;
            // mon_wield_item resets weapon_check as appropriate
            if self.mon_wield_item(mon, events) {
                return MAttk::MISS;
            }
        }
        if !r.v.foundyou {
            self.wildmiss(mon, mattk, events);
            r.skipnonmagc = true; // skip any remaining non-spell attacks
            return MAttk::MISS;
        }
        self.attack.mon_currwep = self.arena.actors[mon].mon.mw; // C mhitu.c:901
        let hittmp = self.mattacku_swings(mon, events);
        r.tmp += hittmp;
        r.j = self.rnd(20 + r.i as u32) as i32;
        self.attack.mhitu_dieroll = r.j;
        let res = if r.tmp > r.j {
            self.hitmu(mon, mattk, events)
        } else {
            self.missmu(mon, r.tmp == r.j, mattk, events);
            MAttk::MISS
        };
        r.tmp -= hittmp; // KMH -- Don't accumulate to-hit bonuses
        res
    }

    /// C mattacku: the to-hit of the weapon in the monster's hand, and the
    /// line of its swing.
    fn mattacku_swings(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let Some(wep) = self.arena.actors[mon].mon.mw else {
            return 0;
        };
        let Some(obj) = self.weapon_obj(wep) else {
            return 0;
        };
        let next2u = dist2(self.arena.actors[mon].coord, self.hero_coord()) <= 2;
        let bash = is_pole(&obj) && obj.artifact.as_deref() != Some("ART_SNICKERSNEE") && next2u;
        let hittmp = self.hitval(&obj, &self.hero_target());
        self.mswings(mon, wep, bash, events);
        hittmp
    }
}

//! C uhitm.c `mhitm_ad_curs`: a gremlin's touch at night cancels a
//! monster and takes an intrinsic from the hero.

use nethacked_arena::ActorId;
use nethacked_data::{mondata, MonsterSpeciesId};
use nethacked_i18n::grammar::s_suffix;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::Messages;
use nethacked_types::Attack;

use crate::events::GameEvent;
use crate::mdeath::XKILL_NOMSG;
use crate::mhitm_ad::MhitmData;
use crate::mon_types::MAttk;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `night()` (hacklib.c): whether the local clock reads 22:00 to
    /// 05:59.
    pub(crate) fn night(&self) -> bool {
        // not modelled: the wall clock; the engine has no time of day and
        // adding one is a field of state (M7). Day, as the oracle records.
        false
    }

    /// Whether `mon` is a gremlin (C `pa == &mons[PM_GREMLIN]`).
    fn is_gremlin(&self, mon: ActorId) -> bool {
        self.mdat(mon).and_then(|d| d.id) == Some(MonsterSpeciesId::GREMLIN)
    }

    /// Whether `mon` is a clay golem (C `pd == &mons[PM_CLAY_GOLEM]`).
    fn is_clay_golem(&self, mon: ActorId) -> bool {
        self.mdat(mon).and_then(|d| d.id) == Some(MonsterSpeciesId::CLAY_GOLEM)
    }

    /// C `mhitm_ad_curs(magr, mattk, mdef, mhm)`: at night (or always for
    /// a curser other than a gremlin) one touch in ten cancels the
    /// defender, wipes a clay golem's word, and on the hero calls
    /// `attrcurse` and gives the intrinsic to the attacker.
    // C: uhitm.c mhitm_ad_curs
    pub fn mhitm_ad_curs(
        &mut self,
        magr: ActorId,
        mattk: &Attack,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if magr == self.player_id {
            // uhitm
            if self.night() && self.rn2(10) == 0 && !self.arena.actors[mdef].is_cancelled {
                if self.is_clay_golem(mdef) {
                    if !self.blind() {
                        let whose = s_suffix(&self.mon_nam(&self.arena.actors[mdef]));
                        say(
                            events,
                            &Messages::writing_vanishes(Some(&whose), self.locale),
                        );
                    }
                    self.xkilled(mdef, XKILL_NOMSG, events);
                    // Don't return yet; keep hp<1 and mhm.damage=0 for pet msg
                } else {
                    self.arena.actors[mdef].is_cancelled = true;
                    say(events, Messages::curse_line(0, self.locale));
                }
            }
            mhm.damage = 0;
        } else if mdef == self.player_id {
            // mhitu
            self.handler_hitmsg(magr, mattk, events);
            if !self.night() && self.is_gremlin(magr) {
                return;
            }
            if !self.arena.actors[magr].is_cancelled && self.rn2(10) == 0 {
                self.curs_hero(magr, events);
            }
        } else {
            self.curs_mhitm(magr, mdef, mhm, events);
        }
    }

    /// uhitm.c:3044-3058: the laughter, a clay-golem hero's word, then
    /// `attrcurse`.
    fn curs_hero(&mut self, magr: ActorId, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if !self.deaf() {
            // not modelled: Soundeffect(se_laughter, 40), a sound (M8)
            if self.blind() {
                if let Some(you) = self.you_hear() {
                    say(events, &Messages::hear_laughter(you, loc));
                }
            } else {
                // not modelled: pline_mon's highlight of magr (M8)
                let who = monnam_cap(&self.monster_view(magr), loc);
                say(events, &Messages::chuckles(&who, loc));
            }
        }
        let umonnum = self.youmonst_data().and_then(|d| d.id);
        if umonnum == Some(MonsterSpeciesId::CLAY_GOLEM) {
            say(events, &Messages::writing_vanishes(None, loc));
            // KMH -- this is okay with unchanging
            // not modelled: rehumanize(), polyself (M7)
            return;
        }
        if let Some(prop) = self.attrcurse_prop(events) {
            self.mon_give_prop(magr, prop, events);
        }
    }

    /// uhitm.c:3059-3094: a curser's touch on another monster.
    fn curs_mhitm(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        if !self.night() && self.is_gremlin(magr) {
            return;
        }
        if self.arena.actors[magr].is_cancelled || self.rn2(10) != 0 {
            return;
        }
        self.arena.actors[mdef].is_cancelled = true; // cancelled regardless of lifesave
        self.stop_waiting(mdef);
        if self
            .mdat(mdef)
            .is_some_and(|pd| mondata::is_were(pd) && pd.glyph != '@')
        {
            self.were_change(mdef, events);
        }
        if self.is_clay_golem(mdef) {
            return self.clay_golem_destroyed(magr, mdef, mhm, events);
        }
        let loc = self.locale;
        if !self.deaf() {
            if !self.attack.vis {
                if let Some(you) = self.you_hear() {
                    say(events, &Messages::hear_laughter(you, loc));
                }
            } else if self.canseemon(&self.arena.actors[magr]) {
                // not modelled: pline_mon's highlight of magr (M8)
                let who = monnam_cap(&self.monster_view(magr), loc);
                say(events, &Messages::chuckles(&who, loc));
            }
        }
    }

    /// uhitm.c:3068-3086: a clay golem's word is wiped and it dies.
    fn clay_golem_destroyed(
        &mut self,
        magr: ActorId,
        mdef: ActorId,
        mhm: &mut MhitmData,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        if self.attack.vis && self.canseemon(&self.arena.actors[mdef]) {
            let whose = s_suffix(&self.mon_nam(&self.arena.actors[mdef]));
            say(events, &Messages::writing_vanishes(Some(&whose), loc));
            // not modelled: pline_mon's highlight of mdef (M8)
            let who = monnam_cap(&self.monster_view(mdef), loc);
            say(events, &Messages::is_killed(true, &who, loc));
        }
        self.mondied(mdef, events);
        if self.arena.actors[mdef].hp > 0 {
            (mhm.hitflags, mhm.done) = (MAttk::MISS, true);
            return;
        } else if self.arena.actors[mdef].tameness > 0 && !self.attack.vis {
            say(events, Messages::curse_line(1, loc));
        }
        let grew = self.grow_up(magr, Some(mdef), events).is_some();
        let agr = if grew { MAttk::MISS } else { MAttk::AGR_DIED };
        (mhm.hitflags, mhm.done) = (MAttk::DEF_DIED | agr, true);
    }
}

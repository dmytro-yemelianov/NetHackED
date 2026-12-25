//! A hero who takes a monster in (C uhitm.c `gulpum`, `start_engulf`,
//! `end_engulf`): she digests it at once, or lets it out after one round.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{is_animal, is_rider, touch_petrifies, type_is_pname};
use nethacked_data::MonsterSpeciesId as Pm;
use nethacked_i18n::grammar::{an, the};
use nethacked_i18n::monnam::{x_monnam, Article, SUPPRESS_INVISIBLE, SUPPRESS_IT, SUPPRESS_NAME};
use nethacked_i18n::{capitalize_first, Engulfer, GulpLine, Messages};
use nethacked_types::{Attack, DamageType as Ad};

use crate::attributes::Attr;
use crate::end::{EndHow, Killer};
use crate::engulf::engulfer_kind;
use crate::events::GameEvent;
use crate::helpless::{AfterNmv, MultiReason, NoMoveMsg};
use crate::mdeath::{NO_NC_FLAGS, XKILL_GIVEMSG, XKILL_NOCORPSE};
use crate::mon_types::MAttk;
use crate::monnam::mon_pmname;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `gulpum(mdef, mattk)`. The hero does not take multiple moves of it:
    /// she kills the monster immediately for AD_DGST and regurgitates it
    /// after exactly 1 round of attack otherwise.
    // C: uhitm.c gulpum
    pub(super) fn gulpum(
        &mut self,
        mdef: ActorId,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let dam = self.d(u32::from(mattk.n), u32::from(mattk.d)) as i32;
        let Some(how) = self.youmonst_data().map(engulfer_kind) else {
            return MAttk::MISS;
        };
        let full = how == Engulfer::Digests && self.player_nutrition >= 1500;
        if !self.engulf_target(self.player_id, mdef) || full || self.plight.uswallow {
            return MAttk::MISS;
        }
        self.gulp_snuffs_lights(self.player_id, mdef, events);
        // force vampire in bat, cloud, or wolf form to revert back to
        // vampire form now instead of dealing with that when it dies
        if self.is_vampshifter(mdef) {
            let cham = self.cham_of(mdef);
            if self.newcham(mdef, cham, NO_NC_FLAGS, false, events) {
                self.gulpum_vampire(mdef, how, events);
                return MAttk::HIT;
            }
        }
        let Some(pd) = self.mdat(mdef).cloned() else {
            return MAttk::MISS;
        };
        // engulfing a cockatrice or digesting a Rider or Medusa
        let stoning = !self.stone_resistance();
        let digests = mattk.ad == Ad::Digest;
        let medusa = pd.id == Some(Pm::MEDUSA) && stoning;
        let fatal = (touch_petrifies(&pd) && stoning) || (digests && (is_rider(&pd) || medusa));
        if digests && (!self.slow_digestion() || fatal) {
            if let Some(m) = pd.id.and_then(|id| self.species_index(id)) {
                self.eating_conducts(m, events);
            }
        }
        if fatal && !is_rider(&pd) {
            self.gulpum_stones(mdef, how, type_is_pname(&pd), events);
            return MAttk::MISS;
        }
        self.start_engulf(mdef, how, events);
        if digests && is_rider(&pd) {
            // eating a Rider or its corpse is fatal
            say(events, Messages::digesting_is_fatal(self.locale));
            let name = format!("unwisely tried to eat {}", self.gulped_name(mdef));
            events.extend(self.end_game(EndHow::Died, Killer::bare(name)));
            return MAttk::MISS; // lifesaved
        }
        if digests && !self.slow_digestion() {
            self.gulpum_digests(mdef, &pd, events);
            return MAttk::DEF_DIED;
        }
        let dam = match digests {
            true => 0,
            false => self.gulpum_hurts(mdef, mattk, dam, events),
        };
        self.gulpum_lets_out(mdef, how, dam, events)
    }

    /// `gulpum` after its damage: `mdef` dies of it, or is let out.
    // C: part of uhitm.c gulpum
    fn gulpum_lets_out(
        &mut self,
        mdef: ActorId,
        how: Engulfer,
        dam: i32,
        events: &mut Vec<GameEvent>,
    ) -> MAttk {
        let m = &mut self.arena.actors[mdef];
        m.hp = m.hp.saturating_sub(dam.max(0) as u32);
        if m.hp == 0 {
            m.is_dead = true;
            self.killed(mdef, events);
            if self.deadmonster(mdef) {
                return MAttk::DEF_DIED; // not lifesaved
            }
        }
        let whom = self.mon_nam(&self.arena.actors[mdef]);
        say(events, &Messages::you_let_out(how, &whom, self.locale));
        let animal = self.youmonst_data().is_some_and(is_animal);
        if (self.slow_digestion() || animal) && how == Engulfer::Digests {
            self.gulp_say(mdef, GulpLine::DislikeTaste, events);
        }
        MAttk::MISS
    }

    /// C `pmname(pd, Mgender(mdef))`.
    fn gulped_name(&self, mdef: ActorId) -> String {
        mon_pmname(self.mdat(mdef), &self.arena.actors[mdef])
    }

    /// `gulpum`'s vampire that is back in its own form.
    // C: part of uhitm.c gulpum
    fn gulpum_vampire(&mut self, mdef: ActorId, how: Engulfer, events: &mut Vec<GameEvent>) {
        say(events, &Messages::you_take_in_then_out(how, self.locale));
        if self.canspotmon(&self.arena.actors[mdef]) {
            // Avoiding a_monnam here: if the target is named, it gives us a
            // sequence like "You bite Dracula. You swallow it, then
            // regurgitate it. It turns into Dracula."
            let flags = SUPPRESS_NAME | SUPPRESS_IT | SUPPRESS_INVISIBLE;
            let view = self.monster_view(mdef);
            let a_name = x_monnam(&view, Article::A, None, flags, false, self.locale);
            say(events, &Messages::it_turns_into(&a_name, self.locale));
        } else {
            self.map_invisible(self.arena.actors[mdef].coord);
        }
    }

    /// `gulpum` of what turns her to stone from within.
    // C: part of uhitm.c gulpum
    fn gulpum_stones(
        &mut self,
        mdef: ActorId,
        how: Engulfer,
        pname: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let name = self.gulped_name(mdef);
        let mnam = if pname { name } else { an(&name) };
        let digests = how == Engulfer::Digests;
        let whom = self.mon_nam(&self.arena.actors[mdef]);
        say(events, &Messages::you_englut(digests, &whom, self.locale));
        let kbuf = match how {
            Engulfer::Digests => format!("swallowing {mnam} whole"),
            Engulfer::Enfolds => format!("enclosing {mnam}"),
            Engulfer::Engulfs => format!("engulfing {mnam}"),
        };
        self.instapetrify(&kbuf, events);
    }

    /// C `start_engulf`; `end_engulf` only takes its picture off.
    // not modelled: her picture over the monster, `tmp_at` (M8)
    // C: uhitm.c start_engulf, end_engulf
    fn start_engulf(&mut self, mdef: ActorId, how: Engulfer, events: &mut Vec<GameEvent>) {
        if !self.invisible() {
            self.map_location(self.hero_coord());
        }
        let whom = self.mon_nam(&self.arena.actors[mdef]);
        say(events, &Messages::you_take_in(how, &whom, self.locale));
    }

    /// `gulpum` of AD_DGST: the monster dies in her, and feeds her when it
    /// can leave a corpse.
    // C: part of uhitm.c gulpum
    fn gulpum_digests(
        &mut self,
        mdef: ActorId,
        pd: &nethacked_data::MonsterDef,
        events: &mut Vec<GameEvent>,
    ) {
        // Use up amulet of life saving
        if let Some(otmp) = self.mlifesaver(mdef) {
            self.m_useup(mdef, otmp, events);
        }
        self.newuhs(false, events);
        self.attack.mswallower = Some(self.player_id);
        // "you kill <mdef>": the level-gain message comes after it
        self.xkilled(mdef, XKILL_GIVEMSG | XKILL_NOCORPSE, events);
        if self.deadmonster(mdef) {
            self.gulpum_feeds(mdef, pd, events);
        } else {
            // monster lifesaved
            let stomach = self.body_part(self.player_id, Part::Stomach);
            say(
                events,
                &Messages::regurgitate_sizzling(stomach, self.locale),
            );
        }
        self.attack.mswallower = None;
    }

    /// `gulpum`'s turns of digestion, and what it gives.
    // C: part of uhitm.c gulpum
    fn gulpum_feeds(
        &mut self,
        mdef: ActorId,
        pd: &nethacked_data::MonsterDef,
        events: &mut Vec<GameEvent>,
    ) {
        let mndx = pd.id.and_then(|id| self.species_index(id));
        let mut tmp = 1 + (pd.body_weight >> 8);
        let corpse = self.corpse_chance(mdef, Some(self.player_id), true, events);
        if corpse && !mndx.is_some_and(|m| self.mv_no_corpse(m)) {
            // nutrition only if there can be a corpse
            self.player_nutrition += (pd.corpse_nutrition as i32 + 1) / 2;
        } else {
            tmp = 0;
        }
        let whom = self.mon_nam(&self.arena.actors[mdef]);
        let name = self.gulped_name(mdef);
        let done = Messages::gulp_line(GulpLine::TotallyDigest, &whom, self.locale);
        if tmp != 0 {
            let line = Messages::gulp_line(GulpLine::Digest, &whom, self.locale);
            say(events, &line);
            if self.slow_digestion() {
                tmp *= 2;
            }
            let why = MultiReason::DigestingSomething;
            self.nomul_helpless(tmp, NoMoveMsg::TotallyDigested, why);
            // possible intrinsic once totally digested
            self.marks.digest_line = done;
            self.attack.corpsenm_digested = mndx;
            self.moveloop.afternmv = Some(AfterNmv::FinishDigestion);
        } else {
            say(events, &done);
        }
        if pd.id == Some(Pm::GREEN_SLIME) {
            // C writes over the `msgbuf` that `nomovemsg` points to
            let what = capitalize_first(&the(&name));
            if tmp != 0 {
                self.marks.digest_line = Messages::isnt_sitting_well(&what, self.locale);
            }
            if !self.unchanging() {
                self.make_slimed(5, None, events);
            }
        } else {
            self.exercise(Attr::Con, true, events);
        }
    }
}

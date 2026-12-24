//! The hero holds up a mirror (apply.c `use_mirror`): to herself, to what
//! is around her, or to a monster.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{haseyes, humanoid, is_demon, is_unicorn, is_vampire, perceives};
use nethacked_data::monsters::{pmname, MonGender};
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::monnam::{mon_nam, monnam_cap};
use nethacked_i18n::{Messages, MirrorSelf};
use nethacked_types::{COLNO, MAXULEV};

use crate::events::GameEvent;
use crate::helpless::MultiReason;
use crate::monmove::isok;
use crate::mtravel::RLOC_MSG;
use crate::question::MagicAsk;
use crate::seduce::sex_of;
use crate::sight::{MONSEEN_INFRAVIS, MONSEEN_NORMAL, MONSEEN_SEEINVIS};
use crate::throw::{closed_door, zap_pos};
use crate::trap::parts::{mbodypart, Part};
use crate::world::{say, SimulationWorld};

/// The ways to directly see a monster: no X-ray vision, no telepathy, no
/// extended detection.
const SEENMON: u32 = MONSEEN_NORMAL | MONSEEN_SEEINVIS | MONSEEN_INFRAVIS;

impl SimulationWorld {
    /// C `use_mirror(obj)`: she is asked where; [`Self::mirror_towards`]
    /// goes on.
    // C: apply.c use_mirror
    pub(crate) fn use_mirror(&mut self, obj: ItemId, _events: &mut Vec<GameEvent>) -> i32 {
        let prompt = Messages::in_what_direction(self.locale).into();
        self.ask_magic(
            MagicAsk::MirrorDirection { mirror: obj },
            prompt,
            Vec::new(),
        );
        0
    }

    /// `use_mirror` once she named the direction, `u.dx`, `u.dy` and `u.dz`.
    // C: apply.c use_mirror
    pub(crate) fn mirror_towards(
        &mut self,
        obj: ItemId,
        (dx, dy, dz): (i32, i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let useeit = !self.blind() && (!self.invis() || self.see_invisible());
        let mirror = self.simpleonames(obj); // "mirror" or "looking glass"
        if self.is_cursed(obj) && self.rn2(2) == 0 {
            match self.blind() {
                false => say(events, &Messages::mirror_fogs_up(&mirror, loc)),
                true => say(events, Messages::nothing_seems_to_happen(loc)),
            }
        } else if (dx, dy, dz) == (0, 0, 0) {
            self.mirror_at_herself(&mirror, useeit, events);
        } else if let Some(mon) = self.engulfer() {
            if let Some(ptr) = self.mdat(mon).filter(|_| useeit) {
                let stomach = mbodypart(ptr, Part::Stomach);
                let whose = mon_nam(&self.monster_view(mon), loc);
                say(events, &Messages::reflect_insides(&whose, stomach, loc));
            }
        } else if self.plight.uinwater {
            if useeit {
                say(events, Messages::reflect_water(self.hallucination(), loc));
            }
        } else if dz != 0 {
            if useeit {
                let here = self.hero_coord();
                let what = match dz > 0 {
                    true => self.surface(here),
                    false => self.ceiling(here),
                };
                say(events, &Messages::reflect_the(what, loc));
            }
        } else if let Some(mon) = self.bhit_invis_beam((dx, dy)) {
            if self.mdat(mon).is_some_and(haseyes) && !self.attack.notonhead {
                self.mirror_at_monster(obj, &mirror, mon, events);
            }
        }
    }

    /// `use_mirror` at herself.
    // not modelled: hcolor, the colour a hallucinating hero looks, by the
    // display's own random numbers (M8)
    // C: part of apply.c use_mirror
    fn mirror_at_herself(&mut self, mirror: &str, useeit: bool, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let uvisage = self.beautiful();
        if !useeit {
            let face = self.body_part(self.player_id, Part::Face);
            say(events, &Messages::cant_see_your_face(uvisage, face, loc));
            return;
        }
        let form = self.youmonst_data().and_then(|d| d.id);
        let vampire = self.youmonst_data().is_some_and(is_vampire);
        let look = if form == Some(M::FLOATING_EYE) {
            self.mirror_freezes_her(mirror, events);
            return;
        } else if vampire || self.is_vampshifter(self.player_id) {
            MirrorSelf::NoReflection
        } else if form == Some(M::UMBER_HULK) {
            say(
                events,
                Messages::mirror_self(MirrorSelf::NotLikeYou, loc).as_str(),
            );
            let more = self.d(3, 4);
            let confused = self.hero.afflictions.transient.confused;
            self.make_confused(confused + more, false, events);
            return;
        } else if self.hallucination() {
            return;
        } else if self.uprop(Prop::Sick).intrinsic != 0 {
            MirrorSelf::Peaked
        } else if self.u_uhs() >= 3 {
            MirrorSelf::Undernourished // WEAK
        } else if self.hero.upolyd() {
            let gender = match self.hero_female() {
                true => MonGender::Female,
                false => MonGender::Male,
            };
            let name = form.map_or("", |id| pmname(id, gender));
            say(events, &Messages::mirror_look_like(name, loc));
            return;
        } else {
            MirrorSelf::As(uvisage)
        };
        say(events, &Messages::mirror_self(look, loc));
    }

    /// A floating eye's form meets her own gaze.
    // C: part of apply.c use_mirror
    fn mirror_freezes_her(&mut self, mirror: &str, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if self.free_action() {
            say(events, Messages::stiffen_under_your_gaze(loc));
            return;
        }
        let hallu = self.hallucination();
        say(
            events,
            &Messages::frozen_yourself(hallu.then_some(mirror), loc),
        );
        if !hallu || self.rn2(4) == 0 {
            let turns = self.rnd(MAXULEV + 6 - self.hero_level());
            self.nomul_wake(turns, true);
            self.moveloop.multi_reason = Some(MultiReason::GazingIntoAMirror);
        }
    }

    /// C `bhit(u.dx, u.dy, COLNO, INVIS_BEAM, ...)`: the first monster that
    /// the light of the mirror meets, and `notonhead`. Nothing meets one that
    /// neither shows nor sees the invisible.
    // C: part of zap.c bhit
    fn bhit_invis_beam(&mut self, (dx, dy): (i32, i32)) -> Option<ActorId> {
        let mut at = self.hero_coord();
        for _ in 0..COLNO {
            let next = isok(at.x as i32 + dx, at.y as i32 + dy)?;
            if let Some(mon) = self.mon_at(next) {
                let sees = self.mdat(mon).is_some_and(perceives);
                if !self.arena.actors[mon].mon.minvis || sees {
                    self.attack.bhitpos = Some(next);
                    self.attack.notonhead = self.arena.actors[mon].coord != next;
                    return Some(mon);
                }
            }
            let tile = self.level.get_tile(next);
            if !zap_pos(tile) || closed_door(tile) {
                return None;
            }
            at = next;
        }
        None
    }

    /// `use_mirror` at `mon`, which has eyes.
    // C: part of apply.c use_mirror
    fn mirror_at_monster(
        &mut self,
        obj: ItemId,
        mirror: &str,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        let Some(ptr) = self.mdat(mon).cloned() else {
            return;
        };
        let rec = self.arena.actors[mon].clone();
        let vis = self.canseemon(&rec);
        let how_seen = if vis { self.howmonseen(&rec) } else { 0 };
        // whether monster is able to use its vision-based capabilities
        let sees = !rec.mon.minvis || perceives(&ptr);
        let monable = !rec.is_cancelled && sees;
        let who = monnam_cap(&self.monster_view(mon), loc);
        let line = if rec.mon.msleeping {
            Messages::too_tired_to_look(&who, mirror, loc)
        } else if !rec.mon.mcansee {
            Messages::cant_see_right_now(&who, loc)
        } else if self.invis() && !perceives(&ptr) {
            Messages::fails_to_notice(&who, mirror, loc)
        } else if how_seen & SEENMON == MONSEEN_INFRAVIS {
            // infravision doesn't produce an image in the mirror
            let sex = sex_of(self.mon_gender(mon));
            Messages::too_far_in_the_dark(&who, sex, loc)
        } else if matches!(ptr.glyph, 'V' | ' ') || self.is_vampshifter(mon) {
            Messages::has_no_reflection(&who, loc) // S_VAMPIRE, S_GHOST
        } else if monable && self.mirror_is_special(obj, mirror, (mon, vis), events) {
            return;
        } else {
            self.mirror_to_the_rest(mon, vis, events);
            return;
        };
        if vis {
            say(events, &line);
        }
    }

    /// The monsters that do special things at the sight of themselves:
    /// whether `mon` is one.
    // C: part of apply.c use_mirror
    fn mirror_is_special(
        &mut self,
        obj: ItemId,
        mirror: &str,
        (mon, vis): (ActorId, bool),
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        let Some(ptr) = self.mdat(mon).cloned() else {
            return false;
        };
        let view = self.monster_view(mon);
        if ptr.id == Some(M::MEDUSA) {
            let away = |v: &_, what: &str, l| Messages::gaze_reflected_away(v, what, true, l);
            if self.mon_reflects_say(mon, away, events) {
                return true;
            }
            if vis {
                say(events, &Messages::turned_to_stone(&view, loc));
            }
            self.attack.stoned = true;
            self.killed(mon, events);
        } else if ptr.id == Some(M::FLOATING_EYE) {
            let damd = ptr.attacks.first().map_or(0, |a| u32::from(a.d));
            let mut tmp = self.d(self.arena.actors[mon].level, damd) as i32;
            if self.rn2(4) == 0 {
                tmp = 120;
            }
            if vis {
                let who = monnam_cap(&view, loc);
                say(events, &Messages::frozen_by_reflection(&who, loc));
            } else if let Some(you) = self.you_hear() {
                say(events, &Messages::hear_it_stop_moving(you, loc));
            }
            let frozen = self.arena.actors[mon].mon.mfrozen as i32;
            self.paralyze_monst(mon, frozen + tmp);
        } else if ptr.id == Some(M::UMBER_HULK) {
            if vis {
                let who = monnam_cap(&view, loc);
                say(events, &Messages::confuses_itself(&who, loc));
            }
            self.arena.actors[mon].mon.mconf = true;
        } else if ptr.glyph == 'n' || ptr.id == Some(M::AMOROUS_DEMON) {
            self.mirror_taken(obj, mirror, (mon, vis), events); // S_NYMPH
        } else {
            return false;
        }
        true
    }

    /// The vain take the mirror and go.
    // C: part of apply.c use_mirror
    fn mirror_taken(
        &mut self,
        obj: ItemId,
        mirror: &str,
        (mon, vis): (ActorId, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let loc = self.locale;
        if vis {
            // "<mon> admires self in your mirror"
            let who = monnam_cap(&self.monster_view(mon), loc);
            let sex = sex_of(self.mon_gender(mon));
            say(events, &Messages::admires_itself(&who, sex, mirror, loc));
            let sex = sex_of(self.mon_gender(mon)); // C mhe(mtmp)
            say(events, &Messages::takes_the_mirror(sex, loc));
        } else {
            say(events, &Messages::steals_your_mirror(mirror, loc));
        }
        self.setnotworn(obj); // in case mirror was wielded
        self.freeinv(obj);
        self.mpickobj(mon, obj, events);
        if !self.tele_restrict(mon, events) {
            self.rloc(mon, RLOC_MSG, events);
        }
    }

    /// The monsters that take fright at their reflection, or ignore it.
    // C: part of apply.c use_mirror
    fn mirror_to_the_rest(&mut self, mon: ActorId, vis: bool, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let Some(ptr) = self.mdat(mon).cloned() else {
            return;
        };
        let view = self.monster_view(mon);
        let who = monnam_cap(&view, loc);
        let minvis = self.arena.actors[mon].mon.minvis;
        let shy = !is_unicorn(&ptr) && !humanoid(&ptr) && !is_demon(&ptr);
        if shy && (!minvis || perceives(&ptr)) && self.rn2(5) != 0 {
            if self.arena.actors[mon].mon.mfrozen != 0 {
                let line = match vis {
                    true => Messages::no_obvious_reaction(&mon_nam(&view, loc), loc),
                    false => Messages::silly_gesturing(self.you_feel(), loc),
                };
                say(events, &line);
                return;
            }
            if vis {
                say(events, &Messages::frightened_by_reflection(&who, loc));
            }
            let turns = self.d(2, 4) as i32;
            self.monflee(mon, turns, false, false, events);
        } else if !self.blind() && !(minvis && !self.see_invisible()) {
            let his = self.mhis(mon);
            // C tests here again what got it this far: eyes, sight, its head
            let line = match minvis && !perceives(&ptr) {
                true => Messages::seems_not_to_notice_reflection(&who, his, loc),
                false => Messages::ignores_reflection(&who, his, loc),
            };
            say(events, &line);
        }
    }
}

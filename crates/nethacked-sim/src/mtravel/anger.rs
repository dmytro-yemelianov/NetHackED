//! Anger (V2; C mon.c `setmangry`, `peacefuls_respond`, mondata.c
//! `big_little_match`).

use crate::attack_state::PlnMsg;
use nethacked_arena::ActorId;
use nethacked_core::{adjalign, alignlim};
use nethacked_data::mondata::{humanoid, is_watch, mindless};
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::makemon::STRAT_WAITMASK;
use crate::mkobj::species::little_to_big;
use crate::world::{say, SimulationWorld};

/// C `big_little_match(montyp1, montyp2)` (mondata.c:1331): the same species,
/// or one grows up into the other.
// C: mondata.c big_little_match
pub fn big_little_match(a: M, b: M, same_class: bool) -> bool {
    if a == b {
        return true;
    }
    if !same_class {
        return false;
    }
    let grows_into = |from: M, to: M| {
        let mut l = from;
        loop {
            let big = little_to_big(l);
            if big == l {
                return false;
            }
            if big == to {
                return true;
            }
            l = big;
        }
    };
    grows_into(a, b) || grows_into(b, a)
}

impl SimulationWorld {
    /// C `setmangry(mtmp, via_attack)` (mon.c:4265): striking from an
    /// Elbereth the monster heeds costs alignment and the engraving; it stops
    /// waiting; a peaceful one that is not tame turns hostile, with its line
    /// or a growl, and the others who see it respond.
    // not modelled: `u.ualign.abuse`; `context.mon_moving`, as only the
    // hero's deeds call it
    // C: mon.c setmangry
    pub fn setmangry(&mut self, mon: ActorId, via_attack: bool, events: &mut Vec<GameEvent>) {
        if via_attack {
            self.hypocrite(mon, events);
        }
        let m = &mut self.arena.actors[mon];
        m.mon.mstrategy &= !STRAT_WAITMASK;
        if !m.is_peaceful || m.tameness > 0 {
            return;
        }
        m.is_peaceful = false;
        let target = m.clone();
        let lim = alignlim(self.scheduler.turn);
        let delta = if target.mon.ispriest {
            if self.p_coaligned(&target) {
                -5
            } else {
                2
            }
        } else {
            -1
        };
        self.alignment_record = adjalign(self.alignment_record, delta, lim);
        let speaks = self.mdat(mon).is_some_and(humanoid) || target.mon.isshk || target.mon.isgd;
        if speaks {
            if self.couldsee(target.coord) {
                let who = self.mon_nam(&target);
                say(events, &Messages::gets_angry(&who, self.locale));
            }
        } else {
            self.growl(mon, events);
        }
        self.qst_guardians_respond(&target, events);
        self.peacefuls_respond(mon, events);
    }

    /// The hypocrite of `setmangry` (mon.c:4267): the hero strikes from an
    /// Elbereth that scares `mon`, or at a peaceful one.
    // C: mon.c setmangry
    fn hypocrite(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let here = self.hero_coord();
        let engraved = self.level.get_engraving(here);
        if !engraved.is_some_and(|e| e.text.eq_ignore_ascii_case("Elbereth")) {
            return;
        }
        if !(self.onscary(here, mon) || self.arena.actors[mon].is_peaceful) {
            return;
        }
        say(events, Messages::feel_hypocrite(self.locale));
        let lim = alignlim(self.scheduler.turn);
        let n = if self.alignment_record > 5 {
            -5
        } else {
            -(self.rnd(5) as i32)
        };
        self.alignment_record = adjalign(self.alignment_record, n, lim);
        if !self.blind() {
            say(events, Messages::engraving_fades(self.locale));
        }
        self.level.remove_engraving(here);
    }

    /// C `qst_guardians_respond()` (mon.c:4135), when the hero attacks her own
    /// quest leader: his guardians are angry.
    // C: mon.c qst_guardians_respond
    fn qst_guardians_respond(
        &mut self,
        target: &nethacked_arena::ActorRecord,
        events: &mut Vec<GameEvent>,
    ) {
        let quest_cfg = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        if !target.name.eq_ignore_ascii_case(quest_cfg.leader_name) {
            return;
        }
        let mut got_mad = 0u32;
        for mon in self.fmon() {
            let m = &mut self.arena.actors[mon];
            if !m.is_dead && m.is_peaceful && m.name.eq_ignore_ascii_case(quest_cfg.guardian_name) {
                m.is_peaceful = false;
                got_mad += 1;
            }
        }
        if got_mad > 0 {
            let line =
                Messages::guardians_angry_too(quest_cfg.guardian_name, got_mad > 1, self.locale);
            say(events, &line);
        }
    }

    /// C `peacefuls_respond(mtmp)` (mon.c:4163): the peacefuls who see the
    /// hero strike `mon` react in C's order: a humanoid may gasp (`rn2(5)`),
    /// flees when `rn2(10)` beats its level (`rn2(50)` turns), else is
    /// angry; an animal of `mon`'s family growls (`rn2(4)`) and flees
    /// (`rn2(6)`, `rn2(25)` turns), one time in three.
    // not modelled: the option `verbose`, on (the interface, M8)
    // C: mon.c peacefuls_respond
    pub fn peacefuls_respond(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let Some(species) = self.mdat(mon).and_then(|d| d.id.map(|id| (id, d.glyph))) else {
            return;
        };
        for other in self.fmon() {
            let o = &self.arena.actors[other];
            if o.hp == 0 || other == mon {
                continue;
            }
            let Some(odat) = self.mdat(other).cloned() else {
                continue;
            };
            let watches = !mindless(&odat) && o.is_peaceful && self.couldsee(o.coord);
            if !(watches && !o.mon.msleeping && o.mon.mcansee && self.m_canseeu(other)) {
                continue;
            }
            if humanoid(&odat) || o.mon.isshk || o.mon.ispriest {
                self.humanoid_responds(other, mon, odat.level, events);
            } else if odat.glyph == species.1
                && odat
                    .id
                    .is_some_and(|id| big_little_match(species.0, id, true))
                && self.rn2(3) == 0
            {
                self.animal_responds(other, events);
            }
        }
    }

    /// A humanoid of `peacefuls_respond` (mon.c:4183): a gasp, flight, anger.
    // C: mon.c peacefuls_respond
    fn humanoid_responds(
        &mut self,
        mon: ActorId,
        struck: ActorId,
        mlevel: u32,
        events: &mut Vec<GameEvent>,
    ) {
        if self.mdat(mon).is_some_and(is_watch) {
            say(events, Messages::watch_halt(self.locale));
            self.angry_guards(self.h_or_e(Prop::Deaf), events);
            return;
        }
        let quest = nethacked_core::get_role_quest_config_or_default(&self.role_name);
        let guardian = quest.guardian_name;
        // the quest leader is angry only for his own guardians
        let leader = self.is_named(mon, quest.leader_name) && !self.is_named(struck, guardian);
        let (mut buf, mut needpunct) = self.bystander_gasps(mon).unwrap_or_default();
        let mut exclaimed = !buf.is_empty();
        let m = &self.arena.actors[mon];
        if m.mon.isshk || m.mon.ispriest || leader {
            if exclaimed {
                say(events, &Messages::then_shrugs(&buf, self.locale));
            }
            return;
        }
        // quest guardians do not turn to flee
        if mlevel < self.rn2(10) && !self.is_named(mon, guardian) {
            let m = &self.arena.actors[mon];
            let alreadyfleeing = m.is_fleeing || m.mon.mfleetim != 0;
            let fleetime = self.rn2(50) as i32 + 25;
            self.monflee(mon, fleetime, true, !exclaimed, events);
            if exclaimed {
                if !alreadyfleeing {
                    buf = Messages::and_turns_to_flee(&buf, self.locale);
                    needpunct = false;
                }
            } else {
                exclaimed = true;
            }
        }
        if !buf.is_empty() {
            say(
                events,
                &format!("{buf}{}", if needpunct { "." } else { "" }),
            );
        }
        if self.arena.actors[mon].tameness == 0 {
            self.angry_bystander(mon, exclaimed, events);
        }
    }

    /// One time in five `mon` gasps or exclaims: the start of its line, and whether the line
    /// still wants its full stop.
    // C: mon.c peacefuls_respond
    fn bystander_gasps(&mut self, mon: ActorId) -> Option<(String, bool)> {
        if self.h_or_e(Prop::Deaf) || self.rn2(5) != 0 {
            return None;
        }
        let gasp = self.maybe_gasp(mon)?;
        let who = self.mon_nam(&self.arena.actors[mon]);
        let start = gasp.get(..4);
        let gasps = start.is_some_and(|g| g.eq_ignore_ascii_case("gasp"));
        let said = (!gasps).then_some(gasp.as_str());
        Some((Messages::peaceful_gasps(&who, said, self.locale), gasps))
    }

    /// Whether `mon` is of the species `name` (C `mon->data == &mons[..]`).
    // C: mon.c peacefuls_respond
    fn is_named(&self, mon: ActorId, name: &str) -> bool {
        let id = self.ruleset.monster(name).and_then(|d| d.id);
        id.is_some() && self.mdat(mon).and_then(|d| d.id) == id
    }

    /// One who saw it and is no pet turns hostile (mon.c:4232).
    // C: mon.c peacefuls_respond
    fn angry_bystander(&mut self, mon: ActorId, exclaimed: bool, events: &mut Vec<GameEvent>) {
        let m = &mut self.arena.actors[mon];
        m.is_peaceful = false;
        m.mon.mstrategy &= !STRAT_WAITMASK;
        let lim = alignlim(self.scheduler.turn);
        self.alignment_record = adjalign(self.alignment_record, -1, lim);
        if !exclaimed {
            let who = self.mon_nam(&self.arena.actors[mon]);
            say(events, &Messages::gets_angry(&who, self.locale));
        }
    }

    /// An animal of the struck one's family (mon.c:4245): a growl, flight.
    // C: mon.c peacefuls_respond
    fn animal_responds(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let mut exclaimed = false;
        if self.rn2(4) == 0 {
            // a growl that says nothing leaves iflags.last_msg as it was,
            // also from an earlier command
            self.growl(mon, events);
            exclaimed = self.last_msg(events) == PlnMsg::Growl;
        }
        if self.rn2(6) != 0 {
            let m = &self.arena.actors[mon];
            let alreadyfleeing = m.is_fleeing || m.mon.mfleetim != 0;
            let fleetime = self.rn2(25) as i32 + 15;
            self.monflee(mon, fleetime, true, !exclaimed, events);
            if exclaimed && !alreadyfleeing {
                say(events, Messages::and_then_starts_to_flee(self.locale));
            }
        }
    }
}

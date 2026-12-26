//! The one line about a monster or the hero (C insight.c).

use nethacked_arena::{ActorId, MApType, MSpeed};
use nethacked_data::mondata::{digests, enfolds, haseyes, is_animal};
use nethacked_data::{MonsterDef, MonsterSize, MonsterSpeciesId as M, Prop};
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::monnam::look::Hidden;
use nethacked_i18n::monnam::{self, Article, SUPPRESS_INVISIBLE, SUPPRESS_IT};
use nethacked_i18n::{BodySize, Messages, StatusFigures, StatusNote as N, WoundedLeg};
use nethacked_types::{Alignment, Coord, Locale};

use crate::afflict::{SICK_NONVOMITABLE, SICK_VOMITABLE};
use crate::events::GameEvent;
use crate::mdeath::sticks;
use crate::mtravel::STRAT_WAITMASK;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

/// C `size_str(msize)`.
// C: insight.c size_str
fn body_size(size: MonsterSize) -> BodySize {
    match size {
        MonsterSize::Tiny => BodySize::Tiny,
        MonsterSize::Small => BodySize::Small,
        MonsterSize::Medium => BodySize::Medium,
        MonsterSize::Large => BodySize::Large,
        MonsterSize::Huge => BodySize::Huge,
        MonsterSize::Gigantic => BodySize::Gigantic,
    }
}

impl SimulationWorld {
    /// C `mstatusline(mtmp)`: how a monster is, for a stethoscope and a wand
    /// of probing. `at` is C's `bhitpos`, the square of it that she touches.
    // C: insight.c mstatusline
    pub(crate) fn mstatusline(&mut self, mtmp: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let mut notes = self.kind_notes(mtmp, at);
        self.hiding_notes(mtmp, at, &mut notes);
        self.plight_notes(mtmp, &mut notes);
        self.bond_notes(mtmp, &mut notes);
        let who = monnam::x_monnam(
            &self.monster_view(mtmp),
            Article::Your,
            None,
            SUPPRESS_IT | SUPPRESS_INVISIBLE,
            false,
            loc,
        );
        let m = &self.arena.actors[mtmp];
        let align = match self.mon_aligntyp(m) {
            -1 => Some(Alignment::Chaotic),
            0 => Some(Alignment::Neutral),
            1 => Some(Alignment::Lawful),
            _ => None,
        };
        let size = self.mdat(mtmp).map_or(MonsterSize::Medium, |d| d.size);
        let figures = StatusFigures {
            level: m.level as i32,
            hp: m.hp as i32,
            hp_max: m.max_hp as i32,
            ac: self.find_mac(mtmp),
        };
        let line = Messages::monster_status(&who, align, body_size(size), figures, &notes, loc);
        say(events, &line);
    }

    /// Whose it is and what it is.
    // C: part of mstatusline (insight.c)
    fn kind_notes(&self, mtmp: ActorId, at: Coord) -> Vec<N> {
        let m = &self.arena.actors[mtmp];
        let mut notes = Vec::new();
        if m.is_tame {
            notes.push(N::Tame);
        } else if m.is_peaceful {
            notes.push(N::Peaceful);
        }
        if self.mdat(mtmp).and_then(|d| d.id) == Some(M::LONG_WORM) {
            notes.push(match self.count_wsegs(mtmp) {
                0 => N::SingleSegment,
                // the head counts as one of them
                nsegs => N::Segment(self.wseg_at(mtmp, at.x as i32, at.y as i32), nsegs + 1),
            });
        }
        let shape = self.mdat(mtmp).map(std::ptr::from_ref);
        let innate = self
            .cham_of(mtmp)
            .map(|c| std::ptr::from_ref(&self.ruleset.monsters[c]));
        if innate.is_some() && innate != shape {
            notes.push(N::Shapechanger);
        }
        if m.mon.meating != 0 {
            notes.push(N::Eating);
        }
        notes
    }

    // C: part of mstatusline (insight.c)
    fn hiding_notes(&mut self, mtmp: ActorId, at: Coord, notes: &mut Vec<N>) {
        let m = &self.arena.actors[mtmp];
        let (coord, hides) = (m.coord, m.mon.mundetected);
        let posed = m.mon.m_ap_type;
        if !hides && posed == MApType::Nothing && self.visible_region_at(at).is_none() {
            return;
        }
        let hidden = match posed {
            MApType::Monster => Some(Hidden::Masquerading(self.masquerade(mtmp))),
            _ => self.mhidden_description(mtmp),
        };
        notes.extend(hidden.map(N::Hidden));
        notes.extend(self.cloud_at(coord).map(N::Cloud));
    }

    // C: part of mstatusline (insight.c)
    fn plight_notes(&self, mtmp: ActorId, notes: &mut Vec<N>) {
        let m = &self.arena.actors[mtmp];
        let still = if m.mon.msleeping {
            Some(N::Asleep)
        } else if m.mon.mfrozen != 0 || !m.mon.mcanmove {
            Some(N::CantMove)
        } else {
            (m.mon.mstrategy & STRAT_WAITMASK != 0).then_some(N::Meditating)
        };
        let speed = match m.mon.mspeed {
            MSpeed::Fast => Some(N::Fast),
            MSpeed::Slow => Some(N::Slow),
            _ => None,
        };
        let has = |is: bool, note: N| is.then_some(note);
        let all = [
            has(m.is_cancelled, N::Cancelled),
            has(m.mon.mconf, N::Confused),
            has(m.mon.mblinded != 0 || !m.mon.mcansee, N::Blind),
            has(m.mon.mstun, N::Stunned),
            still,
            has(m.is_fleeing, N::Scared),
            has(m.mon.mtrapped, N::Trapped),
            speed,
            has(m.mon.minvis, N::Invisible),
        ];
        notes.extend(all.into_iter().flatten());
    }

    /// What it has to do with the hero.
    // C: part of mstatusline (insight.c)
    fn bond_notes(&self, mtmp: ActorId, notes: &mut Vec<N>) {
        if self.plight.ustuck == Some(mtmp) {
            let is = |f: fn(&MonsterDef) -> bool| self.mdat(mtmp).is_some_and(f);
            // being engulfed takes priority over a hero that sticks
            notes.push(match self.plight.uswallow {
                true if is(digests) => N::DigestingYou,
                true if is(is_animal) && !is(enfolds) => N::SwallowingYou,
                true => N::EngulfingYou,
                false if self.youmonst_data().is_some_and(sticks) => N::HeldByYou,
                false => N::HoldingYou,
            });
        }
        if self.usteed() == Some(mtmp) {
            notes.push(N::CarryingYou);
            // her own wounds are the steed's when mounted
            notes.extend(self.injured_legs(mtmp));
        }
        if self.arena.actors[mtmp].mon.mleashed {
            notes.push(N::Leashed);
        }
    }

    /// ", injured leg" or legs of `who`, if `Wounded_legs`.
    // C: part of mstatusline and ustatusline (insight.c)
    fn injured_legs(&self, who: ActorId) -> Option<N> {
        let leg = self.body_part(who, Part::Leg);
        self.wounded_legs().then(|| {
            N::Injured(match self.wounded_side() {
                WoundedLeg::Both => makeplural(leg),
                _ => leg.to_string(),
            })
        })
    }

    /// C `ustatusline()`: how the hero is.
    // C: insight.c ustatusline
    pub(crate) fn ustatusline(&mut self, events: &mut Vec<GameEvent>) {
        let mut notes = self.illness_notes();
        self.sense_notes(&mut notes);
        notes.extend(self.holder_note());
        let cloud = self.cloud_here().filter(|_| !self.plight.uswallow);
        notes.extend(cloud.map(N::Cloud));
        let u = &self.arena.actors[self.player_id];
        let mlevel = self.youmonst_data().map_or(0, |d| d.level as i32);
        let figures = StatusFigures {
            level: if self.hero.upolyd() {
                mlevel
            } else {
                u.level as i32
            },
            hp: u.hp as i32,
            hp_max: u.max_hp as i32,
            ac: u.ac,
        };
        let line = Messages::hero_status(
            &u.name,
            self.hero_alignment(),
            self.alignment_record,
            figures,
            &notes,
            self.locale,
        );
        say(events, &line);
    }

    /// The cloud on the hero's own square: poison gas if it does damage.
    fn cloud_here(&self) -> Option<bool> {
        let reg = self.visible_region_at(self.hero_coord())?;
        Some(self.reg_damg(reg) != 0)
    }

    // C: part of ustatusline (insight.c)
    fn illness_notes(&self) -> Vec<N> {
        let mut notes = Vec::new();
        if self.uprop(Prop::Sick).intrinsic != 0 {
            let kind = i32::from(self.plight.usick_type);
            notes.push(N::Dying {
                food: kind & SICK_VOMITABLE != 0,
                illness: kind & SICK_NONVOMITABLE != 0,
            });
        }
        let has = |is: bool, note: N| is.then_some(note);
        let all = [
            has(self.stoned_left() != 0, N::Solidifying),
            has(self.slimed_left() != 0, N::Slimy),
            has(self.strangled(), N::Strangled),
            has(self.vomiting_left() != 0, N::Nauseated),
            has(self.confusion(), N::Confused),
        ];
        notes.extend(all.into_iter().flatten());
        notes
    }

    // C: part of ustatusline (insight.c)
    fn sense_notes(&self, notes: &mut Vec<N>) {
        if self.blind() {
            notes.push(N::Blind);
            let cream = self.plight.ucreamed;
            if cream != 0 {
                let longer = self.hero.afflictions.transient.blinded > cream;
                let eyeless = !self.youmonst_data().is_none_or(haseyes);
                let cover = longer || self.blindfolded() || eyeless;
                notes.push(N::Creamed { cover });
            }
        }
        if self.stunned() {
            notes.push(N::Stunned);
        }
        if self.usteed().is_none() {
            notes.extend(self.injured_legs(self.player_id));
        }
        if self.glib() {
            notes.push(N::Slippery(self.fingers_or_gloves()));
        }
        let has = |is: bool, note: N| is.then_some(note);
        let fast = if self.very_fast() {
            N::VeryFast
        } else {
            N::Fast
        };
        let posing = !self.plight.uundetected && self.u_ap_type() != MApType::Nothing;
        let all = [
            has(self.plight.utrap != 0, N::Trapped),
            has(self.h_or_e(Prop::Fast), fast),
            has(self.plight.uundetected, N::Concealed),
            has(posing, N::Disguised),
            has(self.invis(), N::Invisible),
        ];
        notes.extend(all.into_iter().flatten());
    }

    // C: part of ustatusline (insight.c)
    fn holder_note(&self) -> Option<N> {
        let ustuck = self.plight.ustuck?;
        let who = monnam::a_monnam(&self.monster_view(ustuck), self.locale);
        Some(if self.plight.uswallow {
            match self.mdat(ustuck).is_some_and(digests) {
                true => N::DigestedBy(who),
                false => N::EngulfedBy(who),
            }
        } else if self.youmonst_data().is_some_and(sticks) {
            N::Holding(who)
        } else {
            N::HeldBy(who)
        })
    }

    /// The species a monster plays, with its article.
    // C: part of mhidden_description (pager.c)
    fn masquerade(&self, mtmp: ActorId) -> String {
        let m = &self.arena.actors[mtmp];
        let what = nethacked_data::pmname(M(m.mon.mappearance as u16), crate::monnam::mgender(m));
        match self.locale {
            Locale::En => nethacked_i18n::an(what),
            Locale::Uk => nethacked_i18n::t_monster(what, self.locale),
        }
    }
}

//! Distance attacks by pole-weapons (C apply.c `use_pole`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{Messages, ReachLine};
use nethacked_types::{Coord, Direction, SkillLevel, Tile, TrapType};

use crate::events::GameEvent;
use crate::mturn::swap::tame;
use crate::props::effects::dist2;
use crate::question::{Asker, ItemsAsk, PendingQuestion};
use crate::throw::Shot;
use crate::uhitm::Shown;
use crate::weapon::is_pole;
use crate::world::{say, SimulationWorld};

/// C `gp.polearm_range_min`, `gp.polearm_range_max`: squares of distances.
#[derive(Clone, Copy)]
struct Reach {
    min: i64,
    max: i64,
}

impl SimulationWorld {
    pub(super) fn reach_says(&self, line: ReachLine, events: &mut Vec<GameEvent>) {
        say(events, Messages::reach_line(line, self.locale));
    }

    /// How well she handles what she wields.
    pub(super) fn wielded_skill(&self) -> SkillLevel {
        self.uwep_skill_type()
            .map_or(SkillLevel::Restricted, |s| self.hero.skills.level(s))
    }

    /// How far she reaches with what she wields: straight ahead only while
    /// unskilled and basic; skilled, a knight's jump too; expert, diagonally.
    // C: apply.c calc_pole_range, grapple_range
    pub(super) fn reach_max(&self) -> i64 {
        match self.wielded_skill() {
            SkillLevel::Skilled => 5,
            level if level > SkillLevel::Skilled => 8,
            _ => 4,
        }
    }

    /// Calculate allowable range (pole's reach is always 2 steps).
    // C: apply.c calc_pole_range
    fn calc_pole_range(&self) -> Reach {
        Reach {
            min: 4,
            max: self.reach_max(),
        }
    }

    /// C `glyph_is_poleable`: a monster, an 'I' or a statue.
    fn poleable(&self, glyph: Shown) -> bool {
        matches!(glyph, Shown::Monster(_) | Shown::Invisible) || self.shows(glyph, K::STATUE)
    }

    /// Whether `glyph` is an object of the type `otyp`.
    fn shows(&self, glyph: Shown, otyp: K) -> bool {
        matches!(glyph, Shown::Object(id) if self.otyp(id) == Some(otyp))
    }

    // C: apply.c get_valid_polearm_position
    fn get_valid_polearm_position(&self, at: Coord, reach: Reach) -> bool {
        let dist = dist2(self.hero_coord(), at);
        (reach.min..=reach.max).contains(&dist)
            && (self.cansee(at) || (self.couldsee(at) && self.poleable(self.glyph_at(at))))
    }

    /// Find pos of monster in range, if only one monster.
    // C: apply.c find_poleable_mon
    fn find_poleable_mon(&self, reach: Reach) -> Option<Coord> {
        let impaired = self.confusion() || self.stunned() || self.hallucination();
        let u = self.hero_coord();
        let rt = reach.max.isqrt() as i32;
        let mut mpos = None;
        for (dx, dy) in (-rt..=rt).flat_map(|dx| (-rt..=rt).map(move |dy| (dx, dy))) {
            let Some(at) = crate::monmove::isok(u.x as i32 + dx, u.y as i32 + dy) else {
                continue;
            };
            if !self.get_valid_polearm_position(at, reach) {
                continue;
            }
            let glyph = self.glyph_at(at);
            // flags.confirm is on
            let spared = |m: ActorId| {
                let m = &self.arena.actors[m];
                tame(m) || m.is_peaceful
            };
            if !impaired && matches!(glyph, Shown::Monster(_)) && self.m_at(at).is_some_and(spared)
            {
                continue;
            }
            if self.poleable(glyph) && (impaired || !self.shows(glyph, K::STATUE)) {
                if mpos.is_some() {
                    return None; // more than one candidate location
                }
                mpos = Some(at);
            }
        }
        mpos
    }

    /// The monster she hit last, if she senses it within `reach`.
    // C: part of apply.c use_pole, could_pole_mon
    fn polearm_hitmon(&self, reach: Reach) -> Option<Coord> {
        let m = self.arena.actors.get(self.marks.polearm_hitmon?)?;
        let dist = dist2(self.hero_coord(), m.coord);
        let near = (reach.min..=reach.max).contains(&dist);
        (!m.is_dead && self.sensemon(m) && near).then_some(m.coord)
    }

    /// Whether she wields a polearm and there is at least one monster she
    /// could hit with it.
    // C: apply.c could_pole_mon
    pub(crate) fn could_pole_mon(&self) -> bool {
        let uwep = self.uwep().and_then(|w| self.weapon_obj(w));
        if !uwep.as_ref().is_some_and(is_pole) {
            return false;
        }
        let reach = self.calc_pole_range();
        self.find_poleable_mon(reach).is_some() || self.polearm_hitmon(reach).is_some()
    }

    /// Was Snickersnee used to attack at distance this turn already?
    // C: apply.c snickersnee_used_dist_attk
    fn snickersnee_used_dist_attk(&self, obj: ItemId) -> bool {
        self.is_art(Some(obj), "ART_SNICKERSNEE")
            && self.marks.snickersnee_turn == self.scheduler.turn as i64
    }

    /// Where `use_pole` looks first: the only monster in reach, else the one
    /// she hit last, else her own square.
    // C: part of apply.c use_pole
    pub(crate) fn pole_starts_at(&self) -> Coord {
        let reach = self.calc_pole_range();
        self.find_poleable_mon(reach)
            .or_else(|| self.polearm_hitmon(reach))
            .unwrap_or(self.hero_coord())
    }

    /// C `use_pole(obj, autohit)`: she wields it first, then is asked where
    /// to hit; `autohit` (`f`) takes the only monster in reach.
    // not modelled: display_polearm_positions, the squares she may hit,
    // shown as she looks (M8)
    // C: apply.c use_pole
    pub(crate) fn use_pole(
        &mut self,
        obj: ItemId,
        autohit: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if self.plight.uswallow {
            self.reach_says(ReachLine::NoRoom, events);
            return false;
        }
        if self.uwep() != Some(obj) {
            if !self.wield_tool(obj, Some("swing"), events) {
                return false;
            }
            self.moveloop.canned_rub = Some(obj); // C cmdq: apply it again
            return true;
        }
        let from = self.pole_starts_at();
        if autohit {
            return self.pole_hits(obj, from, true, events);
        }
        let prompt = Messages::where_to_hit(self.locale);
        say(events, prompt);
        self.ask_items(
            ItemsAsk::PoleWhere { pole: obj, from },
            prompt.into(),
            Vec::new(),
        );
        false
    }

    /// C `use_pole` once she has said where to hit.
    // C: apply.c use_pole
    pub(crate) fn pole_aimed(
        &mut self,
        obj: ItemId,
        at: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) {
        let took = at.is_some_and(|at| self.pole_hits(obj, at, false, events));
        self.applied(obj, took, events);
    }

    /// Why a pole cannot hit at `at`.
    // C: part of apply.c use_pole
    fn pole_cannot(&self, at: Coord, autohit: bool) -> Option<ReachLine> {
        let (u, reach) = (self.hero_coord(), self.calc_pole_range());
        let dist = dist2(u, at);
        if dist > reach.max {
            Some(ReachLine::TooFar)
        } else if dist < reach.min {
            Some(match autohit && at == u {
                true => ReachLine::WhatToHit,
                false => ReachLine::TooClose,
            })
        } else if !self.cansee(at) && !self.poleable(self.glyph_at(at)) {
            Some(ReachLine::CantSeeSpot)
        } else if !self.couldsee(at) {
            Some(ReachLine::CantReach) // Eyes of the Overworld
        } else {
            None
        }
    }

    /// The pole reaches for `at`. Returns whether it takes the move.
    // C: apply.c use_pole
    fn pole_hits(
        &mut self,
        obj: ItemId,
        at: Coord,
        autohit: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if let Some(why) = self.pole_cannot(at, autohit) {
            self.reach_says(why, events);
            return false;
        }
        let glyph = self.glyph_at(at);
        self.marks.polearm_hitmon = None;
        self.attack.bhitpos = Some(at);
        if let Some(mtmp) = self.m_at(at) {
            if self.attack_checks(mtmp, Some(obj), false, events) {
                if let Some(PendingQuestion::Attack(q)) = &mut self.pending {
                    q.asker = Asker::Pole { pole: obj };
                    return false;
                }
                return true; // discovered hidden monster at target spot
            }
            return self.pole_strikes(obj, mtmp, events);
        }
        self.pole_hits_nobody(at, glyph, events);
        events.extend(self.u_wipe_engr(2)); // same as for melee or throwing
        true
    }

    /// C `use_pole` after "Really attack?".
    // C: apply.c use_pole
    pub(crate) fn pole_attack_agreed(
        &mut self,
        pole: ItemId,
        mon: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) {
        let took = mon.is_some_and(|mon| self.pole_strikes(pole, mon, events));
        self.applied(pole, took, events);
    }

    /// The pole at the monster `mtmp`. Returns whether it takes the move:
    /// Snickersnee allows one free hit from a distance per turn.
    // C: part of apply.c use_pole
    fn pole_strikes(&mut self, obj: ItemId, mtmp: ActorId, events: &mut Vec<GameEvent>) -> bool {
        if self.overexertion(events) {
            return true; // burn nutrition; maybe pass out
        }
        self.marks.polearm_hitmon = Some(mtmp);
        if self.snickersnee_used_dist_attk(obj) {
            self.reach_says(ReachLine::BladeTooShort, events);
            return false;
        }
        self.check_caitiff(mtmp, events);
        let mut freehit = false;
        if self.is_art(Some(obj), "ART_SNICKERSNEE") {
            freehit = true;
            self.marks.snickersnee_turn = self.scheduler.turn as i64;
            if !self.deaf() {
                self.reach_says(ReachLine::Shkinng, events);
            }
        }
        self.applied_hits(mtmp, obj, events);
        events.extend(self.u_wipe_engr(2));
        !freehit
    }

    /// C `thitmonst(mtmp, uwep)`: the pole or the hook reaches `mtmp`.
    // C: part of apply.c use_pole, use_grapple
    pub(super) fn applied_hits(
        &mut self,
        mtmp: ActorId,
        uwep: ItemId,
        events: &mut Vec<GameEvent>,
    ) {
        let at = self.attack.bhitpos.unwrap_or(self.arena.actors[mtmp].coord);
        self.attack.notonhead = self.arena.actors[mtmp].coord != at;
        self.thitmonst(mtmp, uwep, &mut Shot::new(Direction::None, at), events);
    }

    /// The pole where no monster is: a statue, a boulder, solid terrain or
    /// nobody. `glyph` is what the map showed there.
    // C: part of apply.c use_pole
    fn pole_hits_nobody(&mut self, at: Coord, glyph: Shown, events: &mut Vec<GameEvent>) {
        if self.shows(glyph, K::STATUE) && self.sobj_at(K::STATUE, at) {
            let trap = self.trap_at(at) == Some(TrapType::Statue);
            if !trap
                || self
                    .activate_statue_trap(Some(at), at, false, events)
                    .is_none()
            {
                // Since statues look like monsters now, we say something
                // different from "you miss" or "there's nobody there"
                self.reach_says(ReachLine::ThumpStatue, events);
                self.wake_nearto(at, 25, events);
            }
            return;
        }
        // no monster here and no statue seen or remembered here
        self.unmap_invisible(at);
        let tile = self.level.get_tile(at);
        if self.shows(glyph, K::BOULDER) && self.sobj_at(K::BOULDER, at) {
            self.reach_says(ReachLine::ThumpBoulder, events);
            self.wake_nearto(at, 25, events);
        } else if !crate::props::accessible_at(tile) || tile.is_furniture() {
            // similar to 'F'orcefight with a melee weapon
            let what = match glyph {
                _ if matches!(tile, Tile::Stone | Tile::SecretCorr) => Some("stone"),
                Shown::Cmap(sym) => Some(MAP_SYMS[sym].explain),
                _ => None,
            };
            say(events, &Messages::uselessly_attack(what, self.locale));
        } else {
            self.reach_says(ReachLine::NoOneThere, events);
        }
    }
}

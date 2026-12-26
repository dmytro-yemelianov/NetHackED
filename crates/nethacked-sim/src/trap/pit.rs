//! A pit: who falls into it, a boulder that fills it and the way out of it
//! (C trap.c), card T2.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{is_clinger, passes_walls};
use nethacked_data::{MonsterDef, MonsterSize};
use nethacked_data::{MonsterSpeciesId as M, WornMask};
use nethacked_i18n::{EdgeWay, Messages, MonSelfTouch, PitFall, SelfTouch};
use nethacked_types::{Coord, TrapType};

use super::effects::{TRAP_EFFECT_FINISHED, TRAP_KILLED_MON};
use super::hit::TrapHit;
use super::pits::is_hole;
use crate::attributes::Attr;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::mtrap::mintrapflags::{FORCETRAP, RECURSIVETRAP, TOOKPLUNGE, VIASITTING};
use crate::mtravel::is_pit;
use crate::progress::A_STR;
use crate::sight::UTrapType;
use crate::trap::parts::Part;
use crate::world::{maybe_half_phys, say, SimulationWorld};

/// What `trapeffect_pit` knows of the hero's fall before she falls.
#[derive(Clone, Copy)]
struct Fall {
    trflags: u32,
    /// `trap->madeby_u`.
    yours: bool,
    /// `ttype == SPIKED_PIT`.
    spiked: bool,
    already_known: bool,
    plunged: bool,
    /// From a pit that joins this one.
    conj_pit: bool,
    /// From another pit beside it.
    adj_pit: bool,
    /// With the `m` prefix.
    deliberate: bool,
}

/// `u.umonnum`, or a monster, is a pit viper or a pit fiend.
fn of_the_pits(ptr: &MonsterDef) -> bool {
    matches!(ptr.id, Some(M::PIT_VIPER | M::PIT_FIEND))
}

impl SimulationWorld {
    /// C `trapeffect_pit`.
    // C: trap.c trapeffect_pit
    pub(crate) fn trapeffect_pit(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        if mon != self.player_id {
            return self.mon_in_pit(mon, trap, trflags, events);
        }
        let Some(record) = self.level.traps.get(&trap) else {
            return TRAP_EFFECT_FINISHED;
        };
        let u0 = self.plight.u0();
        let (dx, dy) = (
            (trap.x as i32 - u0.x as i32).signum(),
            (trap.y as i32 - u0.y as i32).signum(),
        );
        let mut fall = Fall {
            trflags,
            yours: record.madeby_u,
            spiked: record.trap_type == TrapType::SpikedPit,
            already_known: record.tseen,
            plunged: trflags & TOOKPLUNGE != 0,
            conj_pit: self.conjoined_pits(trap, u0, true),
            adj_pit: self.adj_nonconjoined_pit(trap, (dx, dy)),
            deliberate: false,
        };
        // KMH -- You can't escape the Sokoban level traps
        let sokoban = self.sokoban_rules();
        let flies = self.flying() && !fall.plunged && trflags & VIASITTING == 0;
        if !sokoban && (self.levitation() || flies) {
            return TRAP_EFFECT_FINISHED;
        }
        self.feeltrap(trap);
        if !sokoban && !fall.plunged && self.youmonst_data().is_some_and(is_clinger) {
            self.clings_above_pit(fall, events);
            return TRAP_EFFECT_FINISHED;
        }
        if !sokoban {
            fall.deliberate = self.says_into_the_pit(fall, events);
        }
        if self.pit_has_a_bottom(trap) {
            say(events, Messages::it_has_a_bottom(self.locale));
        } else if self.youmonst_data().is_some_and(of_the_pits) {
            say(events, Messages::how_pitiful(self.locale));
        }
        let spikes = self.on_the_spikes(fall, events);
        let utrap = 2 + self.rn2(6); // rn1(6, 2)
        self.set_utrap(utrap, UTrapType::Pit);
        if self.steedintrap(trap, None, events) == 0 {
            self.hurt_in_the_pit(fall, spikes, events);
        }
        TRAP_EFFECT_FINISHED
    }

    /// The wumpus reference: whether a Ranger falls for the first time into this pit of the
    /// quest's locate level.
    // C: part of trap.c trapeffect_pit
    fn pit_has_a_bottom(&mut self, trap: Coord) -> bool {
        let locate = self.at_level(self.dungeon.topology.qlocate_level);
        if !locate || !self.role_is(nethacked_data::RoleId::Ranger) {
            return false;
        }
        let pit = self.level.traps.get_mut(&trap);
        let Some(pit) = pit.filter(|t| !t.madeby_u && !t.once) else {
            return false;
        };
        pit.once = true;
        true
    }

    /// `trapeffect_pit` of a hero who clings to the ceiling.
    // C: trap.c trapeffect_pit
    fn clings_above_pit(&mut self, fall: Fall, events: &mut Vec<GameEvent>) {
        let locale = self.locale;
        if fall.already_known {
            let you_see = self.you_see();
            let line = Messages::pit_below(you_see, fall.yours, fall.spiked, locale);
            say(events, &line);
        } else {
            let line = Messages::pit_opens_up(fall.yours, fall.spiked, locale);
            say(events, &line);
            say(events, Messages::you_dont_fall_in(locale));
        }
    }

    /// `trapeffect_pit`'s line of how the hero comes in; whether she does
    /// so with care (C's `deliberate`).
    // C: trap.c trapeffect_pit
    fn says_into_the_pit(&mut self, fall: Fall, events: &mut Vec<GameEvent>) -> bool {
        let recursive = fall.trflags & RECURSIVETRAP != 0;
        let steed = self.steed_in_trap(if recursive { None } else { Some("poor") });
        // C iflags.menu_requested: the `m` prefix, which is not a run
        let menu_requested = self.move_ctx.nopick && self.move_ctx.run == 0;
        let verb;
        let how = if let Some(steed) = &steed {
            match recursive {
                true => PitFall::WithSteed(steed),
                false => PitFall::LeadSteed(steed),
            }
        } else if menu_requested && fall.already_known {
            verb = self.u_locomotion("lower yourself");
            PitFall::Carefully(&verb)
        } else if fall.conj_pit {
            PitFall::Adjacent
        } else if fall.adj_pit {
            PitFall::Debris(self.rn2(5) == 0)
        } else if !fall.plunged {
            PitFall::Fall
        } else if self.flying() {
            PitFall::Dive
        } else {
            PitFall::Plunge
        };
        let line = Messages::into_the_pit(how, fall.yours, self.locale);
        say(events, &line);
        matches!(how, PitFall::Carefully(_))
    }

    /// `trapeffect_pit`'s spikes under the hero: whether they hurt.
    // C: trap.c trapeffect_pit
    fn on_the_spikes(&mut self, fall: Fall, events: &mut Vec<GameEvent>) -> bool {
        if !fall.spiked {
            return false;
        }
        if self.wearing_iron_shoes(self.player_id) {
            if let Some(uarmf) = self.which_armor(self.player_id, WornMask::W_ARMF) {
                let shoes = self.yname2_observe(uarmf);
                let line = Messages::shoes_protect_from_spikes(&shoes, self.locale);
                say(events, &line);
            }
            return false;
        }
        let steed = self.steed_in_trap(Some("poor"));
        let line = Messages::on_iron_spikes(steed.as_deref(), fall.conj_pit, self.locale);
        say(events, &line);
        true
    }

    /// `trapeffect_pit`'s wounds of a hero whose steed did not take them.
    // C: trap.c trapeffect_pit
    fn hurt_in_the_pit(&mut self, fall: Fall, spikes: bool, events: &mut Vec<GameEvent>) {
        let half = self.half_physical_damage();
        let on_her_feet = fall.conj_pit || fall.deliberate;
        if spikes {
            if self.hurt_by_spikes(fall, events) {
                return;
            }
        } else if !(on_her_feet || fall.plunged && self.flies_or_clings()) {
            // plunging flyers take spike damage but not pit damage
            let dam = self.rnd(if fall.adj_pit { 3 } else { 6 });
            let killer = match fall.plunged {
                true => "deliberately plunged into a pit",
                false => "fell into a pit",
            };
            if self.losehp(
                maybe_half_phys(dam as i32, half),
                Killer::bare(killer),
                events,
            ) {
                return;
            }
        }
        if self.ball_on_floor().is_some() {
            self.unplacebc(events);
            self.ballfall(events);
            self.placebc(events);
            if self.ending.game.is_some() {
                return;
            }
        }
        if !fall.conj_pit {
            self.selftouch(SelfTouch::Falling, events);
        }
        self.vision.full_recalc = true; // vision limits change
        self.exercise(Attr::Str, false, events);
        self.exercise(Attr::Dex, false, events);
    }

    /// `trapeffect_pit`'s spikes, which may be poisoned; whether they killed
    /// her.
    // C: trap.c trapeffect_pit
    fn hurt_by_spikes(&mut self, fall: Fall, events: &mut Vec<GameEvent>) -> bool {
        let half = self.half_physical_damage();
        let on_her_feet = fall.conj_pit || fall.deliberate;
        let oldumort = self.ending.umortality;
        let dam = match (fall.conj_pit, fall.adj_pit) {
            (true, _) => self.rnd(4),
            (_, true) => self.rnd(6),
            _ => self.rnd(10),
        };
        let killer = match (fall.plunged, on_her_feet, fall.adj_pit) {
            (true, ..) => "deliberately plunged into a pit of iron spikes",
            (_, true, _) => "stepped into a pit of iron spikes",
            (_, _, true) => "stumbled into a pit of iron spikes",
            _ => "fell into a pit of iron spikes",
        };
        if self.losehp(
            maybe_half_phys(dam as i32, half),
            Killer::bare(killer),
            events,
        ) {
            return true;
        }
        if self.rn2(6) == 0 {
            let pkiller = match on_her_feet || fall.adj_pit {
                true => "stepping on poison spikes",
                false => "fall onto poison spikes",
            };
            // if damage triggered life-saving, poison is limited to
            // attrib loss
            let fatal = if self.ending.umortality > oldumort {
                0
            } else {
                8
            };
            let told = Messages::spikes_were_poisoned(self.locale);
            let reason = ("spikes", told);
            if self.poisoned(reason, (A_STR, pkiller), (fatal, false), events) {
                return true;
            }
        }
        false
    }

    /// C `Flying || is_clinger(gy.youmonst.data)`.
    pub(super) fn flies_or_clings(&self) -> bool {
        self.flying() || self.youmonst_data().is_some_and(is_clinger)
    }

    /// `trapeffect_pit` of a monster.
    // C: trap.c trapeffect_pit
    fn mon_in_pit(
        &mut self,
        mon: ActorId,
        trap: Coord,
        trflags: u32,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let Some(mptr) = self.mdat(mon).cloned() else {
            return TRAP_EFFECT_FINISHED;
        };
        let in_sight = self.trap_in_sight(mon);
        let forcetrap = trflags & FORCETRAP != 0;
        let (sokoban, yours) = (self.sokoban_rules(), self.made_by_hero(trap));
        let long = self.arena.actors[mon].mon.wormno != 0 && self.count_wsegs(mon) > 5;
        let dragged = !self.grounded(&mptr) || long;
        if dragged {
            if forcetrap && !sokoban {
                // openfallingtrap; not inescapable here
                if in_sight {
                    self.seetrap(trap);
                    let who = self.monster_view(mon);
                    say(
                        events,
                        &Messages::mon_doesnt_fall_into_pit(&who, self.locale),
                    );
                }
                return TRAP_EFFECT_FINISHED;
            }
            if !(forcetrap || sokoban && !yours) {
                return TRAP_EFFECT_FINISHED; // avoids trap
            }
        }
        if !passes_walls(&mptr) {
            self.arena.actors[mon].mon.mtrapped = true;
        }
        if in_sight {
            let who = self.monster_view(mon);
            let line = Messages::mon_falls_into_pit(&who, dragged, yours, self.locale);
            say(events, &line);
            if of_the_pits(&mptr) {
                say(events, Messages::how_pitiful(self.locale));
            }
            self.seetrap(trap);
        }
        let spiked = self.trap_at(trap) == Some(TrapType::SpikedPit);
        self.mselftouch(mon, Some(MonSelfTouch::Falling), false, events);
        if self.dead_monster(mon) {
            return TRAP_KILLED_MON;
        }
        let relevant_spikes = spiked && !self.wearing_iron_shoes(mon);
        let hit = TrapHit {
            d_override: self.rnd(if relevant_spikes { 10 } else { 6 }) as i32,
            ..TrapHit::default()
        };
        let trapkilled = self.thitm(mon, None, hit, events);
        self.trap_result(mon, trapkilled)
    }

    /// C `fill_pit(x, y)`: a boulder fills a pit or a hole at `at`.
    // C: trap.c fill_pit
    pub(crate) fn fill_pit(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let trap = self.trap_at(at);
        if !trap.is_some_and(|t| is_pit(t) || is_hole(t)) {
            return;
        }
        if let Some(otmp) = self.floor_boulder_at(at) {
            self.obj_extract_self(otmp);
            let filled = self.flooreffects(otmp, at, "settle", events);
            // C's flooreffects always takes a boulder at a pit or a hole;
            // one that it did not take stays in the engine
            if !filled && self.arena.items.contains_key(otmp) {
                self.place_object(otmp, at);
            }
        }
    }

    /// C `climb_pit()`: the hero tries to leave the pit.
    // not modelled: `trapname` of a hallucinating hero, whose pit has another name (M8);
    // the display's flush (the interface); the option `verbose`, on (M8)
    // C: trap.c climb_pit
    pub(crate) fn climb_pit(&mut self, events: &mut Vec<GameEvent>) {
        if !self.plight.in_pit() {
            return;
        }
        let (here, locale) = (self.hero_coord(), self.locale);
        let sokoban = self.sokoban_rules();
        if self.passes_walls() {
            // marked as trapped so they can pick things up
            say(events, Messages::ascend_from_the_pit(locale));
            self.leaves_the_pit(here, events);
        } else if self.rn2(2) == 0 && self.floor_boulder_at(here).is_some() {
            let leg = self.body_part(self.player_id, Part::Leg);
            say(events, &Messages::leg_in_a_crevice(true, leg, locale));
            say(events, &Messages::leg_in_a_crevice(false, leg, locale));
        } else if self.flies_or_clings() && !sokoban {
            // eg fell in pit, then poly'd to a flying monster; or used '>'
            // to deliberately enter it
            let verb = self.u_locomotion("climb");
            say(events, &Messages::climb_from_the_pit(&verb, locale));
            self.leaves_the_pit(here, events);
        } else if self.climbed_to_the_edge() {
            self.reset_utrap(false, events);
            let how = if sokoban && self.levitation() {
                EdgeWay::Floats
            } else if self.usteed().is_some() {
                EdgeWay::Rides
            } else {
                EdgeWay::Crawls
            };
            say(events, Messages::to_the_edge_of_the_pit(how, locale));
            self.fill_pit(here, events);
            self.vision.full_recalc = true; // vision limits change
        } else if let Some(steed) = self.usteed() {
            let steed = nethacked_i18n::monnam::y_monnam_cap(&self.monster_view(steed), locale);
            self.norep(events, &Messages::still_in_a_pit(Some(&steed), locale));
        } else if self.hallucination() && self.rn2(5) == 0 {
            self.norep(events, Messages::you_cant_get_up(locale));
        } else {
            self.norep(events, &Messages::still_in_a_pit(None, locale));
        }
    }

    /// `climb_pit`'s `!(--u.utrap) || m_easy_escape_pit(&gy.youmonst)`.
    // C: trap.c climb_pit
    fn climbed_to_the_edge(&mut self) -> bool {
        self.plight.utrap -= 1;
        self.plight.utrap == 0
            || self
                .youmonst_data()
                .is_some_and(|d| d.id == Some(M::PIT_FIEND) || d.size >= MonsterSize::Huge)
    }

    /// `climb_pit`'s way out: a boulder may fill the pit behind her.
    // C: trap.c climb_pit
    fn leaves_the_pit(&mut self, here: Coord, events: &mut Vec<GameEvent>) {
        self.reset_utrap(false, events);
        self.fill_pit(here, events);
        self.vision.full_recalc = true; // vision limits change
    }
}

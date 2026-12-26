//! `#chat` (card C1): sounds.c `dotalk`, `dochat` and `responsive_mon_at`, and invent.c
//! `u_have_novel`.

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata;
use nethacked_data::monsters::pmname;
use nethacked_data::{ItemKindId as K, MonGender};
use nethacked_i18n::Messages;
use nethacked_types::{Coord, Direction, Tile};

use crate::events::GameEvent;
use crate::makemon::STRAT_WAITMASK;
use crate::monmove::isok;
use crate::wear::Ecmd;
use crate::world::{say, SimulationWorld};

/// How `dochat` ends before it asks a direction.
enum NoDirection {
    Refused(String),
    Quoted(ItemId),
}

impl SimulationWorld {
    /// C `dotalk()`: `#chat` in `dir`; a chat that takes time spends the move.
    // C: sounds.c dotalk
    pub(crate) fn dotalk(&mut self, dir: Direction, events: &mut Vec<GameEvent>) {
        if self.dochat(dir, events) == Ecmd::Time {
            self.scheduler.hero_act(NORMAL_SPEED);
        }
    }

    /// Does `#chat` need a direction: false when `dochat` refuses, or quotes the goods the
    /// hero stands on, before C's `getdir`. A frontend asks only when true.
    // C: sounds.c dochat
    pub fn chat_needs_direction(&mut self) -> bool {
        self.before_getdir().is_none()
    }

    /// What `dochat` does without a direction.
    // C: sounds.c dochat
    fn before_getdir(&mut self) -> Option<NoDirection> {
        if let Some(line) = self.cannot_speak() {
            return Some(NoDirection::Refused(line));
        }
        if self.deaf() || self.blind() {
            return None;
        }
        let here = self.hero_coord();
        self.shop_object(here).map(NoDirection::Quoted)
    }

    /// C `dochat()`: the hero speaks, if she can; on goods in a shop the shopkeeper quotes
    /// them; else to the steed below, or to what is in `dir`. C's `ECMD_CANCEL` is `Ecmd::Ok`.
    // C: sounds.c dochat
    fn dochat(&mut self, dir: Direction, events: &mut Vec<GameEvent>) -> Ecmd {
        match self.before_getdir() {
            Some(NoDirection::Refused(line)) => {
                say(events, &line);
                return Ecmd::Ok;
            }
            Some(NoDirection::Quoted(otmp)) => {
                self.price_quote(otmp, events);
                return Ecmd::Time;
            }
            None => {}
        }
        let Some(dir) = self.getdir(dir, events) else {
            return Ecmd::Ok;
        };
        let here = self.hero_coord();
        let steed = self.hero.mount.as_ref().map(|m| m.steed_id);
        if let (Some(steed), Direction::Down) = (steed, dir) {
            if self.mon_helpless(steed) {
                let view = self.monster_view(steed);
                say(events, &Messages::seems_not_to_notice(&view, self.locale));
                return Ecmd::Time;
            }
            return self.domonnoise_ecmd(steed, events);
        }
        match dir {
            Direction::Up | Direction::Down => {
                let up = dir == Direction::Up;
                say(events, Messages::wont_hear_up_down(up, self.locale));
                return Ecmd::Ok;
            }
            Direction::None => {
                say(events, Messages::talking_to_yourself(self.locale));
                return Ecmd::Ok;
            }
            _ => {}
        }
        let (dx, dy) = dir.delta();
        let Some(at) = isok(here.x as i32 + dx as i32, here.y as i32 + dy as i32) else {
            return Ecmd::Ok;
        };
        self.chat_at(at, events)
    }

    /// `dochat`'s first refusals: a silent form, strangling, being engulfed.
    // C: sounds.c dochat
    fn cannot_speak(&self) -> Option<String> {
        if let Some(form) = self.youmonst_data().filter(|d| mondata::is_silent(d)) {
            let gender = if self.hero_female() {
                MonGender::Female
            } else {
                MonGender::Male
            };
            let name = form.id.map_or("creature", |id| pmname(id, gender));
            return Some(Messages::cannot_speak_as(name, self.locale));
        }
        if self.strangled() {
            return Some(Messages::cannot_speak_choking(self.locale).into());
        }
        if self.plight.uswallow {
            return Some(Messages::wont_hear_out_there(self.locale).into());
        }
        if self.plight.uinwater {
            return Some(Messages::speech_unintelligible(self.locale).into());
        }
        None
    }

    /// `dochat` to the square `at`: a statue or a wall, else the monster there.
    // C: sounds.c dochat
    fn chat_at(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> Ecmd {
        let mtmp = self
            .mon_at(at)
            .filter(|&m| !self.arena.actors[m].mon.mundetected);
        if mtmp.is_none() && self.talk_to_thing(at, events) {
            return Ecmd::Ok;
        }
        let Some(mtmp) = mtmp.filter(|&m| {
            !matches!(
                self.arena.actors[m].mon.m_ap_type,
                MApType::Furniture | MApType::Object
            )
        }) else {
            return Ecmd::Ok;
        };
        // sleeping monsters won't talk, except priests (who wake up)
        if self.mon_helpless(mtmp) && !self.arena.actors[mtmp].mon.ispriest {
            if self.canspotmon(&self.arena.actors[mtmp]) {
                let view = self.monster_view(mtmp);
                say(events, &Messages::seems_not_to_notice(&view, self.locale));
            }
            return Ecmd::Ok;
        }
        // if this monster is waiting for something, prod it into action
        self.arena.actors[mtmp].mon.mstrategy &= !STRAT_WAITMASK;
        let m = &self.arena.actors[mtmp];
        if !self.deaf() && m.tameness > 0 && m.mon.meating > 0 {
            if !self.canspotmon(m) {
                self.map_invisible(m.coord);
            }
            let view = self.monster_view(mtmp);
            say(events, &Messages::eating_noisily(&view, self.locale));
            return Ecmd::Ok;
        }
        if self.deaf() {
            let from = self
                .canspotmon(&self.arena.actors[mtmp])
                .then(|| self.mon_nam(&self.arena.actors[mtmp]));
            let humanoid = self.youmonst_data().is_some_and(mondata::humanoid);
            say(
                events,
                &Messages::any_response(from.as_deref(), humanoid, self.locale),
            );
            return Ecmd::Ok;
        }
        self.domonnoise_ecmd(mtmp, events)
    }

    /// `dochat` to no monster: a statue does not notice her, a wall (or a secret door, which
    /// stays hidden) is like a wall. True when that was all.
    // not modelled: rndmonnam, what a hallucinating hero takes the statue for (M8);
    // `svl.lastseentyp`: a blind hero talks only to a wall she has mapped, here to the wall
    // there (M8)
    // C: sounds.c dochat
    fn talk_to_thing(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let top = self.arena.items_at_floor(at).first().copied();
        if top.is_some() && self.otyp(top) == Some(K::STATUE) {
            if !self.blind() {
                say(events, Messages::statue_seems_not_to_notice(self.locale));
            }
            return true;
        }
        let tile = self.level.get_tile(at);
        let wall = matches!(tile, Tile::Wall { .. } | Tile::DrawbridgeWall);
        if self.deaf() || !(wall || matches!(tile, Tile::SecretDoor { .. })) {
            return false;
        }
        if self.blind() && !wall {
            // she has not mapped it as a wall
        } else if !self.hallucination() {
            say(events, Messages::like_talking_to_a_wall(self.locale));
        } else {
            let walltalk = nethacked_data::shop_tables::WALLTALK.len();
            let idx = (self.rn2(10) as usize).min(walltalk - 1);
            say(events, &Messages::wall_talks(idx, self.locale));
        }
        true
    }

    /// C `domonnoise` as the command's result.
    fn domonnoise_ecmd(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> Ecmd {
        if self.domonnoise(mon, events) {
            Ecmd::Time
        } else {
            Ecmd::Ok
        }
    }

    /// C `responsive_mon_at(x, y)`: a monster at `<x,y>` that can see the hero and react: not
    /// helpless, not blind, seeing her, and not a long worm's tail.
    // C: sounds.c responsive_mon_at
    pub fn responsive_mon_at(&self, x: i32, y: i32) -> Option<ActorId> {
        let at = isok(x, y)?;
        let mon = self.mon_at(at)?;
        let m = &self.arena.actors[mon];
        let d = self.mdat(mon)?;
        let unresponsive = self.mon_helpless(mon)
            || !m.mon.mcansee
            || !mondata::haseyes(d)
            || (self.invis() && !mondata::perceives(d))
            || m.coord != at;
        (!unresponsive).then_some(mon)
    }

    /// C `u_have_novel()`: a novel in the hero's pack.
    // C: invent.c u_have_novel
    pub fn u_have_novel(&self) -> Option<ItemId> {
        self.invent()
            .into_iter()
            .find(|&o| self.otyp(o) == Some(K::SPE_NOVEL))
    }
}

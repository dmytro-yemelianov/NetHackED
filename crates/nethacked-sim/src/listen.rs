//! The stethoscope (C apply.c), the status lines (C insight.c) and the tipped
//! hat (C sounds.c).

mod dead;
mod status;
mod tip;

use nethacked_arena::{ActorId, ItemId, MApType};
use nethacked_core::ac::ArmorSlot;
use nethacked_data::mondata::is_whirly;
use nethacked_data::symbols::MAP_SYMS;
use nethacked_data::{pmname, ItemKindId as K, MonsterSpeciesId, ObjIdx, RoleId};
use nethacked_i18n::monnam::{self, Article, SUPPRESS_INVISIBLE, SUPPRESS_IT};
use nethacked_i18n::{
    t_explain, t_item, t_monster, CannotLoot, FoundOut, Messages, SteSound, SteWords,
};
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::monmove::isok;
use crate::monnam::mgender;
use crate::question::Aim;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `use_stethoscope(obj)` up to its direction: whether it took time.
    // C: apply.c use_stethoscope
    pub(crate) fn use_stethoscope(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let hand = self.body_part(self.player_id, Part::Hand);
        let refused = if self.hero_nohands() {
            Messages::cannot_loot(CannotLoot::NoHands, hand, loc)
        } else if self.deaf() {
            Messages::stethoscope(SteWords::Deaf, loc)
        } else if !self.freehand() {
            Messages::stethoscope(SteWords::NoFreeHand(hand), loc)
        } else {
            // the draw of `stethoscope_interferes` comes with the answer
            let prompt = Messages::in_what_direction(loc).to_string();
            self.ask_direction(prompt, obj, Aim::Stethoscope);
            return false;
        };
        self.stethoscope_interferes();
        say(events, &refused);
        false
    }

    /// C's `interference`: a whirling engulfer drowns out what she listens to.
    // C: part of use_stethoscope (apply.c)
    pub(crate) fn stethoscope_interferes(&mut self) -> bool {
        let whirly = self
            .engulfer()
            .and_then(|m| self.mdat(m))
            .is_some_and(is_whirly);
        let odds = if self.role_is(RoleId::Healer) { 10 } else { 3 };
        whirly && self.rn2(odds) == 0
    }

    /// The rest of `use_stethoscope(obj)`: `dir` is `None` where getdir failed.
    // C: apply.c use_stethoscope
    pub(crate) fn use_stethoscope_aimed(
        &mut self,
        obj: ItemId,
        dir: Option<(i32, i32, i32)>,
        interference: bool,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some((dx, dy, dz)) = dir else {
            return false;
        };
        let res = self.marks.hero_seq == self.marks.stethoscope_seq;
        self.marks.stethoscope_seq = self.marks.hero_seq;
        let here = self.hero_coord();
        let engulfer = self.engulfer();
        self.attack.notonhead = engulfer.is_some();
        if let Some(steed) = self.usteed().filter(|_| dz > 0) {
            match self.plight.ustuck.filter(|_| interference) {
                Some(ustuck) => self.interferes(ustuck, events),
                None => self.mstatusline(steed, here, events),
            }
            return res;
        }
        if let Some(ustuck) = engulfer {
            if (dx, dy, dz) != (0, 0, 0) {
                self.mstatusline(ustuck, here, events);
                return res;
            }
            if interference {
                self.interferes(ustuck, events);
                return res;
            }
        }
        if dz != 0 {
            return self.listen_up_or_down(dz, res, events);
        }
        if self.is_cursed(obj) && self.rn2(2) == 0 {
            self.ste_hears(SteSound::HeartBeat, events);
            return res;
        }
        let (dx, dy) = self.confused_way((dx, dy));
        if (dx, dy) == (0, 0) {
            self.ustatusline(events);
            return res;
        }
        let Some(at) = isok(here.x as i32 + dx, here.y as i32 + dy) else {
            self.ste_hears(SteSound::Typing, events);
            return false;
        };
        match self.m_at(at) {
            Some(mtmp) => {
                self.listen_to_mon(mtmp, at, events);
                res
            }
            None => self.listen_at(at, res, events),
        }
    }

    /// `(dx, dy)`, or anywhere for a hero who is stunned or confused.
    // C: part of use_stethoscope (apply.c)
    fn confused_way(&mut self, way: (i32, i32)) -> (i32, i32) {
        if !self.hero_moves_at_random() {
            return way;
        }
        let to = self.confdir();
        self.plight.face(to);
        let (x, y) = to.delta();
        (x as i32, y as i32)
    }

    /// "The fog cloud interferes.", and how it is.
    // C: part of use_stethoscope (apply.c)
    fn interferes(&mut self, ustuck: ActorId, events: &mut Vec<GameEvent>) {
        let who = monnam::monnam_cap(&self.monster_view(ustuck), self.locale);
        say(
            events,
            &Messages::stethoscope(SteWords::Interferes(&who), self.locale),
        );
        self.mstatusline(ustuck, self.hero_coord(), events);
    }

    /// Says what she hears, if she can hear.
    // C: pline.c You_hear
    fn ste_hears(&self, sound: SteSound, events: &mut Vec<GameEvent>) {
        if let Some(you) = self.you_hear() {
            say(
                events,
                &Messages::stethoscope_hears(you, sound, self.locale),
            );
        }
    }

    // C: part of use_stethoscope (apply.c)
    fn listen_up_or_down(&mut self, dz: i32, mut res: bool, events: &mut Vec<GameEvent>) -> bool {
        let here = self.hero_coord();
        if self.plight.uinwater {
            self.ste_hears(SteSound::Splashing, events);
        } else if dz < 0 {
            say(
                events,
                &Messages::cant_reach(self.ceiling(here), self.locale),
            );
        } else if !self.can_reach_floor(true) {
            self.cant_reach_floor_line(events);
        } else if self.its_dead(here, &mut res, events) {
            // message already given
        } else if self.Is_stronghold() {
            self.ste_hears(SteSound::Hellfire, events);
        } else {
            let healthy = SteWords::Healthy(self.surface(here));
            say(events, &Messages::stethoscope(healthy, self.locale));
        }
        res
    }

    /// The monster on the square `at`: a hider or a mimic is found out.
    // C: part of use_stethoscope (apply.c)
    fn listen_to_mon(&mut self, mtmp: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        let mnm = monnam::x_monnam(
            &self.monster_view(mtmp),
            Article::A,
            None,
            SUPPRESS_IT | SUPPRESS_INVISIBLE,
            false,
            loc,
        );
        let m = &self.arena.actors[mtmp];
        let (coord, hidden, look) = (m.coord, m.mon.mundetected, m.mon.mappearance);
        self.attack.notonhead = coord != at;
        let spotted = self.canspotmon(&self.arena.actors[mtmp]);
        if hidden {
            if !spotted {
                let line = Messages::stethoscope_finds(FoundOut::Hidden(&mnm), loc);
                say(events, &line);
            }
            self.arena.actors[mtmp].mon.mundetected = false;
        } else if look != 0 {
            let (what, plural) = self.posed_name(mtmp);
            self.seemimic(mtmp, events);
            let really = FoundOut::Really(&what, plural, &mnm);
            say(events, &Messages::stethoscope_finds(really, loc));
        } else if !spotted {
            say(
                events,
                &Messages::stethoscope_finds(FoundOut::There(&mnm), loc),
            );
        }
        self.mstatusline(mtmp, at, events);
        if !self.canspotmon(&self.arena.actors[mtmp]) {
            self.map_invisible(at);
        }
    }

    /// What the mimic looks like, by its type alone, and whether that is
    /// plural.
    // C: part of use_stethoscope (apply.c); mkobj.c init_dummyobj
    fn posed_name(&self, mtmp: ActorId) -> (String, bool) {
        let m = &self.arena.actors[mtmp];
        let (loc, look) = (self.locale, m.mon.mappearance);
        match m.mon.m_ap_type {
            MApType::Object => {
                let idx = ObjIdx::from_c_otyp(look as u16);
                let kind = idx.and_then(ObjIdx::kind);
                if kind == Some(K::SLIME_MOLD) {
                    return (t_item("slime mold", loc), false);
                }
                let def = kind.and_then(|k| self.ruleset.item_by_id(k));
                let slot = def.and_then(|d| d.armor.as_ref()).map(|a| a.slot);
                let pair = matches!(slot, Some(ArmorSlot::Boots | ArmorSlot::Gloves));
                let name = idx.map_or(t_explain("strange object", loc), |i| {
                    self.simple_typename(i)
                });
                (name, pair || kind == Some(K::LENSES))
            }
            MApType::Monster => {
                let name = pmname(MonsterSpeciesId(look as u16), mgender(m));
                (t_monster(name, loc), false)
            }
            MApType::Furniture => (t_explain(MAP_SYMS[look as usize].explain, loc), false),
            MApType::Nothing => (t_explain("thing", loc), false),
        }
    }

    /// The square `at` with no monster on it.
    // C: part of use_stethoscope (apply.c)
    fn listen_at(&mut self, at: Coord, mut res: bool, events: &mut Vec<GameEvent>) -> bool {
        if self.unmap_invisible(at) {
            say(events, &Messages::stethoscope(SteWords::Moved, self.locale));
        }
        match self.level.get_tile(at) {
            Tile::SecretDoor { .. } => {
                self.ste_hears(SteSound::Hollow { door: true }, events);
                self.cvt_sdoor_to_door(at);
                self.recalc_block_point(at);
                self.feel_newsym(at, events);
                return res;
            }
            Tile::SecretCorr => {
                self.ste_hears(SteSound::Hollow { door: false }, events);
                self.level.set_tile(at, Tile::Corr);
                self.unblock_point(at);
                self.feel_newsym(at, events);
                return res;
            }
            _ => {}
        }
        if !self.its_dead(at, &mut res, events) {
            say(events, Messages::hears_nothing_special(self.locale));
        }
        res
    }
}

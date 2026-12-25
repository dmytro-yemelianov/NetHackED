//! Opening a tin (C eat.c `start_tin`, `opentin`, `use_tin_opener`).

use nethacked_arena::ItemId;
use nethacked_core::energy::NORMAL_SPEED;
use nethacked_data::mondata::metallivorous;
use nethacked_data::ItemKindId as K;
use nethacked_i18n::grammar::makeplural;
use nethacked_i18n::{Messages, TinLine};
use nethacked_types::{Buc, Coord};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::occupation::Occupation;
use crate::question::{Chosen, ItemsAsk, OPEN_TIN};
use crate::trap::parts::Part;
use crate::untrap::GetobjOk;
use crate::world::{say, SimulationWorld};

/// What she opens a tin with, when it takes a while: C's `tmp`.
enum Opening {
    /// At once, with this line.
    Now(TinLine),
    Turns(i32),
    /// It slipped from her fingers.
    Slipped,
}

impl SimulationWorld {
    /// C `obj_here(obj, x, y)`: the object lies there.
    // C: invent.c obj_here
    pub(crate) fn obj_here(&self, obj: ItemId, at: Coord) -> bool {
        self.arena.items_at_floor(at).contains(&obj)
    }

    /// She carries the tin, or can reach it here.
    // C: part of eat.c opentin and Popeye
    pub(crate) fn tin_in_reach(&self, tin: ItemId) -> bool {
        self.arena.items.contains_key(tin)
            && (self.is_carried(tin)
                || (self.obj_here(tin, self.hero_coord()) && self.can_reach_floor(true)))
    }

    /// C `svc.context.tin.tin`, null while the tin is on a level she has left.
    // C: part of save.c saveobjchn
    pub(super) fn opened_tin(&self) -> Option<ItemId> {
        let tin = self.moveloop.tin.tin;
        tin.filter(|t| self.arena.items.contains_key(*t))
    }

    /// The tin she was opening is no longer hers, or no longer is.
    // C: part of invent.c freeinv_core and mkobj.c dealloc_obj
    pub(crate) fn tin_leaves(&mut self, obj: ItemId) {
        if self.moveloop.tin.tin == Some(obj) {
            self.moveloop.tin.tin = None;
        }
    }

    /// C `start_tin(otmp)`: called when starting to open a tin.
    // C: eat.c start_tin
    pub(crate) fn start_tin(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) {
        let opening = if self.youmonst_data().is_some_and(metallivorous) {
            Opening::Now(TinLine::BiteMetal)
        } else if self.cantwield() {
            // nohands || verysmall
            return say(events, TinLine::CannotHandle.text(self.locale));
        } else if self.arena.items[otmp].buc == Buc::Blessed {
            self.open_blessed_tin(events)
        } else {
            self.open_tin_with_tool(otmp, events)
        };
        let turns = match opening {
            Opening::Slipped => return,
            Opening::Now(_) => 0,
            Opening::Turns(turns) => turns,
        };
        self.moveloop.tin.tin = Some(otmp);
        if let Opening::Now(line) = opening {
            return self.consume_tin(line, events); // begin immediately
        }
        self.moveloop.tin.reqtime = turns;
        self.moveloop.tin.usedtime = 0;
        self.moveloop.occupation = Some(Occupation::OpeningTin);
    }

    /// 50/50 chance for immediate access vs 1 turn delay (unless wielding
    /// blessed tin opener which always yields immediate access).
    // C: part of eat.c start_tin
    fn open_blessed_tin(&mut self, events: &mut Vec<GameEvent>) -> Opening {
        let blessed_opener = self.uwep().is_some_and(|w| {
            self.arena.items[w].buc == Buc::Blessed && self.otyp(w) == Some(K::TIN_OPENER)
        });
        if blessed_opener || self.rn2(2) == 0 {
            return Opening::Now(TinLine::LikeMagic);
        }
        say(events, TinLine::SeemsEasy.text(self.locale));
        Opening::Turns(1)
    }

    /// How long her weapon, or her fingers, take.
    // C: part of eat.c start_tin
    fn open_tin_with_tool(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> Opening {
        let uwep = self.uwep();
        let turns = match uwep.and_then(|w| self.otyp(w)) {
            Some(K::TIN_OPENER) => {
                let odds = match uwep.map(|w| self.arena.items[w].buc) {
                    Some(Buc::Cursed) => 3,
                    Some(Buc::Blessed) => 1,
                    _ => 2,
                };
                self.rn2(odds) as i32
            }
            Some(
                K::DAGGER
                | K::SILVER_DAGGER
                | K::ELVEN_DAGGER
                | K::ORCISH_DAGGER
                | K::ATHAME
                | K::KNIFE
                | K::STILETTO
                | K::CRYSKNIFE,
            ) => 3,
            Some(K::PICK_AXE | K::AXE) => 6,
            _ => return self.open_tin_barehanded(otmp, events),
        };
        if let Some(uwep) = uwep {
            let tool = self.yobjnam_observe(uwep, None);
            say(events, &Messages::using_tool_on_tin(&tool, self.locale));
        }
        match turns {
            0 => Opening::Now(TinLine::EasilyOpen),
            turns => Opening::Turns(turns),
        }
    }

    // C: part of eat.c start_tin
    fn open_tin_barehanded(&mut self, otmp: ItemId, events: &mut Vec<GameEvent>) -> Opening {
        say(events, TinLine::NotSoEasy.text(self.locale));
        if !self.glib() {
            let agile = (self.acurr(Attr::Dex) + self.acurrstr()).max(1);
            return Opening::Turns(self.rn1((1 + 500 / agile) as u32, 10));
        }
        // C fingers_or_gloves(FALSE)
        let fingers = makeplural(self.body_part(self.player_id, Part::Finger));
        say(events, &Messages::tin_slips(&fingers, self.locale));
        let slips = match self.arena.items[otmp].quantity {
            0 | 1 => otmp,
            _ => self.splitobj(otmp, 1),
        };
        match self.is_carried(slips) {
            true => self.dropx(slips, events),
            false => self.stackobj(slips, events),
        }
        Opening::Slipped
    }

    /// C `opentin()`: called during each move whilst opening a tin; whether
    /// she is still busy.
    // C: eat.c opentin
    pub(crate) fn opentin(&mut self, events: &mut Vec<GameEvent>) -> bool {
        // perhaps it was stolen (although that should cause interruption)
        if !(self.moveloop.tin.tin).is_some_and(|t| self.tin_in_reach(t)) {
            return false;
        }
        let tin = &mut self.moveloop.tin;
        let used = tin.usedtime;
        tin.usedtime += 1;
        if used >= 50 {
            say(events, TinLine::GiveUp.text(self.locale));
            return false;
        }
        if tin.usedtime < tin.reqtime {
            return true; // still busy
        }
        self.consume_tin(TinLine::Succeed, events);
        false
    }

    /// C `tinopen_ok`: what a tin opener opens.
    // C: eat.c tinopen_ok
    pub fn tinopen_ok(&self, obj: ItemId) -> GetobjOk {
        match self.otyp(obj) == Some(K::TIN) {
            true => GetobjOk::Suggest,
            false => GetobjOk::Exclude,
        }
    }

    /// C `use_tin_opener(obj)` up to its question: wielding the opener takes
    /// the move, whatever she answers.
    // C: eat.c use_tin_opener
    pub(crate) fn use_tin_opener(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.carrying(K::TIN).is_none() {
            return say(events, TinLine::NoTin.text(self.locale));
        }
        if self.uwep() != Some(obj) {
            if self.is_cursed(obj) && self.bknown(obj) {
                let name = self.doname_observe(obj);
                let prompt = Messages::really_wield(&name, self.locale);
                let ask = ItemsAsk::WieldOpener { opener: obj };
                return self.ask_items(ask, prompt, Vec::new());
            }
            return self.wield_opener(obj, events);
        }
        self.ask_what_to_open(obj);
    }

    /// The wield, which takes the move, and then what she opens.
    // C: part of eat.c use_tin_opener
    pub(crate) fn wield_opener(&mut self, obj: ItemId, events: &mut Vec<GameEvent>) {
        if self.wield_tool(obj, Some("use"), events) {
            self.scheduler.hero_act(NORMAL_SPEED);
            self.ask_what_to_open(obj);
        }
    }

    fn ask_what_to_open(&mut self, obj: ItemId) {
        let prompt = self.getobj_question(&OPEN_TIN);
        let kit = Some(obj);
        self.ask_items(ItemsAsk::FloorPick { kit }, prompt, Vec::new());
    }

    /// `use_tin_opener` with the answer. Opening takes the move, unless
    /// wielding did and `answer_items` spends it (`paid`).
    // C: eat.c use_tin_opener
    pub(crate) fn tin_to_open_picked(
        &mut self,
        chosen: Chosen,
        paid: bool,
        events: &mut Vec<GameEvent>,
    ) {
        if let Chosen::Object(otmp) = chosen {
            if !paid {
                self.scheduler.hero_act(NORMAL_SPEED);
            }
            self.start_tin(otmp, events);
        }
    }
}

//! `#engrave` (C engrave.c `doengrave`): what stops her, what becomes of the
//! writing already there, and the text that [`work`] then writes, a hero's
//! move at a time.

mod place;
mod sfx;
mod wand;
mod work;

use nethacked_arena::ItemId;
use nethacked_core::conducts::record_read;
use nethacked_core::engraving::{Engraving, EngravingMedium};
use nethacked_data::mondata::{cantwield, is_animal, is_demon, is_vampire, is_whirly};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::{EngraveLine, Messages, Script, WandWrites};
use nethacked_types::{Coord, ItemClass, Tile, BUFSZ};

use crate::events::GameEvent;
pub(crate) use crate::mklev::DUST;
use crate::moveloop::EngraveInfo;
use crate::naming::mungspaces;
use crate::occupation::Occupation;
use crate::trap::parts::Part;
use crate::untrap::GetobjOk;
use crate::world::{say, SimulationWorld};

/// C's kinds of engraving (engrave.h:26-31).
pub(crate) const ENGRAVE: i32 = 2;
pub(crate) const BURN: i32 = 3;
pub(crate) const MARK: i32 = 4;
pub(crate) const ENGR_BLOOD: i32 = 5;
pub(crate) const HEADSTONE: i32 = 6;

/// C's `engr_type` of the engine's medium.
fn engr_type(medium: EngravingMedium) -> i32 {
    match medium {
        EngravingMedium::Dust => DUST,
        EngravingMedium::Carved => ENGRAVE,
        EngravingMedium::Burned => BURN,
        EngravingMedium::Marked => MARK,
        EngravingMedium::Blood => ENGR_BLOOD,
        EngravingMedium::Headstone => HEADSTONE,
    }
}

/// How the lines word C's `engr_type`.
fn script(kind: i32) -> Script {
    match kind {
        ENGRAVE => Script::Engrave,
        BURN => Script::Burn,
        MARK => Script::Mark,
        ENGR_BLOOD => Script::Blood,
        HEADSTONE => Script::Headstone,
        _ => Script::Dust,
    }
}

/// A kind of engraving that a hand or a cloth wipes out.
fn wipes_out(kind: i32) -> bool {
    matches!(kind, DUST | ENGR_BLOOD | MARK)
}

/// C `struct _doengrave_ctx`.
struct Doengrave {
    at: Coord,
    /// C `otmp`; `None` is C's `hands_obj`, her fingers.
    otmp: Option<ItemId>,
    /// C `writer`.
    writer: String,
    /// C `type`; 0 is a random one.
    kind: i32,
    /// C `oep->engr_type`, until the engraving that was there is gone.
    oep: Option<i32>,
    /// C `buf` and `ebuf`: what the wand makes the engraving read.
    buf: Option<(String, String)>,
    dengr: bool,
    teleengr: bool,
    doblind: bool,
    doknown: bool,
    ptext: bool,
    zapwand: bool,
    frosted: bool,
    post_engr_text: Option<WandWrites>,
}

impl SimulationWorld {
    /// C `engr_at(x, y)`: the engraving at `at`.
    // C: engrave.c engr_at
    pub(crate) fn engr_at(&self, at: Coord) -> Option<&Engraving> {
        self.level.get_engraving(at)
    }

    /// C `stylus_ok(obj)`: `getobj`'s callback for what she engraves with.
    // C: engrave.c stylus_ok
    pub fn stylus_ok(&self, obj: Option<ItemId>) -> GetobjOk {
        let Some(obj) = obj else {
            return GetobjOk::Suggest;
        };
        use ItemClass as C;
        let recommended = matches!(self.otyp(obj), Some(K::TOWEL | K::MAGIC_MARKER));
        match self.oclass(obj) {
            Some(C::Weapon | C::Wand | C::Gem | C::Ring) => GetobjOk::Suggest,
            Some(C::Tool) if recommended => GetobjOk::Suggest,
            _ => GetobjOk::Downplay,
        }
    }

    /// C `u_can_engrave()`: whether she can write at all where she is.
    // C: engrave.c u_can_engrave
    fn u_can_engrave(&self, events: &mut Vec<GameEvent>) -> bool {
        let (at, loc) = (self.hero_coord(), self.locale);
        let levtyp = self.surface_at(at);
        let surface = self.surface(at);
        if let Some(d) = self.engulfer().map(|m| self.mdat(m)) {
            if d.is_some_and(is_animal) {
                say(events, EngraveLine::Jonah.text(loc));
                return false;
            } else if d.is_some_and(is_whirly) {
                say(events, &Messages::cant_reach(surface, loc));
                return false;
            }
        } else if self.level.get_tile(at).is_lava()
            || self.is_pool(at)
            || matches!(levtyp, Tile::Fountain { .. })
        {
            say(events, &Messages::cant_write_on(surface, loc));
            return false;
        } else if matches!(levtyp, Tile::Cloud | Tile::Air) {
            let line = match levtyp {
                Tile::Cloud => EngraveLine::CloudVapor,
                _ => EngraveLine::ThinAir,
            };
            say(events, line.text(loc));
            return false;
        } else if !levtyp.accessible() {
            say(events, EngraveLine::NotHere.text(loc));
            return false;
        }
        if self.youmonst_data().is_some_and(cantwield) {
            say(events, EngraveLine::CantHold.text(loc));
            return false;
        }
        !self.check_capacity(events)
    }

    /// C `doengrave_ctx_init(de)`, with the `writer` C names after it.
    // C: engrave.c doengrave_ctx_init
    fn doengrave_ctx_init(&mut self, otmp: Option<ItemId>) -> Doengrave {
        let at = self.hero_coord();
        let blood = self
            .youmonst_data()
            .is_some_and(|d| is_demon(d) || is_vampire(d));
        let writer = match otmp {
            Some(otmp) => self.yname_observe(otmp),
            None => {
                let finger = self.body_part(self.player_id, Part::Fingertip);
                Messages::your_fingertip(finger, self.locale)
            }
        };
        let old = self.engr_at(at);
        Doengrave {
            at,
            otmp,
            writer,
            kind: if blood { ENGR_BLOOD } else { DUST },
            oep: old.map(|e| engr_type(e.medium)),
            buf: None,
            dengr: false,
            teleengr: false,
            doblind: false,
            doknown: false,
            ptext: true,
            zapwand: false,
            frosted: self.level.get_tile(at).is_ice(),
            post_engr_text: None,
        }
    }

    /// `#engrave` of `text` with `otmp`, or with her fingers (`None`): whether
    /// it takes the move. The writing itself is an occupation, whose first
    /// move is spent by it. The text comes with the command, where C asks
    /// for it once it has told her what she writes with.
    // C: engrave.c doengrave
    pub(crate) fn doengrave(
        &mut self,
        otmp: Option<ItemId>,
        text: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        if !self.u_can_engrave(events) {
            return false;
        }
        self.moveloop.multi = 0; // moves consumed
        let mut de = self.doengrave_ctx_init(otmp);
        if !self.engrave_here(&de, events) {
            return false;
        }
        if let Err(took) = self.doengrave_sfx_item(&mut de, events) {
            return took;
        }
        if matches!(self.level.get_tile(de.at), Tile::Grave { .. }) {
            if matches!(de.kind, 0 | ENGRAVE) {
                de.kind = HEADSTONE;
            } else {
                // ensures the "cannot wipe out" case
                de.kind = DUST;
                (de.dengr, de.teleengr, de.buf) = (false, false, None);
            }
        }
        self.engraving_changes(&mut de, events);
        // Early exit for some implements.
        if !de.ptext {
            let wand = de.otmp.and_then(|o| self.oclass(o)) == Some(ItemClass::Wand);
            if wand && !self.can_reach_floor(true) {
                self.cant_reach_floor(true, events);
            }
            return true;
        }
        match self.add_or_wipe_out(&mut de, events) {
            Ok(eow) => self.engrave_text(de, eow, text, events),
            Err(took) => took,
        }
    }

    /// C `cant_reach_floor(x, y, FALSE, TRUE, wand_engraving)`.
    // C: engrave.c cant_reach_floor
    fn cant_reach_floor(&self, wand_engraving: bool, events: &mut Vec<GameEvent>) {
        let what = match self.can_reach_floor(false) {
            true => "bottom of the pit",
            false => self.surface(self.hero_coord()),
        };
        let line = match wand_engraving {
            true => Messages::wand_tip_cant_reach(what, self.locale),
            false => Messages::cant_reach(what, self.locale),
        };
        say(events, &line);
    }

    /// Whether her hand is free and the place takes writing.
    // C: engrave.c doengrave
    fn engrave_here(&mut self, de: &Doengrave, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        let surface = self.surface(de.at);
        // she cannot write with a wand while both her hands are tied up
        let in_use = |o: ItemId| self.uwep() == Some(o) || self.owornmask(o).bits() != 0;
        if !self.freehand() && !de.otmp.is_some_and(in_use) {
            let hand = self.body_part(self.player_id, Part::Hand);
            say(events, &Messages::no_free_hand_to_write(hand, loc));
            return false;
        }
        if let Some(jello) = self.engulfer() {
            let whom = self.mon_nam(&self.arena.actors[jello]);
            say(events, &Messages::tickle_with(&whom, &de.writer, loc));
            say(events, EngraveLine::MessageDissolves.text(loc));
            return false;
        }
        let gestured = !self.can_reach_floor(true);
        if gestured {
            if de.otmp.and_then(|o| self.oclass(o)) != Some(ItemClass::Wand) {
                self.cant_reach_floor(false, events);
                return false;
            }
            say(events, &Messages::gesture_with_wand(surface, loc));
        }
        match *self.level.get_tile(de.at) {
            Tile::Altar { .. } => {
                if !gestured {
                    say(events, &Messages::motion_towards_altar(&de.writer, loc));
                }
                self.altar_wrath(de.at, events);
                false
            }
            Tile::Grave { .. } if de.otmp.is_none() => {
                say(events, &Messages::small_smudge(surface, loc));
                false
            }
            Tile::Grave { disturbed, .. } if !disturbed => {
                // summons a ghoul, as a kick sometimes does, but only once
                self.disturb_grave(de.at, events);
                false
            }
            _ => true,
        }
    }

    /// What the implement did to itself and to the engraving that was there.
    // C: engrave.c doengrave
    fn engraving_changes(&mut self, de: &mut Doengrave, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if let Some(wand) = de.otmp.filter(|_| de.doknown) {
            self.learnwand(wand);
            if self.otyp(wand).is_some_and(|k| self.oc_name_known(k)) {
                crate::end::more_experienced(&mut self.progress, 0, 10);
            }
        }
        if de.teleengr {
            let to = self.rloc_engr(de.at, events);
            if let Some(ep) = self.level.engravings.get_mut(&to) {
                (ep.eread, ep.erevealed) = (false, false);
            }
            de.oep = None;
        }
        if de.dengr {
            self.del_engr(de.at, events);
            de.oep = None;
        }
        // Something has changed the engraving here
        if let Some((buf, pristine)) = de.buf.take() {
            let moves = self.scheduler.turn as i64;
            self.make_engr_at(de.at, &buf, &pristine, moves, de.kind);
            if !self.blind() {
                say(events, &Messages::engraving_now_reads(&buf, loc));
                self.engraving_is_read(de.at);
            }
            de.ptext = false;
        }
        if let Some(wand) = de.otmp.filter(|w| de.zapwand && self.spe(*w) < 0) {
            let the = self.tobjnam_observe(wand, None);
            say(
                events,
                &Messages::wand_becomes_dust(&the, self.blind(), loc),
            );
            if !matches!(self.level.get_tile(de.at), Tile::Grave { .. }) {
                say(events, &Messages::nowhere_with_your_dust(de.frosted, loc));
            }
            self.useup(wand);
            de.otmp = None; // wand is now gone
            de.ptext = false;
        }
    }

    /// Whether she adds to the engraving here or writes in its place: `Ok` of
    /// C's `eow`, or the end of the command and whether it took the move.
    // not modelled: "Do you want to add to the current engraving?", which has
    // no question of its own yet; its default, yes, is taken (F1)
    // C: engrave.c doengrave
    fn add_or_wipe_out(
        &mut self,
        de: &mut Doengrave,
        events: &mut Vec<GameEvent>,
    ) -> Result<bool, bool> {
        let Some(old) = de.oep else {
            return Ok(false);
        };
        let (blind, loc) = (self.blind(), self.locale);
        let surface = self.surface(de.at);
        // no choice on a headstone, only append
        let felt = !blind || matches!(old, BURN | ENGRAVE);
        let add = de.kind == HEADSTONE || (de.kind == old && felt);
        if add && !blind {
            let there = self.engr_at(de.at);
            if there.is_some_and(|e| e.text.len() >= BUFSZ - 1) {
                say(events, EngraveLine::NoRoomToAdd.text(loc));
                return Err(true);
            }
            return Ok(false);
        }
        if wipes_out(old) {
            if blind {
                // defer deletion until after we *know* we're engraving
                return Ok(true);
            }
            let line = Messages::wipe_out_the_message(script(old), de.frosted, loc);
            say(events, &line);
            self.del_engr(de.at, events);
            de.oep = None;
            return Ok(false);
        }
        if wipes_out(de.kind) {
            let line = Messages::cannot_wipe_out(old == BURN, de.frosted, surface, loc);
            say(events, &line);
            return Err(true);
        }
        if de.kind != old || !add {
            if !blind || self.can_reach_floor(true) {
                say(events, EngraveLine::WillOverwrite.text(loc));
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// C `doengrave_ctx_verb(de)` with the place after the verb: how the
    /// lines and the question word this writing.
    // C: engrave.c doengrave_ctx_verb
    fn doengrave_ctx_verb(
        &self,
        at: Coord,
        kind: i32,
        adding: bool,
    ) -> ((Script, bool, bool), &'static str) {
        let frosted = self.level.get_tile(at).is_ice();
        let eloc = match (kind, frosted) {
            (DUST, true) => "frost",
            (DUST, false) => "dust",
            _ => self.surface(at),
        };
        ((script(kind), adding, frosted), eloc)
    }

    /// C's "What do you want to write in the dust here?" for `otmp`. A client
    /// asks it before the command, so an unknown wand is worded as one that
    /// writes in the dust: what it does shows only as it is used.
    // C: part of `doengrave` (engrave.c)
    pub fn engrave_prompt(&self, otmp: Option<ItemId>) -> String {
        let at = self.hero_coord();
        let known = otmp.is_none_or(|o| {
            let known = self.otyp(o).is_some_and(|k| self.oc_name_known(k));
            self.oclass(o) != Some(ItemClass::Wand) || known
        });
        let mut kind = match otmp {
            Some(otmp) if known => self.engraves_as(otmp).unwrap_or(DUST),
            _ => DUST,
        };
        if kind == ENGRAVE && matches!(self.level.get_tile(at), Tile::Grave { .. }) {
            kind = HEADSTONE;
        }
        let old = self.engr_at(at);
        let adding = old.is_some_and(|e| engr_type(e.medium) == kind);
        let (verb, eloc) = self.doengrave_ctx_verb(at, kind, adding);
        Messages::what_to_engrave(verb, eloc, self.locale)
    }

    /// She says what she writes with, and begins the occupation of writing
    /// `text`, mixed up if the surface or her mind is unsound.
    // not modelled: livelog of the first text she writes (M8)
    // C: engrave.c doengrave
    fn engrave_text(
        &mut self,
        de: Doengrave,
        eow: bool,
        text: &str,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let loc = self.locale;
        let (verb, eloc) = self.doengrave_ctx_verb(de.at, de.kind, de.oep.is_some() && !eow);
        let with = match de.otmp {
            Some(otmp) => {
                let name = self.doname_observe(otmp);
                match de.kind == ENGRAVE && self.arena.items[otmp].quantity > 1 {
                    true => Messages::one_of_stack(&name, loc),
                    false => name,
                }
            }
            None => de.writer.clone(),
        };
        say(events, &Messages::you_engrave(verb, eloc, &with, loc));
        let ebuf = mungspaces(text);
        if ebuf.is_empty() || ebuf.contains('\u{1b}') {
            match de.otmp.filter(|_| de.zapwand) {
                Some(wand) if !self.blind() => {
                    let who = self.tobjnam_observe(wand, None);
                    let line = Messages::wand_glows_then_fades(&who, self.is_plural(wand), loc);
                    say(events, &line);
                }
                Some(_) => {}
                None => say(events, Messages::never_mind(loc)),
            }
            return de.zapwand;
        }
        // A single `x' is the traditional signature of an illiterate person
        if !matches!(ebuf.as_str(), "x" | "X") {
            record_read(&mut self.conducts);
        }
        let text = self.mix_up_engraving(&ebuf, de.kind);
        if eow {
            self.del_engr(de.at, events); // Previous engraving is overwritten
        }
        self.moveloop.engraving = EngraveInfo {
            text,
            nextc: 0,
            stylus: de.otmp,
            kind: de.kind as i8,
            pos: Some(de.at),
            actionct: 0,
        };
        self.moveloop.occupation = Some(Occupation::Engraving);
        if let Some(line) = de.post_engr_text {
            say(events, &line.text(self.surface(de.at), loc));
        }
        if de.doblind && !self.resists_blnd_hero() {
            let duration = i64::from(self.rnd(50));
            self.flashburn(duration, false, events);
        }
        false
    }
}

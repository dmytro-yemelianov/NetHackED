//! A monster's other items (C muse.c, card U3): `find_misc` picks one, or a
//! polymorph trap next to the monster, and `use_misc` uses it. The bag is in
//! `loot.rs`, the bullwhip in `whip.rs`, the cures of stoning and sliming in
//! `unslime.rs` and `stone.rs`, the polymorphs in `poly.rs`.

mod loot;
mod poly;
mod stone;
mod unslime;
mod whip;

use nethacked_arena::{ActorId, ItemId, MSpeed};
use nethacked_core::branch::exit_branch;
use nethacked_data::mondata::{is_animal, mindless, nohands};
use nethacked_data::ItemKindId as K;
use nethacked_i18n::monnam::noit_mon_nam;
use nethacked_i18n::{Messages, Sense};
use nethacked_types::{AttackType, BranchCoord, BranchId, Buc};

use crate::events::GameEvent;
use crate::helpless::NoMoveMsg;
use crate::mgear::species::attacktype;
use crate::props::effects::dist2;
use crate::world::{say, SimulationWorld};

// C muse.c:2083-2092, the `has_misc` of what `find_misc` found.
const MUSE_POT_GAIN_LEVEL: i32 = 1;
const MUSE_WAN_MAKE_INVISIBLE: i32 = 2;
const MUSE_POT_INVISIBILITY: i32 = 3;
const MUSE_POLY_TRAP: i32 = 4;
const MUSE_WAN_POLYMORPH: i32 = 5;
const MUSE_POT_SPEED: i32 = 6;
const MUSE_WAN_SPEED_MONSTER: i32 = 7;
const MUSE_BULLWHIP: i32 = 8;
const MUSE_POT_POLYMORPH: i32 = 9;
const MUSE_BAG: i32 = 10;

/// C `Is_container(o)` (obj.h:337).
fn is_container(otyp: Option<K>) -> bool {
    let bags = K::LARGE_BOX.obj_index()..=K::BAG_OF_TRICKS.obj_index();
    otyp.is_some_and(|k| bags.contains(&k.obj_index()))
}

impl SimulationWorld {
    /// C `find_misc(mon)`: `mon` looks for a polymorph trap next to it or an
    /// item of other use; `attack.muse.misc` and `has_misc` (and
    /// `attack.trapx`, `trapy` for the trap) say what it found. True when it
    /// found one.
    // C: muse.c find_misc
    pub fn find_misc(&mut self, mon: ActorId) -> bool {
        self.attack.muse.misc = None;
        self.attack.muse.has_misc = 0;
        let Some(mdat) = self.mdat(mon) else {
            return false;
        };
        if is_animal(mdat) || mindless(mdat) {
            return false;
        }
        let (no_hands, gaze) = (nohands(mdat), attacktype(mdat, AttackType::Gaze));
        let low = mdat.difficulty < 6;
        let stuck = self.plight.ustuck == Some(mon);
        if self.plight.uswallow && stuck {
            return false;
        }
        // as Junior Pac-Man's energizers: only with the hero nearby
        if dist2(self.arena.actors[mon].coord, self.mux(mon)) > 36 {
            return false;
        }
        if self.find_poly_trap(mon, stuck) {
            return true;
        }
        if no_hands {
            return false;
        }
        // [bug?] of C: the last viable item of the pack is the one chosen
        for obj in self.minvent(mon) {
            self.misc_choice(mon, obj, gaze, low);
        }
        self.attack.muse.has_misc != 0
    }

    /// The tests of `find_misc`'s loop on one item, in C's order; C's
    /// `nomore(x)` skips the rest of them once `has_misc` is `x`.
    // C: muse.c find_misc
    fn misc_choice(&mut self, mon: ActorId, obj: ItemId, gaze: bool, low: bool) {
        let typ = self.otyp(obj);
        let (o, m) = (&self.arena.items[obj], &self.arena.actors[mon]);
        let (cursed, spe, mm) = (o.buc == Buc::Cursed, o.enchantment, &m.mon);
        // monsters shouldn't know cursed items; a kludge for the keepers
        let keeper = mm.isgd || mm.isshk || mm.ispriest;
        // peaceful ones hide only from a hero who sees invisible
        let unseen = (!m.is_peaceful || self.see_invisible()) && (!gaze || m.is_cancelled);
        let hides = !mm.minvis && !mm.invis_blkd && unseen;
        let speeds = mm.mspeed != MSpeed::Fast && !mm.isgd;
        let shapes = mm.cham.is_none() && low;
        if typ == Some(K::POT_GAIN_LEVEL) && (!cursed || !keeper) {
            self.choose_misc(obj, MUSE_POT_GAIN_LEVEL);
        }
        if self.attack.muse.has_misc == MUSE_BULLWHIP {
            return;
        }
        if typ == Some(K::BULLWHIP) && self.whip_disarms(mon, obj) {
            self.choose_misc(obj, MUSE_BULLWHIP);
        }
        let tests = [
            (
                MUSE_WAN_MAKE_INVISIBLE,
                typ == Some(K::WAN_MAKE_INVISIBLE) && spe > 0 && hides,
            ),
            (
                MUSE_POT_INVISIBILITY,
                typ == Some(K::POT_INVISIBILITY) && hides,
            ),
            (
                MUSE_WAN_SPEED_MONSTER,
                typ == Some(K::WAN_SPEED_MONSTER) && spe > 0 && speeds,
            ),
            (MUSE_POT_SPEED, typ == Some(K::POT_SPEED) && speeds),
            (
                MUSE_WAN_POLYMORPH,
                typ == Some(K::WAN_POLYMORPH) && spe > 0 && shapes,
            ),
            (MUSE_POT_POLYMORPH, typ == Some(K::POT_POLYMORPH) && shapes),
        ];
        for (muse, viable) in tests {
            if self.attack.muse.has_misc == muse {
                return;
            }
            if viable {
                self.choose_misc(obj, muse);
            }
        }
        if self.attack.muse.has_misc == MUSE_BAG {
            return;
        }
        if is_container(typ) && typ != Some(K::BAG_OF_TRICKS) && self.rn2(5) == 0 {
            let o = &self.arena.items[obj];
            let schroedinger = typ == Some(K::LARGE_BOX) && o.enchantment == 1;
            let full = !self.arena.items_in_container(obj).is_empty();
            if !schroedinger && self.attack.muse.has_misc == 0 && full && !o.locked && !o.trapped {
                self.choose_misc(obj, MUSE_BAG);
            }
        }
    }

    fn choose_misc(&mut self, obj: ItemId, muse: i32) {
        self.attack.muse.misc = Some(obj);
        self.attack.muse.has_misc = muse;
    }

    /// C `use_misc(mon)`: `mon` uses what `find_misc` found. 0 when it did
    /// nothing, 1 when it used its move, 2 when it may have died or gone.
    // C: muse.c use_misc
    pub fn use_misc(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let otmp = self.attack.muse.misc;
        if let Some(obj) = otmp {
            let i = self.precheck(mon, obj, events);
            if i != 0 {
                return i;
            }
        }
        let vis = self.cansee(self.arena.actors[mon].coord);
        let vismon = self.canseemon(&self.arena.actors[mon]);
        let oseen = otmp.is_some() && vismon;
        let need = |what: &str| otmp.unwrap_or_else(|| panic!("use_misc: no {what}"));
        match self.attack.muse.has_misc {
            MUSE_POT_GAIN_LEVEL => {
                let obj = need("potion of gain level");
                self.misc_gain_level(mon, obj, vismon, oseen, events)
            }
            MUSE_WAN_MAKE_INVISIBLE | MUSE_POT_INVISIBILITY => {
                let obj = need("potion of invisibility");
                self.misc_invisibility(mon, obj, (vis, vismon, oseen), events)
            }
            MUSE_WAN_SPEED_MONSTER => {
                let obj = need("wand of speed monster");
                self.mzapwand(mon, obj, true, events);
                self.mon_adjust_speed(mon, 1, Some(obj), events);
                2
            }
            MUSE_POT_SPEED => {
                let obj = need("potion of speed");
                self.mquaffmsg(mon, obj, events);
                // the monster becomes one stage faster, for good
                self.mon_adjust_speed(mon, 1, Some(obj), events);
                self.m_useup(mon, obj, events);
                2
            }
            MUSE_WAN_POLYMORPH => {
                let obj = need("wand of polymorph");
                self.misc_polymorph(mon, obj, true, (vismon, oseen), events)
            }
            MUSE_POT_POLYMORPH => {
                let obj = need("potion of polymorph");
                self.misc_polymorph(mon, obj, false, (vismon, oseen), events)
            }
            MUSE_POLY_TRAP => self.misc_poly_trap(mon, vis, vismon, events),
            MUSE_BAG => self.mloot_container(mon, need("container"), vismon, events),
            MUSE_BULLWHIP => self.misc_bullwhip(mon, vismon, events),
            // 0: an exploded wand; else C's impossible("%s wanted to perform
            // action %d?")
            _ => 0,
        }
    }

    /// `use_misc`'s potion of gain level: a cursed one lifts `mon` to the
    /// level above, or leaves it uneasy; else it grows a level.
    // C: muse.c use_misc
    fn misc_gain_level(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        vismon: bool,
        oseen: bool,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        self.mquaffmsg(mon, obj, events);
        if self.arena.items[obj].buc == Buc::Cursed {
            let view = self.monster_view(mon);
            let tolevel = self
                .can_rise_up()
                .then(|| self.get_level(self.cur_depth() - 1));
            // insurance against future changes...
            let above = tolevel.filter(|&to| to != (self.current_branch, self.depth));
            if vismon {
                let line = match above {
                    Some(_) => {
                        let ceiling = self.ceiling(self.arena.actors[mon].coord);
                        Messages::mon_rises_through(&view, ceiling, self.locale)
                    }
                    None => Messages::mon_looks_uneasy(&view, self.locale),
                };
                say(events, &line);
                self.trycall(obj);
            }
            self.m_useup(mon, obj, events);
            if let Some(to) = above {
                self.migrate_to_level(mon, to, 0 /* C MIGR_RANDOM */, None);
            }
            return 2;
        }
        if vismon {
            let view = self.monster_view(mon);
            say(events, &Messages::mon_more_experienced(&view, self.locale));
        }
        if oseen {
            self.makeknown(K::POT_GAIN_LEVEL);
        }
        self.m_useup(mon, obj, events);
        if self.grow_up(mon, None, events).is_none() {
            return 1;
        }
        // grew into a genocided monster
        2
    }

    /// C `Can_rise_up(mx, my, &u.uz)`: a cursed potion of gain level lifts
    /// through the ceiling, but not from the endgame or Sokoban; from the
    /// first level of a dungeon only of one that stairs up leave (the Mines,
    /// Gehennom), not the top of the Dungeons.
    // C: dungeon.c Can_rise_up
    fn can_rise_up(&self) -> bool {
        // not modelled: `In_W_tower`, the inside of the Wizard's tower on its
        // top level (M6c)
        let (branch, depth) = (self.current_branch, self.depth);
        match branch {
            BranchId::Sokoban | BranchId::ElementalPlanes => false,
            _ if depth > 1 => true,
            BranchId::GnomishMines | BranchId::Gehennom => {
                exit_branch(BranchCoord { branch, depth }).is_some()
            }
            _ => false,
        }
    }

    /// `use_misc`'s wand of make invisible and potion of invisibility; a
    /// cursed potion also aggravates the hero. `seen` is C's `vis`,
    /// `vismon` and `oseen`.
    // C: muse.c use_misc
    fn misc_invisibility(
        &mut self,
        mon: ActorId,
        obj: ItemId,
        seen: (bool, bool, bool),
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let (vis, vismon, oseen) = seen;
        let otyp = self.otyp(obj);
        let cursed = self.arena.items[obj].buc == Buc::Cursed;
        if otyp == Some(K::WAN_MAKE_INVISIBLE) {
            self.mzapwand(mon, obj, true, events);
        } else {
            self.mquaffmsg(mon, obj, events);
        }
        // the name before the change of visibility
        let before = self.monster_view(mon);
        self.mon_set_minvis(mon, cursed);
        let m = &self.arena.actors[mon];
        let (minvis, at) = (m.mon.minvis, m.coord);
        let line = if vismon && minvis {
            if self.canspotmon(m) {
                Messages::body_takes_transparency(&before, self.hallucination(), self.locale)
            } else {
                Messages::suddenly_cannot_see(&before, self.locale)
            }
        } else if vismon {
            // a cursed potion: it tried and failed
            Messages::briefly_transparent(&self.monster_view(mon), self.locale)
        } else if self.canseemon(m) {
            // a cursed potion; it won't happen, as C says
            Messages::mon_suddenly_appears(&self.monster_view(mon), self.locale)
        } else {
            String::new()
        };
        if !line.is_empty() {
            say(events, &line);
        }
        if vismon && minvis {
            if !self.canspotmon(&self.arena.actors[mon]) && vis {
                self.map_invisible(at);
            }
            if let Some(k) = otyp.filter(|_| oseen) {
                self.makeknown(k);
            }
        }
        if otyp == Some(K::POT_INVISIBILITY) {
            if cursed {
                self.you_aggravate(mon, events);
            }
            self.m_useup(mon, obj, events);
        }
        2
    }

    /// C `you_aggravate(mon)`: the hero learns where `mon` is, and comes
    /// round if she was unconscious.
    // C: muse.c you_aggravate
    // not modelled: cls, cliparound, show_glyph, display_self, docrt and
    // newsym, the screen's show of `mon` (display, M8)
    fn you_aggravate(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        let noit = noit_mon_nam(&self.monster_view(mon), self.locale);
        say(events, &Messages::presence_known(&noit, self.locale));
        let you_feel = Messages::you_sense(Sense::Feel, self.unaware(), false, self.locale);
        say(
            events,
            &Messages::aggravated_at(you_feel, &noit, self.locale),
        );
        if self.unconscious() {
            self.hero.afflictions.transient.helpless = 1; // C multi = -1
            self.moveloop.nomovemsg = Some(NoMoveMsg::Aggravated);
        }
        let m = &self.arena.actors[mon];
        if !self.canspotmon(m) {
            self.map_invisible(m.coord);
        }
    }
}

//! The hero in water (C trap.c `drown`, `emergency_disrobe`), card W1.

use nethacked_arena::ItemId;
use nethacked_core::inventory::EncumbranceTier;
use nethacked_data::mondata::{can_teleport, is_swimmer};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M, Prop};
use nethacked_i18n::{LeashLine, LiquidLine, Messages, WaterPlace};
use nethacked_types::{Buc, Coord};

use crate::end::{EndHow, Killer};
use crate::events::GameEvent;
use crate::question::{PendingQuestion, PositionPurpose};
use crate::steed::Dismount;
use crate::world::{maybe_half_phys, say, SimulationWorld};
use crate::worm::segs::C_DIRS;

impl SimulationWorld {
    /// C `Swimming`.
    // C: youprop.h Swimming
    pub(crate) fn swimming(&self) -> bool {
        let steed = self.usteed().and_then(|s| self.mdat(s));
        self.h_or_e(Prop::Swimming) || steed.is_some_and(is_swimmer)
    }

    /// C `Swimming || Amphibious || Breathless`.
    pub(crate) fn safe_in_water(&self) -> bool {
        self.swimming() || self.hero_amphibious() || self.breathless()
    }

    /// Says a line of the hero in a liquid.
    pub(super) fn liquid_line(&self, line: LiquidLine, events: &mut Vec<GameEvent>) {
        say(events, line.text(self.locale));
    }

    /// Whether `drown` waits for the square of the drowning hero's teleport
    /// ([`PositionPurpose::TeleportDrowning`]): C is inside `getpos`.
    pub(crate) fn drown_waits(&self) -> bool {
        use PositionPurpose::TeleportDrowning;
        matches!(&self.pending, Some(PendingQuestion::Position(q)) if q.purpose == TeleportDrowning)
    }

    /// C `drown()`: the hero is in the water of her square. True when she is
    /// elsewhere after it, and when she died; also when it waits for the
    /// answer where to teleport, as nothing after that question returns false.
    // C: trap.c drown
    pub(crate) fn drown(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.drown_waits() {
            return true;
        }
        let here = self.hero_coord();
        let is_solid = self.level.get_tile(here).is_waterwall();
        self.feel_newsym(here, events); // in case Blind, map the water here
        let mut inpool_ok = false;
        // happily wading in the same contiguous pool
        if self.plight.uinwater && self.is_pool(self.plight.u0()) && self.safe_in_water() {
            // water effects on objects every now and then
            if self.rn2(5) != 0 {
                return false;
            }
            inpool_ok = true;
        }
        if !self.plight.uinwater {
            let what = self.waterbody_name(here);
            let safe = self.safe_in_water();
            let line = Messages::you_fall_into(is_solid, what, safe, self.locale);
            say(events, &line);
            if !self.swimming() && !is_solid {
                let line = match self.hallucination() {
                    true => LiquidLine::SinkLikeTitanic,
                    false => LiquidLine::SinkLikeRock,
                };
                self.liquid_line(line, events);
            }
        }
        let pack = self.invent();
        self.water_damage_chain(&pack, false, events);
        if self.water_and_form(events) {
            return true;
        }
        if inpool_ok {
            return false;
        }
        let leashed = self.number_leashed();
        if leashed > 0 {
            self.leash_says(LeashLine::AllSlip { more: leashed > 1 }, events);
            self.unleash_all();
        }
        if self.safe_in_water() {
            self.goes_under(events);
            return false;
        }
        self.teleports_out(events) || self.drown_after_teleport(events)
    }

    /// `drown` after the spell, of a hero still in the water: always true.
    // C: trap.c drown
    pub(crate) fn drown_after_teleport(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if self.usteed().is_some() {
            self.dismount_steed(Dismount::Generic, events);
            if self.ending.game.is_some() || !self.is_pool(self.hero_coord()) {
                return true;
            }
        }
        let here = self.hero_coord();
        // if sleeping, wake up now so that we don't crawl out of water while
        // still asleep
        if self.moveloop.usleep != 0 {
            self.unmul(LiquidLine::SuddenlyWake.text(self.locale), events);
        }
        // being doused will revive from fainting
        self.reset_faint(events);
        self.crawls_out(here, events) || self.drowns(events)
    }

    /// `drown`: water divides a gremlin and rusts an iron golem. True when
    /// she died of it.
    // C: trap.c drown
    fn water_and_form(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let form = self.hero.upolyd().then(|| self.youmonst_data()).flatten();
        let form = form.and_then(|d| d.id);
        if form == Some(M::GREMLIN) {
            if self.rn2(3) != 0 {
                self.split_hero(None, events);
            }
        } else if form == Some(M::IRON_GOLEM) {
            self.liquid_line(LiquidLine::YouRust, events);
            let dam = self.d(2, 6) as i32;
            let dam = maybe_half_phys(dam, self.half_physical_damage());
            let (mh, mhmax) = self.form_hp();
            if mhmax > dam {
                self.set_form_hp(mh, mhmax - dam);
            }
            return self.losehp(dam, Killer::by("rusting away"), events);
        }
        false
    }

    /// `drown` of a hero who can live there: she is under water.
    // C: trap.c drown
    fn goes_under(&mut self, events: &mut Vec<GameEvent>) {
        if self.hero_amphibious() || self.breathless() {
            self.liquid_line(LiquidLine::NotDrowning, events);
            let line = match self.hallucination() {
                true => LiquidLine::KeelHitsBottom,
                false => LiquidLine::TouchBottom,
            };
            if !self.is_waterlevel() {
                self.liquid_line(line, events);
            }
        }
        if self.punished() {
            self.unplacebc(events);
            self.placebc(events);
        }
        // C's vision_recalc(2) clears what she saw from the shore before the
        // map of the water; the one full recalculation does both
        // C: vision.c vision_recalc
        self.set_uinwater(true, events);
        // not modelled: under_water, the map of the squares around (M8)
        self.vision.full_recalc = true;
    }

    /// `drown`: the spell of a hero who can teleport. True when it took her
    /// out of the water, or asks where to: the answer goes on with
    /// [`Self::drown_after_teleport`].
    // C: trap.c drown
    fn teleports_out(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let can = self.teleportation() || self.youmonst_data().is_some_and(can_teleport);
        if !can || self.unaware() {
            return false;
        }
        if !self.teleport_control() && self.rn2(3) as i32 >= self.luck() + 2 {
            return false;
        }
        self.liquid_line(LiquidLine::AttemptTeleport, events);
        if self.noteleport_level(self.player_id) {
            self.liquid_line(LiquidLine::TeleportFails, events);
            return false;
        }
        let asked = self.pending.is_some(); // by someone else
        self.dotele(false, events);
        if let (false, Some(PendingQuestion::Position(q))) = (asked, &mut self.pending) {
            q.purpose = PositionPurpose::TeleportDrowning;
            return true;
        }
        !self.is_pool(self.hero_coord())
    }

    /// `drown`: the hero crawls to a square beside the water, if there is
    /// one and she can carry what she has. Whether she did.
    // C: trap.c drown
    fn crawls_out(&mut self, here: Coord, events: &mut Vec<GameEvent>) -> bool {
        // have to be able to move in order to crawl
        let moves = self.hero.afflictions.transient.helpless == 0
            && self.youmonst_data().is_none_or(|d| d.speed > 0);
        if !moves {
            return false;
        }
        let Some(to) = self.rnd_nextto_crawl(here, events) else {
            return false;
        };
        // time to do some strip-tease...
        let mut lost = false;
        let mut stripped = Vec::new();
        let succ = self.is_waterlevel() || self.emergency_disrobe(&mut lost, &mut stripped);
        events.append(&mut stripped);
        self.liquid_line(LiquidLine::TryCrawl, events);
        if lost {
            self.liquid_line(LiquidLine::DumpGear, events);
        }
        if succ {
            self.liquid_line(LiquidLine::Pheew, events);
            self.teleds_drag(to, events);
            return true;
        }
        self.liquid_line(LiquidLine::InVain, events); // still too much weight
        false
    }

    /// `drown` of a hero who found no way out.
    // C: trap.c drown
    fn drowns(&mut self, events: &mut Vec<GameEvent>) -> bool {
        self.set_uinwater(true, events);
        self.liquid_line(LiquidLine::Drown, events);
        // the first pass is survivable by an amulet of life saving
        for _ in 0..2 {
            let killer = match self.waterbody_name(self.hero_coord()) {
                WaterPlace::Water => Killer::by("deep water"),
                what => Killer::an(what.en()),
            };
            events.extend(self.end_game(EndHow::Drowning, killer));
            if self.ending.game.is_some() {
                return true;
            }
            // oops, we're still alive. better get out of the water.
            if self.safe_teleds(true, events) {
                break; // successful life-save
            }
            // nowhere safe to land; repeat drowning loop...
            self.liquid_line(LiquidLine::StillDrowning, events);
        }
        self.set_uinwater(false, events);
        self.rescued_from_terrain(EndHow::Drowning, events);
        true
    }

    /// C `rnd_nextto_goodpos(&x, &y, &youmonst)`: a square beside `at` the
    /// hero can crawl to.
    // C: trap.c rnd_nextto_goodpos
    fn rnd_nextto_crawl(&mut self, at: Coord, events: &mut Vec<GameEvent>) -> Option<Coord> {
        for d in self.shuffled_dirs() {
            // crawl_destination includes an isok() check
            let Some(c) = at.step(C_DIRS[d]) else {
                continue;
            };
            if self.crawl_destination(c, events) {
                return Some(c);
            }
        }
        None
    }

    /// C `emergency_disrobe(&lostsome)`: the hero drops things picked at
    /// random until she is light enough to crawl. Whether she is.
    // C: trap.c emergency_disrobe
    fn emergency_disrobe(&mut self, lostsome: &mut bool, events: &mut Vec<GameEvent>) -> bool {
        let mut invc = self.inv_cnt(true) as i32;
        let most = match self.punished() {
            true => EncumbranceTier::Unencumbered,
            false => EncumbranceTier::Burdened,
        };
        while self.hero_encumbrance() > most {
            let mut otmp = None;
            if invc > 0 {
                let mut i = self.rn2(invc as u32) as i32;
                for obj in self.invent() {
                    if self.can_shed(obj) {
                        otmp = Some(obj);
                    }
                    // reached the mark and found some stuff to drop?
                    i -= 1;
                    if i < 0 && otmp.is_some() {
                        break;
                    }
                }
            }
            let Some(otmp) = otmp else {
                return false; // nothing to drop!
            };
            if self.worn.owornmask(otmp).bits() != 0 {
                self.remove_worn_item(otmp, false, events);
            }
            *lostsome = true;
            self.dropx(otmp, events);
            invc -= 1;
        }
        true
    }

    /// Not the undroppables of `emergency_disrobe`: body armor, boots,
    /// gloves, amulets and rings, for the time it takes to remove them, a
    /// loadstone and other cursed stuff, and what is being stolen.
    // C: trap.c emergency_disrobe
    fn can_shed(&self, obj: ItemId) -> bool {
        let w = &self.worn;
        let item = &self.arena.items[obj];
        let cursed = item.buc == Buc::Cursed;
        let slow = [
            self.uamul(),
            w.uleft,
            w.uright,
            w.ublindf,
            w.uarm,
            w.uarmc,
            w.uarmg,
            w.uarmf,
            w.uarmu,
        ];
        let held = cursed && [w.uarmh, w.uarms].contains(&Some(obj));
        let stolen = self.attack.stealoid != 0 && item.obj.o_id == self.attack.stealoid;
        !((self.otyp(obj) == Some(K::LOADSTONE) && cursed)
            || slow.contains(&Some(obj))
            || held
            || self.welded(Some(obj))
            || stolen
            || item.obj.in_use)
    }
}

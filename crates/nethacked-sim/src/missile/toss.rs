//! A returning weapon that a monster threw flies back (C mthrowu.c
//! `return_from_mtoss`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::WornMask;
use nethacked_i18n::{makeplural, Messages};
use nethacked_types::{Coord, DamageType};

use crate::events::GameEvent;
use crate::mdeath::KilledHow;
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `return_from_mtoss(magr, otmp, tethered_weapon)`: `otmp` flies
    /// back from `gb.bhitpos` to `magr`, which catches it, or it lands at
    /// its feet or hits its arm; one time in a hundred it snaps.
    // C: mthrowu.c return_from_mtoss
    pub(crate) fn return_from_mtoss(
        &mut self,
        magr: ActorId,
        otmp: ItemId,
        tethered: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let m = &self.arena.actors[magr];
        let impaired = m.mon.mconf || m.mon.mstun || m.mon.mblinded > 0;
        let mut at = self.attack.bhitpos.unwrap_or(m.coord);
        let (mut notcaught, mut hits_thrower, mut dmg) = (false, false, 0);
        if self.rn2(100) != 0 {
            // it made it back to thrower's location
            at = self.mtoss_flies_back(magr, otmp, at, tethered, events);
            if !impaired && self.rn2(100) != 0 {
                self.mtoss_caught(magr, otmp, tethered, events);
            } else {
                dmg = self.rn2(2) as i32;
                if dmg != 0 {
                    dmg += self.rnd(3) as i32;
                    hits_thrower = true;
                }
                self.mtoss_falls(magr, otmp, dmg != 0, events);
                notcaught = true;
            }
        } else {
            // it didn't make it back to thrower's location
            if self.you_hear().is_some() {
                say(
                    events,
                    &Messages::hear_loud_snap(self.hearing(), self.locale),
                );
            }
            notcaught = true;
        }
        if hits_thrower {
            if self.oartifact(otmp).is_some() {
                self.artifact_hit(None, magr, otmp, &mut dmg, 0, events);
            }
            let m = &mut self.arena.actors[magr];
            m.hp = (m.hp as i32 - dmg).max(0) as u32;
            if m.hp == 0 {
                let seen = self.canspotmon(&self.arena.actors[magr]);
                let how = KilledHow::Attack(DamageType::Phys);
                self.monkilled(magr, seen.then_some(""), how, events);
            }
        }
        if notcaught {
            self.snuff_candle(otmp, events);
            if !self.ship_object(otmp, at, false, events) {
                if self.flooreffects(otmp, at, "drop", events) {
                    return;
                }
                self.place_object_with(otmp, at, events);
                self.stackobj(otmp, events);
            }
            self.mtoss_splashes(otmp, at, events);
            self.vision.full_recalc |= self.obj_sheds_light(otmp);
        }
    }

    /// `return_from_mtoss`'s flight back from `at`, drawn: to the thrower's square.
    // C: mthrowu.c return_from_mtoss
    fn mtoss_flies_back(
        &self,
        magr: ActorId,
        otmp: ItemId,
        at: Coord,
        tethered: bool,
        events: &mut Vec<GameEvent>,
    ) -> Coord {
        let home = self.arena.actors[magr].coord;
        let way = |a: usize, b: usize| (a as isize - b as isize).signum();
        let way = (way(at.x, home.x), way(at.y, home.y));
        self.draw_flight_back(otmp, (at, home), way, tethered, events);
        home
    }

    /// `return_from_mtoss`'s "Splash!" or "Plop!" in water or lava.
    // C: mthrowu.c return_from_mtoss
    fn mtoss_splashes(&self, otmp: ItemId, at: Coord, events: &mut Vec<GameEvent>) {
        let tile = self.level.get_tile(at);
        // C: && !is_flammable(otmp), and an aklys, of iron, never is
        let liquid = tile.is_pool() || tile.is_lava();
        if liquid && !self.deaf() && !self.plight.uinwater {
            let heavy = self.arena.items[otmp].weight > 9;
            say(events, Messages::splash_or_plop(heavy, self.locale));
        }
    }

    /// `return_from_mtoss`'s catch: "The aklys returns to the orc's hand!"
    fn mtoss_caught(
        &mut self,
        magr: ActorId,
        otmp: ItemId,
        tethered: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let moves = self.scheduler.turn as i64;
        let last = self.attack.do_not_annoy;
        if last == 0 || moves - last > 500 {
            let returns = self.tobjnam_observe(otmp, Some("return"));
            let (view, hand) = (self.monster_view(magr), self.mon_hand(magr));
            say(
                events,
                &Messages::returns_to_hand(&returns, &view, hand, self.locale),
            );
            self.attack.do_not_annoy = moves;
        }
        self.add_to_minv(magr, otmp, events);
        if tethered {
            self.arena.actors[magr].mon.mw = Some(otmp);
            self.arena.items[otmp].obj.owornmask |= WornMask::W_WEP.bits();
        }
    }

    /// `return_from_mtoss`'s miss: it lands at the thrower's feet, or hits
    /// its arm (`hits`).
    fn mtoss_falls(
        &mut self,
        magr: ActorId,
        otmp: ItemId,
        hits: bool,
        events: &mut Vec<GameEvent>,
    ) {
        let seen = self.canseemon(&self.arena.actors[magr]);
        let view = self.monster_view(magr);
        // C `mlevitating` is always FALSE ("msg future-proofing only")
        let line = match (seen, hits) {
            (true, false) => {
                let returns = self.tobjnam_observe(otmp, Some("return"));
                let g = self.mon_gender(magr);
                let feet = makeplural(self.body_part(magr, Part::Foot));
                Messages::returns_landing(&returns, &view, (g, &feet), self.locale)
            }
            (true, true) => {
                let flies = self.tobjnam_observe(otmp, Some("fly"));
                let g = self.mon_gender(magr);
                // C names the arm of the hero here
                let arm = self.body_part(self.player_id, Part::Arm);
                Messages::flies_back_hitting(&flies, &view, (g, arm), self.locale)
            }
            (false, _) if self.deaf() => return,
            (false, false) => Messages::hear_land_near(self.hearing(), &view, self.locale),
            (false, true) => Messages::hear_thud(self.hearing(), &view, self.locale),
        };
        say(events, &line);
    }
}

//! A monster's misses (C mhitu.c `missmu`, `mswings`, `wildmiss`).

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata::{nolimbs, perceives};
use nethacked_i18n::{Lunge, Messages, WildMiss};
use nethacked_types::{Attack, AttackType as At, DamageType as Ad};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `missmu(mtmp, nearmiss, mattk)`: the monster missed the hero.
    // C: mhitu.c missmu
    pub(crate) fn missmu(
        &mut self,
        mon: ActorId,
        nearmiss: bool,
        mattk: &Attack,
        events: &mut Vec<GameEvent>,
    ) {
        self.attack.hitmsg_mid = 0;
        self.attack.hitmsg_prev = None;
        if !self.canspotmon(&self.arena.actors[mon]) {
            self.map_invisible(self.arena.actors[mon].coord);
        }
        // the engine's record of the blow, for its observers (no C line)
        events.push(GameEvent::AttackMissed {
            attacker: mon,
            target: self.player_id,
        });
        let seduces = self.could_seduce(mon, self.player_id, Some(mattk)) != 0;
        let view = self.monster_view(mon);
        let line = if seduces && !self.arena.actors[mon].is_cancelled {
            Messages::pretends_friendly(&view, self.locale)
        } else {
            // flags.verbose is on
            Messages::monster_misses(&view, nearmiss, self.locale)
        };
        say(events, &line);
        self.stop_occupation(events);
    }

    /// C `mswings(mtmp, otemp, bash)`: the hero sees the monster swing its
    /// weapon.
    // C: mhitu.c mswings
    pub(crate) fn mswings(
        &mut self,
        mon: ActorId,
        otemp: ItemId,
        bash: bool,
        events: &mut Vec<GameEvent>,
    ) {
        // flags.verbose is on
        if self.blind() || !self.mon_visible_id(mon) {
            return;
        }
        let view = self.monster_view(mon);
        let verb = self.mswings_verb(otemp, bash);
        let one_of = self.arena.items[otemp].quantity > 1;
        let his = self.mon_gender(mon);
        let name = self.xname_observe(otemp);
        say(
            events,
            &Messages::monster_swings(&view, verb, one_of, his, &name, self.locale),
        );
    }

    /// C `mon_visible(mon)`: the monster is neither invisible to the hero
    /// nor hiding.
    // C: display.h _mon_visible
    pub(crate) fn mon_visible_id(&self, mon: ActorId) -> bool {
        let m = &self.arena.actors[mon].mon;
        (!m.minvis || self.see_invisible()) && !m.mundetected
    }

    /// C `wildmiss(mtmp, mattk)`: the monster attacks where it guesses the
    /// hero is, as it does not see her or sees her displaced image.
    // C: mhitu.c wildmiss
    pub(crate) fn wildmiss(&mut self, mon: ActorId, mattk: &Attack, events: &mut Vec<GameEvent>) {
        let rec = &self.arena.actors[mon];
        let mdat = self.mdat(mon);
        let unotseen = !rec.mon.mcansee || (self.invis() && !mdat.is_some_and(perceives));
        let unotthere = self.displaced();
        let usubmerged = self.plight.uinwater;
        if !unotseen && !unotthere && !usubmerged {
            return; // impossible("%s attacks you without knowing your location?")
        }
        // flags.verbose is on
        if !self.cansee(rec.coord) {
            return;
        }
        events.push(GameEvent::BlowWide {
            attacker: mon,
            at: self.mux(mon),
        });
        let lunge = match mattk.at {
            At::Bite => Lunge::Snaps,
            At::Kick => Lunge::Kicks,
            At::Sting | At::Butt => Lunge::Lunges,
            _ if mdat.is_some_and(nolimbs) => Lunge::Lunges,
            _ => Lunge::Swings,
        };
        let compat = match mattk.ad {
            Ad::Seduce | Ad::SeduceSex => self.could_seduce(mon, self.player_id, Some(mattk)),
            _ => 0,
        };
        let view = self.monster_view(mon);
        // not modelled: set_msg_xy, where the line is shown (display)
        let invisible = self.invis();
        let how = match (unotseen, compat) {
            (true, 0) => match self.rn2(3) {
                0 => WildMiss::Wildly(lunge),
                1 => WildMiss::SpotBeside,
                _ if self.level.get_tile(self.mux(mon)).is_waterwall() => WildMiss::EmptyWater,
                _ => WildMiss::ThinAir,
            },
            (true, _) => WildMiss::TriesToTouch,
            (false, 0) if !unotthere => WildMiss::FooledByWater,
            (false, _) if !unotthere => WildMiss::ReachesInWater,
            (false, 0) => WildMiss::StrikesAtImage { invisible },
            (false, c) => WildMiss::SmilesAtImage {
                engagingly: c == 2,
                invisible,
            },
        };
        say(events, &Messages::wild_miss(&view, how, self.locale));
    }
}

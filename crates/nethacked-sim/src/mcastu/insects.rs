//! A caster's insects, or snakes from sticks (C mcastu.c `mcast_insects`).

use nethacked_arena::ActorId;
use nethacked_i18n::{InsectsSeen, Messages, SpellAim};
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::makemon::ClassPick;
use crate::mon_types::MmFlags;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `mcast_insects(mtmp)` (mcastu.c:646): ants, or snakes when none
    /// are left, around where the caster takes the hero to be.
    // C: mcastu.c mcast_insects
    pub(crate) fn mcast_insects(&mut self, mtmp: ActorId, events: &mut Vec<GameEvent>) {
        // try for insects, and if there are none left, go for (sticks to) snakes
        let snakes = self
            .mkclass('a' /* S_ANT */, ClassPick::default())
            .is_none();
        let class = if snakes {
            'S' /* S_SNAKE */
        } else {
            'a' /* S_ANT */
        };
        let oldseen = self.monster_census(true);
        let ml = self.arena.actors[mtmp].level;
        let quan = if ml < 2 { 1 } else { self.rnd(ml / 2) }.max(3);
        let m = &self.arena.actors[mtmp];
        let target = Coord {
            x: m.mon.mux as usize,
            y: m.mon.muy as usize,
        };
        let Some(mdat) = self.mdat(mtmp).cloned() else {
            return;
        };
        let mut success = false;
        for _ in 0..=quan {
            let Some(bypos) = self.enexto(target, &mdat) else {
                return;
            };
            let Some(pm) = self.mkclass(class, ClassPick::default()) else {
                continue;
            };
            let flags = MmFlags::ANGRY | MmFlags::NOMSG;
            if let Some(mtmp2) = self.makemon(Some(pm), Some(bypos), flags, events) {
                success = true;
                let m2 = &mut self.arena.actors[mtmp2];
                (m2.mon.msleeping, m2.is_peaceful, m2.is_tame) = (false, false, false);
                self.set_malign(mtmp2);
            }
        }
        let newseen = self.monster_census(true);
        self.insects_lines(mtmp, snakes, success, (oldseen, newseen), events);
    }

    /// C mcast_insects (mcastu.c:673-723): what the hero is told.
    fn insects_lines(
        &mut self,
        mtmp: ActorId,
        snakes: bool,
        success: bool,
        (oldseen, newseen): (i32, i32),
        events: &mut Vec<GameEvent>,
    ) {
        let locale = self.locale;
        let rec = &self.arena.actors[mtmp];
        // not canspotmon() which includes unseen things sensed via warning
        let seecaster = self.canseemon(rec) || self.tp_sensemon(rec) || self.detect_monsters();
        // not modelled: a hallucinating hero's bogusmon names (M8)
        if !seecaster {
            if newseen <= oldseen || self.unaware() {
                // unseen caster fails or summons unseen critters
                if let Some(you) = self.you_hear() {
                    say(events, &Messages::insects_heard(you, snakes, None, locale));
                }
            } else {
                // unseen caster summoned seen critter(s)
                let single = newseen == oldseen + 1;
                // not modelled: Soundeffect(se_someone_summoning) (M8)
                if !self.deaf() {
                    let you = self.you_hear().unwrap_or_default();
                    say(
                        events,
                        &Messages::insects_heard(you, snakes, Some(single), locale),
                    );
                } else {
                    say(events, &Messages::insects_appear(snakes, single, locale));
                }
            }
            return;
        }
        let seen = if !success {
            InsectsSeen::Nothing
        } else if snakes {
            InsectsSeen::Sticks
        } else {
            InsectsSeen::Summons(match self.spell_aim(mtmp) {
                SpellAim::AtYou => SpellAim::Undirected,
                aim => aim,
            })
        };
        let who = self.caster_monnam(mtmp);
        say(events, &Messages::insects_seen(seen, &who, snakes, locale));
    }
}

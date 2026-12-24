//! A throne and who sits on it (sit.c `throne_sit_effect`).

use nethacked_data::mondata::{eyecount, is_prince};
use nethacked_data::props::intrinsic::{FROMOUTSIDE, INTRINSIC};
use nethacked_data::{MonsterSpeciesId as M, Prop};
use nethacked_i18n::{Messages, ThroneLine as Line};
use nethacked_types::{Coord, Tile};

use crate::afflict::SICK_ALL;
use crate::end::Killer;
use crate::events::GameEvent;
use crate::makemon::ClassPick;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::question::{PendingQuestion, PositionPurpose, WishGiver};
use crate::trap::parts::Part;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `throne_sit_effect()`: maybe the throne does something to the hero,
    /// and maybe it is gone then. False when a question is open whose answer
    /// goes on with it and takes the move; the menu of an insight only holds it.
    // not modelled: "Throne sit effect", which C asks a wizard (M8)
    // C: sit.c throne_sit_effect
    pub(super) fn throne_sit_effect(&mut self, events: &mut Vec<GameEvent>) -> bool {
        let at = self.hero_coord();
        let special_throne = self.In_V_tower(self.u_uz());
        if self.rnd(6) > 4 {
            let effect = self.rnd(13);
            let over = match special_throne {
                true => return self.special_throne_effect(effect, events),
                false => self.throne_effect(effect, at, events),
            };
            if !over {
                return false;
            }
        } else {
            // not modelled: u.uevent.uhand_of_elbereth, the crowned hero (M7)
            let line = match self.youmonst_data().is_some_and(is_prince) {
                true => Line::Comfortable,
                false => Line::OutOfPlace,
            };
            say(events, line.text(self.locale));
        }
        // the menu of its insight takes the move with the answer
        let asks = matches!(self.pending, Some(PendingQuestion::Identify(_)));
        if !special_throne && !asks {
            self.throne_may_vanish(at, events);
        }
        true
    }

    /// One time in three the throne at `at` vanishes, even when the hero was
    /// teleported away from it. C's `done` of a dead hero does not come back
    /// to it.
    // not modelled: "Analyze throne?", which C asks a wizard (M8)
    // C: part of `throne_sit_effect` (sit.c)
    pub(crate) fn throne_may_vanish(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        if self.ending.game.is_some() || self.rn2(3) != 0 {
            return;
        }
        self.set_levltyp(at, Tile::Room);
        let seen = self.cansee(at);
        say(events, Messages::throne_vanishes(seen, self.locale));
    }

    /// The thirteen effects of an ordinary throne. False when the hero is
    /// asked for a wish or a place.
    // C: sit.c throne_sit_effect
    fn throne_effect(&mut self, effect: u32, at: Coord, events: &mut Vec<GameEvent>) -> bool {
        let loc = self.locale;
        match effect {
            1 => {
                let attr = self.any_attr();
                let loss = self.rn1(4, 3);
                self.adjattrib_into(attr, -loss, 0, events);
                let dmg = self.rnd(10) as i32;
                self.losehp(dmg, Killer::an("cursed throne"), events);
            }
            2 => {
                let attr = self.any_attr();
                self.adjattrib_into(attr, 1, 0, events);
            }
            3 => self.electric_chair(events),
            4 => self.much_better(events),
            5 => self.take_gold(events),
            6 => {
                if self.player_luck + self.rn2(5) as i32 >= 0 {
                    self.makewish(WishGiver::Throne(at), events);
                    return false;
                }
                say(events, Line::LuckChanging.text(loc));
                self.change_luck(1);
            }
            7 => self.audience(at, events),
            8 => {
                // Magical voice not affected by deafness
                say(events, Line::VoiceEchoes.text(loc));
                let female = self.hero_female();
                say(events, Messages::imperious_order(female, loc));
                // not modelled: `do_genocide`(5), REALLY|ONTHRONE (M7)
            }
            9 => self.throne_curse(events),
            10 => self.throne_vision(events),
            11 if self.player_luck < 0 => {
                say(events, Line::Threatened.text(loc));
                self.aggravate(events);
            }
            11 => {
                say(events, Line::Wrenching.text(loc));
                let from = PositionPurpose::TeleportFromThrone(at);
                return !self.scrolltele(None, from, events); // C: tele()
            }
            12 => {
                say(events, Line::Insight.text(loc));
                self.throne_insight(at, events);
            }
            _ => {
                say(events, Line::Pretzel.text(loc));
                let more = self.rn1(7, 16) as u32;
                let confused = self.hero.afflictions.transient.confused;
                self.make_confused(confused + more, false, events);
            }
        }
        true
    }

    /// The throne identifies some of the pack. Its menu keeps the throne at
    /// `at`, which may vanish only after the last answer.
    // C: part of `throne_sit_effect` (sit.c), case 12
    fn throne_insight(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        if self.pack_is_empty() {
            return;
        }
        let limit = self.rn2(5) as usize; // agrees w/seffects()
        self.identify_pack(limit, false, events);
        if let Some(PendingQuestion::Identify(q)) = &mut self.pending {
            q.throne = Some(at);
        }
    }

    /// `rn2(A_MAX)`.
    fn any_attr(&mut self) -> Attr {
        Attr::ALL[self.rn2(Attr::ALL.len() as u32) as usize]
    }

    // C: part of `throne_sit_effect` (sit.c), case 3
    fn electric_chair(&mut self, events: &mut Vec<GameEvent>) {
        let (line, most) = match self.shock_resistance() {
            true => (Line::Shock, 6),
            false => (Line::MassiveShock, 30),
        };
        say(events, line.text(self.locale));
        let dmg = self.rnd(most) as i32;
        if !self.losehp(dmg, Killer::an("electric chair"), events) {
            self.exercise(Attr::Con, false, events);
        }
    }

    // C: part of `throne_sit_effect` (sit.c), case 4
    fn much_better(&mut self, events: &mut Vec<GameEvent>) {
        say(events, Line::MuchBetter.text(self.locale));
        if self.hero.upolyd() {
            if self.hero.mh >= self.hero.mhmax - 5 {
                self.hero.mhmax += 4;
            }
            self.hero.mh = self.hero.mhmax;
            let hp = self.hero.mh.max(0) as u32;
            let hero = &mut self.arena.actors[self.player_id];
            (hero.hp, hero.max_hp) = (hp, hp);
        }
        let (uhp, mut uhpmax) = self.uhp();
        if uhp >= uhpmax - 5 {
            uhpmax += 4;
            self.plight.uhppeak = self.plight.uhppeak.max(uhpmax);
        }
        self.set_uhp(uhpmax, uhpmax);
        self.plight.ucreamed = 0;
        self.make_blinded(0, true, events);
        self.make_sick(0, None, false, SICK_ALL, events);
        self.heal_legs(0, events);
    }

    // C: part of `throne_sit_effect` (sit.c), case 7
    fn audience(&mut self, at: Coord, events: &mut Vec<GameEvent>) {
        let cnt = self.rnd(10);
        // Magical voice not affected by deafness
        say(events, Line::VoiceEchoes.text(self.locale));
        let female = self.hero_female();
        say(events, Messages::audience_summoned(female, self.locale));
        for _ in 0..cnt {
            let mdat = self.courtmon();
            self.makemon(mdat, Some(at), MmFlags::NONE, events);
        }
    }

    // C: part of `throne_sit_effect` (sit.c), case 9
    fn throne_curse(&mut self, events: &mut Vec<GameEvent>) {
        // Magical voice not affected by deafness
        say(events, Line::VoiceEchoes.text(self.locale));
        say(events, Line::Curse.text(self.locale));
        if self.player_luck > 0 {
            let blinded = self.hero.afflictions.transient.blinded;
            let more = self.rn1(100, 250) as u32;
            self.make_blinded(blinded + more, true, events);
            let loss = match self.player_luck > 1 {
                true => self.rnd(2) as i32,
                false => 1,
            };
            self.change_luck(-loss);
        } else {
            self.rndcurse(events);
        }
    }

    // C: part of `throne_sit_effect` (sit.c), case 10
    fn throne_vision(&mut self, events: &mut Vec<GameEvent>) {
        let see_invisible = self.uprop(Prop::SeeInvis).intrinsic & INTRINSIC != 0;
        if self.player_luck < 0 || see_invisible {
            if self.level.flags.nommap {
                say(events, Line::TerribleDrone.text(self.locale));
                let long = self.hero.afflictions.transient.confused + self.rnd(30);
                self.make_confused(long, false, events);
                return;
            }
            say(events, Line::ImageForms.text(self.locale));
            // not modelled: do_mapping (M7)
            return;
        }
        // avoid "vision clears" if hero can't see
        if !self.blind() {
            say(events, Line::VisionClear.text(self.locale));
        } else {
            let eyes = self.youmonst_data().map_or(2, eyecount);
            let part = |p| self.body_part(self.player_id, p);
            let (eye, head) = (part(Part::Eye), part(Part::Head));
            say(events, &Messages::eyes_tingle(eyes, eye, head, self.locale));
        }
        self.set_intrinsic(Prop::SeeInvis, FROMOUTSIDE);
    }

    /// C `courtmon()`: who comes to a court, the stronger the deeper it lies.
    // C: mkroom.c courtmon
    pub(crate) fn courtmon(&mut self) -> Option<Mndx> {
        let deep = 3 * self.hero_level_difficulty();
        let i = self.rn2(60) + self.rn2(deep.max(1) as u32);
        let class = match i {
            101.. => 'D',
            96..=100 => 'H',
            86..=95 => 'T',
            76..=85 => 'C',
            61..=75 => 'o',
            46..=60 => return self.species_index(M::BUGBEAR),
            31..=45 => return self.species_index(M::HOBGOBLIN),
            16..=30 => 'G',
            _ => 'k',
        };
        self.mkclass(class, ClassPick::default())
    }
}

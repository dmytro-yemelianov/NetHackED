//! What a fountain sends out (fountain.c), and how it dries up.

use nethacked_arena::ActorId;
use nethacked_data::mondata::{is_watch, nolimbs};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as M};
use nethacked_i18n::{FountainLine as Line, Messages};
use nethacked_types::{Coord, Tile};

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::mtrap::mintrapflags::NO_TRAP_FLAGS;
use crate::question::WishGiver;
use crate::seduce::sex_of;
use crate::sight::UTrapType;

use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `floating_above(what)`: she cannot reach it. Stuck in the floor, she
    /// is told that instead.
    // C: fountain.c floating_above
    pub(crate) fn floating_above(&mut self, what: &str, events: &mut Vec<GameEvent>) {
        let stuck = matches!(self.plight.utraptype, UTrapType::InFloor | UTrapType::Lava);
        let line = match self.plight.utrap != 0 && stuck {
            true => Messages::trapped_in_the(self.surface(self.hero_coord()), self.locale),
            false => Messages::floating_above(what, self.locale),
        };
        say(events, &line);
    }

    /// Whether the species has been wiped out or is no more to be made
    /// (`mvitals[mndx].mvflags & G_GONE`).
    pub(crate) fn species_gone(&self, species: M) -> bool {
        self.species_index(species).is_none_or(|m| self.is_gone(m))
    }

    /// `makemon(&mons[species], u.ux, u.uy, MM_NOMSG)`.
    pub(super) fn makes_from_water(
        &mut self,
        species: M,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let mndx = self.species_index(species)?;
        let at = self.hero_coord();
        self.makemon(Some(mndx), Some(at), MmFlags::NOMSG, events)
    }

    /// `if (t_at(mtmp->mx, mtmp->my)) (void) mintrap(mtmp, NO_TRAP_FLAGS)`.
    fn lands_on_trap(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.trap_at(self.arena.actors[mon].coord).is_some() {
            self.mintrap(mon, NO_TRAP_FLAGS, events);
        }
    }

    /// C `dowatersnakes()`: two to six water moccasins.
    // C: fountain.c dowatersnakes
    pub(super) fn dowatersnakes(&mut self, events: &mut Vec<GameEvent>) {
        let num = self.rn1(5, 2);
        if self.species_gone(M::WATER_MOCCASIN) {
            say(events, Line::Bubbles.text(self.locale));
            return;
        }
        if !self.blind() {
            // not modelled: rndmonnam of a hallucinating hero, for "snakes" (M8)
            say(events, Line::Snakes.text(self.locale));
        } else if let Some(you_hear) = self.you_hear() {
            say(events, &Messages::something_hissing(you_hear, self.locale));
        }
        for _ in 0..num {
            if let Some(mon) = self.makes_from_water(M::WATER_MOCCASIN, events) {
                self.lands_on_trap(mon, events);
            }
        }
    }

    /// C `dowaterdemon()`: a water demon, who may grant a wish.
    // C: fountain.c dowaterdemon
    pub(super) fn dowaterdemon(&mut self, events: &mut Vec<GameEvent>) {
        if self.species_gone(M::WATER_DEMON) {
            say(events, Line::Bubbles.text(self.locale));
            return;
        }
        let Some(mon) = self.makes_from_water(M::WATER_DEMON, events) else {
            return;
        };
        if self.blind() {
            say(events, Line::Evil.text(self.locale));
        } else {
            let view = self.monster_view(mon);
            say(events, &Messages::you_unleash(&view, self.locale));
        }
        // Give those on low levels a (slightly) better chance of survival
        if self.rnd(100) as i32 > 80 + self.hero_level_difficulty() {
            let who = sex_of(self.mon_gender(mon));
            say(events, &Messages::grateful_for_release(who, self.locale));
            // give a wish and discard the monster
            let here = self.hero_coord();
            self.mongrantswish(mon, WishGiver::Fountain(here), events);
        } else {
            self.lands_on_trap(mon, events);
        }
    }

    /// C `dowaternymph()`: a water nymph, awake.
    // C: fountain.c dowaternymph
    pub(super) fn dowaternymph(&mut self, events: &mut Vec<GameEvent>) {
        let nymph = match self.species_gone(M::WATER_NYMPH) {
            true => None,
            false => self.makes_from_water(M::WATER_NYMPH, events),
        };
        if self.blind() {
            if let Some(you_hear) = self.you_hear() {
                let line = Messages::nymph_heard(you_hear, nymph.is_some(), self.locale);
                say(events, &line);
            }
        } else if let Some(mon) = nymph {
            let view = self.monster_view(mon);
            say(events, &Messages::you_attract(&view, self.locale));
        } else {
            say(events, Line::BubblePops.text(self.locale));
        }
        if let Some(mon) = nymph {
            self.arena.actors[mon].mon.msleeping = false;
            self.lands_on_trap(mon, events);
        }
    }

    /// C `dofindgem()`: a gem in the sparkling waters.
    // C: fountain.c dofindgem
    pub(super) fn dofindgem(&mut self, events: &mut Vec<GameEvent>) {
        let line = match self.blind() {
            false => Line::SpotGem,
            true => Line::FeelGem,
        };
        say(events, line.text(self.locale));
        // C: LUCKSTONE - 1
        let gem = self.rnd_class(K::DILITHIUM_CRYSTAL, LAST_GEM);
        let here = self.hero_coord();
        self.mksobj_at(gem, here, false, false);
        self.set_fountain_looted(true);
        self.exercise(Attr::Wis, true, events); // a discovery!
    }

    /// C `SET_FOUNTAIN_LOOTED(u.ux, u.uy)` and `CLEAR_FOUNTAIN_LOOTED`.
    // C: rm.h SET_FOUNTAIN_LOOTED, CLEAR_FOUNTAIN_LOOTED
    pub(super) fn set_fountain_looted(&mut self, to: bool) {
        let here = self.hero_coord();
        if let Tile::Fountain { looted, .. } = self.level.get_tile_mut(here) {
            *looted = to;
        }
    }

    /// C `FOUNTAIN_IS_LOOTED(u.ux, u.uy)`.
    // C: rm.h FOUNTAIN_IS_LOOTED
    pub(super) fn fountain_is_looted(&self) -> bool {
        let tile = self.level.get_tile(self.hero_coord());
        matches!(tile, Tile::Fountain { looted: true, .. })
    }

    /// C `watchman_warn_fountain(mtmp)`: whether `mtmp`, a peaceful watchman
    /// who has the hero in his line of sight, warns her.
    // C: fountain.c watchman_warn_fountain
    fn watchman_warn_fountain(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let m = &self.arena.actors[mon];
        let watch = self.mdat(mon).is_some_and(is_watch);
        if !(watch && m.is_peaceful && self.couldsee(m.coord)) {
            return false;
        }
        let view = self.monster_view(mon);
        if self.deaf() {
            let nolimbs = self.mdat(mon).is_some_and(nolimbs);
            let his = sex_of(self.mon_gender(mon));
            let gesture = Messages::angry_gesture(nolimbs, his, self.locale);
            say(events, &Messages::earnestly(&view, &gesture, self.locale));
        } else {
            say(events, &Messages::watchman_yells(&view, self.locale));
            let shout = Messages::stop_using_that_fountain(self.locale);
            say(events, &format!("\"{shout}\""));
        }
        true
    }

    /// C `dryup(x, y, isyou)`: a fountain dries up one time in three, and
    /// always once the watch has warned the hero. In a town her first time
    /// only brings the warning.
    // C: fountain.c dryup
    pub(crate) fn dryup(&mut self, at: Coord, isyou: bool, events: &mut Vec<GameEvent>) {
        let Tile::Fountain { warned, .. } = *self.level.get_tile(at) else {
            return;
        };
        if self.rn2(3) != 0 && !warned {
            return;
        }
        let hers_in_town = isyou && self.in_town(at);
        if hers_in_town && !warned {
            if let Tile::Fountain { warned, .. } = self.level.get_tile_mut(at) {
                *warned = true;
            }
            // Warn about future fountain use.
            let mut guard = |w: &mut Self, m: &ActorId| {
                !w.deadmonster(*m) && w.watchman_warn_fountain(*m, events)
            };
            let warner = self.fmon().into_iter().find(|m| guard(self, m));
            // You can see or hear this effect
            if warner.is_none() {
                say(events, Line::Trickle.text(self.locale));
            }
            return;
        }
        // not modelled: "Dry up fountain?", which C asks a wizard (M8)
        if self.cansee(at) {
            let cloud = self.shown_region(at).is_some() && self.cloud_at(at) == Some(false);
            if !cloud {
                say(events, Line::DriesUp.text(self.locale));
            }
        }
        // replace the fountain with ordinary floor
        self.set_levltyp(at, Tile::Room);
        if hers_in_town {
            self.angry_guards(false, events);
        }
    }
}

/// C's `LUCKSTONE - 1`: the last of the gems, of glass too.
const LAST_GEM: K = K::WORTHLESS_VIOLET_GLASS;

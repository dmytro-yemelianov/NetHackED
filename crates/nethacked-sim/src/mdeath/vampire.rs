//! Vampires that shift shape and rise (D2; C mon.c `vamprises`,
//! `pickvampshape`, `validvamp`, `valid_vampshiftform`), or revert rather
//! than turn to stone (`vamp_stone`).

use nethacked_arena::ActorId;
use nethacked_data::{mondata, MonsterSpeciesId as Pm};
use nethacked_i18n::{DoorSmash, Lapidify, Messages};
use nethacked_types::MResist;
use nethacked_types::{Coord, DoorState, Tile};

use crate::events::GameEvent;
use crate::mdeath::{Dying, NC_SHOW_MSG, NO_NC_FLAGS};
use crate::mkobj::species::Mndx;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `vamprises(mon)`: a vampire killed as a bat, a wolf or fog rises in
    /// its own shape with at least ten points. True when it did.
    // C: mon.c vamprises
    pub fn vamprises(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        self.vamp_rises(mon, self.dying(false), events).0
    }

    /// [`Self::vamprises`] with C's `gd.disintegested` and
    /// `svc.context.mon_moving`; also whether the hero was told (C
    /// `gv.vamp_rise_msg`).
    // C: mon.c vamprises
    pub(crate) fn vamp_rises(
        &mut self,
        mon: ActorId,
        how: Dying,
        events: &mut Vec<GameEvent>,
    ) -> (bool, bool) {
        let cham = self.arena.actors[mon].mon.cham.clone();
        let rules = std::sync::Arc::clone(&self.ruleset);
        let own = cham.as_ref().and_then(|c| rules.monster_for_species(c));
        let Some(mndx) = own.and_then(|d| rules.monsters.iter().position(|e| std::ptr::eq(d, e)))
        else {
            return (false, false);
        };
        if Some(mndx) == self.monsndx(mon) || self.is_genod(mndx) {
            return (false, false);
        }
        let data = self.mon_data(mon).expect("a species");
        let odd = mondata::noncorporeal(data) || mondata::amorphous(data);
        // alternate message phrasing for some monster types
        let spec = (
            mondata::nonliving(data) || odd,
            how.disintegested || odd,
            self.unaware(),
        );
        // C's x_monnam of the old form draws even when nobody sees it
        let old = self.augmented_view(mon);
        let at = self.arena.actors[mon].coord;
        let m = &mut self.arena.actors[mon];
        (m.mon.mcanmove, m.mon.mfrozen) = (true, 0);
        super::save::set_mon_min_mhpmax(m, 10);
        (m.hp, m.is_dead) = (m.max_hp, false);
        if self.plight.ustuck == Some(mon) {
            self.lets_go_of_vampire(mon, events);
            if self.ending.game.is_some() {
                return (true, false); // C is not back from her death
            }
        }
        if !self.newcham(mon, Some(mndx), 0, how.mon_moving, events) {
            return (self.arena.actors[mon].hp > 0, false);
        }
        let now = self.monsndx(mon);
        self.arena.actors[mon].mon.cham = (now != Some(mndx)).then_some(cham).flatten();
        let mut told = false;
        if self.canspotmon(&self.arena.actors[mon]) {
            let new = self.monster_view(mon);
            say(
                events,
                &Messages::vampire_rises(&old, &new, spec, self.locale),
            );
            told = true;
        }
        // revived vampire is in normal shape, so can't be amorphous; if on a
        // closed door spot, destroy the door and if trapped, blow it up
        if crate::throw::closed_door(self.level.get_tile(at)) {
            self.vampire_smashes_door(mon, at, events);
        }
        (true, told)
    }

    /// `vamprises`: the vampire that had swallowed the hero spits her out, and
    /// a sticky hero lets go of it.
    // C: part of mon.c vamprises
    fn lets_go_of_vampire(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) {
        if self.plight.uswallow {
            self.expels(mon, self.monsndx(mon), false, events);
        } else {
            self.uunstick(events);
        }
    }

    /// C `vamp_stone(mtmp)`: a shapeshifted vampire about to turn to stone
    /// takes its own shape instead, and a shapeshifter that resists stoning
    /// (a sandestin) its innate one. True when it petrifies.
    // C: mon.c vamp_stone
    pub fn vamp_stone(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let cham = self.cham_index(mon);
        if self.is_vampshifter(mon) {
            // this only happens if shapeshifted
            return match cham.filter(|&m| Some(m) != self.monsndx(mon) && !self.is_genod(m)) {
                Some(mndx) => self.vamp_unstone(mon, mndx, events),
                None => true,
            };
        }
        let Some(mndx) =
            cham.filter(|&m| self.ruleset.monsters[m].resists.intersects(MResist::STONE))
        else {
            return true;
        };
        // sandestins are stoning-immune so if hit by stoning damage they
        // revert to innate shape rather than become a statue
        let m = &mut self.arena.actors[mon];
        (m.mon.mcanmove, m.mon.mfrozen) = (true, 0);
        super::save::set_mon_min_mhpmax(m, 10);
        m.hp = m.max_hp;
        self.newcham(mon, Some(mndx), NC_SHOW_MSG, self.attack.mon_moving, events);
        false
    }

    /// The index of a shapeshifter's own species (C `mtmp->cham`).
    fn cham_index(&self, mon: ActorId) -> Option<Mndx> {
        let cham = self.arena.actors[mon].mon.cham.as_ref()?;
        let own = self.ruleset.monster_for_species(cham)?;
        self.ruleset
            .monsters
            .iter()
            .position(|e| std::ptr::eq(own, e))
    }

    /// C `vamp_stone` of a shifted vampire: it writhes and rises as itself.
    // C: mon.c vamp_stone
    fn vamp_unstone(&mut self, mon: ActorId, mndx: Mndx, events: &mut Vec<GameEvent>) -> bool {
        let at = self.arena.actors[mon].coord;
        let data = self.mon_data(mon).expect("a species");
        let how = match (mondata::amorphous(data), mondata::is_flyer(data)) {
            (true, _) => Lapidify::Coalesces,
            (false, true) => Lapidify::Drops,
            (false, false) => Lapidify::Writhes,
        };
        let amorphous = how == Lapidify::Coalesces;
        // construct a format string before transformation
        let line =
            Messages::lapidifying(&self.monster_view(mon), how, self.surface(at), self.locale);
        let m = &mut self.arena.actors[mon];
        (m.mon.mcanmove, m.mon.mfrozen) = (true, 0);
        super::save::set_mon_min_mhpmax(m, 10);
        m.hp = m.max_hp;
        // this can happen if previously a fog cloud
        if self.engulfing_u(mon) {
            self.expels(mon, self.monsndx(mon), false, events);
            if self.ending.game.is_some() {
                return false; // C is not back from her death
            }
        }
        if amorphous && crate::throw::closed_door(self.level.get_tile(at)) {
            let own = self.ruleset.monsters[mndx].clone();
            if let Some(to) = self.enexto(at, &own) {
                self.rloc_to(mon, to, events);
            }
        }
        if self.canspotmon(&self.arena.actors[mon]) {
            say(events, &line);
        }
        self.newcham(mon, Some(mndx), NO_NC_FLAGS, self.attack.mon_moving, events);
        let now = self.monsndx(mon);
        if now == Some(mndx) {
            self.arena.actors[mon].mon.cham = None;
        }
        if self.canspotmon(&self.arena.actors[mon]) {
            let at = self.arena.actors[mon].coord;
            let view = self.monster_view(mon);
            let text = Messages::rises_with_renewed_agility(&view, self.surface(at), self.locale);
            say(events, &text);
        }
        false // didn't petrify
    }

    /// C `vamprises`: the door under a risen vampire is smashed, and if it
    /// was trapped it explodes.
    // C: part of vamprises (mon.c)
    fn vampire_smashes_door(&mut self, mon: ActorId, at: Coord, events: &mut Vec<GameEvent>) {
        let trapped = matches!(self.level.get_tile(at), Tile::Door { trapped: true, .. });
        let seeit = self.cansee(at);
        let how = if !seeit {
            self.you_hear().map(|you| (you, DoorSmash::Heard))
        } else if !self.canspotmon(&self.arena.actors[mon]) {
            Some((self.you_see(), DoorSmash::Seen))
        } else {
            (!self.unaware()).then_some(("", DoorSmash::Told))
        };
        if let Some((you, how)) = how {
            let line = Messages::door_smashed(you, how, trapped, self.locale);
            say(events, &line);
        }
        let door = Tile::Door {
            state: DoorState::NoDoor,
            trapped: false,
        };
        self.level.set_tile(at, door);
        self.recalc_block_point(at);
        if trapped {
            // suppress mb_trapped() messages (that makes the 'seeit' arg moot)
            let trap_killed = self.mb_trapped_as(mon, seeit, false, events);
            if trap_killed && self.canspotmon(&self.arena.actors[mon]) && !self.unaware() {
                let view = self.monster_view(mon);
                say(events, &Messages::mon_is_destroyed(&view, self.locale));
            }
        }
    }

    /// C `pickvampshape(mon)`: the shape a vampire shifts to: a fog cloud or
    /// a vampire bat, a wolf for a lord, its own shape at times.
    // C: mon.c pickvampshape
    pub(crate) fn pickvampshape(&mut self, mon: ActorId) -> Option<Mndx> {
        let cham = self.arena.actors[mon].mon.cham.clone();
        let rules = std::sync::Arc::clone(&self.ruleset);
        let own = cham.as_ref().and_then(|c| rules.monster_for_species(c));
        let own_id = own.and_then(|d| d.id);
        let own = own.and_then(|d| rules.monsters.iter().position(|e| std::ptr::eq(d, e)));
        let uppercase_only = self.is_rogue_level();
        let at = self.arena.actors[mon].coord;
        let mut pick = own;
        let mut wolfchance = 10;
        let vlad = own_id == Some(Pm::VLAD_THE_IMPALER);
        if !(vlad && self.mon_has_special(mon)) {
            if vlad {
                wolfchance = 3;
            }
            let wolf = matches!(own_id, Some(Pm::VLAD_THE_IMPALER | Pm::VAMPIRE_LEADER))
                && self.rn2(wolfchance) == 0
                && !uppercase_only
                && !self.is_pool_or_lava(at);
            if wolf {
                pick = self.species_index(Pm::WOLF);
            } else if matches!(
                own_id,
                Some(Pm::VLAD_THE_IMPALER | Pm::VAMPIRE_LEADER | Pm::VAMPIRE)
            ) {
                let fog = self.rn2(4) == 0 && !uppercase_only;
                pick = self.species_index(if fog { Pm::FOG_CLOUD } else { Pm::VAMPIRE_BAT });
            }
        }
        // return to base form if chosen poly target has been genocided or
        // randomly if already in an alternate form
        let shifted = self.monsndx(mon) != own;
        if pick.is_some_and(|m| self.is_genod(m)) || (shifted && self.rn2(4) == 0) {
            return own;
        }
        pick
    }

    /// C `is_pool_or_lava(x, y)`.
    // C: dbridge.c is_pool_or_lava
    pub(crate) fn is_pool_or_lava(&self, at: Coord) -> bool {
        self.is_pool(at) || self.level.get_tile(at).is_lava()
    }

    /// C `valid_vampshiftform(base, form)`: `form` is a shape a vampire of
    /// species `base` may take (the hero's polymorph asks it).
    // C: mon.c valid_vampshiftform
    pub fn valid_vampshiftform(&self, base: Mndx, form: Mndx) -> bool {
        let (base, form) = (&self.ruleset.monsters[base], self.ruleset.monsters[form].id);
        mondata::is_vampire(base)
            && match form {
                Some(Pm::VAMPIRE_BAT | Pm::FOG_CLOUD) => true,
                Some(Pm::WOLF) => base.id != Some(Pm::VAMPIRE),
                _ => false,
            }
    }

    /// C `validvamp(mon, &mndx, monclass)`: whether the form a wizard asked
    /// for suits the vampire `mon`; it may be changed into one that does.
    // C: mon.c validvamp
    pub fn validvamp(&mut self, mon: ActorId, mndx: &mut Option<Mndx>, monclass: char) -> bool {
        if !self.is_vampshifter(mon) {
            return self.validspecmon(mon, *mndx);
        }
        let rules = std::sync::Arc::clone(&self.ruleset);
        let cham = self.arena.actors[mon].mon.cham.clone();
        let own = cham.as_ref().and_then(|c| rules.monster_for_species(c));
        let (own_id, own) = (
            own.and_then(|d| d.id),
            own.and_then(|d| rules.monsters.iter().position(|e| std::ptr::eq(d, e))),
        );
        if own_id == Some(Pm::VLAD_THE_IMPALER) && self.mon_has_special(mon) {
            *mndx = own; // Vlad with Candelabrum
            return true;
        }
        if mndx.is_some_and(|m| mondata::is_shapeshifter(&rules.monsters[m])) {
            *mndx = own;
            return true;
        }
        match mndx.and_then(|m| rules.monsters[m].id) {
            Some(Pm::WOLF) => return own_id != Some(Pm::VAMPIRE),
            Some(Pm::FOG_CLOUD | Pm::VAMPIRE_BAT) => return true,
            _ => {}
        }
        // specific type was no good; try by class
        *mndx = match monclass {
            'V' => own,
            'B' => self.species_index(Pm::VAMPIRE_BAT),
            'v' => self.species_index(Pm::FOG_CLOUD),
            'd' if own_id != Some(Pm::VAMPIRE) => self.species_index(Pm::WOLF),
            _ => None,
        };
        mndx.is_some()
    }
}

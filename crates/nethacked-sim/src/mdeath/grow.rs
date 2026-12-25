//! A monster grows up (D2; C makemon.c `grow_up`).

use nethacked_arena::{ActorId, ActorSex};
use nethacked_data::generation::is_home_elemental;
use nethacked_data::monsters::{pmname, MonGender};
use nethacked_data::{mondata, MonsterSpeciesId as Pm};
use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::mkobj::species::{little_to_big, Mndx};
use crate::world::{say, SimulationWorld};

/// What `grow_up` is to raise, and by how much.
struct Gain {
    max_increase: u32,
    cur_increase: u32,
    hp_threshold: i64,
    lev_limit: i64,
}

impl SimulationWorld {
    /// C `grow_up(mtmp, victim)`: `mon` gains hit points from killing
    /// `victim`, or from a potion or a wraith (`None`); a level at a time, it
    /// may grow into a bigger species. The species it has after, or `None`
    /// when it died of it (the bigger species is genocided).
    // C: makemon.c grow_up
    pub fn grow_up(
        &mut self,
        mon: ActorId,
        victim: Option<ActorId>,
        events: &mut Vec<GameEvent>,
    ) -> Option<Mndx> {
        // monster died after killing enemy but before calling this function
        if self.arena.actors[mon].hp == 0 {
            return None;
        }
        let oldtype = self.monsndx(mon)?;
        let rules = std::sync::Arc::clone(&self.ruleset);
        let ptr = &rules.monsters[oldtype];
        let newtype = match (ptr.id, victim) {
            (Some(Pm::KILLER_BEE), None) => self.species_index(Pm::QUEEN_BEE),
            _ => ptr
                .id
                .map(little_to_big)
                .and_then(|id| self.species_index(id)),
        };
        let newtype = newtype.unwrap_or(oldtype);
        let mut gain = match victim {
            Some(v) => self.gain_of_a_kill(mon, v, oldtype, newtype),
            // a gain level potion or wraith corpse; always go up a level
            None => self.gain_of_a_potion(),
        };
        let m = &mut self.arena.actors[mon];
        m.max_hp += gain.max_increase;
        m.hp += gain.cur_increase;
        if i64::from(m.max_hp) <= gain.hp_threshold {
            return Some(oldtype); // doesn't gain a level
        }
        gain.lev_limit = match gain.lev_limit {
            _ if mondata::is_mplayer(ptr) => 30, // same as player
            l if l < 5 => 5,                     // arbitrary
            l if l > 49 => 49 + i64::from(ptr.level > 49),
            l => l,
        };
        m.level += 1;
        let mut now = oldtype;
        if m.level >= rules.monsters[newtype].level && newtype != oldtype {
            now = self.grow_into(mon, oldtype, newtype, events)?;
            gain.lev_limit = i64::from(self.arena.actors[mon].level); // never undo increment
        }
        grow_sanity(&mut self.arena.actors[mon], &gain);
        Some(now)
    }

    /// C `grow_up`'s points from a potion or a wraith: `rnd(8)` to both.
    // C: part of grow_up (makemon.c)
    fn gain_of_a_potion(&mut self) -> Gain {
        let n = self.rnd(8);
        Gain {
            max_increase: n,
            cur_increase: n,
            hp_threshold: 0, // smaller than `mhpmax + max_increase'
            lev_limit: 50,   // recalc below
        }
    }

    /// C `grow_up`'s points from a kill: `rnd(level of the victim + 1)` to the
    /// maximum, cut at the threshold of the level, then `rn2` of that.
    // C: part of grow_up (makemon.c)
    fn gain_of_a_kill(
        &mut self,
        mon: ActorId,
        victim: ActorId,
        oldtype: Mndx,
        newtype: Mndx,
    ) -> Gain {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let ptr = &rules.monsters[oldtype];
        let m = &self.arena.actors[mon];
        let (m_lev, mhpmax) = (i64::from(m.level), i64::from(m.max_hp));
        let hp_threshold = match m_lev {
            0 => 4,
            _ if mondata::is_golem(ptr) => ((mhpmax / 10) + 1) * 10 - 1, // strange creatures
            l if is_home_elemental(ptr, self.monster_spawn_context().endgame_plane) => l * 8 * 3,
            l => l * 8,
        };
        let mut lev_limit = 3 * i64::from(ptr.level) / 2; // same as adj_lev()
        let big = i64::from(rules.monsters[newtype].level);
        if oldtype != newtype && big > lev_limit {
            lev_limit = big;
        }
        let victim_lev = self.arena.actors[victim].level;
        let mut max_increase = i64::from(self.rnd(victim_lev + 1));
        if mhpmax + max_increase > hp_threshold + 1 {
            max_increase = ((hp_threshold + 1) - mhpmax).max(0);
        }
        let cur_increase = match max_increase {
            n if n > 1 => self.rn2(n as u32),
            _ => 0,
        };
        let max_increase = max_increase as u32;
        Gain {
            max_increase,
            cur_increase,
            hp_threshold,
            lev_limit,
        }
    }

    /// C `grow_up`'s new species: "grows up into", "becomes" or "changes
    /// into", and the sex the new form may force; a genocided one dies.
    // C: part of grow_up (makemon.c)
    fn grow_into(
        &mut self,
        mon: ActorId,
        oldtype: Mndx,
        newtype: Mndx,
        events: &mut Vec<GameEvent>,
    ) -> Option<Mndx> {
        let rules = std::sync::Arc::clone(&self.ruleset);
        let ptr = &rules.monsters[newtype];
        let female = self.arena.actors[mon].sex == Some(ActorSex::Female);
        // new form might force gender change
        let forced = match (mondata::is_male(ptr), mondata::is_female(ptr)) {
            (true, _) => Some(ActorSex::Male),
            (_, true) => Some(ActorSex::Female),
            _ => None,
        };
        let fem = forced.map_or(female, |s| s == ActorSex::Female);
        if self.canspotmon(&self.arena.actors[mon]) {
            self.say_growth(mon, ptr, (female, fem), events);
        }
        if self.is_genod(newtype) {
            // allow G_EXTINCT
            self.set_mon_data(mon, newtype); // keep mvitals accurate
            self.mondied(mon, events);
            return None;
        }
        self.set_mon_data(mon, newtype);
        let old = self.ruleset.monsters[oldtype].actor_species();
        let m = &mut self.arena.actors[mon];
        if m.mon.cham.as_ref() == Some(&old) && mondata::is_shapeshifter(ptr) {
            m.mon.cham = Some(ptr.actor_species()); // vampire growing into vampire lord
        }
        if forced.is_some() {
            m.sex = forced; // gender might be changing
        }
        Some(newtype)
    }

    /// The line of `grow_into`: it grows up into the new species, or dies of
    /// it when the species is genocided. `sex` is its `female` before and
    /// after.
    // C: part of grow_up (makemon.c)
    fn say_growth(
        &mut self,
        mon: ActorId,
        ptr: &nethacked_data::MonsterDef,
        (female, fem): (bool, bool),
        events: &mut Vec<GameEvent>,
    ) {
        let name = |fem: bool| {
            let g = if fem {
                MonGender::Female
            } else {
                MonGender::Male
            };
            ptr.id
                .map_or(ptr.name.clone(), |id| pmname(id, g).to_owned())
        };
        let view = self.monster_view(mon);
        let newtype = ptr.id.and_then(|id| self.species_index(id));
        let line = if newtype.is_some_and(|m| self.is_genod(m)) {
            let he = super::burst::sex(self.mon_gender(mon)); // C mhe(mtmp)
            let expires = mondata::nonliving(ptr);
            Messages::grows_up_and_dies(&view, &name(female), he, expires, self.locale)
        } else {
            let how = match (female, fem) {
                (true, false) => nethacked_i18n::Growth::ChangesIntoMale,
                (false, true) => nethacked_i18n::Growth::ChangesIntoFemale,
                _ if mondata::humanoid(ptr) => nethacked_i18n::Growth::Becomes,
                _ => nethacked_i18n::Growth::GrowsUpInto,
            };
            Messages::grows_up(&view, how, &name(fem), self.locale)
        };
        say(events, &line);
    }
}

/// C `grow_up`'s sanity checks: a level over the limit is taken back, with
/// the point that came with it, and the maximum stays under 400.
// C: part of grow_up (makemon.c)
fn grow_sanity(m: &mut nethacked_arena::ActorRecord, gain: &Gain) {
    if i64::from(m.level) > gain.lev_limit {
        m.level -= 1; // undo increment
                      // HP might have been allowed to grow when it shouldn't
        if i64::from(m.max_hp) == gain.hp_threshold + 1 {
            m.max_hp -= 1;
        }
    }
    m.max_hp = m.max_hp.min(50 * 8); // absolute limit
    m.hp = m.hp.min(m.max_hp);
}

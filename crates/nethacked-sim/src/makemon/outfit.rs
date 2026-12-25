//! What `m_initweap` and `m_initinv` share: the monster, its species and the
//! ways it comes by a thing.

use nethacked_types::ONAME_RANDOM;
use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::mondata;
use nethacked_data::ruleset::Ruleset;
use nethacked_data::{ItemKindId as K, MonsterDef, MonsterSound, MonsterSpeciesId as M};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// A new monster and the world it is given things in.
pub(super) struct Outfit<'a> {
    pub w: &'a mut SimulationWorld,
    pub mon: ActorId,
    /// C `mtmp->data`.
    pub def: &'a MonsterDef,
    pub events: &'a mut Vec<GameEvent>,
}

impl SimulationWorld {
    /// Gives `mon` what `give` says.
    pub(super) fn outfit(
        &mut self,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
        give: impl FnOnce(&mut Outfit<'_>),
    ) {
        let rules: Arc<Ruleset> = Arc::clone(&self.ruleset);
        if let Some(def) = rules.monster_for_actor(&self.arena.actors[mon]) {
            give(&mut Outfit {
                w: self,
                mon,
                def,
                events,
            });
        }
    }
}

impl Outfit<'_> {
    pub fn is(&self, species: M) -> bool {
        self.def.id == Some(species)
    }

    pub fn rn2(&mut self, n: u32) -> u32 {
        self.w.rn2(n)
    }

    /// C `rn2(n) ? a : b`.
    pub fn one_of(&mut self, n: u32, a: K, b: K) -> K {
        if self.rn2(n) != 0 {
            a
        } else {
            b
        }
    }

    /// C `(void) mongets(mtmp, otyp)`.
    pub fn get(&mut self, otyp: K) {
        self.w.mongets(self.mon, otyp, self.events);
    }

    /// C `(void) mongets(mtmp, rn2(n) ? a : b)`.
    pub fn get_one(&mut self, n: u32, a: K, b: K) {
        let otyp = self.one_of(n, a, b);
        self.get(otyp);
    }

    /// C `if (rn2(n)) (void) mongets(mtmp, otyp)`.
    pub fn get_mostly(&mut self, n: u32, otyp: K) {
        if self.rn2(n) != 0 {
            self.get(otyp);
        }
    }

    /// C `if (!rn2(n)) (void) mongets(mtmp, otyp)`.
    pub fn get_sometimes(&mut self, n: u32, otyp: K) {
        if self.rn2(n) == 0 {
            self.get(otyp);
        }
    }

    /// C `gi.in_mklev && Is_earthlevel(&u.uz)`: who is made with the level always has the tool
    /// to dig a way out.
    // C: makemon.c m_initweap, m_initinv
    pub fn made_with_the_plane_of_earth(&self) -> bool {
        self.w.in_mklev && self.w.is_earthlevel()
    }

    /// C `(void) mpickobj(mtmp, otmp)`.
    pub fn take(&mut self, otmp: ItemId) -> bool {
        self.w.mpickobj(self.mon, otmp, self.events)
    }

    /// C `m_initthrow(mtmp, otyp, oquan)`: a stack of 3 to `oquan + 2` to
    /// throw or shoot, one object past `mongets`; orcish arrows are poisoned.
    // C: makemon.c m_initthrow
    pub fn throws(&mut self, otyp: K, oquan: u32) {
        let otmp = self.w.mksobj(otyp, true, false);
        let quan = self.w.rn1(oquan, 3) as u32;
        let item = &mut self.w.arena.items[otmp];
        item.quantity = quan;
        if otyp == K::ORCISH_ARROW {
            item.poisoned = true;
        }
        self.w.set_own_weight(otmp);
        self.take(otmp);
    }

    /// C `(int) mtmp->m_lev > rn2(n)`.
    pub fn beats(&mut self, n: u32) -> bool {
        let level = self.w.arena.actors[self.mon].level;
        level > self.rn2(n)
    }

    /// C `quest_mon_represents_role(ptr, role)`: the leader or the nemesis
    /// of a hero of that role.
    // C: makemon.c quest_mon_represents_role
    pub fn represents_role(&self, role: nethacked_data::RoleId) -> bool {
        let quest = matches!(
            self.def.msound,
            MonsterSound::Leader | MonsterSound::Nemesis
        );
        self.def.glyph == '@' && self.w.role_is(role) && quest
    }

    /// Whether it has the things of a priest.
    pub fn is_priest(&self) -> bool {
        self.def.msound == MonsterSound::Priest
            || self.represents_role(nethacked_data::RoleId::Priest)
    }

    /// C `mkmonmoney(mtmp, amount)`.
    pub fn purse(&mut self, amount: u32) {
        self.w.mkmonmoney(self.mon, amount, self.events);
    }

    /// C `oname(otmp, nam, ONAME_RANDOM)` with the name of the artifact `art`:
    /// the weapon becomes it, unless there is one already.
    // C: do_name.c oname, artifact.c artifact_exists
    pub fn promote(&mut self, weapon: ItemId, art: K) {
        let rules = Arc::clone(&self.w.ruleset);
        self.w.register_existing_artifacts();
        let history = &mut self.w.arena.artiexist;
        let found = rules.artifacts.iter().find(|a| a.item == art);
        if let Some(a) = found.filter(|a| !history.contains(&a.id)) {
            rules.christen_artifact(&mut self.w.arena.items[weapon], a, history);
            history.origin(&a.id, ONAME_RANDOM);
        }
    }
}

/// Whether the species never carries a thing to use: C's first test of
/// `rnd_offensive_item`, `rnd_defensive_item` and `rnd_misc_item`.
// C: muse.c rnd_offensive_item
pub(super) fn uses_no_items(pm: &MonsterDef) -> bool {
    use nethacked_types::AttackType::Explode;
    mondata::is_animal(pm)
        || pm.attacks.iter().any(|a| a.at == Explode)
        || mondata::mindless(pm)
        || matches!(pm.glyph, ' ' | 'K')
}

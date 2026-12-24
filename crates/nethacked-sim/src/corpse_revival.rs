//! The troll that gets up again (C do.c `revive_mon`, zap.c `revive` and
//! `montraits`), when its corpse's timer runs out.
//!
//! Not modelled: the timer of a Rider, eels and the corpses of ice; the ghost
//! that returns to its body (M7), and C's `wary_dog` for a pet that comes
//! back (P1).

use std::sync::Arc;

use nethacked_arena::{ActorId, ItemId, ItemLocation, ItemRecord, MonState};
use nethacked_data::corpses::CorpseDefinition;
use nethacked_data::mondata;
use nethacked_data::monsters::{
    CorpseThawPolicy, CorpseTimeoutPolicy, DamageType, MonsterSpeciesId,
};
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::ItemKindId;
use nethacked_types::{Coord, Tile, COLNO, CORPSTAT_FEMALE, CORPSTAT_GENDER, CORPSTAT_MALE, ROWNO};

use nethacked_i18n::Messages;

use crate::events::GameEvent;
use crate::mkobj::species::Mndx;
use crate::mon_types::MmFlags;
use crate::monmove::aggress::zombie_form;
use crate::world::say;
use crate::{ObjectTimerKind, ObjectTimerTarget, SimulationWorld};

mod lines;

/// What every creature that returns from the dead is made with.
const REVIVED: MmFlags =
    MmFlags(MmFlags::NO_MINVENT.0 | MmFlags::NOWAIT.0 | MmFlags::NOMSG.0 | MmFlags::NOCOUNTBIRTH.0);

/// Whether the corpse is one of a troll that gets up by itself.
fn is_ordinary_troll(def: &MonsterDef) -> bool {
    def.glyph == 'T'
        && def.corpse_timeout_policy == CorpseTimeoutPolicy::Ordinary
        && def.corpse_thaw_policy == CorpseThawPolicy::Ordinary
}

impl SimulationWorld {
    /// C `revive_mon(body)`: the timer of the corpse `id` ran out. The troll
    /// revives, or else its corpse rots away.
    // C: do.c revive_mon
    pub(crate) fn revive_mon(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        let Some(item) = self.arena.items.get(id).filter(|i| i.is_corpse()) else {
            return;
        };
        match self.ruleset.corpse_body_definition(item) {
            CorpseDefinition::Owned(body) if is_ordinary_troll(body) || body.glyph == 'Z' => {}
            _ => return,
        }
        // not modelled: a Rider's revival (M7, as in start_corpse_timeout): it
        // bumps a monster out of its way (`rloc`, `Monnam`) and usually tries
        // again (`rider_revival_time`)
        // if we succeed, the corpse is gone
        if self.revive_corpse(id, events) {
            return;
        }
        // rot this corpse away
        let target = ObjectTimerTarget::Active(id);
        if !self.obj_has_timer(id, ObjectTimerKind::RotCorpse) {
            say(events, Messages::less_hassled(false, self.locale));
        }
        let age = i64::from(self.arena.items[id].corpse_age);
        let when = (i64::from(self.d(5, 50)) - age).max(1) as u64;
        if !self.obj_has_timer(id, ObjectTimerKind::RotCorpse) {
            self.start_object_timer(target, ObjectTimerKind::RotCorpse, when)
                .expect("revival rot deadline fits");
        }
    }

    /// C `zombify_mon(body)`: the corpse `id` gets up as a zombie, or rots
    /// away.
    // C: do.c zombify_mon
    pub(crate) fn zombify_mon(&mut self, id: ItemId, events: &mut Vec<GameEvent>) {
        let form = self.corpsenm(id).and_then(|m| {
            let zmon = zombie_form(&self.ruleset.monsters[m])?;
            self.species_index(zmon)
        });
        let Some(zmon) = form.filter(|&m| !self.is_genod(m)) else {
            self.rot_corpse(id, events);
            return;
        };
        let item = &mut self.arena.items[id];
        item.obj.free_omid();
        item.saved_monster_traits = None; // C free_omonst
        self.set_corpsenm(id, Some(zmon), self.birthplace());
        self.revive_mon(id, events);
    }

    /// C `revive(corpse, by_hero)`: the creature of the corpse `id` lives
    /// again, where the corpse is or next to it, and the corpse is gone.
    // not modelled: the `by_hero` block (its glow, "A corpse is resuscitated.",
    // the shopkeeper's `stolen_value`); every caller passes false (W1)
    // C: zap.c revive
    pub(crate) fn revive(
        &mut self,
        id: ItemId,
        _by_hero: bool,
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let mut at = self.revival_place(id)?;
        let rules = Arc::clone(&self.ruleset);
        let item = self.arena.items[id].clone();
        let CorpseDefinition::Owned(body) = rules.corpse_body_definition(&item) else {
            return None;
        };
        if self.mon_at(at).is_some() {
            at = self.enexto(at, body).unwrap_or(at);
        }
        if item.corpse_no_revive || !self.arena.items_in_container(id).is_empty() {
            return None;
        }
        let CorpseDefinition::Owned(def) = rules.corpse_revival_definition(&item) else {
            return None;
        };
        let species = rules.monsters.iter().position(|d| std::ptr::eq(d, def))?;
        let mon = if item.saved_monster_traits.is_some() {
            self.montraits(&item, species, (at, false), events)?
        } else {
            let sex = match item.enchantment & CORPSTAT_GENDER {
                CORPSTAT_FEMALE => MmFlags::FEMALE,
                CORPSTAT_MALE => MmFlags::MALE,
                _ => MmFlags::NONE,
            };
            match self.cant_revive(species, id) {
                Some(instead) => self.revive_as(instead, species, (at, sex), events)?,
                None => self.makemon(Some(species), Some(at), REVIVED | sex, events)?,
            }
        };
        self.leave_the_corpse(id, mon, events);
        Some(mon)
    }

    /// The zombie or the doppelganger `instead` of a creature that is not made twice, the
    /// shapechanger in the shape of the corpse.
    // C: part of `revive` (zap.c)
    fn revive_as(
        &mut self,
        instead: Mndx,
        body: Mndx,
        (at, sex): (Coord, MmFlags),
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let flags = MmFlags::NO_MINVENT | MmFlags::NOWAIT | MmFlags::NOMSG | sex;
        let mon = self.makemon(Some(instead), Some(at), flags, events)?;
        let changer = self.species_index(MonsterSpeciesId::DOPPELGANGER);
        if changer.is_some() && self.cham_of(mon) == changer {
            let mon_moving = self.attack.mon_moving;
            self.newcham(
                mon,
                Some(body),
                crate::mdeath::NO_NC_FLAGS,
                mon_moving,
                events,
            );
        } else if self.mdat(mon).is_some_and(|d| d.glyph == 'Z') {
            let m = &mut self.arena.actors[mon];
            (m.hp, m.max_hp) = (100, 100);
            self.mon_adjust_speed(mon, 2, None, events); // MFAST
        }
        Some(mon)
    }

    /// Where the corpse `id` may give its creature back: on the floor, in a
    /// pack, or in a container that is open, not deep inside others, no
    /// statue, and one time in 40 a bag of holding. A zombie, or a buried
    /// corpse that revives by itself, may dig itself out of the ground, but not
    /// out of a buried container.
    // C: zap.c revive
    fn revival_place(&mut self, id: ItemId) -> Option<Coord> {
        let mut location = self.arena.items[id].location.clone();
        let mut parents: Vec<ItemId> = Vec::new();
        while let ItemLocation::InContainer(parent) = location {
            if parents.contains(&parent) {
                return None;
            }
            parents.push(parent);
            location = self.arena.items.get(parent)?.location.clone();
        }
        let at = match location {
            ItemLocation::Floor(at) => at,
            ItemLocation::CarriedBy(who) => {
                self.arena.actors.get(who).filter(|a| !a.is_dead)?.coord
            }
            ItemLocation::Buried(at) if parents.is_empty() && self.digs_itself_out(id, at) => at,
            _ => return None,
        };
        if at.x == 0 || at.x >= COLNO || at.y >= ROWNO {
            return None;
        }
        if let Some(&holder) = parents.first() {
            let container = &self.arena.items[holder];
            let held = container.is_bag_of_holding;
            // C container_nesting counts the parents of the container itself
            if container.locked
                || parents.len() > 3
                || self.otyp(holder) == Some(ItemKindId::STATUE)
                || (held && self.rn2(40) != 0)
            {
                return None;
            }
        }
        Some(at)
    }

    /// C `is_zomb` of the buried corpse `id`, and `zombie_can_dig(x, y)`: no
    /// trap is at `at`, and the ground is soft.
    // C: zap.c revive, zombie_can_dig
    fn digs_itself_out(&self, id: ItemId, at: Coord) -> bool {
        let body = self.corpsenm(id).map(|m| &self.ruleset.monsters[m]);
        body.is_some_and(|d| d.glyph == 'Z' || mondata::is_reviver(d))
            && !self.level.traps.contains_key(&at)
            && matches!(
                self.level.get_tile(at),
                Tile::Room | Tile::Corr | Tile::Grave { .. }
            )
    }

    /// C `montraits(obj, cc, adjacentok)`: the very creature that died, healed
    /// and whole, in the place of a new one of its species at `at`, or next to
    /// it if `adjacentok`.
    // C: zap.c montraits
    pub(crate) fn montraits(
        &mut self,
        corpse: &ItemRecord,
        species: Mndx,
        (at, adjacentok): (Coord, bool),
        events: &mut Vec<GameEvent>,
    ) -> Option<ActorId> {
        let mut old = corpse.saved_monster_traits.as_ref()?.actor.clone();
        if old.max_hp == 0 {
            return None;
        }
        let near = match adjacentok {
            true => MmFlags::ADJACENTOK,
            false => MmFlags::NONE,
        };
        let flags = REVIVED | MmFlags::NOTAIL | near;
        let new = self.makemon(Some(species), Some(at), flags, events)?;
        let rules = Arc::clone(&self.ruleset);
        let def = &rules.monsters[species];
        // a drained one may get some of its levels back
        if self.arena.actors[new].level < def.level {
            let level = self.rnd(def.level + 1);
            if level > self.arena.actors[new].level {
                while self.arena.actors[new].level < level {
                    self.arena.actors[new].level += 1;
                    let gain = self.monhp_per_lvl(new);
                    self.arena.actors[new].max_hp += gain;
                }
                old.level = level;
            }
        }
        let made = &self.arena.actors[new];
        old.max_hp = old.max_hp.max(made.max_hp);
        old.hp = old.max_hp;
        old.coord = made.coord;
        old.is_dead = false;
        old.is_fleeing = made.is_fleeing;
        old.mon = mon_state_of_revived(&old.mon, &made.mon);
        // most that were cancelled are so no more
        let seduces = |ad| matches!(ad, DamageType::Seduce | DamageType::SeduceSex);
        old.is_cancelled &= def.attacks.iter().any(|a| seduces(a.ad));
        old.intrinsics.blind = false;
        self.arena.actors[new] = old;
        Some(new)
    }

    /// The end of C `revive`: the creature shows itself, with the wounds of a
    /// corpse that was eaten from and its name, and the corpse is gone.
    // C: zap.c revive
    fn leave_the_corpse(&mut self, id: ItemId, mon: ActorId, events: &mut Vec<GameEvent>) {
        let one = if self.arena.items[id].quantity > 1 {
            self.splitobj(id, 1)
        } else {
            id
        };
        if self.arena.items[one].obj.oeaten > 0 {
            let hp = self.arena.actors[mon].hp;
            self.arena.actors[mon].hp = self.eaten_stat(hp, one);
        }
        let def = self.ruleset.monster_for_actor(&self.arena.actors[mon]);
        let unique = def.is_some_and(mondata::unique_corpstat);
        if let Some(name) = self.arena.items[one].obj.oname.clone().filter(|_| !unique) {
            self.christen_monst(mon, &name);
        }
        let m = &mut self.arena.actors[mon].mon;
        m.mundetected = false;
        (m.m_ap_type, m.m_ap_dknown) = Default::default();
        m.mrevived = true;
        self.forget_rot_corpse_references(one);
        match self.arena.items[one].location {
            ItemLocation::CarriedBy(who) if who == self.player_id => self.useup(one),
            ItemLocation::CarriedBy(who) => self.m_useup(who, one, events),
            // not useupf(), which charges; a Rider's corpse goes too
            ItemLocation::Floor(_) => self.delobj_core(one, true, events),
            _ => {
                self.arena.set_location(one, ItemLocation::Limbo);
                self.obfree(one);
            }
        }
    }
}

/// What C `montraits` leaves of the dead one's state `old`, with the place and
/// number of `new`.
// C: zap.c montraits
fn mon_state_of_revived(old: &MonState, new: &MonState) -> MonState {
    MonState {
        birth: new.birth,
        m_id: new.m_id,
        mux: new.mux,
        muy: new.muy,
        mw: new.mw,
        misc_worn_check: new.misc_worn_check,
        weapon_check: new.weapon_check,
        mtrapseen: new.mtrapseen,
        mundetected: new.mundetected,
        mfleetim: new.mfleetim,
        mlstmv: new.mlstmv,
        m_ap_type: new.m_ap_type,
        m_ap_dknown: new.m_ap_dknown,
        mrevived: true,
        mavenge: false,
        meating: 0,
        mtrapped: false,
        msleeping: false,
        mfrozen: 0,
        mcanmove: true,
        mcansee: true,
        mblinded: 0,
        mstun: false,
        mconf: false,
        ..old.clone()
    }
}

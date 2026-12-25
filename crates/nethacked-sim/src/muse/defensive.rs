//! A monster's defensive items (C muse.c `use_defensive` and `m_tele`); the
//! stairs and traps are in `escape`, the lines of an item used in `precheck`.

use nethacked_arena::{ActorId, ItemId};
use nethacked_data::{ItemKindId as K, MonsterSpeciesId as Pm};
use nethacked_i18n::{Healed, Messages};
use nethacked_types::{Buc, Coord, TrapType};

use super::escape::MIGR_RANDOM;
use crate::attack_state::PlnMsg;
use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::mtrap::mintrapflags::FORCETRAP;
use crate::mtravel::RLOC_MSG;
use crate::world::{say, SimulationWorld};

// C's `MUSE_*` of the defensive items (muse.c:308-327); MUSE_INNATE_TPT is
// not used by C either.
pub(super) const MUSE_SCR_TELEPORTATION: i32 = 1;
pub(super) const MUSE_WAN_TELEPORTATION_SELF: i32 = 2;
pub(super) const MUSE_POT_HEALING: i32 = 3;
pub(super) const MUSE_POT_EXTRA_HEALING: i32 = 4;
pub(super) const MUSE_WAN_DIGGING: i32 = 5;
pub(super) const MUSE_TRAPDOOR: i32 = 6;
pub(super) const MUSE_TELEPORT_TRAP: i32 = 7;
pub(super) const MUSE_UPSTAIRS: i32 = 8;
pub(super) const MUSE_DOWNSTAIRS: i32 = 9;
pub(super) const MUSE_WAN_CREATE_MONSTER: i32 = 10;
pub(super) const MUSE_SCR_CREATE_MONSTER: i32 = 11;
pub(super) const MUSE_UP_LADDER: i32 = 12;
pub(super) const MUSE_DN_LADDER: i32 = 13;
pub(super) const MUSE_SSTAIRS: i32 = 14;
pub(super) const MUSE_WAN_TELEPORTATION: i32 = 15;
pub(super) const MUSE_BUGLE: i32 = 16;
pub(super) const MUSE_UNICORN_HORN: i32 = 17;
pub(super) const MUSE_POT_FULL_HEALING: i32 = 18;
pub(super) const MUSE_LIZARD_CORPSE: i32 = 19;
pub(super) const MUSE_WAN_UNDEAD_TURNING: i32 = 20;

/// What `use_defensive` knows before it acts: the monster, whether the hero
/// sees its square (`vis`), it (`vismon`) and the item (`oseen`), and how
/// long it runs (`fleetim`).
#[derive(Debug, Clone, Copy)]
pub(super) struct DefUse {
    pub mon: ActorId,
    pub vis: bool,
    pub vismon: bool,
    pub oseen: bool,
    pub fleetim: i32,
}

impl SimulationWorld {
    /// C `use_defensive(mon)`: `mon` does what `find_defensive` chose. 0: it
    /// did something, 1: it died, 2: it did something and cannot attack
    /// again.
    // C: muse.c use_defensive
    pub fn use_defensive(&mut self, mon: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let otmp = self.attack.muse.defensive;
        if let Some(obj) = otmp {
            let i = self.precheck(mon, obj, events);
            if i != 0 {
                return i;
            }
        }
        let m = &self.arena.actors[mon];
        let vis = self.cansee(m.coord);
        let vismon = self.canseemon(m);
        // when using defensive choice to run away, we want monster to avoid
        // rushing right straight back; don't override if already scared
        let (hp, max) = (i64::from(m.hp), i64::from(m.max_hp).max(1));
        let fleetim = if m.is_fleeing {
            0
        } else {
            (33 - 30 * hp / max) as i32
        };
        let oseen = otmp.is_some() && vismon;
        let u = DefUse {
            mon,
            vis,
            vismon,
            oseen,
            fleetim,
        };
        let how = self.attack.muse.has_defense;
        match (how, otmp) {
            (MUSE_UNICORN_HORN, _) => self.use_unicorn_horn(u, otmp, events),
            (
                MUSE_UPSTAIRS | MUSE_DOWNSTAIRS | MUSE_UP_LADDER | MUSE_DN_LADDER | MUSE_SSTAIRS,
                _,
            ) => self.use_stairs(u, how, events),
            (MUSE_TRAPDOOR, _) => self.use_trapdoor(u, events),
            (MUSE_TELEPORT_TRAP, _) => self.use_teleport_trap(u, events),
            // C panics without the object
            (_, None) => 0,
            (MUSE_BUGLE, Some(obj)) => self.use_bugle(u, obj, events),
            (MUSE_WAN_TELEPORTATION_SELF, Some(obj)) => self.use_tele_self(u, obj, events),
            (MUSE_WAN_TELEPORTATION | MUSE_WAN_UNDEAD_TURNING, Some(obj)) => {
                self.use_beam_wand(u, how, obj, events)
            }
            (MUSE_SCR_TELEPORTATION, Some(obj)) => self.use_tele_scroll(u, obj, events),
            (MUSE_WAN_DIGGING, Some(obj)) => self.use_digging(u, obj, events),
            (MUSE_WAN_CREATE_MONSTER, Some(obj)) => self.use_create_wand(u, obj, events),
            (MUSE_SCR_CREATE_MONSTER, Some(obj)) => self.use_create_scroll(u, obj, events),
            (MUSE_POT_HEALING | MUSE_POT_EXTRA_HEALING | MUSE_POT_FULL_HEALING, Some(obj)) => {
                self.use_healing(u, how, obj, events)
            }
            (MUSE_LIZARD_CORPSE, Some(obj)) => {
                // not actually called for its unstoning effect
                self.mon_consume_unstone(mon, obj, false, false, events);
                2
            }
            // 0: an exploded wand; any other is C's impossible()
            _ => 0,
        }
    }

    /// C `use_defensive`'s `MUSE_WAN_TELEPORTATION` and
    /// `MUSE_WAN_UNDEAD_TURNING` (muse.c:858): the wand's beam at `mon`'s
    /// foes.
    fn use_beam_wand(
        &mut self,
        u: DefUse,
        how: i32,
        obj: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mon = u.mon;
        self.attack.zap_oseen = u.oseen;
        self.mzapwand(mon, obj, false, events);
        self.attack.m_using = true;
        let range = self.rn1(8, 6);
        self.mbhit(mon, range, Self::mbhitm, Self::bhito, obj, events);
        // monster learns that teleportation isn't useful here
        if how == MUSE_WAN_TELEPORTATION && self.noteleport_level(mon) {
            self.mon_learns_traps(mon, TrapType::Teleport);
        }
        self.attack.m_using = false;
        2
    }

    /// C `m_flee(m)` of `use_defensive` (muse.c:810): it runs, unless it is
    /// the Wizard or already runs.
    pub(super) fn m_flee(&mut self, u: DefUse, events: &mut Vec<GameEvent>) {
        if u.fleetim != 0 && !self.arena.actors[u.mon].mon.iswiz {
            self.monflee(u.mon, u.fleetim, false, false, events);
        }
    }

    /// `use_defensive`'s unicorn horn (muse.c:817-835), carried or its own.
    // not modelled: a horn the hero applies, `use_unicorn_horn` with its
    // make_deaf and make_vomiting (apply.c, M7b)
    // C: muse.c use_defensive
    fn use_unicorn_horn(
        &mut self,
        u: DefUse,
        otmp: Option<ItemId>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mon = u.mon;
        if u.vismon {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::uses_unicorn_horn(&view, otmp.is_some(), self.locale),
            );
        }
        let m = &mut self.arena.actors[mon].mon;
        if !m.mcansee {
            self.mcureblindness(mon, events);
        } else if m.mconf || m.mstun {
            (m.mconf, m.mstun) = (false, false);
            if u.vismon {
                let view = self.monster_view(mon);
                say(events, &Messages::seems_steadier(&view, self.locale));
            }
        }
        2
    }

    /// `use_defensive`'s bugle (muse.c:836-848).
    // C: muse.c use_defensive
    fn use_bugle(&mut self, u: DefUse, obj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        if u.vismon {
            let view = self.monster_view(u.mon);
            let bugle = self.doname_observe(obj);
            say(events, &Messages::mon_plays(&view, &bugle, self.locale));
        } else if !self.deaf() {
            // not modelled: Soundeffect (M8)
            let how = self.hearing();
            say(events, &Messages::you_hear_reveille(how, self.locale));
        }
        self.awaken_soldiers(Some(u.mon), events);
        2
    }

    /// `use_defensive`'s wand of teleportation zapped at itself
    /// (muse.c:849-857).
    // C: muse.c use_defensive
    fn use_tele_self(&mut self, u: DefUse, obj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let m = &self.arena.actors[u.mon].mon;
        if (m.isshk && self.inhishop(u.mon)) || m.isgd || m.ispriest {
            return 2;
        }
        self.m_flee(u, events);
        self.mzapwand(u.mon, obj, true, events);
        self.m_tele(u.mon, u.vismon, u.oseen, Some(K::WAN_TELEPORTATION), events);
        2
    }

    /// `use_defensive`'s scroll of teleportation (muse.c:870-915).
    // C: muse.c use_defensive
    fn use_tele_scroll(&mut self, u: DefUse, otmp: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let mon = u.mon;
        let obj_is_cursed = self.arena.items[otmp].buc == Buc::Cursed;
        let m = &self.arena.actors[mon].mon;
        if m.isshk || m.isgd || m.ispriest {
            return 2;
        }
        self.m_flee(u, events);
        // we want to be able to access otmp after the teleport but it might
        // get destroyed if still in mtmp's inventory, so take it out
        let otmp = match self.arena.items[otmp].quantity > 1 {
            true => self.splitobj(otmp, 1),
            false => otmp,
        };
        self.extract_from_minvent(mon, otmp, false, false, events);
        // 'last_msg' becomes PLNMSG_UNKNOWN if any line is given
        self.attack.last_msg = PlnMsg::Enum;
        let said = events.len();
        self.mreadmsg(mon, otmp, events); // sets dknown if !Blind or !Deaf
        if obj_is_cursed || self.arena.actors[mon].mon.mconf {
            self.tele_scroll_level(u, events);
        } else {
            self.m_tele(mon, u.vismon, u.oseen, Some(K::SCR_TELEPORTATION), events);
        }
        let lines = events[said..].iter();
        if lines
            .into_iter()
            .any(|e| matches!(e, GameEvent::LogMessage { .. }))
        {
            self.attack.last_msg = PlnMsg::Unknown; // as C's pline sets it
        }
        // m_tele() handles makeknown(); trycall() will be a no-op when
        // otmp->otyp is already discovered
        if self.arena.items[otmp].obj.dknown && self.attack.last_msg != PlnMsg::Enum {
            self.trycall(otmp);
        }
        // already removed from mtmp->minvent so not 'm_useup(mtmp, otmp)'
        self.obfree(otmp);
        2
    }

    /// The cursed or confused scroll of teleportation (muse.c:889-905): to
    /// another level, if it can.
    // C: muse.c use_defensive
    fn tele_scroll_level(&mut self, u: DefUse, events: &mut Vec<GameEvent>) {
        let nlev = self.random_teleport_level();
        let endgame = self.in_endgame();
        if self.mon_has_amulet(u.mon) || endgame {
            if u.vismon {
                let view = self.monster_view(u.mon);
                say(
                    events,
                    &Messages::muse_seems_disoriented(&view, true, self.locale),
                );
            }
        } else if nlev == self.cur_depth() {
            if u.vismon {
                let view = self.monster_view(u.mon);
                say(events, &Messages::shudders_for_a_moment(&view, self.locale));
            }
        } else {
            let to = self.get_level(nlev);
            self.migrate_to_level(u.mon, to, MIGR_RANDOM, None);
        }
    }

    /// `use_defensive`'s wand of create monster (muse.c:976-993).
    // C: muse.c use_defensive
    fn use_create_wand(&mut self, u: DefUse, obj: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let at = self.arena.actors[u.mon].coord;
        // pm: 0 => random, eel => aquatic, croc => amphibious
        let pm = self.wet_species(at);
        let rules = std::sync::Arc::clone(&self.ruleset);
        let def = pm.map(|m| &rules.monsters[m]);
        let Some(cc) = self.enexto_maybe(at, def) else {
            return 0;
        };
        self.mzapwand(u.mon, obj, false, events);
        let made = self.makemon(None, Some(cc), MmFlags::NONE, events);
        if made.is_some_and(|m| self.canspotmon(&self.arena.actors[m])) && u.oseen {
            self.makeknown(K::WAN_CREATE_MONSTER);
        }
        2
    }

    /// The species whose place a new monster takes in a pool: the giant
    /// eel's while the hero is in the water, else the crocodile's.
    // C: muse.c use_defensive
    fn wet_species(&self, at: Coord) -> Option<usize> {
        let id = match self.plight.uinwater {
            true => Pm::GIANT_EEL,
            false => Pm::CROCODILE,
        };
        self.is_pool(at).then(|| self.species_index(id)).flatten()
    }

    /// `use_defensive`'s scroll of create monster (muse.c:994-1034).
    // C: muse.c use_defensive
    fn use_create_scroll(&mut self, u: DefUse, otmp: ItemId, events: &mut Vec<GameEvent>) -> i32 {
        let mon = u.mon;
        let at = self.arena.actors[mon].coord;
        let mut cnt = 1;
        if self.rn2(73) == 0 {
            cnt += self.rnd(4);
        }
        let confused = self.arena.actors[mon].mon.mconf;
        if confused || self.arena.items[otmp].buc == Buc::Cursed {
            cnt += 12;
        }
        let (pm, fish) = match confused {
            true => (
                self.species_index(Pm::ACID_BLOB),
                self.species_index(Pm::ACID_BLOB),
            ),
            false if self.is_pool(at) => (None, self.wet_species(at)),
            false => (None, None),
        };
        self.mreadmsg(mon, otmp, events);
        let rules = std::sync::Arc::clone(&self.ruleset);
        let mut known = false;
        for _ in 0..cnt {
            // `fish' potentially gives bias towards water locations; `pm' is
            // what to actually create (0 => random)
            let Some(cc) = self.enexto_maybe(at, fish.map(|f| &rules.monsters[f])) else {
                break;
            };
            let made = self.makemon(pm, Some(cc), MmFlags::NONE, events);
            known |= made.is_some_and(|m| self.canspotmon(&self.arena.actors[m]));
        }
        // the only case where we don't use oseen
        if known {
            self.makeknown(K::SCR_CREATE_MONSTER);
        } else {
            self.trycall(otmp);
        }
        self.m_useup(mon, otmp, events);
        2
    }

    /// `use_defensive`'s potions of healing, extra healing and full healing
    /// (muse.c:1159-1203); Pestilence's potion of sickness is full healing.
    // C: muse.c use_defensive
    fn use_healing(
        &mut self,
        u: DefUse,
        how: i32,
        otmp: ItemId,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let mon = u.mon;
        self.mquaffmsg(mon, otmp, events);
        let otyp = self.otyp(otmp);
        let sign = self.bcsign(otmp);
        let cursed = self.arena.items[otmp].buc == Buc::Cursed;
        let (line, cures, kind) = match how {
            MUSE_POT_HEALING => {
                let i = self.d((6 + 2 * sign) as u32, 4) as i32;
                self.healmon(mon, i, 1);
                (Healed::Better, !cursed, Some(K::POT_HEALING))
            }
            MUSE_POT_EXTRA_HEALING => {
                let i = self.d((6 + 2 * sign) as u32, 8) as i32;
                let blessed = self.arena.items[otmp].buc == Buc::Blessed;
                self.healmon(mon, i, if blessed { 5 } else { 2 });
                (Healed::MuchBetter, true, Some(K::POT_EXTRA_HEALING))
            }
            _ => {
                let sickness = otyp == Some(K::POT_SICKNESS);
                if sickness {
                    self.unbless(otmp); // Pestilence
                }
                let blessed = self.arena.items[otmp].buc == Buc::Blessed;
                let max = self.arena.actors[mon].max_hp as i32;
                self.healmon(mon, max, if blessed { 8 } else { 4 });
                (Healed::Completely, !sickness, otyp)
            }
        };
        if cures && !self.arena.actors[mon].mon.mcansee {
            self.mcureblindness(mon, events);
        }
        if u.vismon {
            let view = self.monster_view(mon);
            say(
                events,
                &Messages::mon_looks_healed(&view, line, self.locale),
            );
        }
        if let (true, Some(kind)) = (u.oseen, kind) {
            self.makeknown(kind);
        }
        self.m_useup(mon, otmp, events);
        2
    }

    /// C `m_tele(mon, vismon, oseen, how)`: `mon` teleports by the object of
    /// type `how`, or by the teleportation trap it stands on for `None`.
    // C: muse.c m_tele
    pub(super) fn m_tele(
        &mut self,
        mon: ActorId,
        vismon: bool,
        oseen: bool,
        how: Option<K>,
        events: &mut Vec<GameEvent>,
    ) {
        let w_tower = self.On_W_tower_level(self.u_uz());
        if self.tele_restrict(mon, events) {
            // mysterious force...
            if let (true, Some(how)) = (vismon, how) {
                self.makeknown(how); // mentions 'teleport'
            }
            // monster learns that teleportation isn't useful here
            if self.noteleport_level(mon) {
                self.mon_learns_traps(mon, TrapType::Teleport);
            }
        } else if (self.mon_has_amulet(mon) || w_tower) && self.rn2(3) == 0 {
            if vismon {
                let view = self.monster_view(mon);
                say(
                    events,
                    &Messages::muse_seems_disoriented(&view, false, self.locale),
                );
            }
        } else if let Some(how) = how {
            // teleportation has been triggered by an object
            if oseen {
                self.makeknown(how);
            }
            self.rloc(mon, RLOC_MSG, events);
        } else {
            // monster is voluntarily entering a teleportation trap; use the
            // trap instead of rloc() in case it sends 'victim' to a vault
            let (x, y) = (self.attack.trapx as usize, self.attack.trapy as usize);
            self.arena.actors[mon].coord = nethacked_types::Coord::new_unchecked(x, y);
            self.mintrap(mon, FORCETRAP, events);
        }
    }
}

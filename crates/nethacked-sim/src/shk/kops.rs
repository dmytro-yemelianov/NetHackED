//! The Keystone Kops (card S1, C shk.c): the alarm of a robbed shop (`call_kops`), the
//! swarms (`makekops`), their end (`kops_gone`), and the keeper after the hero
//! (`hot_pursuit`).

use std::sync::Arc;

use nethacked_arena::ActorId;
use nethacked_data::MonsterSpeciesId as M;
use nethacked_i18n::Messages;
use nethacked_types::Coord;

use crate::events::GameEvent;
use crate::mon_types::MmFlags;
use crate::were::class_is;
use crate::world::{say, SimulationWorld};

/// C `k_mndx[]` of `makekops` (shk.c:5115): the four Kops, lowest rank first.
const K_MNDX: [M; 4] = [
    M::KEYSTONE_KOP,
    M::KOP_SERGEANT,
    M::KOP_LIEUTENANT,
    M::KOP_KAPTAIN,
];

impl SimulationWorld {
    /// C `hot_pursuit(shkp)`: the keeper follows the hero as his customer; no object on
    /// the level's floor is free any more.
    // C: shk.c hot_pursuit
    #[allow(clippy::ptr_arg)] // X1's signature
    pub fn hot_pursuit(&mut self, shkp: ActorId, _events: &mut Vec<GameEvent>) {
        if !self.arena.actors[shkp].mon.isshk {
            return;
        }
        self.rile_shk(shkp);
        let plname = self.plname();
        if let Some(eshk) = self.arena.actors[shkp].mon.eshk.as_deref_mut() {
            eshk.customer = plname;
            eshk.following = true;
        }
        // shopkeeper networking:  clear obj->no_charge for all obj on the floor of this
        // level (including inside containers on floor), even those that are in other
        // shopkeepers' shops
        // not modelled: C's NULL keeper of clear_no_charge, which card B1's signature
        // takes as an ActorId: this one stands for it (B1)
        let floor: Vec<_> = self.fobj().into_iter().map(|(o, _)| o).collect();
        self.clear_no_charge(shkp, &floor);
        self.clear_no_charge_pets(shkp);
    }

    /// C `call_kops(shkp, nearshop)`: the alarm of a robbed shop calls the Kops, around
    /// the hero who stepped out (`nearshop`), else at the stairs down and at the keeper.
    // not modelled: Soundeffect(se_alarm) (M8)
    // C: shk.c call_kops
    pub(crate) fn call_kops(&mut self, shkp: ActorId, nearshop: bool, events: &mut Vec<GameEvent>) {
        let loc = self.locale;
        if !self.deaf() {
            say(events, Messages::shk_alarm_sounds(loc));
        }
        let nokops = K_MNDX
            .iter()
            .all(|&pm| self.species_index(pm).is_some_and(|m| self.is_gone(m)));
        if !self.angry_guards(self.deaf(), events) && nokops {
            if !self.deaf() {
                say(events, Messages::shk_no_one_responds(loc));
            }
            return;
        }
        if nokops {
            return;
        }
        let stairs = self.choose_stairs(true);
        if nearshop {
            // Create swarm around you, if you merely "stepped out"
            say(events, Messages::shk_kops_come(true, loc));
            self.makekops(self.hero_coord(), events);
            return;
        }
        say(events, Messages::shk_kops_come(false, loc));
        // Create swarm near down staircase (hinders return to level)
        if let Some(stairs) = stairs {
            self.makekops(stairs, events);
        }
        // Create swarm near shopkeeper (hinders return to shop)
        self.makekops(self.arena.actors[shkp].coord, events);
    }

    /// C `makekops(mm)`: a swarm of Kops by the depth around `mm`, each placed by
    /// `enexto` from where the last one went.
    // C: shk.c makekops
    fn makekops(&mut self, mut mm: Coord, events: &mut Vec<GameEvent>) {
        let cnt = i64::from(self.cur_depth().abs()) + i64::from(self.rnd(5));
        // at least one sarge, maybe a lieutenant, and maybe a kaptain
        let k_cnt = [cnt, cnt / 3 + 1, cnt / 6, cnt / 9];
        let rules = Arc::clone(&self.ruleset);
        for (k, &pm) in K_MNDX.iter().enumerate() {
            if k_cnt[k] == 0 {
                break;
            }
            let Some(mndx) = self.species_index(pm) else {
                continue;
            };
            if self.is_gone(mndx) {
                continue;
            }
            for _ in 0..k_cnt[k] {
                if let Some(c) = self.enexto(mm, &rules.monsters[mndx]) {
                    mm = c;
                    self.makemon(Some(mndx), Some(mm), MmFlags::NOMSG, events);
                }
            }
        }
    }

    /// C `kops_gone(silent)`: every Kop of the level vanishes; the hero hears of those
    /// she saw.
    // C: shk.c kops_gone
    pub(crate) fn kops_gone(&mut self, silent: bool, events: &mut Vec<GameEvent>) {
        let mut cnt = 0;
        for mtmp in self.fmon() {
            if self.deadmonster(mtmp) {
                continue;
            }
            if self.mdat(mtmp).is_some_and(|d| class_is(d, "kop")) {
                if self.canspotmon(&self.arena.actors[mtmp]) {
                    cnt += 1;
                }
                self.mongone(mtmp, events);
            }
        }
        if cnt != 0 && !silent {
            say(events, &Messages::shk_kops_vanish(cnt, self.locale));
        }
    }
}

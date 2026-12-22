//! The functions of card V1 that other lanes call (X1's stubs, now ports):
//! the guard's move, his death, the hero's turns in the vault, her leaving
//! it and the end's settling.

use nethacked_arena::ActorId;
use nethacked_core::Reply;
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_i18n::monnam::monnam_cap;
use nethacked_i18n::{GuardSays, Messages};
use nethacked_types::Coord;

use super::arrive::GuardAsk;
use super::VAULT_GUARD_TIME;
use crate::events::GameEvent;
use crate::mtravel::RLOC_NOMSG;
use crate::question::{MonsterStage, QuestionKind};
use crate::shk::{cstr, on_level};
use crate::wish::text::mungspaces;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `gd_move(grd)`: the guard's move. 1: he moved, 0: he did not, -1:
    /// `m_move` moves him, -2: he died.
    // C: vault.c gd_move
    pub fn gd_move(&mut self, grd: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let uz = self.u_uz();
        let Some(egrd) = self.egd(grd) else {
            return -1;
        };
        if !on_level(&egrd.gdlevel, &uz) {
            return -1;
        }
        let semi_dead = self.deadmonster(grd);
        if semi_dead || self.arena.actors[grd].coord.x == 0 || egrd.gddone {
            if let Some(egrd) = self.egd_mut(grd) {
                egrd.gddone = true;
            }
            return self.gd_move_cleanup(grd, semi_dead, false, events);
        }
        // not modelled: debugpline1 (the interface, M8)
        let u_in_vault = self.vault_occupied(cstr(&self.hero_rooms.urooms)) != 0;
        let grd_in_vault = !self
            .in_rooms(self.arena.actors[grd].coord, VAULT)
            .is_empty();
        if !u_in_vault && !grd_in_vault {
            self.wallify_vault(grd, events);
        }
        if !self.arena.actors[grd].is_peaceful {
            return self.gd_move_hostile(grd, u_in_vault, grd_in_vault, events);
        }
        let (at, Some(egrd)) = (self.arena.actors[grd].coord, self.egd(grd)) else {
            return -1;
        };
        let far = |o: i16, m: usize| (i32::from(o) - m as i32).abs() > 1;
        if far(egrd.ogx, at.x) || far(egrd.ogy, at.y) {
            return -1; // teleported guard - treat as monster
        }
        if egrd.witness != 0 {
            return self.gd_witnessed(grd, events);
        }
        let umoney = self.money_cnt();
        let u_carry_gold = umoney > 0 || self.hidden_gold(true) > 0;
        let fcend = egrd.fcend;
        if fcend == 1 {
            let r = self.gd_move_at_door(grd, u_in_vault, umoney, u_carry_gold, events);
            if let Some(r) = r {
                return r;
            }
        }
        if fcend > 1 {
            if let Some(r) = self.gd_move_in_corridor(grd, u_in_vault, u_carry_gold, events) {
                return r;
            }
        }
        self.gd_move_on(grd, u_in_vault, semi_dead, events)
    }

    /// `gd_move` of a guard who saw the hero eat or destroy gold.
    // C: vault.c gd_move
    fn gd_witnessed(&mut self, grd: ActorId, events: &mut Vec<GameEvent>) -> i32 {
        let witness = self.egd(grd).map_or(0, |e| e.witness);
        if !self.deaf() {
            // not modelled: SetVoice (M8)
            let eat = witness & super::query::GD_EATGOLD != 0;
            say(events, &Messages::how_dare_you(eat, self.locale));
        }
        if let Some(egrd) = self.egd_mut(grd) {
            egrd.witness = 0;
        }
        self.arena.actors[grd].is_peaceful = false;
        -1
    }

    /// C `grddead(grd)`: the guard dies or goes; his corridor goes with
    /// him, at once if it can. True when the guard can be disposed of; else
    /// he is kept, dead, at <0,0> until his corridor has gone.
    // C: vault.c grddead
    pub fn grddead(&mut self, grd: ActorId, events: &mut Vec<GameEvent>) -> bool {
        let mut dispose = self.clear_fcorr(grd, true, events);
        if !dispose {
            // destroy guard's gold; drop any other inventory
            self.relobj(grd, 0, false, events);
            self.arena.actors[grd].hp = 0;
            self.parkguard(grd);
            dispose = self.clear_fcorr(grd, true, events);
        }
        if dispose {
            self.arena.actors[grd].mon.isgd = false; // for dmonsfree()
        }
        dispose
    }

    /// C `invault()`: a turn of the hero in a vault; after
    /// `VAULT_GUARD_TIME` of them its guard comes and asks who she is.
    /// The turn stops in the question (`turn_after_invault` ends it).
    // C: vault.c invault
    pub fn invault(&mut self, events: &mut Vec<GameEvent>) {
        if let Some(ask) = self.invault_asks(events) {
            self.guard_asks_name(ask, 5, events); // C's trycount
        }
    }

    /// The guard's `getlin`, with `tries` left to give a name.
    // C: vault.c invault
    fn guard_asks_name(&mut self, ask: GuardAsk, tries: u8, events: &mut Vec<GameEvent>) {
        let stage = MonsterStage::Guard {
            ask: ask.clone(),
            tries,
        };
        let prompt = ask.prompt.clone();
        if let Some(reply) = self.ask_monster(ask.guard, prompt, QuestionKind::Text, stage) {
            self.guard_named(ask, tries, &reply, events);
        }
    }

    /// The name she gives; he asks again for an empty one while `tries` last.
    // C: vault.c invault
    pub(crate) fn guard_named(
        &mut self,
        ask: GuardAsk,
        tries: u8,
        reply: &Reply,
        events: &mut Vec<GameEvent>,
    ) {
        let buf = match reply {
            Reply::Text(buf) => buf.as_str(),
            _ => "\u{1b}", // getlin's Escape
        };
        if mungspaces(buf.bytes()).is_empty() && tries > 1 {
            return self.guard_asks_name(ask, tries - 1, events);
        }
        self.guard_answer(&ask, buf, events);
    }

    /// C `vault_summon_gd()`: a whistle in a vault with no guard calls one
    /// next turn.
    // not modelled: its caller, use_whistle of a cursed tin whistle
    // (apply.c:490), which the engine does not apply: the whistles of the
    // objects-dungeon row "Horns, whistles, flutes, harps, drums" (M7)
    // C: vault.c vault_summon_gd
    pub fn vault_summon_gd(&mut self) {
        if self.vault_occupied(cstr(&self.hero_rooms.urooms)) != 0 && self.findgd().is_none() {
            self.hero_rooms.uinvault = VAULT_GUARD_TIME - 1;
        }
    }

    /// C `paygd(silently)`: the hero dies or quits with a guard about; her
    /// gold goes to the vault and the guard goes.
    // C: vault.c paygd
    pub fn paygd(&mut self, silently: bool, events: &mut Vec<GameEvent>) {
        let grd = self.findgd();
        let umoney = self.money_cnt();
        let Some(grd) = grd.filter(|_| umoney != 0) else {
            return;
        };
        let at = if self.hero_rooms.uinvault != 0 {
            if !silently {
                let cur = self.currency(umoney);
                say(
                    events,
                    &Messages::gold_to_memory_vault(umoney, &cur, self.locale),
                );
            }
            self.hero_coord()
        } else {
            if self.arena.actors[grd].is_peaceful {
                // peaceful guard has no "right" to your gold
                return self.mongone(grd, events);
            }
            match self.gd_remits(grd, silently, events) {
                Some(at) => at,
                None => return self.mongone(grd, events),
            }
        };
        // C's coins of the pack are the purse
        let coins = self.purse_coins(self.player_gold);
        self.place_object(coins, at);
        self.stackobj(coins, events);
        self.mongone(grd, events);
    }

    /// `paygd` away from the vault: the guard takes the gold to a corner
    /// of it.
    // C: vault.c paygd
    fn gd_remits(
        &mut self,
        grd: ActorId,
        silently: bool,
        ev: &mut Vec<GameEvent>,
    ) -> Option<Coord> {
        self.mnexto(grd, RLOC_NOMSG, ev);
        if !silently {
            let who = monnam_cap(&self.monster_view(grd), self.locale);
            say(ev, &Messages::remits_gold(&who, self.locale));
        }
        let vroom = self.egd(grd).and_then(|e| usize::try_from(e.vroom).ok())?;
        let r = self.room_box(vroom)?;
        let gdx = r.lx + self.rn2(2) as i32;
        let gdy = r.ly + self.rn2(2) as i32;
        let at = Coord::new_unchecked(gdx as usize, gdy as usize);
        let me = &self.arena.actors[self.player_id];
        let umonster = (self.role_id).and_then(|r| self.ruleset.original_monster_for_role(r));
        let role = crate::monnam::mon_pmname(umonster, me);
        let buf = format!(
            "To Croesus: here's the gold recovered from {} the {role}.",
            me.name
        );
        self.make_grave(at, Some(&buf));
        Some(at)
    }

    /// C `uleftvault(grd)`: the hero left the vault (by teleport); with
    /// gold, away from the guard, she sets him loose.
    // C: vault.c uleftvault
    pub fn uleftvault(&mut self, grd: Option<ActorId>, events: &mut Vec<GameEvent>) {
        // only called if caller has checked vault_occupied() and findgd()
        let alive = |w: &Self, g: ActorId| {
            w.arena.actors.get(g).is_some_and(|r| r.mon.isgd) && !w.deadmonster(g)
        };
        let Some(grd) = grd.filter(|&g| alive(self, g)) else {
            // not modelled: impossible("escaping vault without guard?")
            // (the interface, M8)
            return;
        };
        // if carrying gold and arriving anywhere other than next to the
        // guard, set the guard loose
        let at = self.arena.actors[grd].coord;
        let gold = self.money_cnt() != 0 || self.hidden_gold(true) != 0;
        if !(gold && self.gd_um_dist(at, 1)) {
            return;
        }
        if self.arena.actors[grd].is_peaceful {
            if self.canspotmon(&self.arena.actors[grd]) {
                let who = monnam_cap(&self.monster_view(grd), self.locale);
                say(events, &Messages::becomes_irate(&who, self.locale));
            }
            self.arena.actors[grd].is_peaceful = false; // bypass setmangry()
        }
        // if arriving outside guard's temporary corridor, give the guard an
        // extra move to deliver message(s) and to teleport out of and remove
        // that corridor
        if !self.in_fcorridor(grd, self.hero_coord()) {
            let _ = self.gd_move(grd, events);
        }
    }

    /// The guard's line `line` unless the hero is deaf.
    pub(super) fn gd_say_unless_deaf(&self, line: GuardSays, events: &mut Vec<GameEvent>) {
        if !self.deaf() {
            self.gd_say(line, events);
        }
    }
}

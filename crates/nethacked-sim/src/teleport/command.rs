//! The command `^T` (C teleport.c `dotelecmd`, `dotele`), the vault
//! teleporter's jump and the way to a pet.

use crate::spell::SpellKnowledge;
use nethacked_data::mondata::can_teleport;
use nethacked_data::{ItemKindId as K, RoleId};
use nethacked_dungeon::room::rtype::VAULT;
use nethacked_i18n::{Messages, TeleLack};
use nethacked_types::{Coord, TrapType};

use crate::attributes::Attr;
use crate::events::GameEvent;
use crate::mtrap::mintrapflags;
use crate::question::{PositionPurpose, TeleportAfter, TeleportStage};
use crate::u_init::spell_level;
use crate::world::{say, SimulationWorld};

impl SimulationWorld {
    /// C `tele_jump_ok(x1, y1, x2, y2)`: whether a teleport may go from
    /// `from` to `to`.
    // C: teleport.c tele_jump_ok
    pub(crate) fn tele_jump_ok(&self, from: Coord, to: Coord) -> bool {
        // who is in a restricted region can't teleport outside, nor inside from outside
        let dests = [self.level.dndest, self.level.updest];
        let mut closed = dests.into_iter().filter_map(|d| d?.exclude);
        (1..nethacked_types::COLNO).contains(&to.x)
            && to.y < nethacked_types::ROWNO
            && closed.all(|n| n.within(from) == n.within(to))
    }

    /// C `vault_tele()`: into the vault, or anywhere if there is none.
    /// Whether a question for the place is open.
    // C: teleport.c vault_tele
    pub(super) fn vault_tele(&mut self, events: &mut Vec<GameEvent>) -> bool {
        if let Some(c) = self.vault_spot() {
            if self.teleok(c, false, events) {
                self.teleds(c, events);
                return false;
            }
        }
        self.tele(events)
    }

    /// C `croom = search_special(VAULT)` and `somexyspace(croom, &c)`.
    pub(super) fn vault_spot(&mut self) -> Option<Coord> {
        let idx = self.search_special(VAULT)?;
        let croom = *self.svr_room(idx)?;
        self.somexyspace(&croom)
    }

    /// C `tele_to_rnd_pet()`: the hero goes next to a pet of hers picked at
    /// random, if the square there is good.
    // C: teleport.c tele_to_rnd_pet
    pub(crate) fn tele_to_rnd_pet(&mut self, events: &mut Vec<GameEvent>) {
        if self.noteleport_level(self.player_id) {
            return; // impossible()
        }
        let (mut pet, mut cnt) = (None, 0);
        for mon in self.fmon() {
            let m = &self.arena.actors[mon];
            if m.hp > 0 && m.is_tame && m.mon.mstate == 0 {
                cnt += 1;
                if self.rn2(cnt) == 0 {
                    pet = Some(mon);
                }
            }
        }
        let Some(pet) = pet.filter(|p| !self.m_next2u(*p)) else {
            return;
        };
        let at = self.arena.actors[pet].coord;
        let tx = at.x as i64 + i64::from(self.rn2(3)) - 1;
        let ty = at.y as i64 + i64::from(self.rn2(3)) - 1;
        if let Some(c) = (tx >= 1 && ty >= 0)
            .then(|| Coord::new(tx as usize, ty as usize))
            .flatten()
        {
            if self.teleok(c, false, events) {
                self.teleds(c, events);
            }
        }
    }

    /// C `dotelecmd()`, the command `^T`: whether it took time.
    // not modelled: the menu of `m ^T` and wizard mode's choices (interface, M8)
    // C: teleport.c dotelecmd
    pub(crate) fn dotelecmd(&mut self, events: &mut Vec<GameEvent>) -> bool {
        self.dotele(false, events) != 0
    }

    /// C `dotele(break_the_rules)`: by the trap the hero stands on and has
    /// seen, or at will, at the cost of the spell. A trap that asks first
    /// goes on in [`Self::answer_teleport`].
    // C: teleport.c dotele
    pub(crate) fn dotele(&mut self, break_the_rules: bool, events: &mut Vec<GameEvent>) -> i32 {
        let here = self.hero_coord();
        let trap = self.level.traps.get(&here).filter(|t| t.tseen);
        match trap.map(|t| (t.trap_type, t.once)) {
            Some((TrapType::LevelTeleport, _)) => {
                self.ask_teleport(TeleportStage::Trigger, TeleportAfter::Nothing);
                0
            }
            Some((TrapType::Teleport, true)) => {
                say(events, Messages::vault_teleport_once(self.locale));
                self.ask_teleport(TeleportStage::JumpIn, TeleportAfter::Nothing);
                0
            }
            Some((TrapType::Teleport, false)) => {
                let dest = self.level.traps.get(&here).and_then(|t| t.launch);
                self.dotele_by_trap(false, dest, events)
            }
            _ => self.dotele_at_will(break_the_rules, events),
        }
    }

    /// The hero answered `dotele`'s question on a level teleporter.
    // C: teleport.c dotele
    pub(crate) fn dotele_trigger(&mut self, yes: bool, events: &mut Vec<GameEvent>) -> i32 {
        if !yes {
            return self.dotele_at_will(false, events); // a normal teleport
        }
        self.level_tele_trap(self.hero_coord(), mintrapflags::FORCETRAP, events);
        1 // jumping always takes time even if it doesn't work
    }

    /// The hero answered `dotele`'s question on a vault teleporter.
    // C: teleport.c dotele
    pub(crate) fn dotele_jump_in(&mut self, yes: bool, events: &mut Vec<GameEvent>) -> i32 {
        if !yes {
            return self.dotele_at_will(false, events);
        }
        let here = self.hero_coord();
        let dest = self.level.traps.get(&here).and_then(|t| t.launch);
        self.deltrap(here, events);
        self.dotele_by_trap(true, dest, events)
    }

    /// `dotele` with a teleportation trap underfoot.
    // C: teleport.c dotele
    fn dotele_by_trap(
        &mut self,
        trap_once: bool,
        teledest: Option<Coord>,
        events: &mut Vec<GameEvent>,
    ) -> i32 {
        let verb = self.u_locomotion("jump");
        say(
            events,
            &Messages::onto_the_teleportation_trap(&verb, self.locale),
        );
        if !self.next_to_u(events) {
            say(events, Messages::you_shudder(self.locale));
            return 0;
        }
        if trap_once {
            self.vault_tele(events);
        } else if let Some(c) = teledest {
            self.teleds(c, events);
        } else {
            self.move_ctx.travelcc = (0, 0);
            self.tele(events);
        }
        let _ = self.next_to_u(events);
        1
    }

    /// `dotele` without a trap: teleportitis at a level that masters it.
    // C: teleport.c dotele
    fn dotele_at_will(&mut self, break_the_rules: bool, events: &mut Vec<GameEvent>) -> i32 {
        if !break_the_rules {
            let least = if self.role_is(RoleId::Wizard) { 8 } else { 12 };
            let able = self.teleportation();
            let form = self.youmonst_data().is_some_and(can_teleport);
            let castit = !able || (self.hero_level() < least && !form);
            if castit && !self.teleport_by_spell(able, events) {
                return 0;
            }
            if let Some(took) = self.dotele_cost(castit, events) {
                return took;
            }
            if castit {
                self.exercise(Attr::Wis, true, events);
                return self.spelleffects(K::SPE_TELEPORT_AWAY, true, false, events);
            }
        }
        if !self.next_to_u(events) {
            say(events, Messages::you_shudder(self.locale));
            return 0;
        }
        self.move_ctx.travelcc = (0, 0);
        if !self.scrolltele(None, PositionPurpose::TeleportAtWill, events) {
            let _ = self.next_to_u(events);
            self.more_hungry(100, events);
        }
        1
    }

    /// Whether the hero without the knack has a spell of teleport away to
    /// cast (C `castit`); if not, the line that says why.
    // C: part of teleport.c dotele
    fn teleport_by_spell(&mut self, able: bool, events: &mut Vec<GameEvent>) -> bool {
        let known = self.known_spell(K::SPE_TELEPORT_AWAY);
        let fresh = matches!(known, SpellKnowledge::Fresh | SpellKnowledge::GoingStale);
        let castit = fresh && !self.confusion();
        if !castit {
            let knows = known != SpellKnowledge::Unknown;
            say(
                events,
                Messages::cannot_teleport_at_will(able, knows, self.locale),
            );
        }
        castit
    }

    /// `dotele`'s energy: `None` once it is paid (the spell takes its own),
    /// else what the refused command took.
    // C: teleport.c dotele
    fn dotele_cost(&mut self, castit: bool, events: &mut Vec<GameEvent>) -> Option<i32> {
        let def = self.ruleset.item_by_id(K::SPE_TELEPORT_AWAY);
        let energy = 5 * def.map_or(0, spell_level);
        let lack = if self.player_nutrition <= 10 {
            Some(TeleLack::Hunger)
        } else if self.acurr(Attr::Str) < 4 {
            Some(TeleLack::Strength)
        } else {
            (energy > self.player_pw).then_some(TeleLack::Energy)
        };
        if let Some(what) = lack {
            say(
                events,
                &Messages::lacks_to_teleport(what, castit, self.locale),
            );
            return Some(0);
        }
        let line = Messages::falters_from_carrying(self.locale);
        if self.check_capacity_saying(line, events) {
            return Some(1); // this failure in spelleffects() also uses the move
        }
        if !castit {
            self.player_pw -= energy;
        }
        None
    }
}

//! The monster action phase (C `movemon` / `dochug`): which monsters act,
//! and how pets, peacefuls and hostiles spend their move.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_core::engraving::Engraving;
use nethacked_core::pathfinding::DijkstraField;
use nethacked_data::ruleset::MonsterDef;
use nethacked_data::{AiBehavior, MonsterSpeciesId};
use nethacked_i18n::Messages;
use nethacked_types::{AttackType, Buc, Coord, MonsterAbility, MonsterSpell};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

/// What one monster sees of the phase: the hero's square, the field of
/// distances to it, and the engraving under the hero.
struct Phase<'a> {
    pc: Coord,
    field: &'a DijkstraField,
    engraving: Option<&'a Engraving>,
}

impl SimulationWorld {
    /// One monster action phase: pets, peacefuls and hostiles move by
    /// descending (or, when fleeing, ascending) a distance field to the hero.
    ///
    /// Movement follows C `mfndpos` (mon.c:2250-2257): no diagonal step into
    /// or out of a door that is not broken or empty (doorway), via
    /// [`SimulationWorld::can_step`] as the edge predicate of every field,
    /// descent and ascent, and as a filter on peaceful random steps. Melee is
    /// not restricted: an adjacent monster attacks diagonally across a doorway.
    pub(crate) fn step_monsters(&mut self) -> Vec<GameEvent> {
        let mut events = Vec::new();
        let player_coord = self
            .arena
            .actors
            .get(self.player_id)
            .filter(|p| !p.is_dead)
            .map(|p| p.coord);
        let Some(pc) = player_coord else {
            return events;
        };
        let field = DijkstraField::compute_with_edges(
            pc,
            |c| self.level.is_passable(c),
            |a, b| self.can_step(a, b),
        );
        let engraving = self.level.get_engraving(pc).cloned();
        let phase = Phase {
            pc,
            field: &field,
            engraving: engraving.as_ref(),
        };
        // C mon.c movemon: the chain `fmon`, newest first
        let mon_ids: Vec<ActorId> = self
            .fmon()
            .into_iter()
            .filter(|id| self.arena.actors.get(*id).is_some_and(|a| !a.is_dead))
            .collect();
        for mon_id in mon_ids {
            if self
                .arena
                .actors
                .get(self.player_id)
                .is_none_or(|hero| hero.is_dead || hero.hp == 0)
            {
                break;
            }
            if self.vision.full_recalc {
                self.vision_recalc(); // C mon.c:1258
            }
            if let Some(mon) = self.spend_monster_move(mon_id) {
                self.monster_turn(mon_id, mon, &phase, &mut events);
            }
        }
        if self.any_light_source() {
            self.vision.full_recalc = true; // C mon.c:1332, a light has moved
        }
        events
    }

    /// A live monster with a full move spends it; its record after spending.
    fn spend_monster_move(&mut self, mon_id: ActorId) -> Option<ActorRecord> {
        let actor = self.arena.actors.get_mut(mon_id)?;
        if actor.is_dead || actor.hp == 0 || actor.movement < nethacked_core::energy::NORMAL_SPEED {
            return None;
        }
        // Spend before every AI branch, including stationary/fleeing actors.
        actor.movement -= nethacked_core::energy::NORMAL_SPEED;
        let mon = self.arena.actors.get(mon_id).cloned()?;
        (!mon.is_dead).then_some(mon)
    }

    /// One monster's move: fleeing, then pet, peaceful or hostile AI.
    fn monster_turn(
        &mut self,
        mon_id: ActorId,
        mut mon: ActorRecord,
        phase: &Phase,
        events: &mut Vec<GameEvent>,
    ) {
        // C monmove.c:744-749: every fleeing monster draws rn2(40)
        // before teleport eligibility/restrictions, even when injured.
        if mon.is_fleeing
            && self.rn2(40) == 0
            && self.ruleset.monster_for_actor(&mon).is_some_and(|def| {
                def.has_flag("tport") && def.id != Some(MonsterSpeciesId::WIZARD_OF_YENDOR)
            })
            && !self.level.no_teleport
        {
            self.teleport_theft_attacker(mon_id, events);
            return; // teleportation consumes the monster's turn
        }
        // C monmove.c:757-760: untimed fleeing can regain courage at
        // full HP; the new state otherwise drives the existing retreat AI.
        if mon.is_fleeing && mon.hp == mon.max_hp && self.rn2(25) == 0 {
            mon.is_fleeing = false;
            self.arena.actors.get_mut(mon_id).unwrap().is_fleeing = false;
        }
        if mon.is_fleeing {
            // C mfndpos (mon.c:2250-2257) binds a fleeing monster too.
            let can_step = |a, b| self.can_step(a, b);
            if let Some(to) = phase.field.steepest_ascent_by(mon.coord, can_step) {
                if self.level.is_passable(to) && self.actor_at(to).is_none() {
                    self.move_monster(mon_id, mon.coord, to, events);
                }
            }
            return;
        }
        if mon.is_tame {
            self.pet_turn(mon_id, &mon, phase, events);
            return;
        }
        let rs = std::sync::Arc::clone(&self.ruleset);
        let archetype = rs.monster_for_actor(&mon);
        if mon.is_peaceful {
            self.peaceful_wanders(mon_id, &mon, archetype, phase.pc, events);
            return;
        }
        self.hostile_turn(mon_id, &mon, archetype, phase, events);
    }

    /// `mon_id` moves from `from` to `to`.
    fn move_monster(
        &mut self,
        mon_id: ActorId,
        from: Coord,
        to: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        if let Some(m) = self.arena.actors.get_mut(mon_id) {
            m.coord = to;
        }
        events.push(GameEvent::ActorMoved {
            actor: mon_id,
            from,
            to,
        });
    }

    /// A hostile (not tame, not peaceful) monster next to `c`, if any.
    fn hostile_next_to(&self, c: Coord) -> Option<ActorId> {
        c.neighbors().into_iter().find_map(|adj| {
            self.actor_at(adj).filter(|&other_id| {
                other_id != self.player_id
                    && !self
                        .arena
                        .actors
                        .get(other_id)
                        .map(|a| a.is_tame || a.is_peaceful)
                        .unwrap_or(false)
            })
        })
    }

    /// Companion pet AI: defend the hero, fight an adjacent hostile, or keep
    /// within two squares of the hero.
    fn pet_turn(
        &mut self,
        mon_id: ActorId,
        mon: &ActorRecord,
        phase: &Phase,
        events: &mut Vec<GameEvent>,
    ) {
        let adjacent_hostile = self.hostile_next_to(mon.coord);
        // Tactical Co-op Priority: check if hostile directly threatens hero
        let threatening_hero = self.hostile_next_to(phase.pc);
        let goal = nethacked_core::choose_pet_goal(threatening_hero.or(adjacent_hostile), None);
        match goal {
            nethacked_core::PetGoal::AttackHostile(enemy) => {
                let defends_hero = threatening_hero == Some(enemy);
                self.pet_attacks(mon_id, mon, enemy, defends_hero, phase.pc, events);
            }
            _ => {
                if mon.coord.chebyshev_distance(phase.pc) > 2 {
                    if let Some(next_c) = phase
                        .field
                        .steepest_descent_by(mon.coord, |a, b| self.can_step(a, b))
                    {
                        self.pet_steps(mon_id, mon, next_c, events);
                    }
                }
            }
        }
    }

    /// The pet fights `enemy` when adjacent, else steps towards it.
    fn pet_attacks(
        &mut self,
        mon_id: ActorId,
        mon: &ActorRecord,
        enemy: ActorId,
        defends_hero: bool,
        pc: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        let enemy_coord = self.arena.actors.get(enemy).map(|a| a.coord).unwrap_or(pc);
        if mon.coord.chebyshev_distance(enemy_coord) <= 1 {
            let enemy_name = self
                .arena
                .actors
                .get(enemy)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "monster".into());
            if defends_hero {
                events.push(GameEvent::LogMessage {
                    text: Messages::pet_defends_hero(&mon.name, &enemy_name, self.locale),
                });
            }
            events.extend(self.resolve_combat(mon_id, enemy));
            return;
        }
        let threat_field = DijkstraField::compute_with_edges(
            enemy_coord,
            |c| self.level.is_passable(c),
            |a, b| self.can_step(a, b),
        );
        if let Some(step_c) =
            threat_field.steepest_descent_by(mon.coord, |a, b| self.can_step(a, b))
        {
            self.pet_steps(mon_id, mon, step_c, events);
        }
    }

    /// The pet steps to `to` unless a cursed object lies there (it whimpers)
    /// or the square is blocked.
    fn pet_steps(
        &mut self,
        mon_id: ActorId,
        mon: &ActorRecord,
        to: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        let bucs: Vec<Buc> = self
            .arena
            .items_at_floor(to)
            .iter()
            .filter_map(|&id| self.arena.items.get(id).map(|it| it.buc))
            .collect();
        if !nethacked_core::pet_tile_steppable(&bucs) {
            events.push(GameEvent::LogMessage {
                text: Messages::pet_whimpers_at_cursed(&mon.name, self.locale),
            });
        } else if self.level.is_passable(to) && self.actor_at(to).is_none() {
            self.move_monster(mon_id, mon.coord, to, events);
        }
    }

    /// Peaceful monsters do not attack or approach the hero; a mobile one
    /// steps to a random free neighbour. Stationary monsters (shopkeepers,
    /// priests, watchmen, quest leaders/guardians) stay put.
    fn peaceful_wanders(
        &mut self,
        mon_id: ActorId,
        mon: &ActorRecord,
        archetype: Option<&MonsterDef>,
        pc: Coord,
        events: &mut Vec<GameEvent>,
    ) {
        let is_stationary = archetype
            .map(|a| a.ai_behavior == AiBehavior::Stationary)
            .unwrap_or(false)
            || mon.name == "shopkeeper"
            || mon.name == "priest";
        if is_stationary {
            return;
        }
        let free: Vec<Coord> = mon
            .coord
            .neighbors()
            .into_iter()
            .filter(|&c| {
                c != pc
                    && self.level.is_passable(c)
                    && self.actor_at(c).is_none()
                    && self.can_step(mon.coord, c)
            })
            .collect();
        if !free.is_empty() {
            let idx = self.rn2(free.len() as u32) as usize;
            self.move_monster(mon_id, mon.coord, free[idx], events);
        }
    }

    /// A hostile monster: its special attacks, then melee when adjacent,
    /// else a step along the field.
    fn hostile_turn(
        &mut self,
        mon_id: ActorId,
        mon: &ActorRecord,
        archetype: Option<&MonsterDef>,
        phase: &Phase,
        events: &mut Vec<GameEvent>,
    ) {
        let (acted_special, melee_spells) =
            self.monster_specials(mon_id, mon, archetype, phase.pc, events);
        if acted_special {
            return;
        }
        // monmove.c:754-755: a reflected gaze can kill Medusa.
        if self.arena.actors.get(mon_id).is_none_or(|m| m.is_dead) {
            return;
        }
        if mon.coord.chebyshev_distance(phase.pc) == 1 {
            self.hostile_adjacent(mon_id, mon, phase, melee_spells, events);
        } else {
            // Dijkstra metric gradient step: flee if low on HP
            let should_flee = mon.hp <= (mon.max_hp / 3).max(1);
            let can_step = |a, b| self.can_step(a, b);
            let target_opt = if should_flee {
                phase.field.steepest_ascent_by(mon.coord, can_step)
            } else {
                phase.field.steepest_descent_by(mon.coord, can_step)
            };
            if let Some(nc) = target_opt {
                if self.level.is_passable(nc) && self.actor_at(nc).is_none() {
                    self.move_monster(mon_id, mon.coord, nc, events);
                }
            }
        }
    }

    /// Breath, gaze and spells before the melee phase. Returns whether one of
    /// them was the monster's action, and the spells an adjacent caster casts
    /// after its melee.
    fn monster_specials(
        &mut self,
        mon_id: ActorId,
        mon: &ActorRecord,
        archetype: Option<&MonsterDef>,
        pc: Coord,
        events: &mut Vec<GameEvent>,
    ) -> (bool, Vec<MonsterSpell>) {
        // C mattacku AT_BREA (mhitu.c:873): ranged only (`range2`), via breamm.
        if let Some(breath) =
            archetype.and_then(|arch| arch.attacks.iter().find(|a| a.at == AttackType::Breath))
        {
            if self.monster_ranged_breath(mon_id, mon, breath, pc, events) {
                return (true, Vec::new());
            }
        }
        let adjacent = mon.coord.chebyshev_distance(pc) == 1;
        // Spells of an adjacent caster are its AT_MAGC slot(s) in the
        // same mattacku round (`castmu`, mhitu.c:926-931): every
        // C caster lists its hand-to-hand slot(s) first, so they are
        // cast after the melee below.
        let mut melee_spells: Vec<MonsterSpell> = Vec::new();
        for ability in &mon.abilities {
            match *ability {
                MonsterAbility::Gaze { gaze } => {
                    if has_attack(archetype, AttackType::Gaze)
                        && mon.coord.chebyshev_distance(pc) <= 4
                        && self.is_line_clear(mon.coord, pc)
                    {
                        // C m_respond_medusa (mon.c:4109-4118) runs in
                        // dochug before the move/attack phases
                        // (monmove.c:753): the gaze is not the
                        // monster's action, mattacku still follows.
                        self.monster_gazes(mon_id, &mon.name, gaze, events);
                        break;
                    }
                }
                MonsterAbility::Spellcaster {
                    spell,
                    cooldown_turns,
                } if self.spell_due(archetype, mon, cooldown_turns, pc) => {
                    if adjacent {
                        melee_spells.push(spell);
                    } else if self.cast_monster_spell(mon, spell, events) {
                        return (true, melee_spells);
                    }
                }
                // Breath is driven by the archetype's AT_BREA entry above
                // (C dice); a Breath ability alone (e.g. on an old save) is
                // not a C attack and does nothing.
                MonsterAbility::Breath { .. } | MonsterAbility::Spellcaster { .. } => {}
            }
        }
        (false, melee_spells)
    }

    /// A spellcaster's spell is due: an AT_MAGC attack, its cooldown turn,
    /// and the hero within six squares.
    fn spell_due(
        &self,
        archetype: Option<&MonsterDef>,
        mon: &ActorRecord,
        cooldown_turns: u32,
        pc: Coord,
    ) -> bool {
        has_attack(archetype, AttackType::Magic)
            && cooldown_turns > 0
            && self.scheduler.turn % (cooldown_turns as u64) == 0
            && mon.coord.chebyshev_distance(pc) <= 6
    }

    /// An adjacent hostile: Elbereth repels it, else it attacks in melee and
    /// casts its AT_MAGC slot(s) of the same round.
    fn hostile_adjacent(
        &mut self,
        mon_id: ActorId,
        mon: &ActorRecord,
        phase: &Phase,
        melee_spells: Vec<MonsterSpell>,
        events: &mut Vec<GameEvent>,
    ) {
        // C onscary (monmove.c:240-302): `@`-class, unique, shopkeeper,
        // blind and peaceful monsters ignore a written Elbereth.
        if self.elbereth_scares(mon, phase.engraving) {
            // Monster repelled by Elbereth! Cannot attack, forced to retreat!
            events.push(GameEvent::LogMessage {
                text: format!(
                    "{} is repelled by the sacred ward of Elbereth and retreats!",
                    mon.name
                ),
            });
            if let Some(flee_c) = phase
                .field
                .steepest_ascent_by(mon.coord, |a, b| self.can_step(a, b))
            {
                if self.level.is_passable(flee_c) && self.actor_at(flee_c).is_none() {
                    self.move_monster(mon_id, mon.coord, flee_c, events);
                }
            }
            return;
        }
        // Monster is adjacent to player -> Melee Attack
        let (combat_events, attacker_done) = self.resolve_monster_attacks(mon_id, self.player_id);
        events.extend(combat_events);
        // Then the AT_MAGC slot(s) of the same round (castmu).
        let hero_alive = self
            .arena
            .actors
            .get(self.player_id)
            .is_some_and(|p| !p.is_dead);
        if hero_alive && !attacker_done {
            for spell in melee_spells {
                if self.cast_monster_spell(mon, spell, events) {
                    break;
                }
            }
        }
    }
}

/// An ability acts only when the C attack list has the matching attack type
/// (actors without an archetype keep their abilities).
fn has_attack(archetype: Option<&MonsterDef>, at: AttackType) -> bool {
    archetype.is_none_or(|arch| arch.attacks.iter().any(|a| a.at == at))
}

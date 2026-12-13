//! Today's attacks of a monster against the hero (breath, gaze, spells and
//! melee), which the stub `mattacku` runs until M5b ports C mhitu.c. The old
//! turn of the monsters, with its field of distances, is gone (T2): C's turn
//! is in `mturn/`.

use nethacked_arena::{ActorId, ActorRecord};
use nethacked_data::ruleset::MonsterDef;
use nethacked_types::{AttackType, Coord, MonsterAbility, MonsterSpell};

use crate::events::GameEvent;
use crate::world::SimulationWorld;

impl SimulationWorld {
    /// Today's attack of `mon` on the hero: its breath, gaze or spell from
    /// afar, else, next to the square where it takes her to be, melee and
    /// the spells of the same round. C's `range2` and `foundyou`: it strikes
    /// only where it takes her to be, and hurts her only there.
    // not modelled: wildmiss, the blow at the wrong square (M5b)
    // C: mhitu.c mattacku
    pub(crate) fn todays_attack_on_hero(
        &mut self,
        mon: ActorId,
        events: &mut Vec<GameEvent>,
    ) -> bool {
        let Some(m) = self.arena.actors.get(mon).cloned() else {
            return true;
        };
        let rs = std::sync::Arc::clone(&self.ruleset);
        let archetype = rs.monster_for_actor(&m);
        let pc = self.hero_coord();
        let (acted, melee_spells) = self.monster_specials(mon, &m, archetype, pc, events);
        let dead = |w: &Self| {
            w.arena
                .actors
                .get(mon)
                .is_none_or(|m| m.is_dead || m.hp == 0)
        };
        if acted || dead(self) {
            return dead(self);
        }
        let mux = self.mux(mon);
        let range2 = !self.monnear(mon, mux);
        let foundyou = mux == pc;
        if range2 || !foundyou || m.coord.chebyshev_distance(pc) != 1 {
            return false;
        }
        let (round, attacker_done) = self.resolve_monster_attacks(mon, self.player_id);
        events.extend(round);
        // then the AT_MAGC slot(s) of the same round (castmu)
        let hero_alive = self
            .arena
            .actors
            .get(self.player_id)
            .is_some_and(|p| !p.is_dead);
        if hero_alive && !attacker_done {
            for spell in melee_spells {
                if self.cast_monster_spell(&m, spell, events) {
                    break;
                }
            }
        }
        dead(self)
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
                        self.monster_gazes(mon_id, gaze, events);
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
}

/// An ability acts only when the C attack list has the matching attack type
/// (actors without an archetype keep their abilities).
fn has_attack(archetype: Option<&MonsterDef>, at: AttackType) -> bool {
    archetype.is_none_or(|arch| arch.attacks.iter().any(|a| a.at == at))
}

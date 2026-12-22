//! The fallible form of the ports, and the adapter from the infallible ones.

use super::*;

/// Borrowed adapter from the existing infallible ports.
pub struct InfalliblePort<'a, T>(pub &'a mut T);

pub trait TryObjectFacts<E> {
    fn carried(&self, actor: ActorId) -> Result<Vec<ItemId>, E>;
    fn object(&self, id: ItemId) -> Result<Option<SelectedObject>, E>;
}
impl<T: ObjectFacts> TryObjectFacts<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn carried(&self, actor: ActorId) -> Result<Vec<ItemId>, std::convert::Infallible> {
        Ok(self.0.carried(actor))
    }
    fn object(&self, id: ItemId) -> Result<Option<SelectedObject>, std::convert::Infallible> {
        Ok(self.0.object(id))
    }
}

pub trait TryObjects<E>: TryObjectFacts<E> {
    fn source_charge_policy(&self) -> bool {
        false
    }
    /// Whether the algorithm itself samples the source wrest draw
    /// (`rn2(WAND_WREST_CHANCE)`, zap.c:2516) and resolves the signed charge
    /// for every valid wand, instead of delegating to [`Self::charge_attempt`].
    /// Only the infallible production adapter opts in; it is effective only
    /// together with [`Self::source_charge_policy`]. Default: delegate.
    fn prescribes_charge_draw(&self) -> bool {
        false
    }
    fn charge_attempt(
        &mut self,
        _id: ItemId,
        _spe: i8,
        _supported: bool,
    ) -> Result<Option<nethacked_core::artifacts_wands::WandChargeAttempt>, E> {
        Ok(None)
    }
    fn spend_positive_charge(&mut self, id: ItemId, remaining: i8) -> Result<(), E>;
    fn insert_generated(&mut self, item: ItemRecord) -> Result<ItemId, E>;
    /// See [`Objects::defers_kill_drops`]. Default: the effect makes them.
    fn defers_kill_drops(&self) -> bool {
        false
    }
    /// See [`Objects::defer_kill_drop`]. Default: no-op.
    fn defer_kill_drop(&mut self, _drop: KillDrop) -> Result<(), E> {
        Ok(())
    }
    fn timer_target_exists(&self, target: ObjectTimerTarget) -> Result<bool, E>;
    fn frozen(&self, id: ItemId) -> Result<bool, E>;
    /// See [`Objects::backfire_policy`]. Default: no backfire on this route.
    fn backfire_policy(&self) -> bool {
        false
    }
    /// See [`Objects::unpaid_usage`]. Default: no shop billing on this route.
    fn unpaid_usage(&self, _id: ItemId) -> Result<Option<UnpaidUsage>, E> {
        Ok(None)
    }
    /// See [`Objects::record_usage_debit`]. Default: no-op.
    fn record_usage_debit(&mut self, _shopkeeper: ActorId, _amount: i64) -> Result<(), E> {
        Ok(())
    }
}
impl<T: Objects> TryObjects<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn source_charge_policy(&self) -> bool {
        self.0.source_charge_policy()
    }
    fn prescribes_charge_draw(&self) -> bool {
        true
    }
    fn backfire_policy(&self) -> bool {
        self.0.backfire_policy()
    }
    fn unpaid_usage(&self, id: ItemId) -> Result<Option<UnpaidUsage>, std::convert::Infallible> {
        Ok(self.0.unpaid_usage(id))
    }
    fn record_usage_debit(
        &mut self,
        shopkeeper: ActorId,
        amount: i64,
    ) -> Result<(), std::convert::Infallible> {
        self.0.record_usage_debit(shopkeeper, amount);
        Ok(())
    }
    fn spend_positive_charge(
        &mut self,
        id: ItemId,
        remaining: i8,
    ) -> Result<(), std::convert::Infallible> {
        self.0.spend_positive_charge(id, remaining);
        Ok(())
    }
    fn insert_generated(&mut self, item: ItemRecord) -> Result<ItemId, std::convert::Infallible> {
        Ok(self.0.insert_generated(item))
    }
    fn defers_kill_drops(&self) -> bool {
        self.0.defers_kill_drops()
    }
    fn defer_kill_drop(&mut self, drop: KillDrop) -> Result<(), std::convert::Infallible> {
        self.0.defer_kill_drop(drop);
        Ok(())
    }
    fn timer_target_exists(
        &self,
        target: ObjectTimerTarget,
    ) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.timer_target_exists(target))
    }
    fn frozen(&self, id: ItemId) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.frozen(id))
    }
}

pub trait TryActors<E> {
    fn actor(&self, id: ActorId) -> Result<Option<ActorRecord>, E>;
    fn at(&self, coord: Coord) -> Result<Option<ActorId>, E>;
    fn damage(&mut self, id: ActorId, damage: u32) -> Result<Option<bool>, E>;
    fn polymorph(&mut self, id: ActorId, definition: &MonsterDef) -> Result<(), E>;
    fn make_hostile(&mut self, id: ActorId) -> Result<(), E>;
    fn guardians(
        &self,
        name: &str,
        include_sound: bool,
        ruleset: &Ruleset,
    ) -> Result<Vec<ActorId>, E>;
    fn gain_level(&mut self, id: ActorId, hp: u32, level: u32) -> Result<(), E>;
    fn genocided(&self, name: &str, glyph: char) -> Result<bool, E>;
    /// Acquire a pure genocide predicate at the factory call site. The returned
    /// predicate must use observed facts only, without authority calls, draws or effects.
    /// This keeps the data factories' pure `gone` callbacks separate from
    /// fallible authority acquisition. No predicate is retained across calls.
    fn genocide_filter(&self) -> Result<impl Fn(&str, char) -> bool + '_, E>;
}
impl<T: Actors> TryActors<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn actor(&self, id: ActorId) -> Result<Option<ActorRecord>, std::convert::Infallible> {
        Ok(self.0.actor(id))
    }
    fn at(&self, coord: Coord) -> Result<Option<ActorId>, std::convert::Infallible> {
        Ok(self.0.at(coord))
    }
    fn damage(
        &mut self,
        id: ActorId,
        damage: u32,
    ) -> Result<Option<bool>, std::convert::Infallible> {
        Ok(self.0.damage(id, damage))
    }
    fn polymorph(
        &mut self,
        id: ActorId,
        definition: &MonsterDef,
    ) -> Result<(), std::convert::Infallible> {
        self.0.polymorph(id, definition);
        Ok(())
    }
    fn make_hostile(&mut self, id: ActorId) -> Result<(), std::convert::Infallible> {
        self.0.make_hostile(id);
        Ok(())
    }
    fn guardians(
        &self,
        name: &str,
        include_sound: bool,
        ruleset: &Ruleset,
    ) -> Result<Vec<ActorId>, std::convert::Infallible> {
        Ok(self.0.guardians(name, include_sound, ruleset))
    }
    fn gain_level(
        &mut self,
        id: ActorId,
        hp: u32,
        level: u32,
    ) -> Result<(), std::convert::Infallible> {
        self.0.gain_level(id, hp, level);
        Ok(())
    }
    fn genocided(&self, name: &str, glyph: char) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.genocided(name, glyph))
    }
    fn genocide_filter(
        &self,
    ) -> Result<impl Fn(&str, char) -> bool + '_, std::convert::Infallible> {
        Ok(|name: &str, glyph: char| self.0.genocided(name, glyph))
    }
}

pub trait TryWorldClock<E> {
    fn turn(&self) -> Result<u64, E>;
}
impl<T: WorldClock> TryWorldClock<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn turn(&self) -> Result<u64, std::convert::Infallible> {
        Ok(self.0.turn())
    }
}

pub trait TryClock<E>: TryWorldClock<E> {
    fn hero_act(&mut self) -> Result<(), E>;
    fn start_corpse_timer(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
        objects: &mut impl TryObjects<E>,
    ) -> Result<Result<u64, ObjectTimerError>, E>;
    fn cancel_corpse_timers(&mut self, target: ObjectTimerTarget) -> Result<(), E>;
}
impl<T: Clock> TryClock<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn hero_act(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.hero_act();
        Ok(())
    }
    fn start_corpse_timer(
        &mut self,
        target: ObjectTimerTarget,
        kind: ObjectTimerKind,
        due: Option<u64>,
        objects: &mut impl TryObjects<std::convert::Infallible>,
    ) -> Result<Result<u64, ObjectTimerError>, std::convert::Infallible> {
        Ok(self
            .0
            .start_corpse_timer(target, kind, due, &LegacyObjects(objects)))
    }
    fn cancel_corpse_timers(
        &mut self,
        target: ObjectTimerTarget,
    ) -> Result<(), std::convert::Infallible> {
        self.0.cancel_corpse_timers(target);
        Ok(())
    }
}

pub trait TryHeroFacts<E> {
    fn role_name(&self) -> Result<&str, E>;
    fn alignment_record(&self) -> Result<i32, E>;
}
impl<T: HeroFacts> TryHeroFacts<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn role_name(&self) -> Result<&str, std::convert::Infallible> {
        Ok(self.0.role_name())
    }
    fn alignment_record(&self) -> Result<i32, std::convert::Infallible> {
        Ok(self.0.alignment_record())
    }
}

pub trait TryHero<E>: TryHeroFacts<E> {
    fn polymorphed(&self) -> Result<bool, E>;
    fn adjust_alignment(&mut self, delta: i32, limit: i32) -> Result<(), E>;
    fn record_kill(&mut self) -> Result<(), E>;
    fn quest_leader_killed(&self) -> Result<bool, E>;
    fn quest_progress(&self) -> Result<QuestProgress, E>;
    fn mark_quest_leader_killed(&mut self) -> Result<(), E>;
    fn defeat_quest_nemesis(&mut self) -> Result<(), E>;
    fn adjust_favor(&mut self, delta: i32) -> Result<(), E>;
    fn adjust_luck(&mut self, delta: i32) -> Result<(), E>;
    fn clear_divine_protection(&mut self) -> Result<(), E>;
    fn credit_experience(&mut self, experience: u64) -> Result<(), E>;
    fn experience(&self) -> Result<u64, E>;
    fn level_max(&self) -> Result<u32, E>;
    fn constitution(&self) -> Result<i32, E>;
    fn record_level_gain(
        &mut self,
        from: u32,
        hp: i32,
        energy: i32,
        experience: u64,
    ) -> Result<(), E>;
    /// See [`Hero::overtaxed`]. Default: never overtaxed on this route.
    fn overtaxed(&self) -> Result<bool, E> {
        Ok(false)
    }
    /// See [`Hero::wisdom_exercise`]. Default: `None`.
    fn wisdom_exercise(&self) -> Result<Option<i32>, E> {
        Ok(None)
    }
    /// See [`Hero::exercise_wisdom`]. Default: no-op.
    fn exercise_wisdom(&mut self, _gained: bool) -> Result<(), E> {
        Ok(())
    }
    /// See [`Hero::hallucinating`]. Default: never hallucinating.
    fn hallucinating(&self) -> Result<bool, E> {
        Ok(false)
    }
    /// See [`Hero::wand_of_nothing_dir`]. Default: `None`.
    fn wand_of_nothing_dir(&self) -> Result<Option<WandDir>, E> {
        Ok(None)
    }
}
impl<T: Hero> TryHero<std::convert::Infallible> for InfalliblePort<'_, T> {
    fn polymorphed(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.polymorphed())
    }
    fn adjust_alignment(&mut self, delta: i32, limit: i32) -> Result<(), std::convert::Infallible> {
        self.0.adjust_alignment(delta, limit);
        Ok(())
    }
    fn record_kill(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.record_kill();
        Ok(())
    }
    fn quest_leader_killed(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.quest_leader_killed())
    }
    fn quest_progress(&self) -> Result<QuestProgress, std::convert::Infallible> {
        Ok(self.0.quest_progress())
    }
    fn mark_quest_leader_killed(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.mark_quest_leader_killed();
        Ok(())
    }
    fn defeat_quest_nemesis(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.defeat_quest_nemesis();
        Ok(())
    }
    fn adjust_favor(&mut self, delta: i32) -> Result<(), std::convert::Infallible> {
        self.0.adjust_favor(delta);
        Ok(())
    }
    fn adjust_luck(&mut self, delta: i32) -> Result<(), std::convert::Infallible> {
        self.0.adjust_luck(delta);
        Ok(())
    }
    fn clear_divine_protection(&mut self) -> Result<(), std::convert::Infallible> {
        self.0.clear_divine_protection();
        Ok(())
    }
    fn credit_experience(&mut self, experience: u64) -> Result<(), std::convert::Infallible> {
        self.0.credit_experience(experience);
        Ok(())
    }
    fn experience(&self) -> Result<u64, std::convert::Infallible> {
        Ok(self.0.experience())
    }
    fn level_max(&self) -> Result<u32, std::convert::Infallible> {
        Ok(self.0.level_max())
    }
    fn constitution(&self) -> Result<i32, std::convert::Infallible> {
        Ok(self.0.constitution())
    }
    fn record_level_gain(
        &mut self,
        from: u32,
        hp: i32,
        energy: i32,
        experience: u64,
    ) -> Result<(), std::convert::Infallible> {
        self.0.record_level_gain(from, hp, energy, experience);
        Ok(())
    }
    fn overtaxed(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.overtaxed())
    }
    fn wisdom_exercise(&self) -> Result<Option<i32>, std::convert::Infallible> {
        Ok(self.0.wisdom_exercise())
    }
    fn exercise_wisdom(&mut self, gained: bool) -> Result<(), std::convert::Infallible> {
        self.0.exercise_wisdom(gained);
        Ok(())
    }
    fn hallucinating(&self) -> Result<bool, std::convert::Infallible> {
        Ok(self.0.hallucinating())
    }
    fn wand_of_nothing_dir(&self) -> Result<Option<WandDir>, std::convert::Infallible> {
        Ok(self.0.wand_of_nothing_dir())
    }
}

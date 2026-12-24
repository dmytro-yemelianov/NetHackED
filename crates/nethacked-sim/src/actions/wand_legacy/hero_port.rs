//! The `Hero` port of the selected wand, over the world's progress record.

use super::*;

pub(super) struct LegacyHero<'a> {
    pub(super) polymorphed: bool,
    pub(super) preflight: ZapPreflight,
    pub(super) role_name: &'a str,
    pub(super) alignment: &'a mut i32,
    pub(super) conducts: &'a mut ConductTracker,
    pub(super) quest: &'a mut QuestState,
    /// C `u.ugangr`: a lost favour of `n` is `u.ugangr += n`.
    pub(super) ugangr: &'a mut i32,
    pub(super) luck: &'a mut i32,
    pub(super) protection: &'a mut u32,
    pub(super) progress: &'a mut HeroProgress,
    pub(super) power: &'a mut u32,
    pub(super) max_power: &'a mut u32,
}
impl HeroFacts for LegacyHero<'_> {
    fn role_name(&self) -> &str {
        self.role_name
    }
    fn alignment_record(&self) -> i32 {
        *self.alignment
    }
}
impl Hero for LegacyHero<'_> {
    fn polymorphed(&self) -> bool {
        self.polymorphed
    }
    fn adjust_alignment(&mut self, delta: i32, limit: i32) {
        *self.alignment = nethacked_core::adjalign(*self.alignment, delta, limit);
    }
    fn record_kill(&mut self) {
        nethacked_core::conducts::record_kill(self.conducts);
    }
    fn quest_leader_killed(&self) -> bool {
        self.quest.killed_leader
    }
    fn quest_progress(&self) -> QuestProgress {
        self.quest.progress
    }
    fn mark_quest_leader_killed(&mut self) {
        self.quest.killed_leader = true;
    }
    fn defeat_quest_nemesis(&mut self) {
        nethacked_core::nemesis_dies(self.quest);
    }
    fn adjust_favor(&mut self, delta: i32) {
        *self.ugangr = (*self.ugangr - delta).max(0);
    }
    fn adjust_luck(&mut self, delta: i32) {
        *self.luck = nethacked_core::mines::clamp_luck(*self.luck + delta);
    }
    fn clear_divine_protection(&mut self) {
        *self.protection = 0;
    }
    fn credit_experience(&mut self, experience: u64) {
        crate::end::more_experienced(self.progress, experience, 0);
    }
    fn experience(&self) -> u64 {
        self.progress.exp
    }
    fn level_max(&self) -> u32 {
        self.progress.level_max
    }
    fn constitution(&self) -> i32 {
        self.progress.attr_base[crate::progress::A_CON]
    }
    fn record_level_gain(&mut self, from: u32, hp: i32, energy: i32, experience: u64) {
        let idx = from as usize;
        if self.progress.hp_increments.len() <= idx {
            self.progress.hp_increments.resize(idx + 1, 0);
            self.progress.en_increments.resize(idx + 1, 0);
        }
        self.progress.hp_increments[idx] = hp;
        self.progress.en_increments[idx] = energy;
        *self.max_power = self.max_power.saturating_add(energy as u32);
        *self.power = self.power.saturating_add(energy as u32);
        self.progress.exp = experience;
        self.progress.level_max = self.progress.level_max.max(from + 1);
    }
    fn overtaxed(&self) -> bool {
        self.preflight.overtaxed
    }
    fn wisdom_exercise(&self) -> Option<i32> {
        can_exercise_wisdom(self.progress).then_some(self.preflight.wisdom)
    }
    fn exercise_wisdom(&mut self, gained: bool) {
        usage_fee_wisdom_gain(self.progress, gained);
    }
    fn hallucinating(&self) -> bool {
        self.preflight.hallucinating
    }
    fn wand_of_nothing_dir(&self) -> Option<WandDir> {
        self.preflight.nothing_dir
    }
}

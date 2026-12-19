//! What a mind flayer's meal makes the hero forget: C spell.c `losespells`
//! and weapon.c `drain_weapon_skill`.

use nethacked_core::skills::{practice_needed_to_advance, prev_level, slots_required};
use nethacked_i18n::Messages;
use nethacked_types::{Skill, SkillLevel};

use crate::events::GameEvent;
use crate::world::{say, SimulationWorld};
use crate::Attr;

impl SimulationWorld {
    /// C `losespells()`: the hero forgets from none to all of her known
    /// spells (the worse of two rolls when confused, fewer with good
    /// Luck), each chosen with equal odds; a forgotten spell's retention
    /// becomes zero and abuses Wisdom.
    // C: spell.c losespells
    pub(crate) fn losespells(&mut self, events: &mut Vec<GameEvent>) {
        // not modelled: svc.context.spbook, a book being read; the engine
        // has no study time (identify/by_read.rs study_book)
        let n = self.known_spells.len() as u32;
        let mut nzap = self.rn2(n + 1);
        // C Confusion
        if self.hero.afflictions.transient.confused > 0 {
            nzap = nzap.max(self.rn2(n + 1));
        }
        // good Luck might ameliorate spell loss
        if nzap > 1 && self.rnl(7) == 0 {
            nzap = self.rnd(nzap);
        }
        let mut i = 0;
        while nzap > 0 {
            // overall, exactly nzap entries are affected
            if self.rn2(n - i) < nzap {
                // lose access to spell [i]; forget_single_object is #if 0 in C
                self.known_spells[i as usize].1 = 0;
                self.exercise(Attr::Wis, false, events); // and abuse wisdom
                nzap -= 1;
            }
            i += 1;
        }
    }

    /// C `drain_weapon_skill(n)`: `n` times, a random advanced skill
    /// drops one level, refunds its slots and has its practice cut to
    /// fit; then "You forget [some of ]your training in <skill>." for each.
    // C: weapon.c drain_weapon_skill
    pub(crate) fn drain_weapon_skill(&mut self, n: i32, events: &mut Vec<GameEvent>) {
        let mut drained = Vec::new();
        for _ in 0..n.max(0) {
            if self.hero.skills.record.is_empty() {
                continue;
            }
            // Pick a random skill, deleting it from the list.
            let i = self.rn2(self.hero.skills.record.len() as u32) as usize;
            let skill = self.hero.skills.record.remove(i);
            drained.push(skill);
            let tree = &mut self.hero.skills;
            let level = tree.level(skill);
            // C panic("drain_weapon_skill (%d)") for P_UNSKILLED or less
            debug_assert!(
                level > SkillLevel::Unskilled,
                "drain_weapon_skill ({skill:?})"
            );
            let level = prev_level(level); // drop skill one level
            tree.skills.insert(skill, level);
            // refund slots used for skill
            tree.available_slots += slots_required(tree, skill);
            // drain skill training to a value appropriate for new level
            let curradv = practice_needed_to_advance(level);
            let prevadv = practice_needed_to_advance(prev_level(level));
            if tree.practice(skill) >= curradv {
                let back = self.rn2(u32::from(curradv - prevadv)) as u16;
                self.hero.skills.advance.insert(skill, prevadv + back);
            }
        }
        let loc = self.locale;
        for skill in Skill::ALL.into_iter().filter(|s| drained.contains(s)) {
            let some = self.hero.skills.level(skill) >= SkillLevel::Basic;
            let name = Messages::skill_name(skill, self.martial_bonus(), loc);
            say(events, &Messages::forget_training(some, name, loc));
        }
    }
}
